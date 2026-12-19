#!/usr/bin/env bash
# Add AetherOS Secure Boot (MOK) signatures to an AetherOS live ISO.
#
# The vendor signatures stay in place: sbsign adds a second signature to GRUB
# and the kernel. The script also updates /boot/grub/efi.img and the internal
# sha256sum.txt, repacks the ISO with xorriso, and optionally creates the
# Ed25519 release signature.
#
# Usage:
#   scripts/sign-iso.sh --iso IN.iso --keys KEYDIR --out OUT.iso
#                       [--release-key FILE] [--release-pub FILE]
#
# KEYDIR must hold aetheros-mok.key and aetheros-mok.crt from
# scripts/secure-boot-keygen.sh. Private keys never enter the repository.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ISO=""
KEYS=""
OUT=""
RELEASE_KEY=""
RELEASE_PUB=""

usage() { sed -n '2,15p' "$0"; }
die() { printf 'sign-iso: ERROR: %s\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case "$1" in
        --iso) [ $# -ge 2 ] || die "--iso needs a file"; ISO="$2"; shift 2 ;;
        --keys) [ $# -ge 2 ] || die "--keys needs a directory"; KEYS="$2"; shift 2 ;;
        --out) [ $# -ge 2 ] || die "--out needs a file"; OUT="$2"; shift 2 ;;
        --release-key) [ $# -ge 2 ] || die "--release-key needs a file"; RELEASE_KEY="$2"; shift 2 ;;
        --release-pub) [ $# -ge 2 ] || die "--release-pub needs a file"; RELEASE_PUB="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done

[ -n "$ISO" ] || die "--iso is required"
[ -n "$KEYS" ] || die "--keys is required"
[ -n "$OUT" ] || die "--out is required"
[ -f "$ISO" ] || die "input ISO not found: $ISO"
[ "$(id -u)" -eq 0 ] || die "run as root (loop mount and xorriso repack)"
for cmd in xorriso sbsign sbverify mcopy mount sha256sum cmp awk sort; do
    command -v "$cmd" >/dev/null 2>&1 || die "missing required tool: $cmd"
done
MOK_KEY="$KEYS/aetheros-mok.key"
MOK_CRT="$KEYS/aetheros-mok.crt"
[ -f "$MOK_KEY" ] || die "MOK private key not found: $MOK_KEY"
[ -f "$MOK_CRT" ] || die "MOK certificate not found: $MOK_CRT"
case "$OUT" in
    "$ISO") die "--out must differ from --iso; keep the unsigned baseline" ;;
esac
[ -z "$RELEASE_PUB" ] || [ -f "$RELEASE_PUB" ] || die "release public key not found: $RELEASE_PUB"

ISO_MNT="$(mktemp -d)"
WORK="$(mktemp -d)"
cleanup() {
    umount "$ISO_MNT" 2>/dev/null || true
    rmdir "$ISO_MNT" 2>/dev/null || true
    rm -rf "$WORK"
}
trap cleanup EXIT

mount -o loop,ro "$ISO" "$ISO_MNT" || die "cannot mount $ISO"
mkdir -p "$WORK/live"

sign_and_check() {
    local src="$1" dst="$2" label="$3" list
    sbsign --cert "$MOK_CRT" --key "$MOK_KEY" --output "$dst" "$src" >/dev/null
    list="$(sbverify --list "$dst" 2>&1 || true)"
    grep -Fq 'Debian Secure Boot CA' <<<"$list" ||
        die "$label: Debian signature was not preserved"
    grep -Fq 'AetherOS Secure Boot MOK' <<<"$list" ||
        die "$label: AetherOS MOK signature is missing after signing"
    sbverify --cert "$MOK_CRT" "$dst" >/dev/null 2>&1 ||
        die "$label: sbverify cannot verify the AetherOS MOK signature"
}

# 1. Sign GRUB and the kernel copies on /live.
cp "$ISO_MNT/EFI/boot/grubx64.efi" "$WORK/grubx64.orig.efi"
sign_and_check "$WORK/grubx64.orig.efi" "$WORK/grubx64.efi" "GRUB"

mapfile -t kernel_names < <(find "$ISO_MNT/live" -maxdepth 1 -type f -name 'vmlinuz*' -printf '%f\n' | sort)
[ "${#kernel_names[@]}" -gt 0 ] || die "no kernel found under /live"
for name in "${kernel_names[@]}"; do
    sign_and_check "$ISO_MNT/live/$name" "$WORK/live/$name" "kernel $name"
done

# 2. Replace GRUB inside the El Torito EFI image. Shim stays Microsoft-signed.
cp "$ISO_MNT/boot/grub/efi.img" "$WORK/efi.img"
mcopy -o -i "$WORK/efi.img" "$WORK/grubx64.efi" ::/EFI/boot/grubx64.efi
mcopy -i "$WORK/efi.img" ::/EFI/boot/grubx64.efi "$WORK/efi-grub-check.efi" >/dev/null
cmp -s "$WORK/grubx64.efi" "$WORK/efi-grub-check.efi" ||
    die "efi.img does not contain the signed GRUB"
mcopy -i "$WORK/efi.img" ::/EFI/boot/bootx64.efi "$WORK/efi-shim-check.efi" >/dev/null
cmp -s "$ISO_MNT/EFI/boot/bootx64.efi" "$WORK/efi-shim-check.efi" ||
    die "efi.img shim changed unexpectedly"

# 3. Keep the ISO's internal integrity list consistent with the new bytes.
declare -A NEW_HASH=()
NEW_HASH["./EFI/boot/grubx64.efi"]="$(sha256sum "$WORK/grubx64.efi" | awk '{print $1}')"
NEW_HASH["./boot/grub/efi.img"]="$(sha256sum "$WORK/efi.img" | awk '{print $1}')"
for name in "${kernel_names[@]}"; do
    NEW_HASH["./live/$name"]="$(sha256sum "$WORK/live/$name" | awk '{print $1}')"
done
while IFS= read -r line || [ -n "$line" ]; do
    rel="${line#*  }"
    if [ -n "${NEW_HASH[$rel]+x}" ]; then
        printf '%s  %s\n' "${NEW_HASH[$rel]}" "$rel"
    else
        printf '%s\n' "$line"
    fi
done < "$ISO_MNT/sha256sum.txt" > "$WORK/sha256sum.txt"
[ "$(wc -l < "$ISO_MNT/sha256sum.txt")" -eq "$(wc -l < "$WORK/sha256sum.txt")" ] ||
    die "sha256sum.txt line count changed"

# 4. Repack the ISO and keep the existing El Torito boot equipment.
mkdir -p "$(dirname "$OUT")"
rm -f "$OUT"
map_args=(
    -map "$WORK/grubx64.efi" /EFI/boot/grubx64.efi
    -map "$WORK/efi.img" /boot/grub/efi.img
    -map "$WORK/sha256sum.txt" /sha256sum.txt
)
for name in "${kernel_names[@]}"; do
    map_args+=(-map "$WORK/live/$name" "/live/$name")
done
echo "sign-iso: repacking signed ISO -> $OUT"
xorriso -indev "$ISO" -outdev "$OUT" -boot_image any keep "${map_args[@]}" >/dev/null 2>&1 ||
    die "xorriso failed to write $OUT"
umount "$ISO_MNT"
rmdir "$ISO_MNT" 2>/dev/null || true

# 5. Verify the signed image and optionally sign the release itself.
bash "$ROOT/scripts/check-secure-boot.sh" "$OUT" --mok-cert "$MOK_CRT" --require-aetheros
bash "$ROOT/scripts/check-iso.sh" "$OUT"

out_dir="$(cd "$(dirname "$OUT")" && pwd)"
out_base="$(basename "$OUT")"
( cd "$out_dir" && sha256sum "$out_base" > "$out_base.sha256" )

if [ -n "$RELEASE_KEY" ]; then
    [ -f "$RELEASE_KEY" ] || die "release private key not found: $RELEASE_KEY"
    bash "$ROOT/scripts/sign-release.sh" sign "$OUT" --key "$RELEASE_KEY"
    if [ -n "$RELEASE_PUB" ]; then
        bash "$ROOT/scripts/sign-release.sh" verify "$OUT" --pub "$RELEASE_PUB"
    fi
else
    echo "sign-iso: release signature not created (no --release-key)"
fi

echo "sign-iso: OK $OUT"
echo "sign-iso: vendor Debian/Microsoft signatures preserved; AetherOS MOK signature added."
echo "sign-iso: physical firmware and hardware Secure Boot are NOT TESTED."
