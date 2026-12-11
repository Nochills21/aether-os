#!/usr/bin/env bash
# Record one memory measurement of the release shell, per queue row and phase.
#
#   scripts/measure-memory.sh <row> <before|after|current>
#   scripts/measure-memory.sh --row 57 --phase before
#
# It runs the release binary with `--memory-demo`, samples the process tree
# while it runs, then appends a section to design/renders/perf/MEMORY.md:
# cold start, multitasking, idle after closing, and the largest tree seen.
# Nothing is measured when a phase line is missing: the script exits non-zero.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ROW=""
PHASE=""

while [ $# -gt 0 ]; do
    case "$1" in
        --row) ROW="${2:-}"; shift 2 ;;
        --phase) PHASE="${2:-}"; shift 2 ;;
        -h|--help)
            echo "usage: scripts/measure-memory.sh <row> <before|after|current>"
            exit 0 ;;
        *)
            if [ -z "$ROW" ]; then ROW="$1"; elif [ -z "$PHASE" ]; then PHASE="$1"; else
                echo "FAIL measure-memory: unexpected argument: $1" >&2; exit 2
            fi
            shift ;;
    esac
done

if [ -z "$ROW" ] || [ -z "$PHASE" ]; then
    echo "usage: scripts/measure-memory.sh <row> <before|after|current>" >&2
    exit 2
fi
case "$PHASE" in
    before|after|current) ;;
    *) echo "FAIL measure-memory: phase must be before, after or current" >&2; exit 2 ;;
esac

if [ -n "${AETHER_BIN:-}" ]; then
    BIN="$AETHER_BIN"
else
    BIN="$ROOT/shell/target/release/aether-shell.exe"
    [ -f "$BIN" ] || BIN="$ROOT/shell/target/release/aether-shell"
fi
if [ ! -f "$BIN" ]; then
    echo "FAIL measure-memory: no release binary at $BIN; run scripts/build-shell.sh" >&2
    exit 2
fi

RECORD="$ROOT/design/renders/perf/MEMORY.md"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/aether-memory-XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
LOG="$TMP/demo.log"
TREE="$TMP/tree.txt"

if [ ! -f "$RECORD" ]; then
    mkdir -p "$(dirname "$RECORD")"
    cat > "$RECORD" <<'HEADER'
# Shell memory record

One section per queue row and phase: `scripts/measure-memory.sh <row> <before|after|current>`.
Every run starts the release binary with `--memory-demo` in a temporary state
folder, reads the three printed phases, and samples the process tree while it
runs. Working set is the shell process only; the tree lists the shell and its
children. A host that cannot sample the tree says so instead of inventing one.

HEADER
fi

WINDOWS=0
if command -v powershell.exe >/dev/null 2>&1; then
    WINDOWS=1
fi

"$BIN" --memory-demo --state "$TMP/state.toml" > "$LOG" 2>&1 &
DEMO=$!

if [ "$WINDOWS" = "1" ]; then
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$ROOT/scripts/process-tree.ps1" \
        -Root 0 -Seconds 180 -Out "$TREE" > "$TMP/tree.err" 2>&1 &
    SAMPLER=$!
else
    # Linux: the demo's pid is a real pid, so walk its children with ps.
    : > "$TREE"
    (
        best=0
        while kill -0 "$DEMO" 2>/dev/null; do
            ids="$DEMO"
            changed=1
            while [ "$changed" = "1" ]; do
                changed=0
                kids=$(ps -eo pid=,ppid= | awk -v ids="$ids" '
                    BEGIN { n = split(ids, a, " "); for (i = 1; i <= n; i++) keep[a[i]] = 1 }
                    { for (p in keep) if ($2 == p && !($1 in keep)) { keep[$1] = 1; print $1 } }')
                if [ -n "$kids" ]; then
                    ids="$ids $(echo "$kids" | tr '\n' ' ')"
                    changed=1
                fi
            done
            snap="$TMP/snap.txt"
            : > "$snap"
            for id in $ids; do
                ps -o pid=,ppid=,comm=,rss= -p "$id" 2>/dev/null | awk '{ mb = $4 / 1024; printf "%s|%s|%s|%.1f\n", $1, $2, $3, mb }' >> "$snap"
            done
            count=$(wc -l < "$snap")
            if [ "$count" -gt "$best" ]; then cp "$snap" "$TREE"; best=$count; fi
            sleep 0.5
        done
    ) &
    SAMPLER=$!
fi

wait "$DEMO"
STATUS=$?
wait "$SAMPLER" 2>/dev/null

if [ "$STATUS" -ne 0 ]; then
    echo "FAIL measure-memory: --memory-demo exited $STATUS" >&2
    tail -20 "$LOG" >&2
    exit 1
fi

pick() {
    grep -F "memory: $1" "$LOG" | head -1 | sed -E \
        's/.*: ([0-9.]+) MiB working set, ([0-9.]+) MiB private, peak ([0-9.]+) MiB; ([0-9]+) child process\(es\) ([0-9.]+) MiB.*/\1|\2|\3|\4|\5/'
}

COLD="$(pick 'cold start:')"
MULTI="$(pick 'multitasking:')"
IDLE="$(pick 'idle after closing them:')"

for entry in "cold:$COLD" "multitasking:$MULTI" "idle:$IDLE"; do
    name="${entry%%:*}"
    value="${entry#*:}"
    fields="$(printf '%s' "$value" | tr -cd '|' | wc -c | tr -d ' ')"
    if [ -z "$value" ] || [ "$fields" -ne 4 ]; then
        echo "FAIL measure-memory: the demo printed no $name phase" >&2
        tail -20 "$LOG" >&2
        exit 1
    fi
done

split() { printf '%s' "$1" | tr '|' '\n'; }
COLD_WS="$(split "$COLD" | sed -n 1p)"; COLD_PRIV="$(split "$COLD" | sed -n 2p)"
COLD_PEAK="$(split "$COLD" | sed -n 3p)"; COLD_KIDS="$(split "$COLD" | sed -n 4p)"; COLD_KIDS_WS="$(split "$COLD" | sed -n 5p)"
MULTI_WS="$(split "$MULTI" | sed -n 1p)"; MULTI_PRIV="$(split "$MULTI" | sed -n 2p)"
MULTI_PEAK="$(split "$MULTI" | sed -n 3p)"; MULTI_KIDS="$(split "$MULTI" | sed -n 4p)"; MULTI_KIDS_WS="$(split "$MULTI" | sed -n 5p)"
IDLE_WS="$(split "$IDLE" | sed -n 1p)"; IDLE_PRIV="$(split "$IDLE" | sed -n 2p)"
IDLE_PEAK="$(split "$IDLE" | sed -n 3p)"; IDLE_KIDS="$(split "$IDLE" | sed -n 4p)"; IDLE_KIDS_WS="$(split "$IDLE" | sed -n 5p)"

WHEN="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
if [ "$WINDOWS" = "1" ]; then
    HOST="Windows ($(uname -s) $(uname -m)), ${NUMBER_OF_PROCESSORS:-unknown} logical processors"
else
    HOST="$(uname -s) $(uname -m), $(nproc 2>/dev/null || echo unknown) logical processors"
fi
TREE_COUNT=0
if [ -s "$TREE" ]; then TREE_COUNT=$(grep -c '|' "$TREE"); fi

{
    echo "### $ROW — $PHASE"
    echo
    echo "- host: $HOST"
    echo "- binary: \`${BIN#"$ROOT"/}\`"
    echo "- measured: $WHEN (temporary state folder, no saved session)"
    echo
    echo "| Phase | Working set | Private | Peak | Children |"
    echo "| --- | --- | --- | --- | --- |"
    echo "| Cold start | $COLD_WS MiB | $COLD_PRIV MiB | $COLD_PEAK MiB | $COLD_KIDS, $COLD_KIDS_WS MiB |"
    echo "| Multitasking: Files, Terminal and Hub open | $MULTI_WS MiB | $MULTI_PRIV MiB | $MULTI_PEAK MiB | $MULTI_KIDS, $MULTI_KIDS_WS MiB |"
    echo "| Idle after closing them | $IDLE_WS MiB | $IDLE_PRIV MiB | $IDLE_PEAK MiB | $IDLE_KIDS, $IDLE_KIDS_WS MiB |"
    echo
    if [ "$TREE_COUNT" -gt 0 ]; then
        echo "Processes seen during the run ($TREE_COUNT):"
        echo
        echo "| PID | Parent | Name | Working set |"
        echo "| --- | --- | --- | --- |"
        while IFS='|' read -r pid parent name ws; do
            [ -z "$pid" ] && continue
            echo "| $pid | $parent | $name | $ws MiB |"
        done < "$TREE"
    else
        echo "Process tree: not sampled on this host (no process sampler ran)."
    fi
    echo
} >> "$RECORD"

echo "memory: $ROW — $PHASE"
echo "memory: cold start ${COLD_WS} MiB, multitasking ${MULTI_WS} MiB, idle ${IDLE_WS} MiB (working set)"
echo "memory: process tree: ${TREE_COUNT} process(es) seen"
echo "memory: recorded in design/renders/perf/MEMORY.md"
