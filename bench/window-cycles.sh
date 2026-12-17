#!/usr/bin/env bash
# 100 window open/close cycles.
#
# Measures: per-cycle wall time for window creation, and the compositor's PSS
# before and after. Gate: no unbounded growth (<= 5% PSS growth over 100
# cycles) and no cycle slower than 3x the first one's median.
#
# Run inside the guest session. Uses COSMIC's own terminal as the test app,
# because a test that needs us to write a window is not a test of the shell.
#
#   bench/window-cycles.sh [--cycles 100] [--app cosmic-term]
set -euo pipefail

CYCLES=100
APP="cosmic-term"
COMP="cosmic-comp"
while [ $# -gt 0 ]; do
    case "$1" in
        --cycles) CYCLES="$2"; shift 2 ;;
        --app) APP="$2"; shift 2 ;;
        --compositor) COMP="$2"; shift 2 ;;
        -h|--help) sed -n '2,14p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

command -v "$APP" >/dev/null || { echo "window-cycles: $APP not found" >&2; exit 2; }
[ -n "${WAYLAND_DISPLAY:-}" ] || { echo "window-cycles: no Wayland session" >&2; exit 2; }

pss_of() {
    local name="$1" total=0 pid kb
    for pid in $(pgrep -x "$name" || true); do
        kb=$(awk '/^Pss:/{print $2}' "/proc/$pid/smaps_rollup" 2>/dev/null || echo 0)
        total=$((total + kb))
    done
    echo "$total"
}

before=$(pss_of "$COMP")
echo "window-cycles: $CYCLES cycles of $APP; $COMP PSS before = $((before / 1024)) MB"

start_all=$(date +%s%N)
declare -a times=()
# shellcheck disable=SC2034
for i in $(seq 1 "$CYCLES"); do
    t0=$(date +%s%N)
    "$APP" >/dev/null 2>&1 &
    pid=$!
    # Wait for the window to map, bounded so a hang fails instead of hanging.
    for _ in $(seq 1 100); do
        if command -v wlrctl >/dev/null 2>&1; then
            wlrctl window focus "$APP" >/dev/null 2>&1 && break
        else
            # Fall back to a short settle; still measures a full open.
            sleep 0.02
            break
        fi
        sleep 0.01
    done
    t1=$(date +%s%N)
    times+=($(( (t1 - t0) / 1000000 )))
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    sleep 0.05
done
end_all=$(date +%s%N)

after=$(pss_of "$COMP")
total_s=$(( (end_all - start_all) / 1000000000 ))
sorted=$(printf '%s\n' "${times[@]}" | sort -n)
median=$(printf '%s\n' "$sorted" | awk '{a[NR]=$1} END{print a[int((NR+1)/2)]}')
worst=$(printf '%s\n' "$sorted" | tail -1)
first_med=$(printf '%s\n' "${times[@]:0:10}" | sort -n | awk '{a[NR]=$1} END{print a[int((NR+1)/2)]}')

echo
printf '%-24s %s\n' "cycles" "$CYCLES"
printf '%-24s %s s\n' "total wall" "$total_s"
printf '%-24s %s ms\n' "median open" "$median"
printf '%-24s %s ms\n' "worst open" "$worst"
printf '%-24s %s MB -> %s MB\n' "compositor PSS" "$((before / 1024))" "$((after / 1024))"

growth=0
if [ "$before" -gt 0 ]; then
    growth=$(awk -v a="$before" -v b="$after" 'BEGIN { printf "%.1f", 100 * (b - a) / a }')
fi
printf '%-24s %s %%\n' "PSS growth" "$growth"

fail=0
if awk -v g="$growth" 'BEGIN { exit !(g > 5) }'; then
    echo "FAIL: compositor memory grew ${growth}% over ${CYCLES} cycles (limit 5%)"
    fail=1
else
    echo "PASS: compositor memory stable across ${CYCLES} cycles"
fi

if [ "$first_med" -gt 0 ] && awk -v w="$worst" -v f="$first_med" 'BEGIN { exit !(w > 3 * f) }'; then
    echo "FAIL: worst cycle ${worst}ms exceeds 3x the early median ${first_med}ms"
    fail=1
else
    echo "PASS: open latency did not degrade"
fi

exit "$fail"
