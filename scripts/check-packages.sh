#!/usr/bin/env bash
# Verify that every package named in build/live/config/package-lists exists in
# the Debian archive for the target suite.
#
# Why: a typo in a package list is a build failure 40 minutes in, or worse, a
# package silently pulled from testing. This checks names against the live
# archive index so the list cannot drift into fiction.
#
# Usage: scripts/check-packages.sh [suite]   (default: trixie)
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SUITE="${1:-trixie}"
LIST_DIR="$ROOT/build/live/config/package-lists"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

command -v curl >/dev/null || { echo "check-packages: curl required" >&2; exit 2; }

# Collect package names (skip comments and blanks), dedupe.
grep -hv '^\s*#' "$LIST_DIR"/*.list.chroot 2>/dev/null |
    grep -v '^\s*$' | tr -d ' \r' | sort -u > "$TMP/pkgs"

total=$(wc -l < "$TMP/pkgs")
echo "check-packages: $total unique packages against Debian '$SUITE'"

check_one() {
    local pkg="$1" suite="$2"
    local url="https://packages.debian.org/search?keywords=${pkg}&searchon=names&suite=${suite}&section=all"
    local page
    page="$(curl -fsSL --max-time 25 "$url" 2>/dev/null | sed -e 's/<[^>]*>/ /g')"
    if grep -qE "Package ${pkg//+/\\+}([^a-z0-9]|$)" <<< "$page"; then
        return 0
    fi
    echo "MISSING $pkg"
    return 1
}
export -f check_one

# shellcheck disable=SC2016
cat "$TMP/pkgs" | xargs -P 8 -I{} bash -c 'check_one "$@"' _ {} "$SUITE" \
    > "$TMP/missing" 2>/dev/null

missing=$(grep -c '^MISSING' "$TMP/missing" || true)
present=$((total - missing))

echo "present: $present / $total"
if [ "$missing" -gt 0 ]; then
    echo
    echo "not found in $SUITE:"
    grep '^MISSING' "$TMP/missing" | sed 's/^MISSING /  /' | sort
    exit 1
fi
echo "all package names resolve in $SUITE"
