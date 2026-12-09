#!/usr/bin/env bash
# Regenerate the live captures from the compiled binary. The binary renders its
# own widgets into an offscreen framebuffer at each size and scale, so the
# 1920x1080 and 2x images do not depend on this host's 1280x800 panel.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
out="${1:-design/renders/live}"
scripts/run-shell.sh --capture-all "$out"
echo "capture-live: $out"
