use std::convert::Infallible;
use std::time::Duration;

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::StreamExt;
use tokio_stream::wrappers::BroadcastStream;

use crate::overlay_frontend;
use crate::state::AppState;

pub fn build_router(state: AppState) -> Router {
    // Single router for assets + API endpoints used by OBS Browser Sources.
    Router::new()
        .route("/", get(overlay))
        .route("/overlay", get(overlay))
        .route("/overlay.css", get(overlay_css))
        .route("/overlay.js", get(overlay_js))
        .route("/icons/twitch.svg", get(twitch_svg))
        .route("/icons/youtube.svg", get(youtube_svg))
        .route("/admin", get(admin))
        .route("/admin.css", get(admin_css))
        .route("/admin.js", get(admin_js))
        .route("/dock", get(dock))
        .route("/dock.css", get(dock_css))
        .route("/api/messages", get(api_messages))
        .route("/api/stream", get(api_stream))
        .route("/api/status", get(api_status))
        .route("/api/clear", post(api_clear))
        .with_state(state)
}

async fn overlay(State(state): State<AppState>) -> Html<String> {
    Html(overlay_frontend::overlay_html(&state.config))
}

async fn overlay_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css")],
        overlay_frontend::overlay_css(),
    )
}

async fn overlay_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript")],
        overlay_frontend::overlay_js(),
    )
}

async fn admin() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html")],
        overlay_frontend::admin_html(),
    )
}

async fn admin_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css")],
        overlay_frontend::admin_css(),
    )
}

async fn admin_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/javascript")],
        overlay_frontend::admin_js(),
    )
}

async fn dock(State(state): State<AppState>) -> Html<String> {
    Html(overlay_frontend::dock_html(&state.config))
}

async fn dock_css() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css")],
        overlay_frontend::dock_css(),
    )
}

async fn twitch_svg() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "image/svg+xml")],
        overlay_frontend::twitch_svg(),
    )
}

async fn youtube_svg() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "image/svg+xml")],
        overlay_frontend::youtube_svg(),
    )
}

async fn api_messages(State(state): State<AppState>) -> impl IntoResponse {
    let snapshot = state.aggregator.read().await.snapshot();
    Json(snapshot)
}

async fn api_stream(State(state): State<AppState>) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    // BroadcastStream turns the fan-out channel into a backpressure-friendly SSE stream.
    let rx = state.broadcaster.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|result| async move {
        match result {
            Ok(msg) => {
                let data = serde_json::to_string(&msg).unwrap_or_default();
                Some(Ok(Event::default().event("chat").data(data)))
            }
            Err(_) => None,
        }
    });

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}

async fn api_status(State(state): State<AppState>) -> impl IntoResponse {
    let status = state.status.read().await.clone();
    Json(status)
}

async fn api_clear(State(state): State<AppState>) -> impl IntoResponse {
    state.aggregator.write().await.clear();
    StatusCode::NO_CONTENT
}
