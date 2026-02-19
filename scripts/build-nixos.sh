#!/usr/bin/env bash
set -euo pipefail

nix-shell --command "cargo build --release"

echo "Built: target/release/open-multichat-rs"
