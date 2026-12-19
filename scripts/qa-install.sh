#!/usr/bin/env bash
# Batch B8 installer QA on a Linux KVM host (run in WSL as root).
#
# All disk operations target disposable qcow2/raw files in WORK, never a host
# disk. The driver (scripts/qa_install_driver.py) runs:
#   1. scripts/check-iso.sh on the ISO;
#   2. QEMU live ISO (direct kernel boot, serial console) with a blank disk:
#      aether-installer --auto --disk /dev/vda --erase-disk --user alice ...
#      (UEFI layout; BIOS path is best effort);
#   3. installed disk boot without ISO under OVMF UEFI: real user login,
#      sudo rules, greetd/cage/aether-shell desktop login, AetherOS Rescue
#      entry in /boot/grub/grub.cfg, package update check, cold reboot with a
#      created user file, and the AetherOS (persistent) live entry;
#   4. persistence: ext4 partition labelled persistence with persistence.conf
#      (`/ union`), live boot with persistence-label=persistence, saved file,
#      NetworkManager profile and ~/.config/aether/shell.toml survive reboot;
#   5. encrypted install: aether-installer --auto --encrypt --passphrase-file,
#      boot and unlock the LUKS2 passphrase on serial, login;
#   6. live ISO boot under OVMF with a VGA screendump (desktop still boots).
#
# Usage: scripts/qa-install.sh ISO [WORK] [--only stage,stage] [--skip stage]
# Env: QA_MEM (default 4096), QA_TIMEOUT (default 900 seconds per wait).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DRIVER="$ROOT/scripts/qa_install_driver.py"
ISO="${1:-$ROOT/dist/aetheros-0.0.1-amd64.iso}"
if [ "$#" -gt 0 ]; then shift; fi
WORK="${1:-/srv/aether-qa/install}"
if [ "$#" -gt 0 ] && [ "${1#--}" = "$1" ]; then shift; fi

[ -f "$ISO" ] || { echo "qa-install: ISO not found: $ISO" >&2; exit 2; }
[ -f "$DRIVER" ] || { echo "qa-install: missing $DRIVER" >&2; exit 2; }
[ "$(id -u)" -eq 0 ] || { echo "qa-install: run as root (mount loop, KVM)" >&2; exit 2; }
command -v qemu-system-x86_64 >/dev/null 2>&1 || { echo "qa-install: qemu-system-x86_64 missing" >&2; exit 2; }
[ -f /usr/share/OVMF/OVMF_CODE_4M.fd ] || { echo "qa-install: OVMF_CODE_4M.fd missing" >&2; exit 2; }

mkdir -p "$WORK"
echo "qa-install: checking ISO with scripts/check-iso.sh"
bash "$ROOT/scripts/check-iso.sh" "$ISO" | tee "$WORK/check-iso.log"
echo "qa-install: starting QEMU driver (iso=$ISO work=$WORK)"
exec python3 "$DRIVER" "$ISO" "$WORK" "$@"
