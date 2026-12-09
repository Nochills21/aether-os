#!/usr/bin/env bash
# Run the compiled AetherOS shell. The Rust toolchain and MinGW live outside the
# source tree on this host; both are only needed to build, not to run.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
toolchain="${AETHER_TOOLCHAIN:-$HOME/AppData/Local/aether-toolchain}"
export PATH="$toolchain/mingw64/bin:$HOME/.cargo/bin:$PATH"

bin="$root/shell/target/release/aether-shell.exe"
if [ ! -x "$bin" ]; then
  echo "run-shell: $bin is missing; build it with scripts/build-shell.sh" >&2
  exit 1
fi
exec "$bin" "$@"
