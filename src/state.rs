use serde::Serialize;
use std::sync::Arc;

use tokio::sync::{broadcast, RwLock};

use crate::aggregator::Aggregator;
use crate::config::Config;
use crate::models::{now_millis, ChatMessage};

#[derive(Debug, Clone, Serialize)]
pub struct SourceStatus {
    pub name: String,
    pub connected: bool,
    pub last_change_ms: u64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusState {
    pub twitch: Vec<SourceStatus>,
    pub youtube: Vec<SourceStatus>,
    pub mock: Vec<SourceStatus>,
    pub started_at_ms: u64,
}

impl StatusState {
    pub fn new() -> Self {
        Self {
            twitch: Vec::new(),
            youtube: Vec::new(),
            mock: Vec::new(),
            started_at_ms: now_millis(),
        }
    }

    pub fn set_twitch(&mut self, name: &str, connected: bool, error: Option<String>) {
        upsert_status(&mut self.twitch, name, connected, error);
    }

    pub fn set_youtube(&mut self, name: &str, connected: bool, error: Option<String>) {
        upsert_status(&mut self.youtube, name, connected, error);
    }

    pub fn set_mock(&mut self, name: &str, connected: bool, error: Option<String>) {
        upsert_status(&mut self.mock, name, connected, error);
    }
}

fn upsert_status(list: &mut Vec<SourceStatus>, name: &str, connected: bool, error: Option<String>) {
    let now = now_millis();
    if let Some(existing) = list.iter_mut().find(|entry| entry.name == name) {
        existing.connected = connected;
        existing.last_change_ms = now;
        existing.last_error = error;
        return;
    }

    list.push(SourceStatus {
        name: name.to_string(),
        connected,
        last_change_ms: now,
        last_error: error,
    });
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub aggregator: Arc<RwLock<Aggregator>>,
    pub broadcaster: broadcast::Sender<ChatMessage>,
    pub status: Arc<RwLock<StatusState>>,
}
