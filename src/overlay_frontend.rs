use serde::Serialize;

use crate::config::{Anchor, Config, ThemeConfig};

const OVERLAY_HTML: &str = include_str!("../assets/overlay.html");
const OVERLAY_CSS: &str = include_str!("../assets/overlay.css");
const OVERLAY_JS: &str = include_str!("../assets/overlay.js");
const ADMIN_HTML: &str = include_str!("../assets/admin.html");
const ADMIN_CSS: &str = include_str!("../assets/admin.css");
const ADMIN_JS: &str = include_str!("../assets/admin.js");
const DOCK_HTML: &str = include_str!("../assets/dock.html");
const DOCK_CSS: &str = include_str!("../assets/dock.css");
const TWITCH_SVG: &str = include_str!("../assets/twitch.svg");
const YOUTUBE_SVG: &str = include_str!("../assets/youtube.svg");

#[derive(Serialize)]
struct OverlayConfig {
    max_messages: usize,
    message_ttl_seconds: Option<u64>,
    show_platform_icons: bool,
    theme: ThemePayload,
}

#[derive(Serialize)]
struct ThemePayload {
    font_family: String,
    font_size_px: u32,
    line_height: f32,
    message_gap_px: u32,
    username_color: String,
    message_color: String,
    shadow_color: String,
    fade_out_ms: u64,
    slide_distance_px: u32,
    anchor: Anchor,
}

impl ThemePayload {
    fn from_config(theme: &ThemeConfig, anchor: Anchor) -> Self {
        Self {
            font_family: theme.font_family.clone(),
            font_size_px: theme.font_size_px,
            line_height: theme.line_height,
            message_gap_px: theme.message_gap_px,
            username_color: theme.username_color.clone(),
            message_color: theme.message_color.clone(),
            shadow_color: theme.shadow_color.clone(),
            fade_out_ms: theme.fade_out_ms,
            slide_distance_px: theme.slide_distance_px,
            anchor,
        }
    }
}

pub fn overlay_html(config: &Config) -> String {
    // Inject the runtime config into the HTML so the overlay can boot without extra requests.
    let overlay_config = OverlayConfig {
        max_messages: config.max_messages,
        message_ttl_seconds: config.message_ttl_seconds,
        show_platform_icons: config.show_platform_icons,
        theme: ThemePayload::from_config(&config.theme, config.theme.anchor_overlay.clone()),
    };
    let json = serde_json::to_string(&overlay_config).unwrap_or_else(|_| "{}".to_string());
    OVERLAY_HTML.replace("{{CONFIG_JSON}}", &json)
}

pub fn overlay_css() -> &'static str {
    OVERLAY_CSS
}

pub fn overlay_js() -> &'static str {
    OVERLAY_JS
}

pub fn admin_html() -> &'static str {
    ADMIN_HTML
}

pub fn admin_css() -> &'static str {
    ADMIN_CSS
}

pub fn admin_js() -> &'static str {
    ADMIN_JS
}

pub fn dock_html(config: &Config) -> String {
    // Dock is the same renderer with a dark background + separate anchor setting.
    let overlay_config = OverlayConfig {
        max_messages: config.max_messages,
        message_ttl_seconds: config.message_ttl_seconds,
        show_platform_icons: config.show_platform_icons,
        theme: ThemePayload::from_config(&config.theme, config.theme.anchor_dock.clone()),
    };
    let json = serde_json::to_string(&overlay_config).unwrap_or_else(|_| "{}".to_string());
    DOCK_HTML.replace("{{CONFIG_JSON}}", &json)
}

pub fn dock_css() -> &'static str {
    DOCK_CSS
}

pub fn twitch_svg() -> &'static str {
    TWITCH_SVG
}

pub fn youtube_svg() -> &'static str {
    YOUTUBE_SVG
}
