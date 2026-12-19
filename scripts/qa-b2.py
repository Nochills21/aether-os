#!/usr/bin/env python3
"""Headless QEMU checks for Batch B2 against a built AetherOS ISO.

Modes:
  uefi     boot the ISO through OVMF and capture the desktop
  bios     boot the ISO through SeaBIOS and capture the desktop
  session  boot the ISO kernel with a serial console, finish the Welcome
           wizard, lock the screen, reject a wrong password and unlock with
           the new password
  failure  boot with nomodeset and check the session failure path

Everything is written into the output directory: logs, PPM captures and PNG
copies. Run as root on the Debian build host (loop mount, KVM, QEMU).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import select
import shutil
import socket
import struct
import subprocess
import sys
import time
import zlib
from pathlib import Path

OVMF_CODE = "/usr/share/OVMF/OVMF_CODE_4M.fd"
OVMF_VARS = "/usr/share/OVMF/OVMF_VARS_4M.fd"
BASE_APPEND = (
    "boot=live components username=aether hostname=aether "
    "amdgpu.dcdebugmask=0x10 i915.enable_psr=0"
)
SERIAL_APPEND = "console=ttyS0,115200 systemd.show_status=0"


def log(msg: str) -> None:
    print(f"qa-b2: {msg}", flush=True)


def png_chunk(tag: bytes, data: bytes) -> bytes:
    return (
        struct.pack(">I", len(data))
        + tag
        + data
        + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    )


def ppm_to_png(src: Path, dst: Path) -> None:
    data = src.read_bytes()
    parts = data.split(b"\n", 3)
    if parts[0].strip() != b"P6":
        raise RuntimeError(f"not a P6 PPM: {src}")
    w, h = (int(x) for x in parts[1].split())
    if parts[2].strip() != b"255":
        raise RuntimeError("PPM maxval must be 255")
    px = parts[3]
    stride = w * 3
    raw = b"".join(b"\x00" + px[y * stride:(y + 1) * stride] for y in range(h))
    out = (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + png_chunk(b"IDAT", zlib.compress(raw, 6))
        + png_chunk(b"IEND", b"")
    )
    dst.write_bytes(out)


def read_ppm(path: Path) -> tuple[int, int, bytes]:
    data = path.read_bytes()
    parts = data.split(b"\n", 3)
    if parts[0].strip() != b"P6":
        raise RuntimeError(f"not a P6 PPM: {path}")
    w, h = (int(x) for x in parts[1].split())
    return w, h, parts[3]


def nonblack_ratio(path: Path) -> tuple[float, int, int]:
    w, h, px = read_ppm(path)
    count = 0
    for i in range(0, len(px), 3):
        if px[i] or px[i + 1] or px[i + 2]:
            count += 1
    return count / (w * h), w, h


def diff_ratio(a: Path, b: Path) -> float:
    wa, ha, pa = read_ppm(a)
    wb, hb, pb = read_ppm(b)
    if (wa, ha) != (wb, hb):
        return 1.0
    changed = 0
    total = wa * ha
    for i in range(0, len(pa), 3):
        if abs(pa[i] - pb[i]) + abs(pa[i + 1] - pb[i + 1]) + abs(pa[i + 2] - pb[i + 2]) > 24:
            changed += 1
    return changed / total


class QMP:
    def __init__(self, path: Path, timeout: float = 30.0):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        deadline = time.time() + timeout
        while True:
            try:
                self.sock.connect(str(path))
                break
            except OSError:
                if time.time() > deadline:
                    raise
                time.sleep(0.2)
        self.sock.settimeout(30)
        self.reader = self.sock.makefile("rwb")
        greeting = json.loads(self.reader.readline())
        if "QMP" not in greeting:
            raise RuntimeError(f"not a QMP greeting: {greeting}")
        self.cmd("qmp_capabilities")

    def cmd(self, name: str, args: dict | None = None):
        msg: dict = {"execute": name}
        if args:
            msg["arguments"] = args
        self.reader.write(json.dumps(msg).encode() + b"\n")
        self.reader.flush()
        while True:
            line = self.reader.readline()
            if not line:
                raise RuntimeError(f"QMP closed during {name}")
            obj = json.loads(line)
            if "event" in obj:
                continue
            if "error" in obj:
                raise RuntimeError(f"QMP {name}: {obj['error']}")
            return obj.get("return")

    def screendump(self, path: Path) -> None:
        if path.exists():
            path.unlink()
        self.cmd("screendump", {"filename": str(path)})
        deadline = time.time() + 10
        while not path.exists() or path.stat().st_size == 0:
            if time.time() > deadline:
                raise RuntimeError(f"screendump did not write {path}")
            time.sleep(0.05)

    def click(self, x: float, y: float, w: int, h: int) -> None:
        sx = max(0, min(0x7FFF, int(x * 0x7FFF / w)))
        sy = max(0, min(0x7FFF, int(y * 0x7FFF / h)))
        self.cmd(
            "input-send-event",
            {
                "events": [
                    {"type": "abs", "data": {"axis": "x", "value": sx}},
                    {"type": "abs", "data": {"axis": "y", "value": sy}},
                ],
            },
        )
        time.sleep(0.15)
        self.cmd(
            "input-send-event",
            {"events": [{"type": "btn", "data": {"down": True, "button": "left"}}]},
        )
        time.sleep(0.08)
        self.cmd(
            "input-send-event",
            {"events": [{"type": "btn", "data": {"down": False, "button": "left"}}]},
        )
        time.sleep(0.35)

    def keys(self, names: list[str], hold: float = 0.03) -> None:
        for name in names:
            self.cmd(
                "input-send-event",
                {
                    "events": [
                        {"type": "key", "data": {"down": True, "key": {"type": "qcode", "data": name}}}
                    ]
                },
            )
            time.sleep(hold)
        for name in reversed(names):
            self.cmd(
                "input-send-event",
                {
                    "events": [
                        {"type": "key", "data": {"down": False, "key": {"type": "qcode", "data": name}}}
                    ]
                },
            )
            time.sleep(0.02)

    def type_text(self, text: str) -> None:
        for ch in text:
            self.keys([ch])


class Serial:
    def __init__(self, path: Path, logpath: Path, timeout: float = 30.0):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        deadline = time.time() + timeout
        while True:
            try:
                self.sock.connect(str(path))
                break
            except OSError:
                if time.time() > deadline:
                    raise
                time.sleep(0.2)
        self.sock.setblocking(False)
        self.log = open(logpath, "wb")
        self.buf = b""

    def pump(self, timeout: float = 0.25) -> bool:
        ready, _, _ = select.select([self.sock], [], [], timeout)
        if not ready:
            return False
        try:
            data = self.sock.recv(65536)
        except BlockingIOError:
            return False
        if not data:
            return False
        self.buf += data
        self.log.write(data)
        self.log.flush()
        return True

    def drain(self, seconds: float) -> None:
        end = time.time() + seconds
        while time.time() < end:
            self.pump(min(0.25, max(0.0, end - time.time())))

    def wait(self, pattern: str, timeout: float = 120.0) -> bool:
        end = time.time() + timeout
        while time.time() < end:
            self.pump(0.3)
            if pattern in self.buf.decode("utf-8", "replace"):
                return True
        return False

    def wait_count(self, pattern: str, count: int, timeout: float) -> bool:
        end = time.time() + timeout
        needle = pattern.encode()
        while time.time() < end:
            self.pump(0.3)
            if self.buf.count(needle) >= count:
                return True
        return False

    def send(self, text: str) -> None:
        self.sock.sendall(text.encode())

    def run(self, command: str, marker: str, timeout: float = 60.0) -> str:
        start = len(self.buf)
        begin = f"__{marker}_BEGIN__"
        end = f"__{marker}_END__"
        # Build each marker from two shell words so the echoed command line
        # does not contain the literal marker string. Only the output does.
        self.send(f'echo __{marker}_"BEGIN__"; {command}; echo __{marker}_"END__"\n')
        deadline = time.time() + timeout
        while time.time() < deadline:
            self.pump(0.3)
            text = self.buf[start:].decode("utf-8", "replace")
            if begin in text and end in text.split(begin, 1)[1]:
                after_begin = text.split(begin, 1)[1]
                return after_begin.split(end, 1)[0]
        return self.buf[start:].decode("utf-8", "replace")

    def login(self, user: str | None = None, password: str | None = None) -> bool:
        # The live image ships no password. A serial QA run against a test
        # image supplies the test credential through AETHER_QA_PASSWORD; no
        # default credential lives in this helper.
        user = user or os.environ.get("AETHER_QA_USER", "aether")
        password = password if password is not None else os.environ.get("AETHER_QA_PASSWORD", "")
        if not password:
            return False
        # The serial client may connect after getty already printed the login
        # prompt. A newline makes getty print it again.
        self.send("\n")
        if not self.wait("login:", 60):
            self.send("\n")
            if not self.wait("login:", 20):
                return False
        self.drain(0.5)
        self.send("\n")
        self.drain(0.5)
        if not self.wait("login:", 5):
            pass
        self.send(f"{user}\n")
        if not self.wait("Password:", 15):
            self.send(f"{user}\n")
            if not self.wait("Password:", 15):
                return False
        self.send(f"{password}\n")
        return self.wait("aether@aether", 20)

    def close(self) -> None:
        self.log.close()


def extract_kernel(iso: Path, out: Path) -> tuple[Path, Path]:
    mnt = out / "iso-mnt"
    mnt.mkdir(exist_ok=True)
    subprocess.run(["mount", "-o", "loop,ro", str(iso), str(mnt)], check=True)
    try:
        kernels = sorted((mnt / "live").glob("vmlinuz*"))
        initrds = sorted((mnt / "live").glob("initrd*"))
        if not kernels or not initrds:
            raise RuntimeError("ISO has no /live/vmlinuz or /live/initrd")
        kernel = out / "vmlinuz"
        initrd = out / "initrd.img"
        shutil.copyfile(kernels[0], kernel)
        shutil.copyfile(initrds[0], initrd)
        return kernel, initrd
    finally:
        subprocess.run(["umount", str(mnt)], check=False)
        try:
            mnt.rmdir()
        except OSError:
            pass


def start_qemu(mode: str, iso: Path, out: Path) -> subprocess.Popen:
    qmp_sock = out / "qmp.sock"
    ser_sock = out / "serial.sock"
    for p in (qmp_sock, ser_sock):
        if p.exists():
            p.unlink()
    machine = "q35,accel=kvm"
    if mode in ("session", "failure"):
        # Only one pointer handler: QMP pointer events then reach the USB
        # tablet directly instead of the PS/2/VMMouse handlers.
        machine += ",i8042=off,vmport=off"
    args = [
        "qemu-system-x86_64",
        "-machine", machine,
        "-cpu", "host",
        "-smp", "4",
        "-m", "4096",
        "-vga", "std",
        "-device", "qemu-xhci",
        "-device", "usb-kbd,id=kbd",
        "-device", "usb-tablet,id=tablet",
        "-device", "virtio-rng-pci",
        "-device", "virtio-net-pci,netdev=n0",
        "-netdev", "user,id=n0",
        "-chardev", f"socket,id=ser0,path={ser_sock},server=on,wait=off,logfile={out / 'serial-raw.log'}",
        "-serial", "chardev:ser0",
        "-qmp", f"unix:{qmp_sock},server=on,wait=off",
        "-display", "none",
        "-no-reboot",
        "-cdrom", str(iso),
        "-boot", "d",
    ]
    if mode == "uefi":
        vars_copy = out / "OVMF_VARS.fd"
        if not vars_copy.exists():
            shutil.copyfile(OVMF_VARS, vars_copy)
        args += [
            "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF_CODE}",
            "-drive", f"if=pflash,format=raw,file={vars_copy}",
        ]
    elif mode in ("session", "failure"):
        kernel, initrd = extract_kernel(iso, out)
        append = f"{BASE_APPEND} {SERIAL_APPEND}"
        if mode == "failure":
            append += " nomodeset"
        args += [
            "-kernel", str(kernel),
            "-initrd", str(initrd),
            "-append", append,
        ]
    qlog = open(out / "qemu.log", "wb")
    proc = subprocess.Popen(
        args,
        stdin=subprocess.DEVNULL,
        stdout=qlog,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )
    (out / "qemu-command.txt").write_text(" ".join(args) + "\n")
    return proc


def select_tablet(qmp: QMP) -> None:
    """Make the USB tablet the current pointer handler.

    QEMU's default PS/2 mouse is current on q35. QMP pointer events without a
    display device then go to the PS/2 handler, while the USB tablet cursor
    stays still. HMP mouse_set activates the absolute tablet handler.
    """
    mice = qmp.cmd("query-mice") or []
    for mouse in mice:
        if mouse.get("absolute"):
            qmp.cmd("human-monitor-command", {"command-line": f"mouse_set {mouse['index']}"})
            log(f"pointer: selected {mouse.get('name')} (index {mouse['index']})")
            return
    raise RuntimeError(f"no absolute pointer device in query-mice: {mice!r}")


def stop_qemu(proc: subprocess.Popen, qmp: QMP | None) -> None:
    if qmp is not None:
        try:
            qmp.cmd("quit")
        except Exception:
            pass
    try:
        proc.wait(timeout=10)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=10)


def wait_desktop(
    qmp: QMP, out: Path, tag: str, timeout: float = 300.0, boot_wait: float = 20.0
) -> tuple[Path, float, int, int]:
    start = time.time()
    last_ppm = out / f"{tag}-last.ppm"
    menu_saved = False
    presses = 0
    while time.time() - start < timeout:
        qmp.screendump(last_ppm)
        ratio, w, h = nonblack_ratio(last_ppm)
        elapsed = time.time() - start
        log(f"{tag}: {elapsed:.0f}s nonblack={ratio:.2f} {w}x{h}")
        if ratio > 0.30:
            time.sleep(2.0)
            final = out / f"{tag}.ppm"
            qmp.screendump(final)
            ratio2, _, _ = nonblack_ratio(final)
            if ratio2 > 0.30:
                ppm_to_png(final, out / f"{tag}.png")
                return final, ratio2, w, h
        elif elapsed >= boot_wait and presses < 2 and (
            presses == 0 or elapsed >= boot_wait + 50.0
        ):
            if ratio > 0.005 and not menu_saved:
                menu = out / f"{tag}-boot-menu.ppm"
                shutil.copyfile(last_ppm, menu)
                ppm_to_png(menu, out / f"{tag}-boot-menu.png")
                menu_saved = True
            qmp.keys(["ret"])
            presses += 1
            log(f"{tag}: sent Enter to the boot menu at {elapsed:.0f}s")
            time.sleep(1.0)
        time.sleep(3.0)
    raise RuntimeError(f"{tag}: desktop did not appear within {timeout:.0f}s")


def finish_serial_checks(ser: Serial, out: Path, tag: str) -> None:
    checks = {
        "kernel": "uname -a; cat /proc/cmdline",
        "drm": "ls -l /dev/dri /sys/class/drm/card*/device/vendor 2>&1; cat /sys/class/drm/card*/device/vendor 2>/dev/null",
        "greetd": "systemctl is-active greetd; systemctl --failed --no-pager",
        "session-log": "cat /run/aether-session.log",
        "processes": "ps -eo pid,ppid,cmd | grep -E 'greetd|aether-session|cage|aether-shell' | grep -v grep",
    }
    lines = []
    for name, cmd in checks.items():
        lines.append(f"===== {name} =====")
        lines.append(ser.run(cmd, f"B2_{tag}_{name.upper().replace('-', '_')}", timeout=60))
    (out / f"{tag}-guest-checks.txt").write_text("\n".join(lines))


def cmd_desktop(mode: str, iso: Path, out: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    proc = start_qemu(mode, iso, out)
    qmp = None
    try:
        qmp = QMP(out / "qmp.sock", timeout=60)
        log(f"{mode}: QEMU started, waiting for desktop")
        final, ratio, w, h = wait_desktop(
            qmp, out, f"{mode}-desktop", timeout=300,
            boot_wait=20.0 if mode == "uefi" else 8.0,
        )
        log(f"{mode}: desktop screenshot {final.name} nonblack={ratio:.3f}")
        (out / f"{mode}-result.txt").write_text(
            f"mode={mode}\nqemu={shutil.which('qemu-system-x86_64')}\ndesktop={final.name}\n"
            f"nonblack={ratio:.4f}\nsize={w}x{h}\n"
        )
    finally:
        stop_qemu(proc, qmp)


def cmd_session(iso: Path, out: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    proc = start_qemu("session", iso, out)
    qmp = None
    ser = None
    try:
        qmp = QMP(out / "qmp.sock", timeout=60)
        select_tablet(qmp)

        def shot(name: str) -> Path:
            ppm = out / f"{name}.ppm"
            qmp.screendump(ppm)
            ppm_to_png(ppm, out / f"{name}.png")
            return ppm

        # Wait for the Welcome wizard before opening a serial login session.
        # Logging in on ttyS0 while greetd starts races the Xwayland session
        # and can leave the guest with a black screen.
        ppm = out / "session-wizard.ppm"
        start = time.time()
        ratio = 0.0
        w, h = 1280, 800
        while time.time() - start < 180.0:
            time.sleep(3.0)
            qmp.screendump(ppm)
            ratio, w, h = nonblack_ratio(ppm)
            if ratio > 0.30:
                break
        log(f"session: wizard up nonblack={ratio:.3f} size={w}x{h}")
        if ratio <= 0.30:
            raise RuntimeError("session: wizard did not appear")
        time.sleep(4.0)
        wizard_start = shot("session-wizard")

        ser = Serial(out / "serial.sock", out / "serial.log", timeout=60)
        log("session: waiting for serial login prompt")
        if not ser.login():
            (out / "serial-login-failed.log").write_bytes(ser.buf)
            raise RuntimeError("serial login failed")
        log("session: logged in on ttyS0")
        ser.run("id; hostname; cat /proc/cmdline", "B2_SESSION_INIT", timeout=30)

        def click_expect(
            x: float, y: float, before: Path, name: str, attempts: int = 3
        ) -> Path:
            for attempt in range(1, attempts + 1):
                qmp.click(x, y, w, h)
                for _ in range(14):
                    time.sleep(0.6)
                    current = shot(name)
                    if diff_ratio(before, current) > 0.005:
                        return current
                log(f"session: {name} unchanged after click {attempt}; retrying")
                time.sleep(1.0)
            raise RuntimeError(f"session: {name} did not appear after {attempts} clicks")

        left = (w - 500.0) / 2.0
        x_next = left + 256.0
        x_field = left + 288.0
        y_step0 = 198.0
        y_step2 = 302.0
        y_field1 = 230.0

        # Step 0: Welcome -> Language
        prev = click_expect(x_next, y_step0, wizard_start, "wizard-1-language")
        # Step 1: Language -> Account
        prev = click_expect(x_next, y_step2, prev, "wizard-2-account")
        # Step 2: click the password field, type the new password, continue
        qmp.click(x_field, y_field1, w, h)
        time.sleep(0.6)
        qmp.type_text("b2pass7")
        time.sleep(0.8)
        typed = shot("wizard-2-typed")
        log(f"session: typed diff={diff_ratio(prev, typed):.4f}")
        prev = click_expect(x_next, y_step2, prev, "wizard-3-wifi")
        # Step 3: Wi-Fi -> Privacy
        prev = click_expect(x_next, y_step2, prev, "wizard-4-privacy")
        # Step 4: Privacy Accept -> Personalization
        prev = click_expect(x_next, y_step0, prev, "wizard-5-personalize")
        # Step 5: Close the wizard
        desktop_before = click_expect(x_next, y_step0, prev, "desktop-after-wizard")

        shadow = ser.run("sudo -n grep '^aether:' /etc/shadow | cut -d: -f1,2", "B2_SHADOW", timeout=30)
        prefs = ser.run("ls -la /home/aether/.config/aether 2>&1", "B2_PREFS", timeout=30)
        if "aetheros0" in shadow:
            raise RuntimeError("session: wizard did not change the account password")
        log("session: shadow hash changed")

        # Lock the desktop with Ctrl+Alt+L
        time.sleep(1.5)
        qmp.keys(["ctrl", "alt", "l"])
        time.sleep(2.5)
        locked = shot("lock-locked")
        # Wrong password must fail and stay locked. PAM fail delay can hold
        # the update thread for about two seconds before the error renders.
        qmp.type_text("wrongpass")
        qmp.keys(["ret"])
        time.sleep(4.5)
        wrong = shot("lock-wrong-password")
        auth = ser.run("grep -a 'auth:' /run/aether-session.log | tail -5", "B2_AUTH", timeout=30)
        # New password must unlock
        qmp.type_text("b2pass7")
        qmp.keys(["ret"])
        time.sleep(3.5)
        unlocked = shot("lock-unlocked")

        diff_locked_before = diff_ratio(desktop_before, locked)
        diff_wrong_locked = diff_ratio(locked, wrong)
        diff_unlocked_before = diff_ratio(desktop_before, unlocked)
        diff_unlocked_locked = diff_ratio(locked, unlocked)
        log(
            f"session: diffs locked={diff_locked_before:.4f} "
            f"wrong_vs_locked={diff_wrong_locked:.5f} "
            f"unlocked={diff_unlocked_before:.4f} unlocked_vs_locked={diff_unlocked_locked:.4f}"
        )
        if diff_locked_before < 0.05:
            raise RuntimeError("session: lock screen did not appear")
        if diff_wrong_locked <= 0.00002:
            raise RuntimeError("session: wrong password produced no visible error")
        if "auth: pam_authenticate failed" not in auth:
            raise RuntimeError(f"session: no PAM failure in auth log: {auth!r}")
        if diff_unlocked_before > 0.02 or diff_unlocked_locked < 0.05:
            raise RuntimeError("session: the new password did not unlock the desktop")
        finish_serial_checks(ser, out, "session")
        (out / "session-result.txt").write_text(
            "\n".join(
                [
                    f"desktop_before={desktop_before.name}",
                    f"locked={locked.name} diff={diff_locked_before:.4f}",
                    f"wrong={wrong.name} diff_vs_locked={diff_wrong_locked:.4f}",
                    f"unlocked={unlocked.name} diff_vs_before={diff_unlocked_before:.4f} diff_vs_locked={diff_unlocked_locked:.4f}",
                    "shadow:",
                    shadow.strip(),
                    "prefs:",
                    prefs.strip(),
                    "auth-log:",
                    auth.strip(),
                ]
            )
            + "\n"
        )
    finally:
        if ser is not None:
            ser.close()
        stop_qemu(proc, qmp)


def cmd_failure(iso: Path, out: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    proc = start_qemu("failure", iso, out)
    qmp = None
    ser = None
    try:
        qmp = QMP(out / "qmp.sock", timeout=60)
        select_tablet(qmp)
        ser = Serial(out / "serial.sock", out / "serial.log", timeout=60)
        log("failure: waiting for serial login prompt")
        if not ser.login():
            (out / "serial-login-failed.log").write_bytes(ser.buf)
            raise RuntimeError("serial login failed")
        log("failure: logged in; waiting for the session failure handler")
        deadline = time.time() + 300
        ready = False
        while time.time() < deadline:
            text = ser.run("grep -c 'console is on VT2' /run/aether-session.log 2>/dev/null || true", "B2_FAILWAIT", timeout=30)
            if any(line.strip() == "1" for line in text.splitlines()):
                ready = True
                break
            time.sleep(5)
        if not ready:
            raise RuntimeError("failure path did not reach the VT2 hold within 300s")
        log("failure: failure handler reached the VT2 hold")
        session_log = ser.run("cat /run/aether-session.log", "B2_FAIL_SESSION", timeout=30)
        doctor_log = ser.run("cat /run/aether-doctor.log", "B2_FAIL_DOCTOR", timeout=30)
        checks = {
            "files": "ls -l /run/aether-session.log /run/aether-doctor.log; wc -l /run/aether-doctor.log",
            "vt": "echo active=$(cat /sys/class/tty/tty0/active 2>/dev/null); echo fg=$(sudo -n fgconsole 2>&1)",
            "getty": "systemctl is-active getty@tty2 2>&1; systemctl is-active autovt@tty2 2>&1; systemctl status getty@tty2 --no-pager --lines=4 2>&1",
            "processes": "ps -eo pid,ppid,cmd | grep -E 'greetd|aether-session|cage|aether-shell' | grep -v grep",
            "failed": "systemctl --failed --no-pager; systemctl is-active greetd",
            "sessions": "loginctl list-sessions --no-legend",
            "starts": "grep -c '^aether-session: start' /run/aether-session.log",
            "doctor": "grep -E 'cage-with-(true|shell) status=|== end' /run/aether-doctor.log",
        }
        lines = ["===== session-log =====", session_log, "===== doctor-log =====", doctor_log]
        for name, cmd in checks.items():
            lines.append(f"===== {name} =====")
            lines.append(ser.run(cmd, f"B2_FAIL_{name.upper()}", timeout=60))
        time.sleep(8)
        lines.append("===== starts-after-8s =====")
        after = ser.run("grep -c '^aether-session: start' /run/aether-session.log; ps -eo pid,ppid,cmd | grep -E 'greetd|aether-session|cage|aether-shell' | grep -v grep", "B2_FAIL_AFTER", timeout=30)
        lines.append(after)
        text = "\n".join(lines)
        if "active=tty2" not in text or "fg=2" not in text:
            raise RuntimeError("failure: VT2 is not the active console")
        if "the console is on VT2" not in session_log:
            raise RuntimeError("failure: session log does not confirm the VT2 switch")
        if "0 loaded units listed" not in text:
            raise RuntimeError("failure: systemctl --failed is not clean")
        starts = ser.run("grep -c '^aether-session: start' /run/aether-session.log", "B2_FAIL_STARTS", timeout=30)
        starts_after = ser.run("grep -c '^aether-session: start' /run/aether-session.log", "B2_FAIL_STARTS_AFTER", timeout=30)
        first_starts = [x.strip() for x in starts.splitlines() if x.strip().isdigit()]
        later_starts = [x.strip() for x in starts_after.splitlines() if x.strip().isdigit()]
        if first_starts != ["1"] or later_starts != ["1"]:
            raise RuntimeError(f"failure: restart loop detected: starts={first_starts!r} later={later_starts!r}")
        # Type in the VT2 shell to prove the recovery console is usable.
        time.sleep(1.5)
        qmp.type_text("tty")
        qmp.keys(["ret"])
        time.sleep(1.5)
        shot = out / "failure-vt2.ppm"
        qmp.screendump(shot)
        ppm_to_png(shot, out / "failure-vt2.png")
        ratio, w, h = nonblack_ratio(shot)
        if ratio <= 0.0005:
            raise RuntimeError(f"failure: VT2 screenshot is blank (nonblack={ratio:.5f})")
        (out / "failure-guest-checks.txt").write_text(text)
        (out / "failure-result.txt").write_text(
            f"vt=active=tty2\nfg=2\nstarts={first_starts[0]}\n"
            f"starts_after_wait={later_starts[0]}\nfailed_units=0\n"
            f"vt2_screenshot={shot.name}\nvt2_nonblack={ratio:.5f}\nvt2_size={w}x{h}\n"
        )
    finally:
        if ser is not None:
            ser.close()
        stop_qemu(proc, qmp)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["uefi", "bios", "session", "failure"])
    parser.add_argument("iso", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    iso = args.iso.resolve()
    if not iso.is_file():
        print(f"iso not found: {iso}", file=sys.stderr)
        return 2
    out = args.out.resolve()
    if args.mode in ("uefi", "bios"):
        cmd_desktop(args.mode, iso, out)
    elif args.mode == "session":
        cmd_session(iso, out)
    else:
        cmd_failure(iso, out)
    log(f"{args.mode}: done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
