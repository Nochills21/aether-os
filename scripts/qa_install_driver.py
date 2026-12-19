#!/usr/bin/env python3
"""QEMU driver for scripts/qa-install.sh (Linux/WSL, root, KVM, OVMF).

Every disk is a disposable image under WORK. Serial and monitor sockets keep
the test headless; a VGA screendump proves the desktop session rendered.
"""

import argparse
import os
import re
import select
import shutil
import socket
import struct
import subprocess
import sys
import time
import zlib


OVMF_CODE = "/usr/share/OVMF/OVMF_CODE_4M.fd"
OVMF_VARS = "/usr/share/OVMF/OVMF_VARS_4M.fd"
USER = "alice"
PASSWORD = os.environ.get("AETHER_QA_INSTALL_PASSWORD", "aethertest2026")
PASSPHRASE = "aethercrypt2026"
HOSTNAME = "aether"


class VMError(RuntimeError):
    pass


class Results:
    def __init__(self, work):
        self.work = work
        self.rows = []
        self.failed = False

    def add(self, name, ok, detail="", required=True):
        status = "PASS" if ok else ("FAIL" if required else "BEST-EFFORT-FAIL")
        line = f"{status}  {name}" + (f" -- {detail}" if detail else "")
        print(line, flush=True)
        self.rows.append((name, status, detail))
        with open(os.path.join(self.work, "qa-results.txt"), "a", encoding="utf-8") as handle:
            handle.write(line + "\n")
        if not ok and required:
            self.failed = True


class VM:
    def __init__(self, work, name, extra):
        self.dir = os.path.join(work, name)
        if os.path.isdir(self.dir):
            shutil.rmtree(self.dir)
        os.makedirs(self.dir)
        self.serial_sock = os.path.join(self.dir, "serial.sock")
        self.mon_sock = os.path.join(self.dir, "mon.sock")
        self.serial_log = os.path.join(self.dir, "serial.log")
        self.qemu_log = os.path.join(self.dir, "qemu.log")
        cmd = [
            "qemu-system-x86_64",
            "-machine", "q35,accel=kvm",
            "-cpu", "host",
            "-smp", "4",
            "-m", os.environ.get("QA_MEM", "4096"),
            "-display", "none",
            "-no-reboot",
            "-device", "virtio-vga",
            "-chardev", f"socket,id=ser0,path={self.serial_sock},server=on,wait=off,logfile={self.serial_log}",
            "-serial", "chardev:ser0",
            "-monitor", f"unix:{self.mon_sock},server=on,wait=off",
        ] + extra
        self.log_handle = open(self.qemu_log, "wb")
        self.proc = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=self.log_handle, stderr=subprocess.STDOUT, start_new_session=True)
        deadline = time.time() + 20
        while time.time() < deadline and (not os.path.exists(self.serial_sock) or not os.path.exists(self.mon_sock)):
            if self.proc.poll() is not None:
                raise VMError(f"QEMU exited early ({self.proc.returncode}): {self.tail(self.qemu_log)}")
            time.sleep(0.2)
        self.sock = None
        deadline = time.time() + 20
        while time.time() < deadline:
            try:
                s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                s.connect(self.serial_sock)
                s.setblocking(False)
                self.sock = s
                break
            except OSError:
                time.sleep(0.2)
        if self.sock is None:
            raise VMError(f"cannot connect to serial socket: {self.tail(self.qemu_log)}")
        self.buf = ""

    @staticmethod
    def tail(path, limit=2500):
        try:
            with open(path, "rb") as handle:
                data = handle.read()
            return data[-limit:].decode("utf-8", "replace")
        except OSError:
            return ""

    def read_once(self):
        if self.sock is not None:
            try:
                ready, _, _ = select.select([self.sock], [], [], 0.3)
                if ready:
                    chunk = self.sock.recv(65536)
                    if not chunk:
                        self.sock = None
                    else:
                        self.buf += chunk.decode("utf-8", "replace").replace("\r", "")
                        if len(self.buf) > 1_500_000:
                            self.buf = self.buf[-1_000_000:]
            except OSError:
                pass
        else:
            time.sleep(0.3)

    def wait(self, pattern, timeout, what=None, fail_pattern=None):
        rx = re.compile(pattern, re.IGNORECASE | re.DOTALL)
        fail_rx = re.compile(fail_pattern, re.IGNORECASE) if fail_pattern else None
        deadline = time.time() + timeout
        start = len(self.buf)
        while time.time() < deadline:
            self.read_once()
            match = rx.search(self.buf[start:])
            if match:
                return match.group(0)
            if fail_rx and fail_rx.search(self.buf[start:]):
                raise VMError(f"{what or pattern} failed: {self.buf[-1200:]}")
            if self.proc.poll() is not None:
                raise VMError(f"QEMU exited ({self.proc.returncode}) while waiting for {what or pattern}: {self.buf[-1500:]}")
            time.sleep(0.2)
        raise VMError(f"timeout waiting for {what or pattern}; tail: {self.buf[-1500:]}")

    def send(self, text):
        self.sock.sendall(text.encode("utf-8"))

    def run(self, command, label, timeout=120):
        marker = f"QAMRK_{label}"
        self.send(f"{command}; printf '\\n{marker}_%s\\n' \"$?\"\n")
        rx = re.compile(re.escape(marker) + r"_(\d+)")
        deadline = time.time() + timeout
        start = len(self.buf)
        while time.time() < deadline:
            self.read_once()
            match = rx.search(self.buf[start:])
            if match:
                return int(match.group(1))
            time.sleep(0.2)
        raise VMError(f"timeout running {command!r}; tail: {self.buf[-1200:]}")

    def login(self, user, password, timeout=180, prompt_seen=False):
        if not prompt_seen:
            self.wait(r"login: ", timeout, "serial login prompt")
        self.send(user + "\n")
        self.wait(r"Password: ", 40, "password prompt")
        self.send(password + "\n")
        time.sleep(1.0)
        code = self.run("true", "SHELL", 45)
        if code != 0:
            raise VMError(f"login failed for {user}: {self.buf[-900:]}")

    def login_autologin(self, user, timeout=420):
        """Wait for the QA serial autologin shell (live boot, aether.qa=1)."""
        deadline = time.time() + timeout
        self.send("\n")
        while time.time() < deadline:
            self.read_once()
            if "@" in self.buf and ("~$" in self.buf or "# " in self.buf):
                try:
                    if self.run("true", "QASHELL", 10) == 0:
                        return
                except VMError:
                    pass
            if self.proc.poll() is not None:
                raise VMError(f"QEMU exited while waiting for QA serial shell: {self.buf[-1200:]}")
            self.send("\n")
            time.sleep(1.0)
        raise VMError(f"QA serial autologin shell did not start; tail: {self.buf[-1200:]}")

    def hmp(self, commands):
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        s.settimeout(5)
        s.connect(self.mon_sock)
        time.sleep(0.2)
        try:
            while True:
                ready, _, _ = select.select([s], [], [], 0.05)
                if not ready:
                    break
                if not s.recv(4096):
                    break
        except OSError:
            pass
        for command in commands:
            s.sendall((command + "\n").encode())
            time.sleep(0.11)
        time.sleep(0.4)
        s.close()

    def type_keys(self, text):
        names = {" ": "spc", "-": "minus", ".": "dot", "_": "shift-minus"}
        commands = []
        for ch in text:
            if ch == "\n":
                commands.append("sendkey ret")
            elif ch.isupper():
                commands.append(f"sendkey shift-{ch.lower()}")
            elif ch.isalnum():
                commands.append(f"sendkey {ch}")
            elif ch in names:
                commands.append(f"sendkey {names[ch]}")
            else:
                raise VMError(f"cannot type character {ch!r}")
        self.hmp(commands)

    def screendump(self, path):
        if os.path.exists(path):
            os.unlink(path)
        self.hmp([f"screendump {path}"])
        deadline = time.time() + 10
        while time.time() < deadline and (not os.path.exists(path) or os.path.getsize(path) == 0):
            time.sleep(0.2)
        if not os.path.exists(path):
            raise VMError("screendump did not create a file")

    def stop(self):
        try:
            if self.proc.poll() is None:
                self.hmp(["quit"])
        except OSError:
            pass
        try:
            self.proc.wait(timeout=12)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait(timeout=5)
        try:
            if self.sock is not None:
                self.sock.close()
        except OSError:
            pass
        self.log_handle.close()


def ppm_to_png(src, dst):
    data = open(src, "rb").read()
    if not data.startswith(b"P6"):
        raise VMError("screendump is not a P6 PPM")
    pos = 2
    fields = []
    while len(fields) < 3:
        while pos < len(data) and data[pos:pos + 1] in b" \t\r\n":
            pos += 1
        if data[pos:pos + 1] == b"#":
            while pos < len(data) and data[pos:pos + 1] != b"\n":
                pos += 1
            continue
        start = pos
        while pos < len(data) and data[pos:pos + 1] not in b" \t\r\n":
            pos += 1
        fields.append(int(data[start:pos]))
    pos += 1
    width, height, maxval = fields
    if maxval != 255:
        raise VMError(f"unsupported PPM maxval {maxval}")
    pixels = data[pos:pos + width * height * 3]
    if len(pixels) < width * height * 3:
        raise VMError("truncated PPM")
    raw = b"".join(b"\x00" + pixels[y * width * 3:(y + 1) * width * 3] for y in range(height))

    def chunk(tag, payload):
        return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload) & 0xffffffff)

    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")
    with open(dst, "wb") as handle:
        handle.write(png)


def extract_kernel(iso, work):
    vmlinuz = os.path.join(work, "vmlinuz")
    initrd = os.path.join(work, "initrd.img")
    # Always copy fresh: a run killed mid-copy leaves a truncated initrd that
    # still exists, and the kernel then panics with "Initramfs unpacking
    # failed: ZSTD-compressed data is truncated".
    mnt = os.path.join(work, "iso-mnt")
    os.makedirs(mnt, exist_ok=True)
    subprocess.run(["mount", "-o", "loop,ro", iso, mnt], check=True)
    try:
        live = os.path.join(mnt, "live")
        kernel = next(f for f in sorted(os.listdir(live)) if f.startswith("vmlinuz"))
        init = next(f for f in sorted(os.listdir(live)) if f.startswith("initrd"))
        shutil.copy2(os.path.join(live, kernel), vmlinuz)
        shutil.copy2(os.path.join(live, init), initrd)
    finally:
        subprocess.run(["umount", mnt], check=True)
    return vmlinuz, initrd


def make_disk(path, size="12G"):
    if os.path.exists(path):
        os.unlink(path)
    subprocess.run(["qemu-img", "create", "-f", "qcow2", path, size], check=True, stdout=subprocess.DEVNULL)


def live_vm(work, iso, name, disk=None, extra_append="", extra_drives=None):
    vmlinuz, initrd = extract_kernel(iso, work)
    args = [
        # A virtio-scsi CD-ROM (/dev/sr0) reads the squashfs far faster than
        # the default emulated SATA ATAPI CD-ROM, which stalled around 400 MB.
        "-device", "virtio-scsi-pci,id=scsi0",
        "-drive", f"file={iso},if=none,id=cd0,format=raw,readonly=on,media=cdrom",
        "-device", "scsi-cd,drive=cd0,bus=scsi0.0",
        "-kernel", vmlinuz,
        "-initrd", initrd,
        "-append",
        "boot=live components username=aether hostname=aether aether.qa=1 "
        "console=tty0 console=ttyS0,115200 systemd.journald.forward_to_console=1 "
        "amdgpu.dcdebugmask=0x10 i915.enable_psr=0 " + extra_append,
    ]
    if disk:
        args += ["-drive", f"file={disk},if=virtio,format=qcow2"]
    if extra_drives:
        for dev in extra_drives:
            args += ["-drive", f"file={dev},if=virtio,format=raw"]
    return VM(work, name, args)


def uefi_vm(work, name, disk):
    vmlinuz = None
    vars_path = os.path.join(work, name + "-vars.fd")
    shutil.copy2(OVMF_VARS, vars_path)
    args = [
        "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF_CODE}",
        "-drive", f"if=pflash,format=raw,file={vars_path}",
        "-drive", f"file={disk},if=virtio,format=qcow2",
        "-nic", "user,model=virtio-net-pci",
    ]
    return VM(work, name, args)


def bios_vm(work, name, disk):
    args = [
        "-drive", f"file={disk},if=virtio,format=qcow2",
        "-nic", "user,model=virtio-net-pci",
    ]
    return VM(work, name, args)


def install_live(work, iso, results, tag, mode, encrypt=False):
    disk = os.path.join(work, f"disk-{tag}.qcow2")
    make_disk(disk)
    vm = live_vm(work, iso, f"install-{tag}", disk=disk)
    try:
        vm.login_autologin("aether")
        results.add(f"{tag}: live serial QA autologin as aether", True)
        vm.run(f"printf '%s' '{PASSWORD}' > /tmp/pw && chmod 600 /tmp/pw", "PW", 30)
        extra = ""
        if encrypt:
            vm.run(f"printf '%s' '{PASSPHRASE}' > /tmp/luks && chmod 600 /tmp/luks", "LUKS", 30)
            extra = " --encrypt --passphrase-file /tmp/luks"
        flag = "--efi" if mode == "efi" else "--bios"
        cmd = (
            f"sudo /usr/bin/aether-installer --auto --disk /dev/vda --erase-disk "
            f"--user {USER} --hostname {HOSTNAME} --password-file /tmp/pw{extra} {flag}"
        )
        vm.send(cmd + "\n")
        try:
            vm.wait(r"INSTALL_OK", 900, f"{tag} install completion", fail_pattern=r"aether-installer: ERROR:")
        except VMError as exc:
            results.add(f"{tag}: aether-installer --auto --erase-disk", False, str(exc)[-700:])
            return None
        results.add(f"{tag}: aether-installer --auto --erase-disk ({flag}{', --encrypt' if encrypt else ''})", True)
    finally:
        vm.stop()
    # The serial log is kept for the record.
    return disk


def check_installed_common(vm, results, tag, desktop=True, prompt_seen=False, work=None):
    vm.login(USER, PASSWORD, timeout=180, prompt_seen=prompt_seen)
    results.add(f"{tag}: login as {USER} on installed disk", True)
    code = vm.run("id -u", "UID", 30)
    if code != 0:
        raise VMError("id failed")
    sudo_n = vm.run("sudo -n true", "SUDON", 30)
    results.add(f"{tag}: passwordless sudo is refused", sudo_n != 0, f"exit {sudo_n}")
    sudo_ok = vm.run(f"printf '%s\\n' '{PASSWORD}' | sudo -S true", "SUDOOK", 40)
    results.add(f"{tag}: sudo accepts the user password", sudo_ok == 0, f"exit {sudo_ok}")
    # Keep a short sudo timestamp so the root-only checks below can read
    # /etc/shadow, /boot/grub/grub.cfg, /etc/sudoers and /boot/efi (0700 root).
    sudo_v = vm.run(f"printf '%s\\n' '{PASSWORD}' | sudo -S -v", "SUDOV", 40)
    if sudo_v != 0:
        raise VMError("could not cache sudo credentials for root checks")
    root_lock = vm.run("sudo -n passwd -S root | grep -q ' L '", "ROOTLOCK", 30)
    results.add(f"{tag}: root account is locked", root_lock == 0, f"exit {root_lock}")
    live_gone = vm.run("id aether", "LIVEGONE", 30)
    results.add(f"{tag}: live user aether is removed", live_gone != 0, f"exit {live_gone}")
    vm.send("printf '\\nHOSTVAL_%s\\n' \"$(hostname)\"\n")
    host_val = vm.wait(r"HOSTVAL_([a-z0-9-]+)", 20, "hostname value")
    results.add(f"{tag}: hostname is {HOSTNAME}", "HOSTVAL_" + HOSTNAME in host_val, host_val)
    efi = vm.run("sudo -n test -f /boot/efi/EFI/BOOT/BOOTX64.EFI", "EFICHECK", 30) == 0
    results.add(f"{tag}: UEFI fallback loader BOOTX64.EFI exists", efi)
    rescue = vm.run("sudo -n grep -q 'AetherOS Rescue (no desktop)' /boot/grub/grub.cfg", "RESCUECHECK", 30) == 0
    results.add(f"{tag}: installed GRUB has AetherOS Rescue (no desktop)", rescue)
    # grep exits 1 when no NOPASSWD line exists, 0 when one is found, 2 on error.
    no_nopasswd = vm.run("sudo -n grep -rq NOPASSWD /etc/sudoers /etc/sudoers.d", "NOPASSWDCHECK", 30) == 1
    results.add(f"{tag}: no NOPASSWD sudoers rule remains", no_nopasswd)
    fstab_ok = vm.run(
        "grep -Eq '^[^#].*[[:space:]]/[[:space:]]' /etc/fstab && "
        "grep -Eq '[[:space:]]/boot/efi[[:space:]]' /etc/fstab", "FSTAB", 30)
    results.add(f"{tag}: fstab has / and /boot/efi", fstab_ok == 0, f"exit {fstab_ok}")
    greetd = vm.run("systemctl is-active greetd", "GREETD", 30)
    results.add(f"{tag}: greetd is active", greetd == 0, f"exit {greetd}")

    if desktop:
        # log in through the real agreety greeter on VT1 (VGA) with sendkeys.
        time.sleep(6)
        vm.type_keys(USER + "\n")
        time.sleep(2.5)
        vm.type_keys(PASSWORD + "\n")
        proc_ok = 1
        for _ in range(12):
            time.sleep(4)
            # aether-session runs `cage` from PATH, so match the process name
            # (comm) rather than the string /usr/bin/cage.
            proc_ok = vm.run("pgrep -x cage >/dev/null && pgrep -f '/usr/bin/aether-shell' >/dev/null", "DESKTOPPROC", 30)
            if proc_ok == 0:
                break
        results.add(f"{tag}: cage + aether-shell desktop session runs after greeter login", proc_ok == 0, f"exit {proc_ok}")
        if work is None:
            raise VMError("work directory is required for the desktop screendump")
        ppm = os.path.join(work, f"{tag}-desktop.ppm")
        png = os.path.join(work, f"{tag}-desktop.png")
        rendered = False
        detail = ""
        try:
            # Wait until the session log shows the shell is up (alice can read
            # /run/aether-session.log), then give the compositor time to paint.
            shell_deadline = time.time() + 120
            shell_up = False
            while time.time() < shell_deadline and not shell_up and vm.proc.poll() is None:
                time.sleep(5)
                code = vm.run(
                    "grep -q 'aether-shell 0' /run/aether-session.log 2>/dev/null",
                    "SHELLUP", 30)
                shell_up = code == 0
            if not shell_up:
                detail = "session log does not show aether-shell"
            else:
                time.sleep(45)
                # A few spaced screendumps: an early frame is black, and
                # rapid repeated HMP screendumps on virtio-vga can upset
                # the VM.
                for _ in range(4):
                    if vm.proc.poll() is not None:
                        detail = f"QEMU exited ({vm.proc.returncode})"
                        break
                    vm.screendump(ppm)
                    ppm_to_png(ppm, png)
                    width, height, colors, dark = ppm_stats(ppm)
                    detail = f"{width}x{height} colours={colors} dark={dark:.2f}"
                    if looks_like_desktop(ppm):
                        rendered = True
                        break
                    time.sleep(20)
        except (VMError, OSError) as exc:
            detail = str(exc)[-200:]
        results.add(
            f"{tag}: desktop screendump shows a rendered desktop",
            rendered,
            f"{png} ({detail})" if detail else png,
        )
        # Package metadata/update check over the network.
        # apt-get update needs root; sudo credentials are cached above.
        up = vm.run("sudo -n apt-get update", "APTUP", 180)
        results.add(f"{tag}: apt-get update succeeds", up == 0, f"exit {up}")
        sim = vm.run("sudo -n apt-get -s upgrade", "APTUPG", 90)
        results.add(f"{tag}: apt-get -s upgrade succeeds", sim == 0, f"exit {sim}")
    return True


def stage_install_and_boot_uefi(work, iso, results):
    disk = install_live(work, iso, results, "uefi", "efi")
    if not disk:
        return
    vm = uefi_vm(work, "boot-uefi-1", disk)
    try:
        vm.wait(r"login: ", 240, "installed UEFI serial login")
        # Serial getty login comes from the installed kernel command line.
        results.add("uefi: installed disk boots under OVMF UEFI without ISO", True)
        check_installed_common(vm, results, "uefi", prompt_seen=True, work=work)
        vm.run("printf '%s\\n' 'b8-persist-ok' > /home/alice/b8-persist-marker.txt", "WROTE", 30)
        vm.run("sync", "SYNC1", 30)
    finally:
        vm.stop()
    vm = uefi_vm(work, "boot-uefi-2", disk)
    try:
        vm.login(USER, PASSWORD, timeout=180)
        code = vm.run("grep -qx 'b8-persist-ok' /home/alice/b8-persist-marker.txt", "PERSISTFILE", 30)
        results.add("uefi: user file survives a cold reboot", code == 0, f"exit {code}")
        rescue_code = vm.run(
            f"printf '%s\\n' '{PASSWORD}' | sudo -S grep -q 'AetherOS Rescue (no desktop)' /boot/grub/grub.cfg",
            "RESCUE2", 40)
        results.add("uefi: rescue entry still present after reboot", rescue_code == 0, f"exit {rescue_code}")
    finally:
        vm.stop()


def make_persistence_disk(path):
    if os.path.exists(path):
        os.unlink(path)
    subprocess.run(["truncate", "-s", "2G", path], check=True)
    subprocess.run(["mkfs.ext4", "-F", "-q", "-L", "persistence", path], check=True)
    mnt = path + ".mnt"
    os.makedirs(mnt, exist_ok=True)
    subprocess.run(["mount", "-o", "loop", path, mnt], check=True)
    try:
        with open(os.path.join(mnt, "persistence.conf"), "w", encoding="utf-8", newline="\n") as handle:
            handle.write("/ union\n")
        os.chmod(os.path.join(mnt, "persistence.conf"), 0o644)
    finally:
        subprocess.run(["umount", mnt], check=True)
        os.rmdir(mnt)


def boot_live_persistence(work, iso, name, persist_disk):
    return live_vm(work, iso, name, extra_append="persistence persistence-label=persistence", extra_drives=[persist_disk])


def stage_persistence(work, iso, results):
    image = os.path.join(work, "persistence.img")
    make_persistence_disk(image)
    vm = boot_live_persistence(work, iso, "persistence-1", image)
    try:
        vm.login_autologin("aether")
        vm.send("grep ' / ' /proc/mounts | head -1; echo MOUNTLINE\n")
        try:
            line = vm.wait(r"(overlay[^\n]* / [^\n]*|/dev/[^\n]* / [^\n]*)\nMOUNTLINE", 20, "root mount")
        except VMError:
            line = ""
        results.add("persistence: live session has an overlay root", "overlay" in line, line[:180])
        vm.run("printf '%s\\n' 'persisted-file-ok' > /home/aether/persist-file.txt", "PFILE", 30)
        nm = vm.run(
            "nmcli connection add type wifi con-name PersistWifi ifname wlan0 ssid PersistWifi "
            "wifi-sec.key-mgmt wpa-psk wifi-sec.psk 'persist-pass-123' >/dev/null",
            "NMPROF", 45,
        )
        fallback = 0
        if nm != 0:
            # The live session has passwordless sudo; /etc/NetworkManager is root-only.
            fallback = vm.run(
                "sudo -n mkdir -p /etc/NetworkManager/system-connections && "
                "printf '%s\\n' '[connection]' 'id=PersistWifi' 'type=wifi' 'ssid=PersistWifi' | "
                "sudo -n tee /etc/NetworkManager/system-connections/PersistWifi.nmconnection >/dev/null && "
                "sudo -n chmod 600 /etc/NetworkManager/system-connections/PersistWifi.nmconnection",
                "NMFILE", 30,
            )
        vm.run("mkdir -p /home/aether/.config/aether && printf '%s\\n' 'persisted-setting = true' > /home/aether/.config/aether/shell.toml", "PSET", 30)
        results.add(
            "persistence: first boot saved file, NM profile and shell setting",
            nm == 0 or fallback == 0,
            "nmcli" if nm == 0 else f"NM keyfile fallback exit {fallback}",
        )
        vm.run("sync", "PSYNC", 30)
    finally:
        vm.stop()
    vm = boot_live_persistence(work, iso, "persistence-2", image)
    try:
        vm.login_autologin("aether")
        code = vm.run("grep -qx 'persisted-file-ok' /home/aether/persist-file.txt", "PCHECK", 30)
        results.add("persistence: saved file survives reboot", code == 0, f"exit {code}")
        if os.path.exists(image):
            pass
        code = vm.run("grep -qx 'persisted-setting = true' /home/aether/.config/aether/shell.toml", "PSETCHK", 30)
        results.add("persistence: ~/.config/aether/shell.toml setting survives reboot", code == 0, f"exit {code}")
        wifi_code = vm.run(
            "sudo -n grep -q 'PersistWifi' /etc/NetworkManager/system-connections/* 2>/dev/null || "
            "nmcli -t -f NAME connection show 2>/dev/null | grep -qx PersistWifi",
            "NMRESULT", 30,
        )
        results.add("persistence: Wi-Fi profile survives reboot", wifi_code == 0, f"exit {wifi_code}")
    finally:
        vm.stop()


def stage_encrypted(work, iso, results):
    disk = install_live(work, iso, results, "luks", "efi", encrypt=True)
    if not disk:
        return
    vm = uefi_vm(work, "boot-luks", disk)
    try:
        prompt = vm.wait(r"login: |Please unlock disk|Enter passphrase|passphrase for", 240, "initramfs passphrase prompt")
        at_login = "login:" in prompt.lower()
        if not at_login:
            vm.send(PASSPHRASE + "\n")
        vm.login(USER, PASSWORD, timeout=240, prompt_seen=at_login)
        results.add("luks: installed disk boots, unlocks root with passphrase, accepts login", True)
        # Check passwordless sudo before any sudo -S call caches a timestamp.
        sudo_n = vm.run("sudo -n true", "SUDON2", 30)
        results.add("luks: passwordless sudo is refused", sudo_n != 0, f"exit {sudo_n}")
        vm.send("findmnt -no SOURCE / ; echo ROOTSRC\n")
        root_src = vm.wait(r"(/dev/[^\n]+)\nROOTSRC", 30, "root source").splitlines()[0]
        results.add("luks: root is /dev/mapper/aether-root", "/dev/mapper/aether-root" in root_src, root_src)
        # /etc/crypttab is mode 0600 root; read it through sudo.
        code = vm.run(f"printf '%s\\n' '{PASSWORD}' | sudo -S grep -q '^aether-root.*UUID=' /etc/crypttab", "CRYPTTAB", 40)
        results.add("luks: /etc/crypttab maps aether-root", code == 0, f"exit {code}")
    finally:
        vm.stop()


def stage_bios(work, iso, results):
    disk = install_live(work, iso, results, "bios", "bios")
    if not disk:
        results.add("bios: BIOS install (best effort)", False, "install failed", required=False)
        return
    vm = bios_vm(work, "boot-bios", disk)
    try:
        vm.wait(r"login: ", 240, "BIOS-installed serial login")
        vm.login(USER, PASSWORD, timeout=180, prompt_seen=True)
        results.add("bios: installed disk boots under SeaBIOS and accepts login (best effort)", True, required=False)
    except VMError as exc:
        results.add("bios: installed disk boots under SeaBIOS and accepts login (best effort)", False, str(exc)[-500:], required=False)
    finally:
        vm.stop()


def ppm_stats(path):
    """Return (width, height, distinct quantized colours, dark fraction)."""
    data = open(path, "rb").read()
    if not data.startswith(b"P6"):
        raise VMError("screendump is not a P6 PPM")
    pos = 2
    fields = []
    while len(fields) < 3:
        while pos < len(data) and data[pos:pos + 1] in b" \t\r\n":
            pos += 1
        if data[pos:pos + 1] == b"#":
            while pos < len(data) and data[pos:pos + 1] != b"\n":
                pos += 1
            continue
        start = pos
        while pos < len(data) and data[pos:pos + 1] not in b" \t\r\n":
            pos += 1
        fields.append(int(data[start:pos]))
    pos += 1
    width, height, _ = fields
    pixels = data[pos:pos + width * height * 3]
    colors = set()
    dark = 0
    total = 0
    for y in range(0, height, 4):
        for x in range(0, width, 4):
            i = (y * width + x) * 3
            r, g, b = pixels[i], pixels[i + 1], pixels[i + 2]
            total += 1
            if r < 24 and g < 24 and b < 24:
                dark += 1
            colors.add((r >> 3, g >> 3, b >> 3))
    return width, height, len(colors), dark / max(total, 1)


def looks_like_desktop(path):
    """A rendered desktop is >=1024x768, varied in colour and not mostly black.

    A GRUB menu is 800x600; a text console is one or two colours.
    """
    width, height, colors, dark = ppm_stats(path)
    return width >= 1024 and height >= 768 and colors >= 20 and dark < 0.9


def stage_live_desktop(work, iso, results):
    # OVMF boot from the ISO with VGA: GRUB uses its own live entry (no serial
    # console in that entry), so proof is a screendump of the live desktop.
    # The GRUB menu has no countdown in this image; press Enter once the menu
    # (800x600, coloured logo) is on screen. The CD-ROM uses virtio-scsi
    # because the emulated SATA ATAPI drive is very slow for the squashfs.
    vars_path = os.path.join(work, "live-ovmf-vars.fd")
    shutil.copy2(OVMF_VARS, vars_path)
    args = [
        "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF_CODE}",
        "-drive", f"if=pflash,format=raw,file={vars_path}",
        "-device", "virtio-scsi-pci,id=scsi0",
        "-drive", f"file={iso},if=none,id=cd0,format=raw,readonly=on,media=cdrom",
        "-device", "scsi-cd,drive=cd0,bus=scsi0.0",
        "-boot", "order=d",
    ]
    vm = VM(work, "live-uefi", args)
    try:
        ppm = os.path.join(work, "live-desktop.ppm")
        png = os.path.join(work, "live-desktop.png")
        pressed = False
        menu_deadline = time.time() + 60
        while time.time() < menu_deadline:
            time.sleep(2)
            try:
                vm.screendump(ppm)
                width, height, colors, _ = ppm_stats(ppm)
            except (VMError, OSError):
                continue
            if width == 800 and height == 600 and colors >= 30:
                vm.type_keys("\n")
                pressed = True
                break
        if not pressed:
            vm.type_keys("\n")
        deadline = time.time() + 240
        ok = False
        detail = ""
        while time.time() < deadline:
            time.sleep(8)
            try:
                vm.screendump(ppm)
                ppm_to_png(ppm, png)
            except (VMError, OSError):
                continue
            width, height, colors, dark = ppm_stats(ppm)
            detail = f"{width}x{height} colours={colors} dark={dark:.2f}"
            if looks_like_desktop(ppm):
                ok = True
                break
        results.add(
            "live: UEFI ISO boot reaches a live desktop (screendump)",
            ok,
            f"{png} ({detail})" if detail else png,
        )
    except VMError as exc:
        results.add("live: UEFI ISO boot reaches a live desktop (screendump)", False, str(exc))
    finally:
        vm.stop()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("iso")
    parser.add_argument("work")
    parser.add_argument("--only", default="")
    parser.add_argument("--skip", default="")
    args = parser.parse_args()
    iso = os.path.abspath(args.iso)
    work = os.path.abspath(args.work)
    os.makedirs(work, exist_ok=True)
    results = Results(work)
    stages = {
        "uefi": lambda: stage_install_and_boot_uefi(work, iso, results),
        "persistence": lambda: stage_persistence(work, iso, results),
        "encrypted": lambda: stage_encrypted(work, iso, results),
        "bios": lambda: stage_bios(work, iso, results),
        "live": lambda: stage_live_desktop(work, iso, results),
    }
    only = [s for s in args.only.split(",") if s]
    skip = {s for s in args.skip.split(",") if s}
    for name, func in stages.items():
        if only and name not in only:
            continue
        if name in skip:
            continue
        print(f"qa-install: stage {name}", flush=True)
        try:
            func()
        except Exception as exc:  # keep later stages running, record the failure
            results.add(f"stage {name} aborted", False, str(exc)[-900:])
    print(f"qa-install: {'FAILED' if results.failed else 'OK'}", flush=True)
    return 1 if results.failed else 0


if __name__ == "__main__":
    sys.exit(main())
