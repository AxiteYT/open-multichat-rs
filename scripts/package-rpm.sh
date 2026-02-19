#!/usr/bin/env bash
set -euo pipefail

target="${1:-x86_64-unknown-linux-gnu}"

if ! command -v cargo-generate-rpm >/dev/null 2>&1; then
  echo "cargo-generate-rpm is required. Install with: cargo install cargo-generate-rpm" >&2
  exit 1
fi

cargo build --release --target "${target}"

bin_path="target/${target}/release/open-multichat-rs"
staging_path="target/release/open-multichat-rs"
if [ -f "${bin_path}" ]; then
  mkdir -p "target/release"
  cp "${bin_path}" "${staging_path}"
fi

cargo generate-rpm --target "${target}"
