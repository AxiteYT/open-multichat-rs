mod aggregator;
mod config;
mod mock;
mod models;
mod overlay_frontend;
mod state;
mod twitch;
mod web;
mod youtube;

use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use tokio::sync::{broadcast, RwLock};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::aggregator::{Aggregator, MessageIngest};
use crate::config::{CliArgs, Config};
use crate::state::{AppState, StatusState};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let cli = CliArgs::parse();
    let config = Config::load(cli)?;

    let message_ttl = config.message_ttl_seconds.map(Duration::from_secs);
    let aggregator = Arc::new(RwLock::new(Aggregator::new(
        config.max_messages,
        config.buffer_multiplier,
        message_ttl,
    )));
    let (broadcaster, _rx) = broadcast::channel(2048);
    let status = Arc::new(RwLock::new(StatusState::new()));

    let ingest = MessageIngest::new(aggregator.clone(), broadcaster.clone());

    if !config.twitch_channels.is_empty() {
        let channels = config.twitch_channels.clone();
        let ingest_clone = ingest.clone();
        let status_clone = status.clone();
        tokio::spawn(async move {
            twitch::run_twitch(channels, ingest_clone, status_clone).await;
        });
    }

    if !config.youtube_live_urls.is_empty() {
        for url in config.youtube_live_urls.clone() {
            let ingest_clone = ingest.clone();
            let status_clone = status.clone();
            tokio::spawn(async move {
                youtube::run_stream(url, ingest_clone, status_clone).await;
            });
        }
    }

    if config.dev_mode_mock {
        let ingest_clone = ingest.clone();
        let status_clone = status.clone();
        let interval = config.mock_message_interval_ms;
        tokio::spawn(async move {
            mock::run_mock(interval, ingest_clone, status_clone).await;
        });
    }

    let config = Arc::new(config);
    let app_state = AppState {
        config: config.clone(),
        aggregator,
        broadcaster,
        status,
    };

    let bind_addr = format!("{}:{}", config.bind_address, config.port);
    let overlay_url = format!("http://{}/overlay", bind_addr);
    let admin_url = format!("http://{}/admin", bind_addr);
    info!(%overlay_url, %admin_url, "overlay server started");

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    let app = web::build_router(app_state);
    if let Err(err) = axum::serve(listener, app).await {
        warn!(error = ?err, "server stopped");
    }

    Ok(())
}
