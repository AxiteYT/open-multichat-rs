# open-multichat-rs

A lightweight, local chat overlay that aggregates Twitch + YouTube live chat without user authentication. It serves a transparent OBS Browser Source overlay with real-time updates.

## Quick start

1) Create a config file:

```toml
# config.toml
bind_address = "127.0.0.1"
port = 8787

# Twitch channels (no auth, read-only via IRC)
twitch_channels = ["yourchannel"]

# YouTube live stream URLs (best-effort scraping, no API key)
# Supported forms: watch?v=ID, youtu.be/ID, youtube.com/live/ID
youtube_live_urls = ["https://www.youtube.com/watch?v=VIDEO_ID"]

max_messages = 20
message_ttl_seconds = 90
show_platform_icons = true
buffer_multiplier = 5

dev_mode_mock = false
mock_message_interval_ms = 1250

[theme]
font_family = "Space Grotesk, Avenir Next, Segoe UI, sans-serif"
font_size_px = 18
line_height = 1.35
message_gap_px = 8
username_color = "#EAF2FF"
message_color = "#F5F7FA"
shadow_color = "rgba(0, 0, 0, 0.35)"
fade_out_ms = 600
slide_distance_px = 12
anchor_overlay = "left"
anchor_dock = "left"
```

Anchor options: `left` (default), `right`, `top`, `bottom`. Use `anchor_overlay` for the transparent overlay and `anchor_dock` for the dark dock view.

2) Run the server (from a release binary, or from a local build):

```bash
./open-multichat-rs --config config.toml
```

3) Open the overlay URL in OBS Browser Source:

```
http://127.0.0.1:8787/overlay
```

## OBS Browser Source recommendations

- URL: `http://127.0.0.1:8787/overlay`
- Width/Height: match your scene (e.g., 800x600)
- Custom CSS: not required (overlay is transparent by default)
- Keep source active: disable \"Shutdown source when not visible\" to avoid reconnect churn

A basic admin/status page is available at:

```
http://127.0.0.1:8787/admin
```

For OBS Custom Browser Docks (which can force a white background), use the dark overlay view:

```
http://127.0.0.1:8787/dock
```

## Configuration

You can use either a TOML config or CLI flags. CLI flags override config when provided.

Common flags:

```bash
./open-multichat-rs --config config.toml \
  --twitch-channel mychannel \
  --youtube-live-url "https://www.youtube.com/watch?v=VIDEO_ID" \
  --max-messages 30 \
  --message-ttl-seconds 120
```

Multiple channels/URLs can be comma-separated:

```bash
--twitch-channel channel1,channel2
--youtube-live-url "https://youtu.be/ID1,https://www.youtube.com/watch?v=ID2"
```

## Limitations (no authentication)

- **Twitch**: Uses anonymous IRC (read-only). Some channels may not deliver chat for followers-only/sub-only or restricted chats. If Twitch blocks anonymous read access, the overlay will reconnect and report the error.
- **YouTube**: Uses best-effort scraping of public endpoints. YouTube may change their HTML/JSON layout. If parsing fails, the overlay will log errors and retry.
- **YouTube channel URLs**: If you provide a channel homepage URL, it may not resolve to the active live video. Prefer a direct live/watch URL.

## Troubleshooting

- **No messages**: Verify the channel/stream is live and public; check logs for errors.
- **Port already in use**: change `port` in config or pass `--port`.
- **OBS shows black background**: ensure the browser source background is transparent and the page is `http://127.0.0.1:PORT/overlay`.

## Development

- Recommended: enter the Nix dev shell (includes Rust toolchain + OBS sandbox):

```bash
nix-shell
```

- Run with mock messages:

```bash
./open-multichat-rs --config config.toml --dev-mode-mock
```

- Tests:

```bash
cargo test
```

## Contributing

- Use the Nix dev shell to ensure consistent toolchains and the OBS sandbox:

```bash
nix-shell
```

- Run tests before opening a PR:

```bash
cargo test
```

## Releases (binaries)

These are plain Rust release builds. Prefer running the prebuilt binary directly (`./open-multichat-rs` or `open-multichat-rs.exe`). If you build from source, the output binary is `target/release/open-multichat-rs` (or `.exe` on Windows).

Build all targets (requires rustup + platform toolchains):

```bash
./scripts/build-targets.sh
```

On macOS, the script builds only the macOS targets.

Create release archives (in `dist/`):

```bash
./scripts/package-release.sh
```

Linux (x86_64):

```bash
cargo build --release
```

Run it:

```bash
./target/release/open-multichat-rs --config config.toml
```

macOS (build on macOS):

```bash
rustup toolchain install stable
cargo build --release
```

Run it:

```bash
./target/release/open-multichat-rs --config config.toml
```

Windows (build on Windows, or cross-compile with MinGW on Linux):

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

Run it:

```bash
./target/x86_64-pc-windows-gnu/release/open-multichat-rs.exe --config config.toml
```

Notes:

- Build macOS binaries on a Mac. Apple Silicon hosts build `aarch64-apple-darwin` by default; Intel hosts build `x86_64-apple-darwin`.
- For Windows cross-compiling on Linux, install a MinGW toolchain and ensure `x86_64-w64-mingw32-gcc` is available.

### Linux packages (.deb / .rpm)

Debian/Ubuntu (.deb):

```bash
./scripts/package-deb.sh x86_64-unknown-linux-gnu
```

Fedora/Red Hat (.rpm):

```bash
./scripts/package-rpm.sh x86_64-unknown-linux-gnu
```

These scripts require the packaging tools:

```bash
cargo install cargo-deb cargo-generate-rpm
```

## Nix

Dev shell (includes Rust toolchain + OBS sandbox launcher):

```bash
nix-shell
obs-sandbox
```

## License

GPL-3.0-or-later. See `LICENSE`.
