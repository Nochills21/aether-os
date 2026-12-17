#!/usr/bin/env bash
# Boot the AetherOS ISO in QEMU at the documented benchmark configuration:
# 4 vCPU, 4 GB RAM, VirtIO disk/net/gpu, UEFI when OVMF is available.
#
# NOT TESTED: no QEMU on this host (docs/HOST_INSPECTION.md).
#
# Usage:
#   scripts/vm-run.sh                  # boot the ISO installer/live session
#   scripts/vm-run.sh --disk           # attach a persistent 24 GiB VirtIO disk
#   scripts/vm-run.sh --iso path.iso
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ISO="$ROOT/dist/aetheros-0.0.1-amd64.iso"
DISK="$ROOT/dist/aetheros-test.qcow2"
CPUS=4
RAM=4096
WITH_DISK=0

while [ $# -gt 0 ]; do
    case "$1" in
        --iso) ISO="$2"; shift 2 ;;
        --disk) WITH_DISK=1; shift ;;
        --cpus) CPUS="$2"; shift 2 ;;
        --ram) RAM="$2"; shift 2 ;;
        -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

command -v qemu-system-x86_64 >/dev/null || {
    echo "vm-run: qemu-system-x86_64 not found" >&2
    echo "        Debian: apt install qemu-system-x86 qemu-utils ovmf" >&2
    exit 2
}
[ -f "$ISO" ] || { echo "vm-run: ISO not found: $ISO" >&2; exit 2; }

args=()
args+=(-machine q35 accel=kvm:tcg)
args+=(-cpu host)
args+=(-smp "$CPUS")
args+=(-m "$RAM")
args+=(-device virtio-vga-gl)
args+=(-display gtk gl=on)
args+=(-device virtio-net-pci netdev=n0)
args+=(-netdev user id=n0)
args+=(-device virtio-rng-pci)
args+=(-device virtio-balloon-pci)
args+=(-usb -device usb-tablet)

if [ "$WITH_DISK" -eq 1 ]; then
    [ -f "$DISK" ] || qemu-img create -f qcow2 "$DISK" 24G
    args+=(-drive file="$DISK" if=virtio format=qcow2)
fi

if [ -f /usr/share/OVMF/OVMF_CODE.fd ]; then
    cp -n /usr/share/OVMF/OVMF_VARS.fd "$ROOT/dist/OVMF_VARS.fd" 2>/dev/null || true
    args+=(-drive if=pflash format=raw readonly=on file=/usr/share/OVMF/OVMF_CODE.fd)
    args+=(-drive if=pflash format=raw file="$ROOT/dist/OVMF_VARS.fd")
else
    echo "vm-run: OVMF not found, booting legacy BIOS (Secure Boot path untestable)" >&2
fi

echo "vm-run: $CPUS vCPU, $RAM MiB, accel=$( [ -w /dev/kvm ] && echo kvm || echo tcg )"
echo "vm-run: note - benchmark numbers are only valid with accel=kvm."
set -x
exec qemu-system-x86_64 "${args[@]}" -cdrom "$ISO" -boot d
