use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::aggregator::MessageIngest;
use crate::models::{now_millis, ChatMessage, Platform};
use crate::state::StatusState;

#[derive(Debug, thiserror::Error)]
pub enum TwitchError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("disconnected")]
    Disconnected,
}

pub async fn run_twitch(
    channels: Vec<String>,
    ingest: MessageIngest,
    status: Arc<RwLock<StatusState>>,
) {
    // Anonymous IRC read-only connection with reconnect + exponential backoff.
    if channels.is_empty() {
        return;
    }

    let channels = channels
        .into_iter()
        .map(|ch| ch.trim_start_matches('#').to_lowercase())
        .collect::<Vec<_>>();

    let mut backoff = Backoff::new(Duration::from_secs(1), Duration::from_secs(30));
    loop {
        let result = connect_and_run(&channels, &ingest, &status).await;
        match result {
            Ok(_) => backoff.reset(),
            Err(err) => {
                warn!(error = ?err, "twitch connection error");
                let mut status_guard = status.write().await;
                for channel in &channels {
                    status_guard.set_twitch(channel, false, Some(err.to_string()));
                }
            }
        }
        let delay = backoff.next_delay();
        tokio::time::sleep(delay).await;
    }
}

async fn connect_and_run(
    channels: &[String],
    ingest: &MessageIngest,
    status: &Arc<RwLock<StatusState>>,
) -> Result<(), TwitchError> {
    let stream = TcpStream::connect("irc.chat.twitch.tv:6667").await?;
    info!("connected to twitch irc");

    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);

    let nick = format!("justinfan{}", now_millis() % 100_000);
    // Twitch allows anonymous logins using a "justinfan" nickname and dummy PASS.
    send_line(&mut writer, "PASS SCHMOOPIIE").await?;
    send_line(&mut writer, &format!("NICK {nick}")).await?;

    for channel in channels {
        send_line(&mut writer, &format!("JOIN #{channel}")).await?;
    }

    {
        let mut status_guard = status.write().await;
        for channel in channels {
            status_guard.set_twitch(channel, true, None);
        }
    }

    let mut line = String::new();
    loop {
        line.clear();
        let bytes = reader.read_line(&mut line).await?;
        if bytes == 0 {
            return Err(TwitchError::Disconnected);
        }
        let trimmed = line.trim_end_matches(|c| c == '\r' || c == '\n');
        if trimmed.starts_with("PING ") {
            let payload = trimmed.trim_start_matches("PING ");
            send_line(&mut writer, &format!("PONG {payload}")).await?;
            continue;
        }
        if let Some(msg) = parse_privmsg(trimmed) {
            ingest.ingest(msg).await;
        }
    }
}

async fn send_line(writer: &mut tokio::net::tcp::OwnedWriteHalf, line: &str) -> Result<(), std::io::Error> {
    writer.write_all(line.as_bytes()).await?;
    writer.write_all(b"\r\n").await?;
    writer.flush().await?;
    Ok(())
}

pub fn parse_privmsg(line: &str) -> Option<ChatMessage> {
    // Minimal IRC parser: strips tags, extracts PRIVMSG, ignores other commands.
    let mut slice = line;
    if slice.starts_with('@') {
        slice = slice.splitn(2, ' ').nth(1)?;
    }
    if !slice.starts_with(':') {
        return None;
    }
    let (before, trailing) = match slice.find(" :") {
        Some(idx) => (&slice[..idx], Some(&slice[idx + 2..])),
        None => (slice, None),
    };
    let mut parts = before.split_whitespace();
    let prefix = parts.next()?.trim_start_matches(':');
    let command = parts.next()?;
    if command != "PRIVMSG" {
        return None;
    }
    let channel = parts.next()?.trim_start_matches('#');
    let username = prefix.split('!').next().unwrap_or("unknown");
    let message = trailing.unwrap_or("");

    Some(ChatMessage {
        platform: Platform::Twitch,
        channel: channel.to_string(),
        username: username.to_string(),
        message: message.to_string(),
        timestamp_ms: now_millis(),
    })
}

struct Backoff {
    base: Duration,
    max: Duration,
    current: Duration,
}

impl Backoff {
    fn new(base: Duration, max: Duration) -> Self {
        Self {
            base,
            max,
            current: base,
        }
    }

    fn reset(&mut self) {
        self.current = self.base;
    }

    fn next_delay(&mut self) -> Duration {
        let delay = self.current;
        self.current = (self.current * 2).min(self.max);
        delay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_privmsg() {
        let line = ":testuser!testuser@testuser.tmi.twitch.tv PRIVMSG #mychannel :hello world";
        let msg = parse_privmsg(line).expect("parsed");
        assert_eq!(msg.channel, "mychannel");
        assert_eq!(msg.username, "testuser");
        assert_eq!(msg.message, "hello world");
    }

    #[test]
    fn ignores_non_privmsg() {
        let line = ":tmi.twitch.tv 001 justinfan123 :Welcome, GLHF!";
        assert!(parse_privmsg(line).is_none());
    }
}
