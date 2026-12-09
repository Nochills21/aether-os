#!/usr/bin/env bash
# Gate for design/theme.toml. Fails the build on any rule violation.
# Usage: scripts/lint-design.sh [path/to/theme.toml]
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
theme="${1:-$root/design/theme.toml}"

PY=""
for candidate in python3 python; do
    if command -v "$candidate" >/dev/null 2>&1 &&
        "$candidate" -c 'import tomllib' >/dev/null 2>&1; then
        PY="$candidate"
        break
    fi
done

if [ -z "$PY" ]; then
    echo "lint-design: SKIP - no Python >= 3.11 with tomllib available" >&2
    exit 2
fi

if [ ! -f "$theme" ]; then
    echo "lint-design: FAIL - theme not found: $theme" >&2
    exit 2
fi

exec "$PY" "$root/scripts/lib/design_lint.py" "$theme"
