#!/usr/bin/env bash
# Boot an AetherOS ISO under OVMF Secure Boot in QEMU/KVM.
#
# This is a virtual-machine check only. It uses OVMF_CODE_4M.secboot.fd with
# OVMF_VARS_4M.ms.fd (Microsoft and Debian Secure Boot keys preloaded) and
# proves the signed live chain paints the desktop. Physical firmware is NOT
# TESTED.
#
# Usage: scripts/qa-secure-boot.sh [ISO] [WORK]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ISO="${1:-$ROOT/dist/aetheros-0.0.1-amd64-signed.iso}"
if [ $# -gt 0 ]; then shift; fi
WORK="${1:-/srv/aether-secure-boot/qa}"
if [ $# -gt 0 ]; then shift; fi
DRIVER="$ROOT/scripts/qa_secure_boot_driver.py"

[ -f "$ISO" ] || { echo "qa-secure-boot: ISO not found: $ISO" >&2; exit 2; }
[ -f "$DRIVER" ] || { echo "qa-secure-boot: missing $DRIVER" >&2; exit 2; }
[ "$(id -u)" -eq 0 ] || { echo "qa-secure-boot: run as root (KVM and OVMF pflash)" >&2; exit 2; }
command -v qemu-system-x86_64 >/dev/null 2>&1 || { echo "qa-secure-boot: qemu-system-x86_64 missing" >&2; exit 2; }
[ -f /usr/share/OVMF/OVMF_CODE_4M.secboot.fd ] || { echo "qa-secure-boot: OVMF_CODE_4M.secboot.fd missing" >&2; exit 2; }
[ -f /usr/share/OVMF/OVMF_VARS_4M.ms.fd ] || { echo "qa-secure-boot: OVMF_VARS_4M.ms.fd missing" >&2; exit 2; }

mkdir -p "$WORK"
export QA_MEM="${QA_MEM:-4096}"
exec python3 "$DRIVER" "$ISO" "$WORK" "$@"
