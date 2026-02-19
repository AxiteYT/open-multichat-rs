#!/usr/bin/env bash
set -euo pipefail

failures=()
orig_nix_cflags="${NIX_CFLAGS_COMPILE-}"
orig_nix_ldflags="${NIX_LDFLAGS-}"

detect_cc() {
  for cc in "$@"; do
    if command -v "$cc" >/dev/null 2>&1; then
      echo "$cc"
      return 0
    fi
  done
  return 1
}


if ! command -v rustup >/dev/null 2>&1; then
  echo "rustup is required to add cross-compilation targets." >&2
  echo "Install rustup from https://rustup.rs or use your system package manager." >&2
  exit 1
fi

host_os="$(uname -s || true)"
if [ "${host_os}" = "Darwin" ]; then
  targets=(
    x86_64-apple-darwin
    aarch64-apple-darwin
  )
else
  targets=(
    x86_64-unknown-linux-gnu
    x86_64-pc-windows-gnu
  )
fi


for target in "${targets[@]}"; do
  echo "==> Building ${target}"
  rustup target add "${target}" || failures+=("${target} (rustup target add)")

  unset CC_x86_64_pc_windows_gnu CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER

  case "${target}" in
    x86_64-pc-windows-gnu)
      if cc=$(detect_cc x86_64-w64-mingw32-gcc); then
        export CC_x86_64_pc_windows_gnu="$cc"
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$cc"
        export NIX_CFLAGS_COMPILE=""
        export NIX_LDFLAGS=""
      fi
      ;;
  esac

  if ! cargo build --release --target "${target}"; then
    failures+=("${target} (cargo build)")
  fi

  export NIX_CFLAGS_COMPILE="${orig_nix_cflags}"
  export NIX_LDFLAGS="${orig_nix_ldflags}"
done

if [ "${#failures[@]}" -ne 0 ]; then
  echo "Build failures:" >&2
  for failure in "${failures[@]}"; do
    echo "  - ${failure}" >&2
  done
  exit 1
fi
