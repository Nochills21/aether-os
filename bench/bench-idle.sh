#!/usr/bin/env bash
# Idle desktop benchmark: settled 60-second window, measured honestly.
#
# Reports, separately:
#   - used RAM (MemTotal - MemAvailable), plus Cached/Buffers/Zram so nothing
#     hides in "cache"
#   - summed PSS and RSS across processes (PSS is the right number; RSS
#     double-counts shared pages)
#   - per-service RSS for the top consumers
#   - average CPU over the window (from /proc/stat deltas, not `top`)
#   - AI cost as its own line: the daemon must be absent when idle
#
# Gates: idle RAM < 1024 MB (hard), avg CPU < 10% (hard)
# Targets: idle RAM <= 550 MB, avg CPU <= 3%
#
# Run inside the guest after login, with nothing else open:
#   bench/bench-idle.sh            # 60 s window
#   bench/bench-idle.sh --settle 120
set -euo pipefail

WINDOW=60
SETTLE=120
while [ $# -gt 0 ]; do
    case "$1" in
        --window) WINDOW="$2"; shift 2 ;;
        --settle) SETTLE="$2"; shift 2 ;;
        -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

[ -r /proc/meminfo ] || { echo "bench-idle: needs Linux /proc" >&2; exit 2; }

mem_kb() { awk -v k="$1" '$1 == k":" {print $2}' /proc/meminfo; }

echo "bench-idle: settling for ${SETTLE}s (leave the desktop alone)..."
sleep "$SETTLE"

# --- CPU baseline ---------------------------------------------------------
read -r _ u1 n1 s1 i1 w1 q1 sq1 st1 _ < /proc/stat
cpu_total_1=$((u1 + n1 + s1 + i1 + w1 + q1 + sq1 + st1))
cpu_idle_1=$((i1 + w1))

echo "bench-idle: sampling ${WINDOW}s..."
sleep "$WINDOW"

read -r _ u2 n2 s2 i2 w2 q2 sq2 st2 _ < /proc/stat
cpu_total_2=$((u2 + n2 + s2 + i2 + w2 + q2 + sq2 + st2))
cpu_idle_2=$((i2 + w2))

dtotal=$((cpu_total_2 - cpu_total_1))
didle=$((cpu_idle_2 - cpu_idle_1))
cpu_pct=$(awk -v d="$dtotal" -v i="$didle" 'BEGIN { printf "%.2f", (d > 0) ? (100 * (d - i) / d) : 0 }')

# --- memory ---------------------------------------------------------------
total=$(mem_kb MemTotal)
avail=$(mem_kb MemAvailable)
cached=$(mem_kb Cached)
buffers=$(mem_kb Buffers)
used=$((total - avail))

# ZRAM: report compressed size and how much RAM it actually occupies.
zram_used=0
if [ -r /sys/block/zram0/mm_stat ]; then
    zram_used=$(awk '{printf "%.0f", $3 / 1024}' /sys/block/zram0/mm_stat)
fi

# --- PSS and RSS across processes ----------------------------------------
pss_total=0
rss_total=0
per_proc=""
for f in /proc/[0-9]*/smaps_rollup; do
    [ -r "$f" ] || continue
    pid=${f#/proc/}; pid=${pid%/smaps_rollup}
    vals=$(awk '/^Pss:/{p=$2} /^Rss:/{r=$2} END{print p+0, r+0}' "$f" 2>/dev/null) || continue
    set -- $vals
    pss_total=$((pss_total + $1))
    rss_total=$((rss_total + $2))
    comm=$(cat "/proc/$pid/comm" 2>/dev/null || echo unknown)
    per_proc="$per_proc$1 $2 $pid $comm\n"
done

# --- AI cost, reported separately ----------------------------------------
ai_kb=0
for f in /proc/[0-9]*/smaps_rollup; do
    [ -r "$f" ] || continue
    pid=${f#/proc/}; pid=${pid%/smaps_rollup}
    if grep -qa "aether-ai\|llama" "/proc/$pid/cmdline" 2>/dev/null; then
        kb=$(awk '/^Pss:/{print $2}' "$f" 2>/dev/null || echo 0)
        ai_kb=$((ai_kb + kb))
    fi
done

# --- report ---------------------------------------------------------------
printf '\n%-28s %10s\n' "metric" "value"
printf '%-28s %10s\n' "------" "-----"
printf '%-28s %8s MB\n' "used (MemTotal-Avail)" "$((used / 1024))"
printf '%-28s %8s MB\n' "cached" "$((cached / 1024))"
printf '%-28s %8s MB\n' "buffers" "$((buffers / 1024))"
printf '%-28s %8s MB\n' "zram occupied" "$((zram_used / 1024))"
printf '%-28s %8s MB\n' "sum PSS (processes)" "$((pss_total / 1024))"
printf '%-28s %8s MB\n' "sum RSS (double counts)" "$((rss_total / 1024))"
printf '%-28s %8s %%\n' "avg CPU" "$cpu_pct"
printf '%-28s %8s MB\n' "AI daemon (idle, expect 0)" "$((ai_kb / 1024))"

echo
echo "top 10 by PSS:"
printf "$per_proc" | sort -rn | head -10 |
    awk '{printf "  %8.1f MB  rss %8.1f MB  pid %-7s %s\n", $1/1024, $2/1024, $3, $4}'

# --- gates ---------------------------------------------------------------
fail=0
used_mb=$((used / 1024))
if [ "$ai_kb" -gt 10240 ]; then
    echo "NOTE: AI daemon is resident while 'idle'; that cost is not idle cost."
fi
if [ "$used_mb" -ge 1024 ]; then
    echo "FAIL: idle RAM ${used_mb} MB >= 1024 MB hard gate"
    fail=1
elif [ "$used_mb" -le 550 ]; then
    echo "PASS: idle RAM ${used_mb} MB within the 550 MB target"
else
    echo "PARTIAL: idle RAM ${used_mb} MB under the hard gate, above the 550 MB target"
fi

if awk -v c="$cpu_pct" 'BEGIN { exit !(c >= 10) }'; then
    echo "FAIL: avg CPU ${cpu_pct}% >= 10% hard gate"
    fail=1
elif awk -v c="$cpu_pct" 'BEGIN { exit !(c <= 3) }'; then
    echo "PASS: avg CPU ${cpu_pct}% within the 3% target"
else
    echo "PARTIAL: avg CPU ${cpu_pct}% under the hard gate, above the 3% target"
fi

echo
echo "valid only under QEMU/KVM with 4 vCPU and 4 GB or 8 GB (scripts/vm-run.sh,"
echo "scripts/qa-perf.sh). TCG results are not comparable and must be labelled as such."
exit "$fail"
