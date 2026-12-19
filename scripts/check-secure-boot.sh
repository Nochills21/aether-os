#!/usr/bin/env bash
# Verify the Secure Boot chain inside an AetherOS release ISO.
#
# Checks the real UEFI boot path: El Torito uses /boot/grub/efi.img, which
# carries shim (Microsoft UEFI CA) and GRUB (Debian Secure Boot CA); the
# kernel /live/vmlinuz* is Debian-signed. When --mok-cert is given, the same
# files must also verify against the AetherOS MOK certificate.
#
# Usage: scripts/check-secure-boot.sh [ISO] [--mok-cert CERT] [--require-aetheros]
# Exit 0 when every required check passes.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ISO="${1:-$ROOT/dist/aetheros-0.0.1-amd64.iso}"
if [ $# -gt 0 ]; then shift; fi
MOK_CERT=""
REQUIRE_AETHEROS=0

while [ $# -gt 0 ]; do
    case "$1" in
        --mok-cert) [ $# -ge 2 ] || { echo "check-secure-boot: --mok-cert needs a file" >&2; exit 2; }; MOK_CERT="$2"; shift 2 ;;
        --require-aetheros) REQUIRE_AETHEROS=1; shift ;;
        -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
        *) echo "check-secure-boot: unknown argument: $1" >&2; exit 2 ;;
    esac
done

passes=0
fails=0
ok() { passes=$((passes + 1)); printf 'PASS  %s\n' "$*"; }
bad() { fails=$((fails + 1)); printf 'FAIL  %s\n' "$*"; }
info() { printf 'INFO  %s\n' "$*"; }
die() { printf 'check-secure-boot: ERROR: %s\n' "$*" >&2; exit 2; }

[ -f "$ISO" ] || die "no ISO at $ISO"
command -v sbverify >/dev/null 2>&1 || die "sbverify missing (apt install sbsigntool on Debian 13)"
command -v mcopy >/dev/null 2>&1 || die "mcopy missing (apt install mtools)"
command -v mount >/dev/null 2>&1 || die "mount is required"
[ -z "$MOK_CERT" ] || [ -f "$MOK_CERT" ] || die "MOK certificate not found: $MOK_CERT"
if [ "$REQUIRE_AETHEROS" -eq 1 ] && [ -z "$MOK_CERT" ]; then
    die "--require-aetheros needs --mok-cert CERT"
fi

ISO_MNT="$(mktemp -d)"
TMP="$(mktemp -d)"
cleanup() {
    umount "$ISO_MNT" 2>/dev/null || true
    rmdir "$ISO_MNT" 2>/dev/null || true
    rm -rf "$TMP"
}
trap cleanup EXIT

mount -o loop,ro "$ISO" "$ISO_MNT" || die "cannot mount $ISO (run as root on Linux/WSL)"

signers() { sbverify --list "$1" 2>&1 || true; }

check_vendor() {
    local path="$1" label="$2" expected="$3" list
    list="$(signers "$path")"
    if [ -n "$expected" ] && grep -Eqi "$expected" <<<"$list"; then
        ok "vendor signature on $label ($expected)"
    else
        bad "vendor signature missing or unexpected on $label (expected: $expected)"
        printf '%s\n' "$list" | sed 's/^/      /'
    fi
}

check_mok() {
    local path="$1" label="$2" list
    [ -n "$MOK_CERT" ] || return 0
    list="$(signers "$path")"
    if grep -Fq 'AetherOS Secure Boot MOK' <<<"$list" &&
        sbverify --cert "$MOK_CERT" "$path" >/dev/null 2>&1; then
        ok "AetherOS MOK signature on $label"
    else
        if [ "$REQUIRE_AETHEROS" -eq 1 ]; then
            bad "AetherOS MOK signature missing or invalid on $label"
        else
            info "AetherOS MOK signature not present on $label (unsigned baseline)"
        fi
    fi
}

EFI_SHIM="$ISO_MNT/EFI/boot/bootx64.efi"
EFI_GRUB="$ISO_MNT/EFI/boot/grubx64.efi"
EFI_IMG="$ISO_MNT/boot/grub/efi.img"
[ -f "$EFI_SHIM" ] || bad "missing /EFI/boot/bootx64.efi"
[ -f "$EFI_GRUB" ] || bad "missing /EFI/boot/grubx64.efi"
[ -f "$EFI_IMG" ] || bad "missing /boot/grub/efi.img"

if [ -f "$EFI_SHIM" ]; then
    check_vendor "$EFI_SHIM" "shim (/EFI/boot/bootx64.efi)" 'Microsoft Corporation UEFI CA 2011|Microsoft UEFI CA 2023'
fi
if [ -f "$EFI_GRUB" ]; then
    check_vendor "$EFI_GRUB" "GRUB (/EFI/boot/grubx64.efi)" 'Debian Secure Boot CA'
    check_mok "$EFI_GRUB" "GRUB (/EFI/boot/grubx64.efi)"
fi

# The El Torito UEFI image must contain the same shim/GRUB as /EFI/boot.
if [ -f "$EFI_IMG" ]; then
    if mcopy -i "$EFI_IMG" ::/EFI/boot/bootx64.efi "$TMP/efi-bootx64.efi" >/dev/null 2>&1 &&
        [ -f "$EFI_SHIM" ] &&
        cmp -s "$TMP/efi-bootx64.efi" "$EFI_SHIM"; then
        ok "El Torito efi.img shim matches /EFI/boot/bootx64.efi"
    else
        bad "El Torito efi.img shim does not match /EFI/boot/bootx64.efi"
    fi
    if mcopy -i "$EFI_IMG" ::/EFI/boot/grubx64.efi "$TMP/efi-grubx64.efi" >/dev/null 2>&1; then
        if [ -f "$EFI_GRUB" ] && cmp -s "$TMP/efi-grubx64.efi" "$EFI_GRUB"; then
            ok "El Torito efi.img GRUB matches /EFI/boot/grubx64.efi"
        else
            bad "El Torito efi.img GRUB does not match /EFI/boot/grubx64.efi"
        fi
        check_vendor "$TMP/efi-grubx64.efi" "GRUB inside /boot/grub/efi.img" 'Debian Secure Boot CA'
        check_mok "$TMP/efi-grubx64.efi" "GRUB inside /boot/grub/efi.img"
    else
        bad "cannot read grubx64.efi from /boot/grub/efi.img"
    fi
    if [ -f "$TMP/efi-bootx64.efi" ]; then
        check_vendor "$TMP/efi-bootx64.efi" "shim inside /boot/grub/efi.img" 'Microsoft Corporation UEFI CA 2011|Microsoft UEFI CA 2023'
    fi
fi

shopt -s nullglob
kernels=("$ISO_MNT"/live/vmlinuz*)
shopt -u nullglob
if [ "${#kernels[@]}" -eq 0 ]; then
    bad "no kernel /live/vmlinuz* found"
fi
for kernel in "${kernels[@]}"; do
    label="/live/$(basename "$kernel")"
    check_vendor "$kernel" "kernel ($label)" 'Debian Secure Boot CA'
    check_mok "$kernel" "kernel ($label)"
done

printf '\nsecure-boot: %d passed, %d failed\n' "$passes" "$fails"
if [ "$fails" -eq 0 ]; then
    echo "check-secure-boot: PASS"
    exit 0
fi
echo "check-secure-boot: FAIL"
exit 1
