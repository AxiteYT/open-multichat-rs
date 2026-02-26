use std::sync::Arc;
use std::time::Duration;

use reqwest::Client;
use serde_json::Value;
use tokio::sync::RwLock;
use tracing::{info, warn};
use url::Url;

use crate::aggregator::MessageIngest;
use crate::models::{now_millis, ChatMessage, Platform};
use crate::state::StatusState;

#[derive(Debug, thiserror::Error)]
pub enum YouTubeError {
    #[error("invalid youtube url")]
    InvalidUrl,
    #[error("missing youtube config data")]
    MissingConfig,
    #[error("missing continuation")]
    MissingContinuation,
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("http status {0}")]
    HttpStatus(reqwest::StatusCode),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
struct InitialState {
    api_key: String,
    context: Value,
    continuation: String,
    channel_label: String,
}

pub async fn run_stream(
    url: String,
    ingest: MessageIngest,
    status: Arc<RwLock<StatusState>>,
) {
    // Best-effort polling loop: scrape watch page for config, then use the live chat API.
    let client = Client::builder()
        .user_agent("open-multichat-rs")
        .timeout(Duration::from_secs(15))
        .build()
        .expect("reqwest client");

    let mut backoff = Backoff::new(Duration::from_secs(2), Duration::from_secs(60));

    loop {
        let result = fetch_initial_state(&client, &url).await;
        let initial = match result {
            Ok(state) => {
                backoff.reset();
                {
                    let mut status_guard = status.write().await;
                    status_guard.set_youtube(&url, true, None);
                }
                state
            }
            Err(err) => {
                warn!(error = ?err, "youtube init failed");
                let mut status_guard = status.write().await;
                status_guard.set_youtube(&url, false, Some(err.to_string()));
                tokio::time::sleep(backoff.next_delay()).await;
                continue;
            }
        };

        if let Err(err) = poll_live_chat(&client, initial, &ingest).await {
            warn!(error = ?err, "youtube polling failed");
            let mut status_guard = status.write().await;
            status_guard.set_youtube(&url, false, Some(err.to_string()));
            tokio::time::sleep(backoff.next_delay()).await;
        }
    }
}

async fn fetch_initial_state(client: &Client, url: &str) -> Result<InitialState, YouTubeError> {
    // Scrape the watch page to extract API key, context, and initial continuation.
    let video_id = extract_video_id(url).ok_or(YouTubeError::InvalidUrl)?;
    let watch_url = format!("https://www.youtube.com/watch?v={video_id}");
    let body = client.get(&watch_url).send().await?.text().await?;

    let ytcfg = extract_ytcfg(&body).ok_or(YouTubeError::MissingConfig)?;
    let api_key = ytcfg
        .get("INNERTUBE_API_KEY")
        .and_then(Value::as_str)
        .ok_or(YouTubeError::MissingConfig)?
        .to_string();
    let context = ytcfg
        .get("INNERTUBE_CONTEXT")
        .cloned()
        .ok_or(YouTubeError::MissingConfig)?;

    let initial_data = extract_yt_initial_data(&body).ok_or(YouTubeError::MissingConfig)?;
    let continuation = extract_continuation(&initial_data).ok_or(YouTubeError::MissingContinuation)?;

    Ok(InitialState {
        api_key,
        context,
        continuation,
        channel_label: video_id,
    })
}

async fn poll_live_chat(
    client: &Client,
    mut state: InitialState,
    ingest: &MessageIngest,
) -> Result<(), YouTubeError> {
    info!(channel = %state.channel_label, "youtube live chat polling started");
    loop {
        let url = format!(
            "https://www.youtube.com/youtubei/v1/live_chat/get_live_chat?key={}",
            state.api_key
        );
        let payload = serde_json::json!({
            "context": state.context.clone(),
            "continuation": state.continuation.clone(),
        });
        let response = client.post(url).json(&payload).send().await?;
        if !response.status().is_success() {
            return Err(YouTubeError::HttpStatus(response.status()));
        }
        let body: Value = response.json().await?;
        let parsed = parse_live_chat_response(&body, &state.channel_label);
        for message in parsed.messages {
            ingest.ingest(message).await;
        }
        if let Some(next) = parsed.next_continuation {
            state.continuation = next;
        } else {
            return Err(YouTubeError::MissingContinuation);
        }
        let wait_ms = parsed.timeout_ms.unwrap_or(1000).max(400);
        tokio::time::sleep(Duration::from_millis(wait_ms)).await;
    }
}

pub(crate) struct PollResult {
    messages: Vec<ChatMessage>,
    next_continuation: Option<String>,
    timeout_ms: Option<u64>,
}

pub fn parse_live_chat_response(value: &Value, channel_label: &str) -> PollResult {
    // Pull new messages + the next continuation token from a live chat response.
    let continuation = value
        .pointer("/continuationContents/liveChatContinuation");

    let mut messages = Vec::new();
    let mut next_continuation = None;
    let mut timeout_ms = None;

    if let Some(cont) = continuation {
        if let Some(actions) = cont.get("actions").and_then(Value::as_array) {
            for action in actions {
                if let Some(item) = action
                    .get("addChatItemAction")
                    .and_then(|a| a.get("item"))
                    .and_then(|item| item.get("liveChatTextMessageRenderer"))
                {
                    if let Some(message) = parse_text_renderer(item, channel_label) {
                        messages.push(message);
                    }
                }
            }
        }

        if let Some(continuations) = cont.get("continuations").and_then(Value::as_array) {
            for cont in continuations {
                if let Some(data) = cont.get("timedContinuationData") {
                    next_continuation = data
                        .get("continuation")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string());
                    timeout_ms = data.get("timeoutMs").and_then(Value::as_u64);
                }
                if next_continuation.is_some() {
                    break;
                }
            }
        }
    }

    PollResult {
        messages,
        next_continuation,
        timeout_ms,
    }
}

fn parse_text_renderer(renderer: &Value, channel_label: &str) -> Option<ChatMessage> {
    let username = renderer
        .get("authorName")
        .and_then(extract_text)
        .unwrap_or_else(|| "unknown".to_string());
    let message = renderer
        .get("message")
        .and_then(extract_runs)
        .unwrap_or_default();
    let timestamp_ms = renderer
        .get("timestampUsec")
        .and_then(Value::as_str)
        .and_then(|s| s.parse::<u64>().ok())
        .map(|us| us / 1000)
        .unwrap_or_else(now_millis);

    if message.is_empty() {
        return None;
    }

    Some(ChatMessage {
        platform: Platform::Youtube,
        channel: channel_label.to_string(),
        username,
        message,
        timestamp_ms,
    })
}

fn extract_runs(value: &Value) -> Option<String> {
    if let Some(simple) = value.get("simpleText").and_then(Value::as_str) {
        return Some(simple.to_string());
    }
    let runs = value.get("runs")?.as_array()?;
    let mut out = String::new();
    for run in runs {
        if let Some(text) = run.get("text").and_then(Value::as_str) {
            out.push_str(text);
        }
    }
    Some(out)
}

fn extract_text(value: &Value) -> Option<String> {
    if let Some(simple) = value.get("simpleText").and_then(Value::as_str) {
        return Some(simple.to_string());
    }
    if let Some(runs) = value.get("runs").and_then(Value::as_array) {
        let mut out = String::new();
        for run in runs {
            if let Some(text) = run.get("text").and_then(Value::as_str) {
                out.push_str(text);
            }
        }
        if !out.is_empty() {
            return Some(out);
        }
    }
    None
}

fn extract_video_id(url: &str) -> Option<String> {
    let parsed = Url::parse(url)
        .or_else(|_| Url::parse(&format!("https://{url}")))
        .ok()?;
    let host = parsed.host_str().unwrap_or("");

    if host.contains("youtu.be") {
        return parsed.path_segments().and_then(|mut segs| segs.next()).map(|s| s.to_string());
    }

    let path = parsed.path();
    if path.starts_with("/watch") {
        return parsed
            .query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| v.to_string());
    }

    if path.starts_with("/live/") || path.starts_with("/embed/") {
        return parsed.path_segments().and_then(|segs| segs.last()).map(|s| s.to_string());
    }

    None
}

fn extract_ytcfg(body: &str) -> Option<Value> {
    let marker = "ytcfg.set(";
    let json = extract_json_object(body, marker)?;
    serde_json::from_str(&json).ok()
}

fn extract_yt_initial_data(body: &str) -> Option<Value> {
    let markers = [
        "var ytInitialData = ",
        "window[\"ytInitialData\"] = ",
        "ytInitialData = ",
    ];
    for marker in markers {
        if let Some(json) = extract_json_object(body, marker) {
            if let Ok(value) = serde_json::from_str::<Value>(&json) {
                return Some(value);
            }
        }
    }
    None
}

fn extract_json_object(body: &str, marker: &str) -> Option<String> {
    // Naive brace matching for JSON blobs embedded in HTML.
    let start = body.find(marker)? + marker.len();
    let bytes = body.as_bytes();
    let mut idx = start;
    while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    if idx >= bytes.len() || bytes[idx] != b'{' {
        return None;
    }
    let mut depth = 0i32;
    for i in idx..bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(body[idx..=i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

fn extract_continuation(value: &Value) -> Option<String> {
    // Depth-first search for a continuation token in the initial data tree.
    if let Some(obj) = value.as_object() {
        if let Some(live_chat) = obj.get("liveChatRenderer").or_else(|| obj.get("liveChatContinuation")) {
            if let Some(found) = continuation_from_live_chat(live_chat) {
                return Some(found);
            }
        }
        for val in obj.values() {
            if let Some(found) = extract_continuation(val) {
                return Some(found);
            }
        }
    } else if let Some(arr) = value.as_array() {
        for val in arr {
            if let Some(found) = extract_continuation(val) {
                return Some(found);
            }
        }
    }
    None
}

fn continuation_from_live_chat(value: &Value) -> Option<String> {
    let continuations = value.get("continuations")?.as_array()?;
    for cont in continuations {
        if let Some(data) = cont.get("reloadContinuationData").or_else(|| cont.get("timedContinuationData")) {
            if let Some(token) = data.get("continuation").and_then(Value::as_str) {
                return Some(token.to_string());
            }
        }
    }
    None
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
    use pretty_assertions::assert_eq;

    #[test]
    fn extracts_video_id() {
        assert_eq!(
            extract_video_id("https://www.youtube.com/watch?v=abc123"),
            Some("abc123".to_string())
        );
        assert_eq!(
            extract_video_id("https://youtu.be/xyz987"),
            Some("xyz987".to_string())
        );
        assert_eq!(
            extract_video_id("https://www.youtube.com/live/liveid456"),
            Some("liveid456".to_string())
        );
    }

    #[test]
    fn parses_live_chat_payload() {
        let fixture = include_str!("../tests/fixtures/youtube_live_chat.json");
        let value: Value = serde_json::from_str(fixture).expect("json");
        let result = parse_live_chat_response(&value, "channel");
        assert_eq!(result.messages.len(), 1);
        let msg = &result.messages[0];
        assert_eq!(msg.username, "Alice");
        assert_eq!(msg.message, "Hello world");
        assert_eq!(result.next_continuation, Some("NEXT_CONT".to_string()));
        assert_eq!(result.timeout_ms, Some(1200));
    }
}
