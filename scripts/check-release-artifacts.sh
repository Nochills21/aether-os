#!/usr/bin/env bash
# Fail when a test-only binary reaches the release artifact set.
#
# The hardware self-test needs a fake `fwupdmgr`. That binary is gated behind
# the `test-tools` cargo feature, so a plain release build cannot produce it and
# cargo refuses to build it by name without the feature. This script proves
# both facts on the actual artifact folder and prints what a release carries.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root/shell"

CARGO="${CARGO:-}"
if [ -z "$CARGO" ]; then
    if command -v cargo >/dev/null 2>&1; then
        CARGO=cargo
    elif [ -x "$HOME/.cargo/bin/cargo" ]; then
        CARGO="$HOME/.cargo/bin/cargo"
    else
        echo "FAIL artifact-check: cargo is not installed"
        exit 1
    fi
fi

# A stub (or its dep file) left by an earlier test build would make the check
# meaningless.
rm -f target/release/fwupdmgr-stub target/release/fwupdmgr-stub.exe target/release/fwupdmgr-stub.d

echo "artifact-check: building the release set the normal way"
"$CARGO" build --release --locked >/dev/null 2>&1

if ! ls target/release/aether-shell* >/dev/null 2>&1; then
    echo "FAIL artifact-check: the shell binary is missing from target/release"
    exit 1
fi

stub=$(find target/release -maxdepth 1 -type f -name '*fwupdmgr*' -print)
if [ -n "$stub" ]; then
    echo "FAIL artifact-check: a test-only stub is in the release set:"
    printf '%s\n' "$stub"
    exit 1
fi

echo "artifact-check: release binaries:"
find target/release -maxdepth 1 -type f \( -name 'aether-shell*' -o -name 'fwupdmgr*' \) -print | sort

if "$CARGO" build --release --bin fwupdmgr-stub >/tmp/aether-stub-refusal.log 2>&1; then
    echo "FAIL artifact-check: cargo built the stub without the test-tools feature"
    exit 1
fi
if ! grep -q "requires the features" /tmp/aether-stub-refusal.log; then
    echo "FAIL artifact-check: the refusal did not name the required feature"
    tail -5 /tmp/aether-stub-refusal.log
    exit 1
fi
echo "artifact-check: cargo refuses the stub without test-tools, as intended"

if [ ! -x target/release/aether-shell.exe ] && [ ! -x target/release/aether-shell ]; then
    echo "FAIL artifact-check: the shell binary is not executable"
    exit 1
fi

echo "artifact-check: PASS. The release set carries the shell only."
