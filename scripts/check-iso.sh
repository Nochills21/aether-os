#!/usr/bin/env bash
# Check a built ISO without booting it.
#
# It proves the parts a desktop start depends on are inside the image: the
# shell is a complete runnable binary, the doctor is present, the graphics
# stack (GPU firmware, Mesa OpenGL, Vulkan) is installed, the session wrapper
# carries the driver fallbacks, and the kernel command line has the panel fix.
#
# Usage: bash scripts/check-iso.sh [path/to.iso]
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ISO="${1:-$ROOT/dist/aetheros-0.0.1-amd64.iso}"
fail=0
ok() { printf 'PASS  %s\n' "$*"; }
bad() { printf 'FAIL  %s\n' "$*"; fail=1; }
[ -f "$ISO" ] || { echo "check-iso: no ISO at $ISO" >&2; exit 2; }

if command -v xorriso >/dev/null 2>&1; then
    el_torito="$(xorriso -indev "$ISO" -report_el_torito plain 2>/dev/null || true)"
    if grep -qi 'El Torito' <<< "$el_torito"; then
        ok 'boot: El Torito catalog present'
    else
        bad 'boot: no El Torito catalog'
    fi
    if grep -qiE 'UEFI|EFI' <<< "$el_torito"; then
        ok 'boot: UEFI boot entry present'
    else
        bad 'boot: no UEFI boot entry'
    fi
else
    echo 'check-iso: xorriso not available; skipping boot entry checks'
fi

# Two mount points: the ISO itself is a read-only iso9660 filesystem, so a
# directory cannot be created inside it for the squashfs mount.
ISO_MNT="$(mktemp -d)"
SQ_MNT="$(mktemp -d)"
cleanup() {
    umount "$SQ_MNT" 2>/dev/null || true
    umount "$ISO_MNT" 2>/dev/null || true
    rmdir "$SQ_MNT" "$ISO_MNT" 2>/dev/null || true
}
trap cleanup EXIT

mount -o loop,ro "$ISO" "$ISO_MNT" || { bad 'cannot mount the ISO'; exit 2; }
SQUASH="$ISO_MNT/live/filesystem.squashfs"
[ -f "$SQUASH" ] || { bad 'no live/filesystem.squashfs inside the ISO'; exit 2; }
mount -o loop,ro "$SQUASH" "$SQ_MNT" || { bad 'cannot mount the squashfs'; exit 2; }
SQ="$SQ_MNT"

SHELL="$SQ/usr/bin/aether-shell"
[ -x "$SHELL" ] || { bad 'the shipped shell is missing or not executable'; exit 2; }
grep -q 'ELF 64-bit LSB' < <(file -b "$SHELL") || { bad 'the shipped shell is not a complete ELF'; exit 2; }
"$SHELL" --dump-theme >/dev/null 2>&1 || { bad 'the shipped shell does not run (--dump-theme failed)'; exit 2; }
ok 'the shipped shell is a complete, runnable ELF'

DO="$SQ/usr/bin/aether-doctor"
[ -x "$DO" ] || { bad 'the shipped aether-doctor is missing or not executable'; exit 2; }
ok 'the shipped aether-doctor is present and executable'

# AetherOS Rescue: script, systemd unit and greetd drop-in inside the image.
RESCUE="$SQ/usr/bin/aether-rescue"
if [ -x "$RESCUE" ]; then
    ok 'the shipped aether-rescue is present and executable'
    if grep -Fq 'fsck -n' "$RESCUE" && grep -Fq 'confirm_typed' "$RESCUE"; then
        ok 'rescue: the shipped script has the read-only check and typed confirmation'
    else
        bad 'rescue: the shipped script is missing its safety checks'
    fi
else
    bad 'the shipped aether-rescue is missing or not executable'
fi
if [ -f "$SQ/etc/systemd/system/aether-rescue.service" ] && grep -Fq 'aether.rescue=1' "$SQ/etc/systemd/system/aether-rescue.service"; then
    ok 'rescue: the systemd unit is in the image'
else
    bad 'rescue: the systemd unit is missing from the image'
fi
if [ -f "$SQ/etc/systemd/system/greetd.service.d/60-aether-rescue.conf" ]; then
    ok 'rescue: the greetd rescue drop-in is in the image'
else
    bad 'rescue: the greetd rescue drop-in is missing from the image'
fi

# Aether Connect service inside the image.
CONNECT="$SQ/usr/bin/aether-connect"
if [ -x "$CONNECT" ]; then
    ok 'the shipped aether-connect is present and executable'
    if connect_version="$("$CONNECT" --version 2>/dev/null)" && grep -q '^aether-connect ' <<< "$connect_version"; then
        ok 'connect: aether-connect --version runs in the image'
    else
        bad 'connect: aether-connect --version failed'
    fi
    TMPHOME="$(mktemp -d)"
    if HOME="$TMPHOME" AETHER_CONNECT_DISCOVERY_MS=50 "$CONNECT" devices >/dev/null 2>&1; then
        ok 'connect: aether-connect devices runs in the image'
    else
        bad 'connect: aether-connect devices failed'
    fi
    rm -rf "$TMPHOME"
else
    bad 'the shipped aether-connect is missing or not executable'
fi

# Graphics stack. A desktop that starts on every GPU needs the firmware and the
# user-space drivers inside the image, not only in the package list: a package
# that fails to install leaves a machine with no /dev/dri node and cage exits 1.
need() {
    if compgen -G "$SQ/$1" >/dev/null; then ok "$2"; else bad "$2 (missing: $1)"; fi
}
need 'lib/firmware/amdgpu/*.bin' 'graphics: AMD GPU firmware is in the image'
need 'lib/firmware/i915/*.bin' 'graphics: Intel GPU firmware is in the image'
need 'usr/lib/x86_64-linux-gnu/dri/radeonsi_dri.so' 'graphics: AMD OpenGL driver is in the image'
need 'usr/lib/x86_64-linux-gnu/dri/iris_dri.so' 'graphics: Intel OpenGL driver is in the image'
need 'usr/lib/x86_64-linux-gnu/dri/swrast_dri.so' 'graphics: Mesa software rasterizer is in the image'
need 'usr/lib/x86_64-linux-gnu/libgallium*.so' 'graphics: Mesa gallium driver is in the image'
need 'usr/lib/x86_64-linux-gnu/libvulkan_radeon.so' 'graphics: AMD Vulkan driver is in the image'
need 'usr/lib/x86_64-linux-gnu/libvulkan_intel.so' 'graphics: Intel Vulkan driver is in the image'
need 'usr/share/vulkan/icd.d/radeon_icd.json' 'graphics: AMD Vulkan ICD is registered'
need 'usr/bin/cage' 'graphics: the cage compositor is in the image'
need 'usr/bin/gammastep' 'night light: the output-wide gamma-control backend is in the image'

# Session wrapper. These are the per-driver fallbacks; a wrapper without them
# gives a black screen on a GPU whose first renderer does not work.
SESS="$SQ/usr/bin/aether-session"
[ -x "$SESS" ] || { bad 'the shipped aether-session is missing or not executable'; exit 2; }
for flag in \
    'WLR_RENDERER=gles2' \
    'WLR_DRM_NO_MODIFIERS=1' \
    'WLR_DRM_NO_ATOMIC=1' \
    'WLR_RENDERER=vulkan' \
    'WLR_NO_HARDWARE_CURSORS=1' \
    'WLR_LIBINPUT_NO_DEVICES=1' \
    'MESA_LOADER_DRIVER_OVERRIDE=llvmpipe' \
    'WLR_RENDERER=pixman'; do
    if grep -Fq -- "$flag" "$SESS"; then
        ok "session: $flag is in the shipped wrapper"
    else
        bad "session: $flag is missing from the shipped wrapper"
    fi
done

# Kernel command line. Panel self-refresh on AMD and Intel laptops leaves a
# black screen after the compositor starts, so the fix must be in the boot
# entries, not only in the source tree.
cmdline_hits=0
for f in "$ISO_MNT"/boot/grub/grub.cfg "$ISO_MNT"/isolinux/*.cfg "$ISO_MNT"/boot/isolinux/*.cfg; do
    [ -f "$f" ] || continue
    if grep -Fq 'boot=live' "$f"; then
        cmdline_hits=$((cmdline_hits + 1))
        if grep -Fq 'amdgpu.dcdebugmask=0x10' "$f"; then
            ok "boot: AMD panel fix is in ${f#"$ISO_MNT"/}"
        else
            bad "boot: AMD panel fix is missing from ${f#"$ISO_MNT"/}"
        fi
        if grep -Fq 'i915.enable_psr=0' "$f"; then
            ok "boot: Intel panel fix is in ${f#"$ISO_MNT"/}"
        else
            bad "boot: Intel panel fix is missing from ${f#"$ISO_MNT"/}"
        fi
    fi
done
[ "$cmdline_hits" -gt 0 ] || bad 'boot: no live boot entry found in the ISO'

# AetherOS Rescue boot entries in both bootloaders.
if [ -f "$ISO_MNT/boot/grub/grub.cfg" ] && grep -Fq 'AetherOS Rescue' "$ISO_MNT/boot/grub/grub.cfg" && grep -Fq 'aether.rescue=1' "$ISO_MNT/boot/grub/grub.cfg"; then
    if grep -Fq 'live-config.noautologin' "$ISO_MNT/boot/grub/grub.cfg"; then
        ok 'boot: GRUB has the AetherOS Rescue entry'
    else
        bad 'boot: GRUB rescue entry does not turn off live console autologin'
    fi
else
    bad 'boot: GRUB is missing the AetherOS Rescue entry'
fi
syslinux_rescue=0
for f in "$ISO_MNT"/isolinux/live.cfg "$ISO_MNT"/boot/isolinux/live.cfg; do
    [ -f "$f" ] || continue
    if grep -Fq 'AetherOS Rescue' "$f" && grep -Fq 'aether.rescue=1' "$f" && grep -Fq 'live-config.noautologin' "$f"; then
        ok "boot: syslinux has the AetherOS Rescue entry (${f#"$ISO_MNT"/})"
        syslinux_rescue=$((syslinux_rescue + 1))
    else
        bad "boot: syslinux is missing the AetherOS Rescue entry (${f#"$ISO_MNT"/})"
    fi
done
[ "$syslinux_rescue" -gt 0 ] || bad 'boot: no syslinux live.cfg found for the rescue entry'

# AetherOS (persistent) boot entries in both bootloaders.
if [ -f "$ISO_MNT/boot/grub/grub.cfg" ] && grep -Fq 'AetherOS (persistent)' "$ISO_MNT/boot/grub/grub.cfg" && grep -Fq 'persistence-label=persistence' "$ISO_MNT/boot/grub/grub.cfg"; then
    ok 'boot: GRUB has the AetherOS (persistent) entry'
else
    bad 'boot: GRUB is missing the AetherOS (persistent) entry'
fi
syslinux_persist=0
for f in "$ISO_MNT"/isolinux/live.cfg "$ISO_MNT"/boot/isolinux/live.cfg; do
    [ -f "$f" ] || continue
    if grep -Fq 'AetherOS (persistent)' "$f" && grep -Fq 'persistence-label=persistence' "$f"; then
        ok "boot: syslinux has the AetherOS (persistent) entry (${f#"$ISO_MNT"/})"
        syslinux_persist=$((syslinux_persist + 1))
    else
        bad "boot: syslinux is missing the AetherOS (persistent) entry (${f#"$ISO_MNT"/})"
    fi
done
[ "$syslinux_persist" -gt 0 ] || bad 'boot: no syslinux live.cfg found for the persistent entry'

# The live image ships no password: inspect every ISO boot configuration.
password_hits=0
for f in "$ISO_MNT"/boot/grub/grub.cfg "$ISO_MNT"/isolinux/*.cfg "$ISO_MNT"/boot/isolinux/*.cfg; do
    [ -f "$f" ] || continue
    if grep -Fq 'user-password=' "$f"; then
        bad "boot: ${f#"$ISO_MNT"/} sets a password on the kernel command line"
        password_hits=$((password_hits + 1))
    fi
done
[ "$password_hits" -eq 0 ] && ok 'boot: no boot entry sets a password on the kernel command line'

# Branding: the login banner and console message are AetherOS, not Debian.
for rel in etc/issue etc/issue.net etc/motd; do
    f="$SQ/$rel"
    if [ ! -f "$f" ]; then
        bad "branding: $rel is missing from the image"
    elif ! grep -Fq 'AetherOS' "$f"; then
        bad "branding: $rel does not name AetherOS"
    elif grep -Fq 'Debian GNU/Linux' "$f"; then
        bad "branding: $rel shows the Debian GNU/Linux banner"
    else
        ok "branding: $rel is AetherOS text with no Debian banner"
    fi
done
if grep -Fq 'PRETTY_NAME="AetherOS 0.0.1"' "$SQ/etc/os-release" 2>/dev/null; then
    ok 'branding: /etc/os-release names AetherOS 0.0.1'
else
    bad 'branding: /etc/os-release does not name AetherOS 0.0.1'
fi
if grep -rIl 'Debian GNU/Linux' "$ISO_MNT/boot/grub" "$ISO_MNT/isolinux" >/dev/null 2>&1; then
    bad 'branding: a bootloader configuration shows Debian GNU/Linux'
else
    ok 'branding: bootloader configurations show no Debian GNU/Linux text'
fi
if [ -f "$ISO_MNT/boot/grub/grub.cfg" ] && grep -Fq 'AetherOS Live (amd64)' "$ISO_MNT/boot/grub/grub.cfg" && ! grep -Fq 'Live system (amd64' "$ISO_MNT/boot/grub/grub.cfg"; then
    ok 'branding: GRUB live entries use AetherOS labels'
else
    bad 'branding: GRUB live entries still use the stock Live system labels'
fi
if [ -f "$ISO_MNT/boot/grub/grub.cfg" ] && grep -Fq 'AetherOS Live (amd64 fail-safe mode)' "$ISO_MNT/boot/grub/grub.cfg"; then
    ok 'branding: GRUB failsafe entry uses an AetherOS label'
else
    bad 'branding: GRUB failsafe entry does not use an AetherOS label'
fi
syslinux_brand=0
for f in "$ISO_MNT"/isolinux/live.cfg "$ISO_MNT"/boot/isolinux/live.cfg; do
    [ -f "$f" ] || continue
    if grep -Fq 'AetherOS Live (amd64)' "$f" && ! grep -Fq 'Live system (amd64' "$f"; then
        syslinux_brand=$((syslinux_brand + 1))
    fi
done
if [ "$syslinux_brand" -gt 0 ]; then
    ok 'branding: syslinux live entries use AetherOS labels'
else
    bad 'branding: syslinux live entries still use the stock Live system labels'
fi
if grep -rI 'Debian GNU/Linux' "$ISO_MNT/boot/grub/splash.png" "$ISO_MNT/isolinux/splash.png" >/dev/null 2>&1; then
    bad 'branding: a splash image contains Debian text'
else
    ok 'branding: splash images contain no Debian text'
fi
if [ -f "$ISO_MNT/.disk/info" ] && grep -Fq 'AetherOS' "$ISO_MNT/.disk/info" && ! grep -Fq 'Debian' "$ISO_MNT/.disk/info"; then
    ok 'branding: media label names AetherOS'
else
    bad 'branding: media label is missing or names Debian'
fi

# QA serial console drop-in, gated on aether.qa=1.
QA_SERIAL_REL='etc/systemd/system/serial-getty@ttyS0.service.d/10-aether-qa.conf'
if [ -f "$SQ/$QA_SERIAL_REL" ] && grep -Fq 'ConditionKernelCommandLine=aether.qa=1' "$SQ/$QA_SERIAL_REL" && grep -Fq -- '--autologin aether' "$SQ/$QA_SERIAL_REL"; then
    ok 'qa: serial autologin is present and gated on aether.qa=1'
else
    bad 'qa: serial QA drop-in is missing or not gated'
fi
if [ -f "$SQ/usr/lib/aether/calamares-post.sh" ] && grep -Fq '10-aether-qa.conf' "$SQ/usr/lib/aether/calamares-post.sh" && grep -Fq '10-aether-qa.conf' "$SQ/usr/bin/aether-installer"; then
    ok 'installer: the installed-system path removes the QA serial autologin'
else
    bad 'installer: the installed-system path does not remove the QA serial autologin'
fi

# Installer: text installer, Calamares and its AetherOS configuration.
if [ -x "$SQ/usr/bin/aether-installer" ]; then
    ok 'installer: aether-installer is executable in the image'
    if "$SQ/usr/bin/aether-installer" --self-test >/dev/null 2>&1; then
        ok 'installer: aether-installer self-test passes from the image'
    else
        bad 'installer: aether-installer self-test failed from the image'
    fi
else
    bad 'installer: aether-installer is missing from the image'
fi
if [ -x "$SQ/usr/bin/aether-installer-launcher" ]; then
    ok 'installer: aether-installer-launcher is executable in the image'
else
    bad 'installer: aether-installer-launcher is missing from the image'
fi
if [ -x "$SQ/usr/bin/calamares" ]; then
    ok 'installer: calamares is executable in the image'
else
    bad 'installer: calamares is missing from the image'
fi
if [ -f "$SQ/etc/calamares/settings.conf" ] && grep -Fq 'branding: aetheros' "$SQ/etc/calamares/settings.conf"; then
    ok 'installer: Calamares settings with AetherOS branding are in the image'
else
    bad 'installer: Calamares settings are missing from the image'
fi
if [ -f "$SQ/etc/calamares/branding/aetheros/branding.desc" ]; then
    ok 'installer: AetherOS Calamares branding file is in the image'
else
    bad 'installer: AetherOS Calamares branding file is missing from the image'
fi
if [ -f "$SQ/etc/calamares/modules/unpackfs.conf" ] && grep -Fq '/run/live/medium/live/filesystem.squashfs' "$SQ/etc/calamares/modules/unpackfs.conf"; then
    ok 'installer: Calamares unpackfs source is the live squashfs'
else
    bad 'installer: Calamares unpackfs source is wrong'
fi
if [ -f "$SQ/etc/calamares/modules/partition.conf" ] && grep -Fq 'luksGeneration: luks2' "$SQ/etc/calamares/modules/partition.conf" && grep -Fq 'enableLuksAutomatedPartitioning: true' "$SQ/etc/calamares/modules/partition.conf"; then
    ok 'installer: Calamares partition page offers LUKS2 and erase-disk'
else
    bad 'installer: Calamares partition settings are missing'
fi
if [ -f "$SQ/usr/share/applications/aether-installer.desktop" ] && grep -Fq 'Name=Install AetherOS' "$SQ/usr/share/applications/aether-installer.desktop"; then
    ok 'installer: Install AetherOS desktop entry is in the image'
else
    bad 'installer: Install AetherOS desktop entry is missing from the image'
fi
if [ -x "$SQ/usr/lib/aether/calamares-post.sh" ]; then
    ok 'installer: Calamares finish script is executable in the image'
else
    bad 'installer: Calamares finish script is missing from the image'
fi

# Neritium is a local, checksum-verified .deb in config/packages.chroot.
# Verify that live-build installed it and retained its desktop entry.
NERITIUM_INFO="$SQ/usr/share/aetheros/neritium-package.info"
if [ -r "$NERITIUM_INFO" ]; then
    NERITIUM_PACKAGE="$(sed -n 's/^Package=//p' "$NERITIUM_INFO")"
    NERITIUM_VERSION="$(sed -n 's/^Version=//p' "$NERITIUM_INFO")"
    NERITIUM_ARCH="$(sed -n 's/^Architecture=//p' "$NERITIUM_INFO")"
    NERITIUM_DESKTOP="$(sed -n 's/^Desktop=//p' "$NERITIUM_INFO")"
    NERITIUM_SHA="$(sed -n 's/^SHA256=//p' "$NERITIUM_INFO")"
    if [ -z "$NERITIUM_PACKAGE" ] || [ -z "$NERITIUM_VERSION" ] ||
        ! grep -Eq '^SHA256=[0-9a-f]{64}
    exit 0
else
    echo 'check-iso: some checks failed'
    exit 1
fi
 "$NERITIUM_INFO"; then
        bad 'Neritium: package manifest is incomplete or has an invalid SHA-256'
    else
        NERITIUM_STATUS="$(dpkg-query --admindir="$SQ/var/lib/dpkg" -W -f='${Status}' "$NERITIUM_PACKAGE" 2>/dev/null || true)"
        NERITIUM_INSTALLED_VERSION="$(dpkg-query --admindir="$SQ/var/lib/dpkg" -W -f='${Version}' "$NERITIUM_PACKAGE" 2>/dev/null || true)"
        NERITIUM_INSTALLED_ARCH="$(dpkg-query --admindir="$SQ/var/lib/dpkg" -W -f='${Architecture}' "$NERITIUM_PACKAGE" 2>/dev/null || true)"
        if [ "$NERITIUM_STATUS" = 'install ok installed' ] &&
            [ "$NERITIUM_INSTALLED_VERSION" = "$NERITIUM_VERSION" ] &&
            [ "$NERITIUM_INSTALLED_ARCH" = "$NERITIUM_ARCH" ]; then
            ok "Neritium: $NERITIUM_PACKAGE $NERITIUM_VERSION is installed in the live filesystem"
        else
            bad "Neritium: expected $NERITIUM_PACKAGE $NERITIUM_VERSION ($NERITIUM_ARCH), got $NERITIUM_STATUS / $NERITIUM_INSTALLED_VERSION / $NERITIUM_INSTALLED_ARCH"
        fi
        case "$NERITIUM_DESKTOP" in
            /usr/share/applications/*.desktop)
                if [ -f "$SQ$NERITIUM_DESKTOP" ]; then
                    ok "Neritium: desktop entry $NERITIUM_DESKTOP is present"
                else
                    bad "Neritium: desktop entry $NERITIUM_DESKTOP is missing"
                fi
                ;;
            *)
                bad "Neritium: invalid desktop entry path in package manifest ($NERITIUM_DESKTOP)"
                ;;
        esac
    fi
else
    bad 'Neritium: verified package manifest is missing from the live filesystem'
fi

if [ "$fail" -eq 0 ]; then
    echo 'check-iso: all checks passed'
    exit 0
else
    echo 'check-iso: some checks failed'
    exit 1
fi
