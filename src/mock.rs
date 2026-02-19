use std::sync::Arc;
use std::time::Duration;

use tokio::sync::RwLock;

use crate::aggregator::MessageIngest;
use crate::models::{now_millis, ChatMessage, Platform};
use crate::state::StatusState;

pub async fn run_mock(
    interval_ms: u64,
    ingest: MessageIngest,
    status: Arc<RwLock<StatusState>>,
) {
    {
        let mut status_guard = status.write().await;
        status_guard.set_mock("dev", true, None);
    }

    let usernames = ["Nebula", "Stitch", "Kora", "Mika", "Rune", "Echo"];
    let messages = [
        "Testing overlay.",
        "Mock chat line for layout.",
        "OBS preview looks good.",
        "Live chat incoming.",
        "Wave hello!",
    ];

    let mut index = 0usize;
    let mut ticker = tokio::time::interval(Duration::from_millis(interval_ms.max(300)));

    loop {
        ticker.tick().await;
        let username = usernames[index % usernames.len()];
        let message = messages[index % messages.len()];
        index += 1;

        let msg = ChatMessage {
            platform: Platform::Mock,
            channel: "dev".to_string(),
            username: username.to_string(),
            message: message.to_string(),
            timestamp_ms: now_millis(),
        };
        ingest.ingest(msg).await;
    }
}
