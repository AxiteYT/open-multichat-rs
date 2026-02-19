#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

echo "Packaging release artifacts..."

version="$(awk -F'"' '/^version[[:space:]]*=/ { print $2; exit }' Cargo.toml)"
if [ -z "${version}" ]; then
  version="unknown"
fi

./scripts/build-targets.sh

dist_dir="$root/dist"
rm -rf "$dist_dir"
mkdir -p "$dist_dir"

archive_from_binary() {
  local target="$1"
  local bin_path="$2"

  if [ ! -f "$bin_path" ]; then
    echo "Skipping ${target}: missing ${bin_path}" >&2
    return 0
  fi

  local base="open-multichat-rs-${version}-${target}"
  local staging
  staging="$(mktemp -d)"

  cp "$bin_path" "$staging/"
  cp README.md LICENSE config.example.toml "$staging/"

  if [[ "$target" == *windows* ]]; then
    if command -v zip >/dev/null 2>&1; then
      (cd "$staging" && zip -q -r "$dist_dir/${base}.zip" .)
    elif command -v python3 >/dev/null 2>&1; then
      (cd "$staging" && DIST_DIR="$dist_dir" BASE_NAME="$base" python3 - <<'PY'
import os
import zipfile

dist_dir = os.environ["DIST_DIR"]
base = os.environ["BASE_NAME"]
zip_path = os.path.join(dist_dir, f"{base}.zip")

with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
    for root, _, files in os.walk("."):
        for name in files:
            path = os.path.join(root, name)
            arcname = os.path.relpath(path, ".")
            zf.write(path, arcname)
PY
      )
    else
      echo "zip or python3 is required to build Windows zip archives." >&2
      return 1
    fi
  else
    (cd "$staging" && tar -czf "$dist_dir/${base}.tar.gz" .)
  fi

  rm -rf "$staging"
}

host_os="$(uname -s || true)"
if [ "${host_os}" = "Darwin" ]; then
  archive_from_binary "x86_64-apple-darwin" "target/x86_64-apple-darwin/release/open-multichat-rs"
  archive_from_binary "aarch64-apple-darwin" "target/aarch64-apple-darwin/release/open-multichat-rs"
else
  archive_from_binary "x86_64-unknown-linux-gnu" "target/x86_64-unknown-linux-gnu/release/open-multichat-rs"
  archive_from_binary "x86_64-pc-windows-gnu" "target/x86_64-pc-windows-gnu/release/open-multichat-rs.exe"
fi

if compgen -G "target/debian/*.deb" >/dev/null; then
  cp target/debian/*.deb "$dist_dir/"
fi

if find target -path "*/generate-rpm/*.rpm" -print -quit | grep -q .; then
  find target -path "*/generate-rpm/*.rpm" -exec cp {} "$dist_dir/" \;
fi

echo "Release artifacts written to $dist_dir"
