use clap::{ArgAction, Parser};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Anchor {
    #[serde(alias = "Left", alias = "LEFT")]
    Left,
    #[serde(alias = "Right", alias = "RIGHT")]
    Right,
    #[serde(alias = "Top", alias = "TOP")]
    Top,
    #[serde(alias = "Bottom", alias = "BOTTOM")]
    Bottom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub font_family: String,
    pub font_size_px: u32,
    pub line_height: f32,
    pub message_gap_px: u32,
    pub username_color: String,
    pub message_color: String,
    pub shadow_color: String,
    pub fade_out_ms: u64,
    pub slide_distance_px: u32,
    #[serde(alias = "anchor")]
    pub anchor_overlay: Anchor,
    pub anchor_dock: Anchor,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            font_family: "Space Grotesk, Avenir Next, Segoe UI, sans-serif".to_string(),
            font_size_px: 18,
            line_height: 1.35,
            message_gap_px: 8,
            username_color: "#EAF2FF".to_string(),
            message_color: "#F5F7FA".to_string(),
            shadow_color: "rgba(0, 0, 0, 0.35)".to_string(),
            fade_out_ms: 600,
            slide_distance_px: 12,
            anchor_overlay: Anchor::Left,
            anchor_dock: Anchor::Left,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub bind_address: String,
    pub port: u16,
    pub twitch_channels: Vec<String>,
    pub youtube_live_urls: Vec<String>,
    pub max_messages: usize,
    pub message_ttl_seconds: Option<u64>,
    pub show_platform_icons: bool,
    pub buffer_multiplier: usize,
    pub theme: ThemeConfig,
    pub dev_mode_mock: bool,
    pub mock_message_interval_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bind_address: "127.0.0.1".to_string(),
            port: 8787,
            twitch_channels: Vec::new(),
            youtube_live_urls: Vec::new(),
            max_messages: 20,
            message_ttl_seconds: Some(90),
            show_platform_icons: true,
            buffer_multiplier: 5,
            theme: ThemeConfig::default(),
            dev_mode_mock: false,
            mock_message_interval_ms: 1250,
        }
    }
}

#[derive(Debug, Parser)]
#[command(name = "open-multichat-rs", version, about = "Multi-streaming chat overlay")]
pub struct CliArgs {
    #[arg(long, default_value = "config.toml")]
    pub config: String,

    #[arg(long, value_delimiter = ',')]
    pub twitch_channel: Vec<String>,

    #[arg(long, value_delimiter = ',')]
    pub youtube_live_url: Vec<String>,

    #[arg(long)]
    pub max_messages: Option<usize>,

    #[arg(long)]
    pub message_ttl_seconds: Option<u64>,

    #[arg(long, action = ArgAction::SetTrue)]
    pub show_platform_icons: bool,

    #[arg(long, action = ArgAction::SetTrue)]
    pub hide_platform_icons: bool,

    #[arg(long)]
    pub port: Option<u16>,

    #[arg(long)]
    pub bind: Option<String>,

    #[arg(long, action = ArgAction::SetTrue)]
    pub dev_mode_mock: bool,

    #[arg(long)]
    pub mock_message_interval_ms: Option<u64>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read config file: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse config file: {0}")]
    Toml(#[from] toml::de::Error),
}

impl Config {
    pub fn load(cli: CliArgs) -> Result<Self, ConfigError> {
        let mut config = if Path::new(&cli.config).exists() {
            let contents = fs::read_to_string(&cli.config)?;
            toml::from_str::<Config>(&contents)?
        } else {
            Config::default()
        };

        if !cli.twitch_channel.is_empty() {
            config.twitch_channels = cli.twitch_channel;
        }
        if !cli.youtube_live_url.is_empty() {
            config.youtube_live_urls = cli.youtube_live_url;
        }
        if let Some(max_messages) = cli.max_messages {
            config.max_messages = max_messages;
        }
        if let Some(ttl) = cli.message_ttl_seconds {
            config.message_ttl_seconds = Some(ttl);
        }
        if cli.show_platform_icons {
            config.show_platform_icons = true;
        }
        if cli.hide_platform_icons {
            config.show_platform_icons = false;
        }
        if let Some(port) = cli.port {
            config.port = port;
        }
        if let Some(bind) = cli.bind {
            config.bind_address = bind;
        }
        if cli.dev_mode_mock {
            config.dev_mode_mock = true;
        }
        if let Some(interval) = cli.mock_message_interval_ms {
            config.mock_message_interval_ms = interval;
        }

        if matches!(config.message_ttl_seconds, Some(0)) {
            config.message_ttl_seconds = None;
        }

        Ok(config)
    }
}
