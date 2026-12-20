#!/bin/sh
# Runs inside the target chroot at the end of the Calamares exec sequence.
# Arguments: $1 = user name chosen on the Calamares users page.
# Fixed POSIX shell, no eval, no shell string from arguments.
set -eu

USER_NAME="${1:-}"
KVER="$(basename "$(ls -1 /boot/vmlinuz-* 2>/dev/null | sort -V | tail -1)")"
KVER="${KVER#vmlinuz-}"

# Installed system: real login on VT1, then the Aether session.
if [ -d /etc/greetd ]; then
    cat > /etc/greetd/config.toml <<'EOF'
# Installed AetherOS: the Aether sign-in screen on VT1, then the Aether
# session. The text sign-in takes over if the graphical one cannot start.
[terminal]
vt = 1

[default_session]
command = "/usr/lib/aether/greeter"
user = "greeter"
EOF
fi
# The sign-in screen draws through the GPU like the desktop does.
usermod -aG video,render,input greeter >/dev/null 2>&1 || true
if [ -n "$USER_NAME" ] && [ "$USER_NAME" != "aether" ] && id aether >/dev/null 2>&1; then
    userdel -r aether >/dev/null 2>&1 || true
    groupdel aether >/dev/null 2>&1 || true
fi

# No passwordless privilege on the installed system.
rm -f /etc/sudoers.d/010-live-user
for rule in /etc/sudoers.d/*; do
    [ -f "$rule" ] || continue
    if grep -q 'NOPASSWD' "$rule"; then
        rm -f "$rule"
    fi
done
passwd -l root >/dev/null 2>&1 || true

# Remove live-only auto-login: the installed system keeps a real password
# login on serial and VT2, and no QA serial autologin.
rm -f /etc/systemd/system/serial-getty@ttyS0.service.d/10-aether-qa.conf
rm -f /etc/systemd/system/getty@tty2.service.d/autologin.conf
rmdir /etc/systemd/system/serial-getty@ttyS0.service.d 2>/dev/null || true
rmdir /etc/systemd/system/getty@tty2.service.d 2>/dev/null || true
printf 'AetherOS 0.0.1 \\n \\l\n\n' > /etc/issue

# Installed GRUB gains the AetherOS Rescue entry (same rescue unit as live).
if [ -n "$KVER" ] && [ -f "/boot/initrd.img-$KVER" ]; then
    ROOT_FS="$(grub-probe --target=fs_uuid / 2>/dev/null || true)"
    if [ -n "$ROOT_FS" ]; then
        ROOT_ARG="UUID=$ROOT_FS"
    else
        ROOT_ARG="/dev/mapper/aether-root"
    fi
    BOOT_FS="$(grub-probe --target=fs_uuid /boot 2>/dev/null || true)"
    SEARCH=""
    if [ -n "$BOOT_FS" ]; then
        SEARCH="search --no-floppy --fs-uuid --set=root $BOOT_FS"
    fi
    cat > /etc/grub.d/40_custom <<EOF
#!/bin/sh
exec tail -n +3 \$0
menuentry 'AetherOS Rescue (no desktop)' {
	$SEARCH
	linux /vmlinuz-$KVER root=$ROOT_ARG ro aether.rescue=1
	initrd /initrd.img-$KVER
}
EOF
    chmod 0755 /etc/grub.d/40_custom
fi
update-initramfs -u -k all >/dev/null 2>&1 || true
if command -v update-grub >/dev/null 2>&1; then
    update-grub >/dev/null 2>&1 || true
fi
# Marker for the first-boot wizard: this is an installed system, so the
# account was created by the installer and the wizard verifies it instead of
# claiming to create or change it.
install -d -m 0755 /etc/aether
: > /etc/aether/installed
chmod 0644 /etc/aether/installed
exit 0
