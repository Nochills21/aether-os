#!/usr/bin/env bash
# Static boot-asset check. Fast, no root, no Debian tools.
#
# It does not prove the ISO boots. It proves the inputs a boot needs are present
# and consistent: bootloader and installer switches, live-user credentials,
# firmware and zram packages, the greetd session, the Aether shell autostart,
# and shell installation in build-iso.sh. build-iso.sh runs it before the
# two-hour COSMIC build.
#
# Usage: bash scripts/check-boot-assets.sh
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONFIG="$ROOT/build/live/auto/config"
CORE="$ROOT/build/live/config/package-lists/aether-core.list.chroot"
DESKTOP="$ROOT/build/live/config/package-lists/aether-desktop.list.chroot"
BRAND="$ROOT/build/live/config/hooks/live/0100-aether-branding.hook.chroot"
DEFAULTS="$ROOT/build/live/config/hooks/live/0200-aether-defaults.hook.chroot"
AUTOSTART="$ROOT/build/live/config/includes.chroot/etc/xdg/autostart/aether-shell.desktop"
PAM="$ROOT/build/live/config/includes.chroot/etc/pam.d/aether-shell"
APPDIR="$ROOT/build/live/config/includes.chroot/usr/share/applications/aether-shell.desktop"
BUILD="$ROOT/scripts/build-iso.sh"
RESCUE_HOOK="$ROOT/build/live/config/hooks/live/0300-aether-rescue.hook.binary"
PERSIST_HOOK="$ROOT/build/live/config/hooks/live/0400-aether-persistence.hook.binary"
BOOT_BRAND_HOOK="$ROOT/build/live/config/hooks/live/0500-aether-boot-branding.hook.binary"
SPLASH_SVG="$ROOT/build/live/config/bootloaders/splash.svg"

passes=0
fails=0
ok() { passes=$((passes + 1)); printf 'PASS  %s\n' "$*"; }
bad() { fails=$((fails + 1)); printf 'FAIL  %s\n' "$*"; }

has() {
    local file="$1" text="$2" label="$3"
    if grep -Fq -- "$text" "$file"; then ok "$label"; else bad "$label (missing: $text)"; fi
}

has_line() {
    local file="$1" text="$2" label="$3"
    if grep -qxF -- "$text" "$file"; then ok "$label"; else bad "$label (missing line: $text)"; fi
}

# 1. Bootloader, installer, image format, architecture ----------------------
has "$CONFIG" 'iso-hybrid' 'boot: hybrid ISO/USB image'
has "$CONFIG" 'grub-efi' 'boot: UEFI grub bootloader'
has "$CONFIG" 'syslinux' 'boot: BIOS syslinux bootloader'
if grep -Fq -- '--debian-installer none' "$CONFIG"; then
    bad 'install: live-only --debian-installer none restriction remains'
else
    ok 'install: auto/config no longer restricts the image to live-only'
fi
has "$CONFIG" '--firmware-chroot true' 'boot: firmware installed in the chroot'
has "$CONFIG" '--backports true' 'boot: trixie-backports is enabled for the kernel and firmware'
KPREF="$ROOT/build/live/config/archives/aether-backports-kernel.pref"
has "$KPREF" 'Package: linux-image-amd64' 'boot: the kernel is pinned to trixie-backports (AMD GC 11.5.3 support)'
has "$KPREF" 'Package: firmware-*' 'boot: device firmware is pinned to trixie-backports (gc_11_5_3, dcn_3_6)'
has "$KPREF" 'Pin: release n=trixie-backports' 'boot: the pin names the backports suite'
has "$KPREF" 'Package: mesa-* libgl1-mesa-dri' 'graphics: Mesa is pinned to backports (ACO radeonsi for gfx1153)'
has "$ROOT/build/live/config/package-lists/aether-core.list.chroot" 'wpasupplicant' 'network: wpa_supplicant is installed for NetworkManager Wi-Fi'
has "$CONFIG" '--initsystem systemd' 'boot: systemd init'
has "$CONFIG" 'non-free-firmware' 'boot: non-free firmware archive enabled'
has "$CONFIG" '--architectures amd64' 'boot: amd64 only'
has "$CONFIG" 'username=aether' 'boot: live user is aether'
if grep -Fq 'user-password=' "$CONFIG"; then
    bad 'boot: live image must not set a password on the kernel command line'
else
    ok 'boot: live image ships no password on the kernel command line'
fi
for hook in "$ROOT/build/live/config/hooks/live/0300-aether-rescue.hook.binary" \
    "$ROOT/build/live/config/hooks/live/0400-aether-persistence.hook.binary"; do
    if grep -Fq 'user-password=' "$hook"; then
        bad "boot: ${hook##*/} must not set a password on the kernel command line"
    else
        ok "boot: ${hook##*/} ships no password on the kernel command line"
    fi
done
has "$CONFIG" 'bootappend-live-failsafe' 'boot: failsafe entry exists'
has "$CONFIG" 'amdgpu.dcdebugmask=0x10' 'boot: AMD panel self-refresh is off (black screen on AMD laptops)'
has "$CONFIG" 'i915.enable_psr=0' 'boot: Intel panel self-refresh is off (black screen on Intel laptops)'
failsafe=$(grep -F 'bootappend-live-failsafe' "$CONFIG")
case "$failsafe" in
    *username=aether*) ok 'boot: failsafe entry uses the live user' ;;
    *) bad 'boot: failsafe entry has no username=aether' ;;
esac
# The default entry boots quietly; the failsafe entry keeps every message so
# a failing machine can still be diagnosed.
case "$failsafe" in
    *quiet*) bad 'boot: failsafe entry stays verbose so failures are visible' ;;
    *) ok 'boot: failsafe entry stays verbose so failures are visible' ;;
esac

# 2. Packages whose absence breaks a common machine --------------------------
has_line "$CORE" 'systemd-zram-generator' 'packages: zram generator (config in hook)'
has_line "$CORE" 'firmware-amd-graphics' 'packages: AMD GPU firmware'
has_line "$CORE" 'firmware-intel-graphics' 'packages: Intel GPU firmware'
has_line "$CORE" 'firmware-misc-nonfree' 'packages: misc firmware'
has_line "$CORE" 'firmware-brcm80211' 'packages: Broadcom Wi-Fi firmware'
has_line "$CORE" 'firmware-mediatek' 'packages: MediaTek Wi-Fi firmware'
has_line "$CORE" 'amd64-microcode' 'packages: AMD CPU microcode'
has_line "$CORE" 'intel-microcode' 'packages: Intel CPU microcode'
has_line "$CORE" 'network-manager' 'packages: NetworkManager'
has_line "$CORE" 'pipewire' 'packages: PipeWire'
has_line "$CORE" 'squashfs-tools' 'packages: squashfs-tools (installer unpack)'
has_line "$CORE" 'grub-pc-bin' 'packages: grub-pc-bin (BIOS best effort)'
has_line "$CORE" 'pkexec' 'packages: pkexec (Calamares launcher)'
has_line "$DESKTOP" 'calamares' 'packages: Calamares 3.3 from trixie'
has_line "$DESKTOP" 'qml-module-qtquick2' 'packages: Calamares QML Quick module'
has_line "$DESKTOP" 'qml-module-qtquick-window2' 'packages: Calamares QML window module'
has_line "$CORE" 'libpam-runtime' 'packages: PAM runtime for the lock screen'
has_line "$CORE" 'greetd' 'packages: greetd display manager'
# live-config creates no live user without this package (0030-user-setup).
has_line "$CORE" 'user-setup' 'packages: user-setup for live-config user creation'
has_line "$DESKTOP" 'libx11-6' 'packages: X11 runtime for the shell'
has_line "$DESKTOP" 'libgl1' 'packages: OpenGL runtime for the shell'
has_line "$DESKTOP" 'libxkbcommon0' 'packages: keyboard handling for Wayland'

# 3. Session, login and shell launch ----------------------------------------
has "$BRAND" 'cosmic-session' 'session: wayland session runs cosmic-session'
has "$BRAND" 'systemctl enable greetd.service' 'session: greetd enabled'
has "$BRAND" 'systemctl set-default graphical.target' 'session: graphical target is default'
has "$BRAND" '[initial_session]' 'session: live autologin entry present'
has "$BRAND" 'user = "aether"' 'session: autologin targets the live user'
has "$BRAND" 'useradd -u "$LIVE_UID" -g "$LIVE_USER"' 'login: live user is created in the image'
has "$BRAND" "usermod -p '!'" 'login: live account has no password'
has "$BRAND" 'systemctl disable getty@tty1.service' 'login: getty does not fight greetd for VT1'
has "$BRAND" 'After=live-config.service' 'login: greetd waits for live-config'
if [ -f "$AUTOSTART" ]; then
    ok 'shell: autostart file exists'
    has "$AUTOSTART" 'Exec=/usr/bin/aether-shell --tokens /etc/aether/theme.toml' 'shell: autostart passes the installed theme'
    has "$AUTOSTART" 'OnlyShowIn=COSMIC;' 'shell: autostart is limited to COSMIC'
else
    bad "shell: autostart missing at $AUTOSTART"
fi
if [ -f "$APPDIR" ]; then ok 'shell: application entry exists'; else bad "shell: application entry missing at $APPDIR"; fi
if [ -f "$PAM" ]; then
    ok 'security: lock-screen PAM service exists'
    has "$PAM" 'auth include common-auth' 'security: PAM uses the distribution auth stack'
else
    bad "security: PAM service missing at $PAM"
fi

# 4. The image build installs the shell -------------------------------------
has "$BUILD" 'usr/bin/aether-shell' 'build: shell is installed into the image'
has "$BUILD" 'design/materials.toml' 'build: materials.toml is installed next to the theme'
has "$BUILD" 'etc/aether/materials.toml' 'build: materials.toml is checked in the image'
has "$BUILD" 'cargo build --release' 'build: shell is compiled before packaging'
has "$BUILD" 'check-iso.sh' 'build: ISO structure check runs on the artefact'
has "$BUILD" 'check_shell_same' 'build: every shell copy is compared by sha256'
has "$BUILD" 'shell after the line-ending cleanup' 'build: the shell hash is re-checked after the CR cleanup'
has "$BUILD" 'shell inside the ISO is a complete, runnable binary' 'build: the shell is verified inside the finished ISO'
if grep -Fq "o -path '*/usr/bin/aether-*'" "$BUILD"; then
    bad 'build: the line-ending pass rewrites the shell binary (sed -i corrupts it)'
else
    ok 'build: the line-ending pass leaves the shell binary alone'
fi
has "$BUILD" 'check-boot-assets.sh' 'build: this check runs in the build preflight'
SESSION="$ROOT/build/live/config/includes.chroot/usr/bin/aether-session"
has "$SESSION" '/run/aether-session.log' 'session: failures are logged'
has "$SESSION" 'LIBGL_ALWAYS_SOFTWARE=1' 'session: software OpenGL fallback exists (vmwgfx dmabuf defect)'
has "$SESSION" '0x15ad' 'session: VMware PCI vendor id is matched'
has "$SESSION" '0x1af4' 'session: virtio-gpu PCI vendor id is matched'
has "$SESSION" 'hardware-gles2' 'session: hardware OpenGL is tried first'
has "$SESSION" 'WLR_DRM_NO_MODIFIERS=1' 'session: dmabuf modifiers can be disabled (AMD/Intel black screen)'
has "$SESSION" 'WLR_DRM_NO_ATOMIC=1' 'session: legacy modesetting is tried (older amdgpu/i915)'
has "$SESSION" 'WLR_RENDERER=vulkan' 'session: Vulkan renderer is tried (RADV/ANV)'
has "$SESSION" 'WLR_NO_HARDWARE_CURSORS=1' 'session: software cursors avoid AMD/NVIDIA cursor faults'
has "$SESSION" 'WLR_LIBINPUT_NO_DEVICES=1' 'session: a seat with no input device still starts'
has "$SESSION" 'MESA_LOADER_DRIVER_OVERRIDE=llvmpipe' 'session: llvmpipe is selected by name, not by a global flag'
has "$SESSION" 'CLEAR_ENV' 'session: every attempt starts from a clean environment'
has "$SESSION" 'software-llvmpipe' 'session: software OpenGL is tried before pixman'
has "$SESSION" 'WLR_RENDERER=pixman' 'session: pixman renderer fallback exists'
has "$SESSION" 'WLR_RENDERER_ALLOW_SOFTWARE=1' 'session: software rendering is allowed for pixman'
has "$SESSION" 'WLR_DRM_DEVICES' 'session: each DRM card is tried before failing'
has "$SESSION" 'XDG_RUNTIME_DIR' 'session: runtime directory is set for manual starts'
has "$SESSION" 'tee -a /etc/issue' 'session: a failed session writes its reason into the login prompt'
has "$BRAND" 'cat > /etc/issue.net' 'branding: issue.net is overwritten with AetherOS text'
has "$BRAND" 'cat > /etc/motd' 'branding: motd is overwritten with AetherOS text'
has "$BRAND" 'Welcome to AetherOS 0.0.1.' 'branding: motd names AetherOS'
if grep -Fq 'Debian GNU/Linux' "$BRAND"; then
    bad 'branding: the boot branding hook must not write a Debian banner'
else
    ok 'branding: the boot branding hook writes no Debian banner'
fi
if [ -f "$SPLASH_SVG" ] && grep -Fq 'AetherOS' "$SPLASH_SVG" && ! grep -Fq 'Debian' "$SPLASH_SVG"; then
    ok 'branding: the boot splash names AetherOS and has no Debian text'
else
    bad 'branding: the boot splash is missing or names Debian'
fi
has "$BOOT_BRAND_HOOK" 'AetherOS Live (amd64)' 'branding: boot hook replaces the stock Live system labels'
has "$BOOT_BRAND_HOOK" 'menu title AetherOS Boot Menu' 'branding: boot hook replaces the syslinux Boot menu title'
has "$BOOT_BRAND_HOOK" '.disk/info' 'branding: boot hook replaces the media label'
if grep -Fq 'Debian GNU/Linux' "$BOOT_BRAND_HOOK"; then
    bad 'branding: the boot menu hook must not use Debian text'
else
    ok 'branding: the boot menu hook uses no Debian text'
fi
QA_SERIAL="$ROOT/build/live/config/includes.chroot/etc/systemd/system/serial-getty@ttyS0.service.d/10-aether-qa.conf"
has "$QA_SERIAL" 'ExecStart=-/sbin/agetty --autologin aether --noreset --noclear --keep-baud' 'qa: serial autologin uses the working VT2 agetty shape'
if grep -Fq -- "-o '--" "$QA_SERIAL"; then
    bad 'qa: serial autologin keeps the broken login option override'
else
    ok 'qa: serial autologin has no login option override'
fi
QA_SERIAL="$ROOT/build/live/config/includes.chroot/etc/systemd/system/serial-getty@ttyS0.service.d/10-aether-qa.conf"
if [ -f "$QA_SERIAL" ]; then
    has "$QA_SERIAL" 'ConditionKernelCommandLine=aether.qa=1' 'qa: serial autologin needs the aether.qa=1 kernel argument'
    has "$QA_SERIAL" '--autologin aether' 'qa: serial autologin runs as the live user'
else
    bad 'qa: serial QA drop-in is missing'
fi
has "$SESSION" '/dev/tty' 'session: startup failures are written to the active terminal without root'
if grep -Eq 'sudo -n (tee|chvt)' "$SESSION"; then
    bad 'session: failure reporting must not depend on passwordless sudo'
else
    ok 'session: installed failure reporting does not depend on passwordless sudo'
fi
has "$SESSION" 'sleep 3600' 'session: a failed session does not exit, so greetd cannot restart it in a loop'
has "$SESSION" 'aether-doctor' 'session: the doctor runs before the session gives up'
has "$SESSION" 'RUST_BACKTRACE=1' 'session: a shell panic keeps its backtrace'
has "$SESSION" 'driver $(basename' 'session: the graphics driver is recorded in the log'
DISPLAY_CHECK="$ROOT/build/live/config/includes.chroot/usr/lib/aether/display-check.sh"
has "$DISPLAY_CHECK" 'aether_kms_cards' 'display: KMS devices are found by their connectors'
has "$DISPLAY_CHECK" 'udevadm settle' 'display: the check waits for udev before deciding'
has "$DISPLAY_CHECK" 'nomodeset' 'display: nomodeset is named as the cause'
has "$DISPLAY_CHECK" '_aether_modprobe -R' 'display: the driver each GPU needs is resolved from its modalias'
has "$DISPLAY_CHECK" 'loginctl show-session' 'display: the seat state is recorded'
has "$SESSION" 'aether_wait_for_kms' 'session: cage is not started without a KMS device'
has "$SESSION" 'Found 0 GPUs' 'session: a backend failure stops the renderer attempts'
has "$SESSION" "can't be used with modifier" 'session: an attempt that cannot import the shell buffers is stopped, not left black'
DOCTOR="$ROOT/build/live/config/includes.chroot/usr/bin/aether-doctor"
if [ -f "$DOCTOR" ]; then
    ok 'doctor: aether-doctor is installed'
else
    bad 'doctor: aether-doctor is missing'
fi
has "$DOCTOR" 'cage -s -- /bin/true' 'doctor: compositor alone is tested'
has "$DOCTOR" 'cage -s -- /usr/bin/aether-shell' 'doctor: compositor with the shell is tested'
has "$DOCTOR" 'renderer matrix' 'doctor: every renderer is tested on this GPU'
has "$DOCTOR" 'WLR_DRM_NO_MODIFIERS=1' 'doctor: the modifier fix is tested'
has "$DOCTOR" 'WLR_RENDERER=vulkan' 'doctor: the Vulkan renderer is tested'
has "$DOCTOR" '/lib/firmware/amdgpu' 'doctor: AMD GPU firmware presence is recorded'
has "$DOCTOR" 'libvulkan_' 'doctor: Vulkan drivers are listed'
has "$DOCTOR" 'journalctl -k' 'doctor: kernel graphics and firmware messages are collected'
has "$DOCTOR" '/sys/class/drm/card*/device' 'doctor: the DRM driver of each card is recorded'
has "$DOCTOR" 'aether_display_report' 'doctor: the display report is collected'
has "$DOCTOR" 'no KMS display device' 'doctor: cage tests are skipped when no KMS device exists'
has "$BUILD" 'chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-doctor"' 'build: the doctor stays executable in the image'

# AetherOS Rescue: offline menu, systemd unit gated on aether.rescue=1, and
# boot entries added to both bootloaders by the binary hook.
RESCUE="$ROOT/build/live/config/includes.chroot/usr/bin/aether-rescue"
RESCUE_UNIT="$ROOT/build/live/config/includes.chroot/etc/systemd/system/aether-rescue.service"
RESCUE_DROPIN="$ROOT/build/live/config/includes.chroot/etc/systemd/system/greetd.service.d/60-aether-rescue.conf"
RESCUE_HOOK="$ROOT/build/live/config/hooks/live/0300-aether-rescue.hook.binary"
if [ -f "$RESCUE" ]; then
    ok 'rescue: aether-rescue is installed'
    has "$RESCUE" 'set -eu' 'rescue: strict mode is on'
    has "$RESCUE" 'id -u' 'rescue: root check is present'
    has "$RESCUE" 'fsck -n' 'rescue: read-only filesystem check is present'
    has "$RESCUE" 'fsck -y' 'rescue: repair uses fsck -y after confirmation'
    has "$RESCUE" 'confirm_typed' 'rescue: destructive actions need typed confirmation'
    has "$RESCUE" 'grub-install' 'rescue: bootloader repair uses grub-install'
    has "$RESCUE" 'update-grub' 'rescue: bootloader repair regenerates the menu'
    has "$RESCUE" 'dpkg --configure -a' 'rescue: package repair runs dpkg --configure -a'
    has "$RESCUE" 'apt-get -f install' 'rescue: package repair runs apt-get -f install'
    has "$RESCUE" 'rsync' 'rescue: user-data backup uses rsync'
    has "$RESCUE" 'aether-doctor' 'rescue: log export runs aether-doctor'
    has "$RESCUE" '/run/aether-session.log' 'rescue: log export collects the session log'
    has "$RESCUE" 'journalctl' 'rescue: log export collects the journal'
    has "$RESCUE" 'systemctl --failed' 'rescue: summary lists failed units'
    has "$RESCUE" 'lsblk' 'rescue: summary lists disks and partitions'
    has "$RESCUE" 'aether.rescue=1' 'rescue: script documents the rescue kernel flag'
    if grep -Fq 'eval ' "$RESCUE"; then
        bad 'rescue: script must not use eval'
    else
        ok 'rescue: script does not use eval'
    fi
else
    bad 'rescue: aether-rescue is missing'
fi
if [ -f "$RESCUE_UNIT" ]; then
    has "$RESCUE_UNIT" 'ConditionKernelCommandLine=aether.rescue=1' 'rescue: unit is gated on aether.rescue=1'
    if grep -Fq 'Conflicts=greetd.service' "$RESCUE_UNIT"; then
        bad 'rescue: unit must not conflict with greetd (it dropped greetd at boot)'
    else
        ok 'rescue: rescue unit does not conflict with greetd'
    fi
    has "$RESCUE_UNIT" 'ExecStart=/usr/bin/aether-rescue --menu' 'rescue: unit starts the rescue menu'
    has "$RESCUE_UNIT" 'TTYPath=/dev/tty1' 'rescue: unit owns tty1'
else
    bad 'rescue: aether-rescue.service is missing'
fi
if [ -f "$RESCUE_DROPIN" ]; then
    has "$RESCUE_DROPIN" 'ConditionKernelCommandLine=!aether.rescue=1' 'rescue: greetd is skipped when aether.rescue=1'
else
    bad 'rescue: greetd rescue drop-in is missing'
fi
if [ -f "$RESCUE_HOOK" ]; then
    has "$RESCUE_HOOK" 'isolinux/live.cfg' 'rescue: syslinux boot entry is added'
    has "$RESCUE_HOOK" 'boot/grub/grub.cfg' 'rescue: GRUB boot entry is added'
    has "$RESCUE_HOOK" 'AetherOS Rescue' 'rescue: boot entry label is AetherOS Rescue'
    has "$RESCUE_HOOK" 'aether.rescue=1' 'rescue: boot entry passes aether.rescue=1'
    has "$RESCUE_HOOK" 'live-config.noautologin' 'rescue: boot entry turns off live console autologin'
    has "$RESCUE" 'timeout 60 /usr/bin/aether-doctor' 'rescue: log export bounds the doctor run'
else
    bad 'rescue: binary bootloader hook is missing'
fi
has "$BRAND" 'systemctl enable aether-rescue.service' 'rescue: unit is enabled in the image'
if grep -Fq 'user-password=' "$RESCUE_HOOK"; then
    bad 'rescue: boot entry must not set a password on the kernel command line'
else
    ok 'rescue: boot entry ships no password on the kernel command line'
fi
if grep -Fq 'user-password=' "$PERSIST_HOOK"; then
    bad 'persistence: boot entry must not set a password on the kernel command line'
else
    ok 'persistence: boot entry ships no password on the kernel command line'
fi
has "$BRAND" 'chmod 0755 /usr/bin/aether-rescue' 'rescue: script is executable in the image'
has "$BUILD" 'chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-rescue"' 'build: rescue script stays executable in the work tree'
has "$BUILD" 'usr/bin/aether-rescue' 'build: rescue script is required in the image'

# Batch B8: installer, Calamares config, persistence entry and rescue in the
# installed system.
INSTALLER="$ROOT/build/live/config/includes.chroot/usr/bin/aether-installer"
LAUNCHER="$ROOT/build/live/config/includes.chroot/usr/bin/aether-installer-launcher"
INSTALLER_DESKTOP="$ROOT/build/live/config/includes.chroot/usr/share/applications/aether-installer.desktop"
CAL_POST="$ROOT/build/live/config/includes.chroot/usr/lib/aether/calamares-post.sh"
CAL="$ROOT/build/live/config/includes.chroot/etc/calamares"
PERSIST_HOOK="$ROOT/build/live/config/hooks/live/0400-aether-persistence.hook.binary"
if [ -f "$INSTALLER" ]; then
    ok 'installer: aether-installer is installed'
    has "$INSTALLER" '--erase-disk' 'installer: erase-disk flag exists'
    has "$INSTALLER" '--encrypt' 'installer: optional LUKS2 encryption exists'
    has "$INSTALLER" 'luksFormat --type luks2' 'installer: LUKS2 formatting is used'
    has "$INSTALLER" 'unsquashfs' 'installer: squashfs is unpacked'
    has "$INSTALLER" 'ERASE $DISK' 'installer: typed erase confirmation exists'
    has "$INSTALLER" 'visudo -cf' 'installer: sudoers is validated'
    has "$INSTALLER" 'command = "/usr/lib/aether/greeter"' 'installer: installed greetd uses the Aether sign-in screen'
    has "$INSTALLER" 'AetherOS Rescue' 'installer: installed GRUB gains the rescue entry'
    has "$INSTALLER" 'console=ttyS0,115200' 'installer: serial console is enabled on the installed system'
    has "$INSTALLER" 'filesystem.squashfs' 'installer: unpacks the live filesystem.squashfs'
    has "$INSTALLER" '--self-test' 'installer: self-test exists'
    if grep -Fq 'NOPASSWD: ALL' "$INSTALLER"; then
        bad 'installer: must not create a passwordless account rule'
    else
        ok 'installer: no passwordless account rule is created'
    fi
    if grep -qE '(^|[[:space:]])eval([[:space:]]|$)' "$INSTALLER"; then
        bad 'installer: script must not use eval'
    else
        ok 'installer: script does not use eval'
    fi
else
    bad 'installer: aether-installer is missing'
fi
if [ -f "$LAUNCHER" ]; then
    has "$LAUNCHER" '/usr/bin/calamares' 'installer: launcher starts Calamares'
    has "$LAUNCHER" '/run/live/medium' 'installer: launcher checks the live medium'
else
    bad 'installer: aether-installer-launcher is missing'
fi
if [ -f "$INSTALLER_DESKTOP" ]; then
    has "$INSTALLER_DESKTOP" 'Name=Install AetherOS' 'installer: desktop entry is named Install AetherOS'
    has "$INSTALLER_DESKTOP" 'Exec=/usr/bin/aether-installer-launcher' 'installer: desktop entry starts the launcher'
else
    bad 'installer: aether-installer.desktop is missing'
fi
if [ -f "$CAL/settings.conf" ]; then
    ok 'calamares: settings.conf exists'
    has "$CAL/settings.conf" 'branding: aetheros' 'calamares: AetherOS branding is selected'
    has "$CAL/settings.conf" 'unpackfs' 'calamares: unpackfs runs'
    has "$CAL/settings.conf" 'shellprocess' 'calamares: finish script runs'
    has "$CAL/branding/aetheros/branding.desc" 'productName:         AetherOS' 'calamares: branding names AetherOS'
    has "$CAL/modules/unpackfs.conf" '/run/live/medium/live/filesystem.squashfs' 'calamares: unpackfs reads the live squashfs'
    has "$CAL/modules/partition.conf" 'enableLuksAutomatedPartitioning: true' 'calamares: erase-disk partitioning is enabled'
    has "$CAL/modules/partition.conf" 'allowManualPartitioning: true' 'calamares: manual partitioning is enabled'
    has "$CAL/modules/partition.conf" 'luksGeneration: luks2' 'calamares: LUKS2 is offered'
    has "$CAL/modules/users.conf" 'minLength: 8' 'calamares: password minimum length is 8'
    has "$CAL/modules/packages.conf" "'live-boot'" 'calamares: live-boot is removed after install'
else
    bad 'calamares: /etc/calamares/settings.conf is missing'
fi
if [ -f "$CAL_POST" ]; then
    has "$CAL_POST" 'command = "/usr/lib/aether/greeter"' 'calamares: finish script installs the Aether sign-in screen'
    GREETER="$ROOT/build/live/config/includes.chroot/usr/lib/aether/greeter"
    has "$GREETER" 'aether-shell' 'greeter: the sign-in screen is the Aether shell in greeter mode'
    has "$GREETER" 'exec /usr/sbin/agreety --cmd /usr/bin/aether-session' 'greeter: the text sign-in takes over when the graphical one cannot start'
    has "$CAL_POST" 'AetherOS Rescue' 'calamares: finish script adds the rescue entry'
    has "$CAL_POST" '010-live-user' 'calamares: finish script removes the live passwordless rule'
    has "$CAL_POST" '10-aether-qa.conf' 'calamares: finish script removes the QA serial autologin'
    has "$CAL_POST" 'autologin.conf' 'calamares: finish script removes the live VT2 autologin'
    has "$INSTALLER" '10-aether-qa.conf' 'installer: removes the QA serial autologin from the target'
    has "$INSTALLER" 'getty@tty2.service.d/autologin.conf' 'installer: removes the live VT2 autologin from the target'
else
    bad 'calamares: finish script is missing'
fi
if [ -f "$PERSIST_HOOK" ]; then
    has "$PERSIST_HOOK" 'persistence.conf' 'persistence: hook documents persistence.conf'
    has "$PERSIST_HOOK" 'persistence-label=persistence' 'persistence: entry passes the persistence label'
    has "$PERSIST_HOOK" 'AetherOS (persistent)' 'persistence: boot entry label exists'
    has "$PERSIST_HOOK" 'isolinux/live.cfg' 'persistence: syslinux entry is added'
    has "$PERSIST_HOOK" 'boot/grub/grub.cfg' 'persistence: GRUB entry is added'
else
    bad 'persistence: 0400-aether-persistence.hook.binary is missing'
fi
has "$BUILD" 'usr/bin/aether-installer' 'build: installer is required in the image'
has "$BUILD" 'chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-installer"' 'build: installer stays executable in the work tree'
has "$BUILD" 'etc/calamares/settings.conf' 'build: Calamares config is required in the image'
has "$ROOT/shell/src/app.rs" 'InstallAetherOS' 'shell: desktop and palette have the install command'
has "$ROOT/shell/src/screens/welcome.rs" '"Install AetherOS"' 'shell: Welcome screen has the install button'
# Aether Connect service: crate, build wiring and packaged binary.
CONNECT_CRATE="$ROOT/services/aether-connect"
for rel in Cargo.toml Cargo.lock src/lib.rs src/main.rs src/link.rs src/naming.rs src/state.rs src/transport.rs src/discovery.rs src/transfer.rs src/server.rs tests/loopback.rs; do
    if [ -f "$CONNECT_CRATE/$rel" ]; then
        ok "connect: crate file $rel exists"
    else
        bad "connect: crate file $rel is missing"
    fi
done
has "$CONNECT_CRATE/Cargo.toml" 'snow = "=0.10.2"' 'connect: Noise IK uses the snow crate (0.10.2 fixed release for Rust 1.87+)'
has "$CONNECT_CRATE/Cargo.toml" 'sha2 = "0.10"' 'connect: digests use sha2'
has "$CONNECT_CRATE/src/link.rs" 'fn is_on_link' 'connect: local-link guard is present'
has "$CONNECT_CRATE/src/transfer.rs" 'is_safe_name' 'connect: transfer rejects unsafe names'
has "$BUILD" 'services/aether-connect' 'build: connect crate is built on the Linux host'
has "$BUILD" 'usr/bin/aether-connect' 'build: aether-connect is installed into the image'
has "$BUILD" 'chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-connect"' 'build: aether-connect stays executable in the work tree'
has "$BUILD" 'aether-connect inside $ISO_NAME does not run' 'build: aether-connect is run inside the finished ISO'
has "$BRAND" 'SESSION_CMD="/usr/bin/aether-session"' 'session: the session command is defined once'
has "$BRAND" 'command = "$SESSION_CMD"' 'session: greetd starts the session without a greeter'
if grep -Fq 'agreety' "$BRAND"; then
    bad 'session: no password-prompt greeter remains in greetd'
else
    ok 'session: no password-prompt greeter remains in greetd'
fi
TMPFILES="$ROOT/build/live/config/includes.chroot/etc/tmpfiles.d/aether-session.conf"
if [ -f "$TMPFILES" ]; then
    has "$TMPFILES" 'f /run/aether-session.log 0660 root aether' 'session: log file is writable only by the live user group'
else
    bad 'session: tmpfiles rule for the session log is missing'
fi

# 5. nftables set order -----------------------------------------------------
# A named set referenced before its declaration makes nft reject the ruleset.
if [ -f "$DEFAULTS" ]; then
    set_line=$(grep -n 'set mdns_allowed' "$DEFAULTS" | head -1 | cut -d: -f1)
    use_line=$(grep -n '@mdns_allowed' "$DEFAULTS" | head -1 | cut -d: -f1)
    if [ -n "$set_line" ] && [ -n "$use_line" ] && [ "$set_line" -lt "$use_line" ]; then
        ok 'services: nftables set is declared before use'
    else
        bad 'services: nftables set is used before declaration (set line ${set_line:-none}, use line ${use_line:-none})'
    fi
else
    bad 'services: defaults hook missing'
fi

# 6. No CRLF in boot scripts ------------------------------------------------
# A CR before the newline turns /bin/sh into /bin/sh^M inside the chroot.
crlf=0
while IFS= read -r file; do
    if LC_ALL=C grep -q $'\r' "$file" 2>/dev/null; then
        bad "line endings: CRLF in ${file#"$ROOT/"}"
        crlf=$((crlf + 1))
    fi
done < <(find "$ROOT/build/live" "$ROOT/scripts/build-iso.sh" "$ROOT/scripts/bootstrap-debian.sh" \
    -type f \( -name '*.sh' -o -name '*.hook.chroot' -o -name '*.hook.binary' -o -name 'aether-rescue' -o -name 'config' -o -name '*.list.chroot' \) 2>/dev/null)
[ "$crlf" -eq 0 ] && ok 'line endings: every boot script is LF'

printf '\nboot-assets: %d passed, %d failed\n' "$passes" "$fails"
[ "$fails" -eq 0 ] || exit 1
