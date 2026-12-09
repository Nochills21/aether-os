#!/usr/bin/env bash
# Build the shell on a Windows host: rustup GNU toolchain + MinGW-w64 gcc.
# On Debian the same crate builds against the standard gnu/glibc toolchain with
# `cargo build --release`; this script only adds the Windows toolchain path.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
toolchain="${AETHER_TOOLCHAIN:-$HOME/AppData/Local/aether-toolchain}"
export PATH="$toolchain/mingw64/bin:$HOME/.cargo/bin:$PATH"

if ! command -v cargo >/dev/null 2>&1; then
  echo "build-shell: no cargo. Install Rust (rustup) and MinGW-w64, or set AETHER_TOOLCHAIN." >&2
  exit 1
fi

cd "$root/shell"
cargo build --release "$@"
echo "build-shell: $root/shell/target/release/aether-shell.exe"
