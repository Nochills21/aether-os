#!/usr/bin/env bash
# Batch B10 performance measurement wrapper (Linux/WSL, root, KVM).
#
# Boots the live ISO in QEMU/KVM (4 vCPU, 4 GB and 8 GB RAM profiles), runs
# bench/bench-idle.sh in the guest for a 120 s settle + 300 s window, records
# systemd-analyze, session facts, disk activity, launch times and screendumps.
#
# Usage:
#   scripts/qa-perf.sh [ISO] [WORK] [--settle S] [--window S] [--only 4gb|8gb]
#   scripts/qa-perf.sh --login-disk /path/disk.qcow2 [WORK] [--login-only]
#
# ISO defaults to dist/aetheros-0.0.1-amd64.iso; WORK to /srv/aether-b10/perf.
# Results land in WORK/<label>/ and WORK/login/. QEMU/KVM only; not physical
# hardware.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DRIVER="$ROOT/scripts/qa_perf_driver.py"
SETTLE=120
WINDOW=300
ONLY=""
LOGIN_DISK=""
LOGIN_ONLY=0
POSITIONAL=()

while [ $# -gt 0 ]; do
    case "$1" in
        --settle) SETTLE="$2"; shift 2 ;;
        --window) WINDOW="$2"; shift 2 ;;
        --only) ONLY="$2"; shift 2 ;;
        --login-disk) LOGIN_DISK="$2"; shift 2 ;;
        --login-only) LOGIN_ONLY=1; shift ;;
        -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
        -*) echo "qa-perf: unknown argument: $1" >&2; exit 2 ;;
        *) POSITIONAL+=("$1"); shift ;;
    esac
done

ISO="${POSITIONAL[0]:-$ROOT/dist/aetheros-0.0.1-amd64.iso}"
WORK="${POSITIONAL[1]:-/srv/aether-b10/perf}"

if [ ! -f "$ISO" ]; then
    echo "qa-perf: ISO not found: $ISO" >&2
    exit 2
fi
if [ ! -c /dev/kvm ] && [ -z "${QA_ALLOW_NO_KVM:-}" ]; then
    echo "qa-perf: /dev/kvm is missing; results would be TCG and not comparable" >&2
    exit 2
fi

mkdir -p "$WORK"
rc=0

if [ "$LOGIN_ONLY" -eq 0 ]; then
    if [ -z "$ONLY" ] || [ "$ONLY" = "4gb" ]; then
        echo "qa-perf: profile 4gb (4096 MiB, 4 vCPU, KVM)"
        python3 "$DRIVER" profile "$ISO" "$WORK" --ram 4096 --label 4gb \
            --settle "$SETTLE" --window "$WINDOW" || rc=1
    fi
    if [ -z "$ONLY" ] || [ "$ONLY" = "8gb" ]; then
        echo "qa-perf: profile 8gb (8192 MiB, 4 vCPU, KVM)"
        python3 "$DRIVER" profile "$ISO" "$WORK" --ram 8192 --label 8gb \
            --settle "$SETTLE" --window "$WINDOW" || rc=1
    fi
fi

if [ -n "$LOGIN_DISK" ]; then
    if [ ! -f "$LOGIN_DISK" ]; then
        echo "qa-perf: login disk not found: $LOGIN_DISK" >&2
        exit 2
    fi
    echo "qa-perf: login-to-desktop on installed disk"
    python3 "$DRIVER" login "$LOGIN_DISK" "$WORK" --label login || rc=1
fi

echo "qa-perf: done (rc=$rc); results under $WORK"
exit "$rc"
