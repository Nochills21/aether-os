#!/usr/bin/env bash
# Batch B4 Linux integration probe.
#
# Runs on a Linux host or guest (WSL Debian or the QEMU image). It prints real
# values from /proc, /sys and read-only tools, then runs the shell's own
# fixture self-tests and one real health probe. It changes nothing.
#
# Usage: bash scripts/qa-linux-integration.sh [path-to-aether-shell]
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SHELL_BIN="${1:-}"
if [ -z "$SHELL_BIN" ]; then
    for candidate in \
        "$ROOT/shell/target/release/aether-shell" \
        "$ROOT/shell/target/debug/aether-shell" \
        "/usr/bin/aether-shell"; do
        if [ -x "$candidate" ]; then
            SHELL_BIN="$candidate"
            break
        fi
    done
fi

fails=0
pass() { printf 'PASS  %s\n' "$*"; }
fail() { fails=$((fails + 1)); printf 'FAIL  %s\n' "$*"; }

printf '== host ==\n'
uname -srm
if [ -r /proc/loadavg ]; then
    pass "proc: loadavg $(cat /proc/loadavg)"
else
    fail "proc: /proc/loadavg is not readable"
fi
if [ -r /proc/meminfo ]; then
    pass "proc: $(grep -m1 '^MemTotal:' /proc/meminfo)"
else
    fail "proc: /proc/meminfo is not readable"
fi
if [ -d /sys/class/drm ]; then
    pass "sys: /sys/class/drm has $(find /sys/class/drm -maxdepth 1 -name 'card[0-9]*' 2>/dev/null | wc -l) card(s)"
else
    printf 'INFO  sys: no /sys/class/drm on this kernel\n'
fi
if [ -d /sys/class/hwmon ]; then
    pass "sys: /sys/class/hwmon has $(find /sys/class/hwmon -maxdepth 1 -name 'hwmon*' 2>/dev/null | wc -l) sensor(s)"
else
    printf 'INFO  sys: no /sys/class/hwmon on this kernel\n'
fi
if [ -d /sys/class/power_supply ]; then
    pass "sys: /sys/class/power_supply has $(find /sys/class/power_supply -mindepth 1 -maxdepth 1 2>/dev/null | wc -l) entr(ies)"
else
    printf 'INFO  sys: no /sys/class/power_supply on this kernel\n'
fi

printf '\n== tools (read-only) ==\n'
if command -v wpctl >/dev/null 2>&1; then
    wpctl status 2>&1 | head -n 12 || true
    pass "tool: wpctl answered"
else
    printf 'INFO  tool: wpctl is not installed\n'
fi
if command -v nmcli >/dev/null 2>&1; then
    nmcli -t -f DEVICE,TYPE,STATE device status 2>&1 | head -n 8 || true
    pass "tool: nmcli answered"
else
    printf 'INFO  tool: nmcli is not installed\n'
fi
if command -v systemctl >/dev/null 2>&1; then
    failed_units=$(systemctl --failed --no-legend --plain 2>/dev/null | wc -l)
    pass "tool: systemctl --failed lists $failed_units unit(s)"
else
    printf 'INFO  tool: systemctl is not installed\n'
fi

printf '\n== shell self-tests ==\n'
if [ -z "$SHELL_BIN" ] || [ ! -x "$SHELL_BIN" ]; then
    fail "shell: no aether-shell binary found (pass its path as the first argument)"
else
    pass "shell: $SHELL_BIN"
    if out=$("$SHELL_BIN" --test-health 2>&1); then
        pass "shell: $(printf '%s' "$out" | grep -E '^health self-test:' | tail -n 1)"
    else
        fail "shell: --test-health failed"
        printf '%s\n' "$out" | tail -n 20
    fi
    if out=$("$SHELL_BIN" --test-integration 2>&1); then
        pass "shell: $(printf '%s' "$out" | grep -E '^linux integration self-test:' | tail -n 1)"
    else
        fail "shell: --test-integration failed"
        printf '%s\n' "$out" | tail -n 20
    fi
    if out=$("$SHELL_BIN" --health-probe 2>&1); then
        printf '%s\n' "$out"
        if grep -q '^memory_percent=' <<< "$out"; then
            pass "probe: memory was read from this kernel"
        else
            fail "probe: no memory reading"
        fi
        if grep -qE '^(loadavg|battery|smart|boot_total_ms)=' <<< "$out"; then
            pass "probe: optional readers report a value or an explicit unavailable state"
        else
            fail "probe: optional readers are missing from the output"
        fi
    else
        fail "shell: --health-probe failed"
        printf '%s\n' "$out" | tail -n 20
    fi
fi

printf '\nqa-linux-integration: %d failed\n' "$fails"
[ "$fails" -eq 0 ]
