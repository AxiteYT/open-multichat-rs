use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{broadcast, RwLock};

use crate::models::{now_millis, ChatMessage};

#[derive(Debug)]
/// In-memory ring buffer for chat messages with optional TTL pruning.
pub struct Aggregator {
    buffer: VecDeque<ChatMessage>,
    capacity: usize,
    max_messages: usize,
    message_ttl: Option<Duration>,
}

impl Aggregator {
    pub fn new(max_messages: usize, buffer_multiplier: usize, message_ttl: Option<Duration>) -> Self {
        let multiplier = buffer_multiplier.max(1);
        let capacity = max_messages.saturating_mul(multiplier).max(max_messages).max(1);
        Self {
            buffer: VecDeque::with_capacity(capacity),
            capacity,
            max_messages: max_messages.max(1),
            message_ttl,
        }
    }

    pub fn push(&mut self, msg: ChatMessage) {
        let now = now_millis();
        // Keep the buffer tidy before inserting a new message.
        if let Some(ttl) = self.message_ttl {
            self.prune_expired(now, ttl);
        }
        self.buffer.push_back(msg);
        while self.buffer.len() > self.capacity {
            self.buffer.pop_front();
        }
    }

    pub fn snapshot(&self) -> Vec<ChatMessage> {
        let now = now_millis();
        let ttl_ms = self.message_ttl.map(|ttl| ttl.as_millis() as u64);
        // Filter by TTL and then keep only the most recent max_messages.
        let mut filtered: Vec<ChatMessage> = self
            .buffer
            .iter()
            .filter(|msg| match ttl_ms {
                Some(ttl) => now.saturating_sub(msg.timestamp_ms) <= ttl,
                None => true,
            })
            .cloned()
            .collect();
        if filtered.len() > self.max_messages {
            let drain_count = filtered.len() - self.max_messages;
            filtered.drain(0..drain_count);
        }
        filtered
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
    }

    fn prune_expired(&mut self, now: u64, ttl: Duration) {
        let ttl_ms = ttl.as_millis() as u64;
        while let Some(front) = self.buffer.front() {
            if now.saturating_sub(front.timestamp_ms) > ttl_ms {
                self.buffer.pop_front();
            } else {
                break;
            }
        }
    }
}

#[derive(Clone)]
/// Fan-in path for chat sources: write to the ring buffer and broadcast to SSE clients.
pub struct MessageIngest {
    aggregator: Arc<RwLock<Aggregator>>,
    broadcaster: broadcast::Sender<ChatMessage>,
}

impl MessageIngest {
    pub fn new(aggregator: Arc<RwLock<Aggregator>>, broadcaster: broadcast::Sender<ChatMessage>) -> Self {
        Self {
            aggregator,
            broadcaster,
        }
    }

    pub async fn ingest(&self, msg: ChatMessage) {
        {
            let mut agg = self.aggregator.write().await;
            agg.push(msg.clone());
        }
        let _ = self.broadcaster.send(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Platform;

    fn make_msg(index: u64, ts: u64) -> ChatMessage {
        ChatMessage {
            platform: Platform::Twitch,
            channel: "test".to_string(),
            username: format!("user{index}"),
            message: format!("msg{index}"),
            timestamp_ms: ts,
        }
    }

    #[test]
    fn snapshot_respects_max_messages() {
        let mut agg = Aggregator::new(3, 2, None);
        let base = 1_700_000_000_000u64;
        for i in 0..8 {
            agg.push(make_msg(i, base + i));
        }
        let snapshot = agg.snapshot();
        assert_eq!(snapshot.len(), 3);
        assert_eq!(snapshot[0].message, "msg5");
        assert_eq!(snapshot[2].message, "msg7");
    }

    #[test]
    fn snapshot_prunes_by_ttl() {
        let ttl = Duration::from_secs(5);
        let mut agg = Aggregator::new(5, 2, Some(ttl));
        let now = now_millis();
        agg.push(make_msg(1, now - 10_000));
        agg.push(make_msg(2, now - 3_000));
        let snapshot = agg.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].message, "msg2");
    }
}
