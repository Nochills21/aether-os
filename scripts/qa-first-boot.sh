#!/usr/bin/env bash
# First-boot QA: boot the built ISO, log in on the serial console, photograph
# the graphical session, and print the session log.
#
# Runs on the same Debian 13 host as build-iso.sh (needs qemu-system-x86_64,
# socat, mount, and KVM). It does not write to any disk or USB device.
#
# Usage: sudo bash scripts/qa-first-boot.sh [iso]
set -uo pipefail

ISO="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/dist/aetheros-0.0.1-amd64.iso}"
OUT="${QA_OUT:-/srv/aether-qa}"
USER_NAME="aether"
# The live image ships no password. Set AETHER_QA_PASSWORD only when booting a
# separate test image that has a test account password.
USER_PASS="${AETHER_QA_PASSWORD:-}"

[ -r "$ISO" ] || { echo "qa: cannot read $ISO" >&2; exit 1; }
for c in qemu-system-x86_64 socat; do
    command -v "$c" >/dev/null || { echo "qa: missing $c" >&2; exit 1; }
done

rm -rf "$OUT"; mkdir -p "$OUT/mnt"

# The ISO's own kernel and initrd, booted with a serial console. This proves
# the live root and the login, and it keeps a readable log; the bootloader
# menus themselves are covered by scripts/check-iso.sh and the QEMU shots.
mount -o loop,ro "$ISO" "$OUT/mnt" || { echo "qa: mount failed" >&2; exit 1; }
cp "$(ls "$OUT"/mnt/live/vmlinuz* | head -1)" "$OUT/vmlinuz"
cp "$(ls "$OUT"/mnt/live/initrd* | head -1)" "$OUT/initrd.img"
umount "$OUT/mnt"

setsid qemu-system-x86_64 -machine q35,accel=kvm:tcg -cpu host -smp 4 -m 4096 \
    -device virtio-vga \
    -cdrom "$ISO" -boot d \
    -kernel "$OUT/vmlinuz" -initrd "$OUT/initrd.img" \
    -append "boot=live components username=$USER_NAME hostname=aether console=ttyS0,115200 systemd.journald.forward_to_console=1" \
    -chardev "socket,id=ser0,path=$OUT/serial.sock,server=on,wait=off,logfile=$OUT/serial.log" \
    -serial chardev:ser0 \
    -monitor "unix:$OUT/mon,server,nowait" -display none -no-reboot \
    > "$OUT/qemu.log" 2>&1 < /dev/null &
QPID=$!

# QEMU logs every serial byte itself (logfile above).

mon() { printf '%s\n' "$1" | socat - "UNIX-CONNECT:$OUT/mon" >/dev/null 2>&1; }
snap() { mon "screendump $OUT/shot-$1.ppm"; }

wait_for() {
    local pattern="$1" limit="${2:-300}" i=0
    while [ "$i" -lt "$limit" ]; do
        grep -qF -- "$pattern" "$OUT/serial.log" 2>/dev/null && return 0
        sleep 1; i=$((i + 1))
    done
    return 1
}

# Photograph the screen while the system comes up.
( for t in 20 45 70 100 130 160; do sleep "$t"; snap "$t"; done ) &
SHOTS=$!

echo "qa: waiting for the login prompt"
if ! wait_for "aether login:" 420; then
    echo "qa: FAIL: no login prompt within 420 s" >&2
    snap timeout
    mon quit
    exit 1
fi
echo "qa: login prompt seen; logging in as $USER_NAME"
{
    printf '%s\n' "$USER_NAME"; sleep 3
    printf '%s\n' "$USER_PASS"; sleep 5
    printf '%s\n' "echo QA_MARK; id; hostname; ls -l /dev/dri; systemctl is-active greetd; loginctl list-sessions --no-legend; echo QA_SESSION; cat /run/aether-session.log; echo QA_JOURNAL; journalctl -b -u greetd --no-pager | tail -25; echo QA_FAILED; systemctl --failed --no-pager; echo QA_END"
    sleep 15
} | timeout 120 socat - UNIX-CONNECT:"$OUT/serial.sock" > "$OUT/attach.log" 2>&1
snap desktop

if grep -q "Login incorrect" "$OUT/attach.log"; then
    echo "qa: FAIL: the live password was rejected" >&2
    snap rejected
    mon quit
    exit 1
fi
if ! grep -q "QA_END" "$OUT/attach.log"; then
    echo "qa: WARN: the console checks did not finish" >&2
fi
mon quit
sleep 2
wait "$QPID" 2>/dev/null
kill "$SHOTS" 2>/dev/null

echo
sed -n '/QA_MARK/,/QA_END/p' "$OUT/attach.log" | tr -d '\r'
echo
# --- rescue boot -----------------------------------------------------------
# Boot the same image with aether.rescue=1: the desktop must not start and the
# rescue menu unit must own tty1. Read-only diagnostics and log export run here;
# destructive repair branches are never run by this script.
RESCUE_OUT="$OUT/rescue"
mkdir -p "$RESCUE_OUT"
setsid qemu-system-x86_64 -machine q35,accel=kvm:tcg -cpu host -smp 4 -m 4096 \
    -device virtio-vga \
    -cdrom "$ISO" -boot d \
    -kernel "$OUT/vmlinuz" -initrd "$OUT/initrd.img" \
    -append "boot=live components username=$USER_NAME hostname=aether console=ttyS0,115200 systemd.journald.forward_to_console=1 aether.rescue=1" \
    -chardev "socket,id=ser1,path=$RESCUE_OUT/serial.sock,server=on,wait=off,logfile=$RESCUE_OUT/serial.log" \
    -serial chardev:ser1 \
    -monitor "unix:$RESCUE_OUT/mon,server,nowait" -display none -no-reboot \
    > "$RESCUE_OUT/qemu.log" 2>&1 < /dev/null &
RQPID=$!

rwait_for() {
    local pattern="$1" limit="${2:-300}" i=0
    while [ "$i" -lt "$limit" ]; do
        grep -qF -- "$pattern" "$RESCUE_OUT/serial.log" 2>/dev/null && return 0
        sleep 1; i=$((i + 1))
    done
    return 1
}

echo "qa: waiting for the rescue login prompt"
if ! rwait_for "aether login:" 420; then
    echo "qa: FAIL: no login prompt in rescue mode within 420 s" >&2
    printf 'quit\n' | socat - "UNIX-CONNECT:$RESCUE_OUT/mon" >/dev/null 2>&1
    exit 1
fi
{
    printf '%s\n' "$USER_NAME"; sleep 3
    printf '%s\n' "$USER_PASS"; sleep 5
    printf '%s\n' "echo RESCUE_MARK; systemctl is-active aether-rescue; systemctl is-active greetd; sudo aether-rescue --summary | head -20; sudo aether-rescue --collect /tmp/rescue-logs; ls /tmp/rescue-logs; echo RESCUE_END"
    sleep 20
} | timeout 120 socat - UNIX-CONNECT:"$RESCUE_OUT/serial.sock" > "$RESCUE_OUT/attach.log" 2>&1
printf 'quit\n' | socat - "UNIX-CONNECT:$RESCUE_OUT/mon" >/dev/null 2>&1
sleep 2
wait "$RQPID" 2>/dev/null
echo
sed -n '/RESCUE_MARK/,/RESCUE_END/p' "$RESCUE_OUT/attach.log" | tr -d '\r'
echo
if grep -q "RESCUE_END" "$RESCUE_OUT/attach.log" && grep -q "Collected" "$RESCUE_OUT/attach.log"; then
    echo "qa: rescue checks finished"
else
    echo "qa: FAIL: rescue checks did not finish" >&2
    exit 1
fi

echo "qa: files in $OUT"
ls -l "$OUT"/*.ppm 2>/dev/null
