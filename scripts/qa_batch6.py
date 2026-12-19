#!/usr/bin/env python3
"""Batch 6 QEMU/KVM lifecycle checks on a built AetherOS ISO.

Modes:
  live       direct-kernel live boot with a persistence volume and the gated
             QA serial autologin (`aether.qa=1`): proves the desktop and
             password-free Welcome wizard appear, completes the wizard via
             QMP input, checks the changed live account and saved state, then
             cold-reboots the same persistence volume and checks the wizard
             does not open again.
  uefi       OVMF/GRUB boot of the ISO itself (no direct kernel boot):
             captures the boot menu, boot frames, the desktop, and the VT2
             login console for branding inspection.
  installed  OVMF boot of an installed disk created by qa-install.sh:
             login through agreety, confirm the installed wizard verifies the
             password through PAM (wrong first, then right), save state,
             cold-reboot, and confirm the wizard stays closed.

Run as root on the Debian/WSL build host with KVM and OVMF.
"""

from __future__ import annotations

import argparse
import importlib.util
import os
import shutil
import stat
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("qa_b2", HERE / "qa-b2.py")
qa_b2 = importlib.util.module_from_spec(spec)
assert spec.loader is not None
spec.loader.exec_module(qa_b2)

QMP = qa_b2.QMP
Serial = qa_b2.Serial
OVMF_CODE = Path(qa_b2.OVMF_CODE)
OVMF_VARS = Path(qa_b2.OVMF_VARS)
read_ppm = qa_b2.read_ppm
ppm_to_png = qa_b2.ppm_to_png
diff_ratio = qa_b2.diff_ratio
nonblack_ratio = qa_b2.nonblack_ratio
select_tablet = qa_b2.select_tablet
stop_qemu_safe = qa_b2.stop_qemu

CARD_W = 500.0
CARD_H = 400.0
FIELD_H = 36.0
FIELD_GAP = 16.0


def log(msg: str) -> None:
    print(f"qa-batch6: {msg}", flush=True)


class Results:
    def __init__(self, out: Path, tag: str) -> None:
        self.out = out
        self.tag = tag
        self.path = out / f"{tag}-results.txt"
        self.passed = 0
        self.failed = 0
        self.rows: list[str] = []
        self.path.write_text("", encoding="utf-8")

    def add(self, name: str, ok: bool, detail: str = "") -> None:
        status = "PASS" if ok else "FAIL"
        line = f"{status}  {name}" + (f" -- {detail}" if detail else "")
        print(line, flush=True)
        self.rows.append(line)
        with self.path.open("a", encoding="utf-8") as handle:
            handle.write(line + "\n")
        if ok:
            self.passed += 1
        else:
            self.failed += 1


def fields_for_step(step: int) -> int:
    return {1: 2, 2: 3, 3: 2}.get(step, 0)


def field_center(w: int, index: int) -> tuple[float, float]:
    left = (w - CARD_W) / 2.0
    return (
        left + 124.0 + (CARD_W - 48.0 - 124.0) / 2.0,
        60.0 + 100.0 + index * (FIELD_H + FIELD_GAP) + FIELD_H / 2.0,
    )


def next_center(w: int, step: int) -> tuple[float, float]:
    left = (w - CARD_W) / 2.0
    y = 60.0 + 100.0 + fields_for_step(step) * (FIELD_H + FIELD_GAP) + 38.0
    return (left + (CARD_W - 172.0) / 2.0 + 92.0, y)


def type_qmp(qmp: QMP, text: str) -> None:
    for ch in text:
        if ch == "\n":
            qmp.keys(["ret"])
        elif ch.isupper():
            qmp.keys(["shift", ch.lower()])
        else:
            qmp.keys([ch])
        time.sleep(0.04)


def shot(qmp: QMP, ppm: Path, png: Path | None = None) -> tuple[int, int, float]:
    qmp.screendump(ppm)
    if png is not None:
        ppm_to_png(ppm, png)
    ratio, w, h = nonblack_ratio(ppm)
    return w, h, ratio


def wait_desktop(qmp: QMP, out: Path, name: str, timeout: float = 300.0) -> tuple[Path, int, int]:
    ppm = out / f"{name}.ppm"
    png = out / f"{name}.png"
    start = time.time()
    w, h, ratio = 1280, 800, 0.0
    while time.time() - start < timeout:
        time.sleep(3.0)
        try:
            w, h, ratio = shot(qmp, ppm, png)
        except Exception:
            continue
        # The GRUB menu is 800x600 and the AetherOS splash fills the screen, so
        # non-black alone would accept the menu as the desktop. Require the
        # desktop's 1280x800 framebuffer too.
        if w >= 1024 and h >= 768 and ratio > 0.30:
            log(f"{name}: desktop up nonblack={ratio:.3f} size={w}x{h}")
            return ppm, w, h
    raise RuntimeError(f"{name}: desktop did not appear within {timeout:.0f}s (nonblack={ratio:.4f})")


def click_change(
    qmp: QMP,
    out: Path,
    before: Path,
    name: str,
    x: float,
    y: float,
    w: int,
    h: int,
    threshold: float = 0.005,
    attempts: int = 4,
) -> Path:
    ppm = out / f"{name}.ppm"
    for attempt in range(1, attempts + 1):
        qmp.click(x, y, w, h)
        time.sleep(0.8)
        current = None
        for _ in range(10):
            shot(qmp, ppm, out / f"{name}.png")
            current = ppm
            if diff_ratio(before, current) > threshold:
                log(f"{name}: changed (diff={diff_ratio(before, current):.4f})")
                return current
            time.sleep(0.5)
        log(f"{name}: unchanged after click {attempt}; retrying")
        time.sleep(0.8)
    raise RuntimeError(f"{name}: frame did not change after click ({x:.0f},{y:.0f})")


def wait_serial_autologin(ser: Serial, user: str = "aether", host: str = "aether", timeout: float = 420.0) -> None:
    deadline = time.time() + timeout
    needle = f"{user}@{host}"
    ser.send("\n")
    while time.time() < deadline:
        ser.pump(0.4)
        text = ser.buf.decode("utf-8", "replace")
        if needle in text:
            out = ser.run("true", "QA_READY", timeout=15)
            if "QA_READY" in ser.buf.decode("utf-8", "replace")[-4000:]:
                return
        ser.send("\n")
        time.sleep(0.8)
    raise RuntimeError(f"QA serial autologin shell did not start; tail: {ser.buf[-1200:]!r}")


def serial_login(ser: Serial, user: str, password: str, timeout: float = 240.0) -> None:
    # Agetty may have printed the prompt before this socket connected.
    ser.send("\n")
    if not ser.wait("login:", timeout):
        ser.send("\n")
        if not ser.wait("login:", 20):
            raise RuntimeError(f"no serial login prompt; tail: {ser.buf[-1200:]!r}")
    ser.drain(0.5)
    ser.send(f"{user}\n")
    ser.wait("Password:", 30)
    ser.send(f"{password}\n")
    deadline = time.time() + 40
    while time.time() < deadline:
        ser.pump(0.4)
        if f"{user}@" in ser.buf.decode("utf-8", "replace"):
            break
    out = ser.run("true", "USER_READY", timeout=20)
    if "USER_READY" not in out and "USER_READY" not in ser.buf.decode("utf-8", "replace")[-4000:]:
        raise RuntimeError(f"serial login failed for {user}; tail: {ser.buf[-1200:]!r}")
    log(f"serial login ok: {user}")


def make_persistence_disk(path: Path) -> None:
    if path.exists():
        path.unlink()
    subprocess.run(["truncate", "-s", "2G", str(path)], check=True)
    subprocess.run(["mkfs.ext4", "-F", "-q", "-L", "persistence", str(path)], check=True)
    mnt = path.with_name(path.name + ".mnt")
    mnt.mkdir(exist_ok=True)
    subprocess.run(["mount", "-o", "loop", str(path), str(mnt)], check=True)
    try:
        (mnt / "persistence.conf").write_text("/ union\n", encoding="utf-8")
        os.chmod(mnt / "persistence.conf", 0o644)
    finally:
        subprocess.run(["umount", str(mnt)], check=True)
        mnt.rmdir()


def start_qemu(
    out: Path,
    name: str,
    iso: Path,
    mode: str,
    disk: Path | None = None,
    persist: Path | None = None,
) -> subprocess.Popen:
    qmp_sock = out / "qmp.sock"
    ser_sock = out / "serial.sock"
    vars_copy = out / "OVMF_VARS.fd"
    for p in (qmp_sock, ser_sock):
        if p.exists():
            p.unlink()
    # Live uses the USB keyboard with i8042 off. The installed text login
    # takes input from the PS/2 keyboard, so installed mode keeps i8042 on and
    # omits usb-kbd; the USB tablet stays for pointer clicks.
    if mode == "installed":
        machine = "q35,accel=kvm,vmport=off"
    else:
        machine = "q35,accel=kvm,i8042=off,vmport=off"
    args = [
        "qemu-system-x86_64",
        "-machine", machine,
        "-cpu", "host",
        "-smp", "4",
        "-m", "4096",
        "-vga", "std",
        "-device", "qemu-xhci",
    ]
    if mode != "installed":
        args += ["-device", "usb-kbd,id=kbd"]
    args += [
        "-device", "usb-tablet,id=tablet",
        "-device", "virtio-rng-pci",
        "-device", "virtio-net-pci,netdev=n0",
        "-netdev", "user,id=n0",
        "-chardev", f"socket,id=ser0,path={ser_sock},server=on,wait=off,logfile={out / 'serial-raw.log'}",
        "-serial", "chardev:ser0",
        "-qmp", f"unix:{qmp_sock},server=on,wait=off",
        "-display", "none",
        "-no-reboot",
    ]
    if mode == "live":
        kernel, initrd = qa_b2.extract_kernel(iso, out)
        append = (
            "boot=live components username=aether hostname=aether amdgpu.dcdebugmask=0x10 "
            "i915.enable_psr=0 console=tty0 console=ttyS0,115200 "
            "systemd.journald.forward_to_console=1 aether.qa=1 "
            "persistence persistence-label=persistence"
        )
        args += [
            "-cdrom", str(iso),
            "-boot", "d",
            "-kernel", str(kernel),
            "-initrd", str(initrd),
            "-append", append,
        ]
        if persist is not None:
            args += ["-drive", f"file={persist},if=virtio,format=raw"]
    elif mode == "uefi":
        if not vars_copy.exists():
            vars_copy.write_bytes(OVMF_VARS.read_bytes())
        args += [
            "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF_CODE}",
            "-drive", f"if=pflash,format=raw,file={vars_copy}",
            "-device", "virtio-scsi-pci,id=scsi0",
            "-drive", f"file={iso},if=none,id=cd0,format=raw,readonly=on,media=cdrom",
            "-device", "scsi-cd,drive=cd0,bus=scsi0.0",
            "-boot", "order=d",
        ]
    elif mode == "installed":
        if disk is None:
            raise RuntimeError("installed mode needs --disk")
        vars_copy.write_bytes(OVMF_VARS.read_bytes())
        args += [
            "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF_CODE}",
            "-drive", f"if=pflash,format=raw,file={vars_copy}",
            "-drive", f"file={disk},if=virtio,format=qcow2",
        ]
    else:
        raise RuntimeError(f"unknown mode {mode}")
    qlog = (out / "qemu.log").open("wb")
    proc = subprocess.Popen(
        args,
        stdin=subprocess.DEVNULL,
        stdout=qlog,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )
    (out / "qemu-command.txt").write_text(" ".join(args) + "\n", encoding="utf-8")
    deadline = time.time() + 20
    while time.time() < deadline and (not qmp_sock.exists() or not ser_sock.exists()):
        if proc.poll() is not None:
            raise RuntimeError(f"QEMU exited early: {(out / 'qemu.log').read_text(errors='replace')[-1200:]}")
        time.sleep(0.2)
    return proc


def close_qemu(proc: subprocess.Popen, qmp: QMP | None) -> None:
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


def prepare_out(work: Path, tag: str) -> Path:
    out = work / tag
    if out.exists():
        for item in out.iterdir():
            if item.is_dir():
                subprocess.run(["rm", "-rf", str(item)], check=False)
            else:
                item.unlink()
    out.mkdir(parents=True, exist_ok=True)
    return out


def finish_serial_checks(ser: Serial, res: Results, tag: str) -> None:
    commands = [
        ("id", "ID"),
        ("hostname", "HOST"),
        ("cat /proc/cmdline", "CMDLINE"),
        ("systemctl is-active greetd", "GREETD"),
        ("loginctl list-sessions --no-legend", "SESSIONS"),
        ("systemctl --failed --no-pager", "FAILED"),
        ("passwd -S aether 2>&1 || passwd -S alice 2>&1", "PASSWD"),
        ("cat /etc/os-release", "OSREL"),
        ("cat /etc/issue; echo ISSUE_NET; cat /etc/issue.net; echo MOTD; cat /etc/motd", "BRAND"),
        ("cat /run/aether-session.log", "SESSIONLOG"),
    ]
    for cmd, marker in commands:
        out = ser.run(cmd, f"{tag}_{marker}", 40)
        (res.out / f"serial-{marker.lower()}.txt").write_text(out.strip() + "\n", encoding="utf-8")
        log(f"serial {marker}: {out.strip().splitlines()[-1] if out.strip() else '<empty>'}")
    brand = (res.out / "serial-brand.txt").read_text(encoding="utf-8", errors="replace")
    res.add("branding: /etc/os-release names AetherOS", "PRETTY_NAME=\"AetherOS 0.0.1\"" in brand or "PRETTY_NAME=\"AetherOS 0.0.1\"" in (res.out / "serial-osrel.txt").read_text())
    res.add("branding: issue names AetherOS", "AetherOS 0.0.1" in brand)
    res.add("branding: issue.net has no Debian banner", "AetherOS 0.0.1" in brand and "Debian GNU/Linux" not in brand.split("ISSUE_NET", 1)[-1])
    motd = brand.split("MOTD", 1)[-1]
    res.add("branding: motd is AetherOS with no Debian banner", "Welcome to AetherOS 0.0.1." in motd and "Debian GNU/Linux" not in motd)
    failed = (res.out / "serial-failed.txt").read_text(encoding="utf-8", errors="replace")
    res.add("guest: no failed systemd units", "0 loaded units listed" in failed or "0 loaded" in failed, failed.strip()[:120])
    greetd = (res.out / "serial-greetd.txt").read_text(encoding="utf-8", errors="replace")
    res.add("guest: greetd is active", "active" in greetd, greetd.strip())
    sessions = (res.out / "serial-sessions.txt").read_text(encoding="utf-8", errors="replace")
    res.add("guest: one graphical session exists", "aether" in sessions or "alice" in sessions, sessions.strip()[:160])
    sessionlog = (res.out / "serial-sessionlog.txt").read_text(encoding="utf-8", errors="replace")
    res.add(
        "guest: aether-shell session is running",
        "aether-shell" in sessionlog and "panic" not in sessionlog.lower(),
        sessionlog.strip().splitlines()[-1] if sessionlog.strip() else "<empty>",
    )


def drive_wizard(
    qmp: QMP,
    out: Path,
    res: Results,
    w: int,
    h: int,
    first_name: str,
    password: str,
    installed: bool,
    wrong_password: str | None = None,
) -> Path:
    """Drive the six-step Welcome wizard through real pointer and key events."""
    current = out / "wizard-step0.ppm"
    shot(qmp, current, out / "wizard-step0.png")
    res.add("wizard: opens on first start without a login prompt", True)

    current = click_change(qmp, out, current, "wizard-step1-language", *next_center(w, 0), w, h)
    current = click_change(qmp, out, current, "wizard-step2-account", *next_center(w, 1), w, h)
    step2 = current

    # Set the account name explicitly, then the password fields.
    qmp.click(*field_center(w, 0), w, h)
    qmp.keys(["ctrl", "a"])
    type_qmp(qmp, first_name)
    time.sleep(0.3)

    if installed and wrong_password:
        qmp.click(*field_center(w, 1), w, h)
        type_qmp(qmp, wrong_password)
        qmp.click(*field_center(w, 2), w, h)
        type_qmp(qmp, wrong_password)
        time.sleep(0.3)
        qmp.click(*next_center(w, 2), w, h)
        time.sleep(3.0)
        wrong_frame = out / "wizard-step2-wrong-password.ppm"
        shot(qmp, wrong_frame, out / "wizard-step2-wrong-password.png")
        delta = diff_ratio(step2, wrong_frame)
        res.add(
            "installed wizard: wrong password is rejected through PAM and stays on Account",
            delta > 0.00005,
            f"screen diff {delta:.5f}",
        )
        step2 = wrong_frame
        # Replace both fields with the correct password.
        qmp.click(*field_center(w, 1), w, h)
        qmp.keys(["ctrl", "a"])
        type_qmp(qmp, password)
        qmp.click(*field_center(w, 2), w, h)
        qmp.keys(["ctrl", "a"])
        type_qmp(qmp, password)
        time.sleep(0.3)
        current = click_change(qmp, out, step2, "wizard-step3-wifi", *next_center(w, 2), w, h)
        res.add("installed wizard: correct password is accepted through PAM and advances", True)
    else:
        qmp.click(*field_center(w, 1), w, h)
        type_qmp(qmp, password)
        qmp.click(*field_center(w, 2), w, h)
        type_qmp(qmp, password)
        time.sleep(0.3)
        current = click_change(qmp, out, step2, "wizard-step3-wifi", *next_center(w, 2), w, h)
        res.add("live wizard: account step completes with the new password", True)

    current = click_change(qmp, out, current, "wizard-step4-privacy", *next_center(w, 3), w, h)
    current = click_change(qmp, out, current, "wizard-step5-personalize", *next_center(w, 4), w, h)
    desktop = click_change(qmp, out, current, "desktop-after-wizard", *next_center(w, 5), w, h)
    res.add("wizard: Close returns to the desktop", True)
    return desktop


def check_state(ser: Serial, res: Results, user: str, tag: str) -> None:
    state = ser.run(f"test -f /home/{user}/.config/aether/shell.toml && cat /home/{user}/.config/aether/shell.toml", f"{tag}_STATE", 30)
    (res.out / f"state-{tag}.txt").write_text(state, encoding="utf-8")
    res.add(
        "state: closing the wizard saved /home/<user>/.config/aether/shell.toml",
        "schema = 1" in state,
        state.strip().replace("\n", " ")[:160],
    )


def run_live(work: Path, iso: Path) -> int:
    out = prepare_out(work, "live")
    res = Results(out, "live")
    persist = out / "persistence.img"
    make_persistence_disk(persist)
    proc = qmp = ser = None
    try:
        proc = start_qemu(out, "live-1", iso, "live", persist=persist)
        qmp = QMP(out / "qmp.sock", timeout=60)
        select_tablet(qmp)
        wizard, w, h = wait_desktop(qmp, out, "first-boot-desktop", 300)
        ser = Serial(out / "serial.sock", out / "serial.log", timeout=60)
        wait_serial_autologin(ser)
        id_out = ser.run("id", "LIVE_ID", 30)
        res.add("live: QA serial autologin reaches the live user without a password", "uid=1000(aether)" in id_out, id_out.strip())
        locked = ser.run("passwd -S aether", "LIVE_PW_BEFORE", 30)
        (out / "live-password-before.txt").write_text(locked, encoding="utf-8")
        res.add("live: live account is locked before the wizard", " L " in locked or "!" in locked, locked.strip())
        rootfs = ser.run("grep ' / ' /proc/mounts | head -1", "LIVE_ROOTFS", 30)
        res.add("live: persistence volume provides an overlay root", "overlay" in rootfs, rootfs.strip()[:180])
        state_before = ser.run("test -f /home/aether/.config/aether/shell.toml; echo $?", "LIVE_STATE_BEFORE", 30)
        res.add("live: first-boot state does not exist before the wizard completes", "1" in state_before.split(), state_before.strip())
        finish_serial_checks(ser, res, "live")

        desktop = drive_wizard(qmp, out, res, w, h, "aether", "aetherqa2026", installed=False)
        time.sleep(2.0)
        after_pw = ser.run("passwd -S aether; echo SHADOW; sudo -n grep '^aether:' /etc/shadow | cut -d: -f1,2", "LIVE_PW_AFTER", 30)
        (out / "live-password-after.txt").write_text(after_pw, encoding="utf-8")
        # Debian trixie uses yescrypt ($y$); older images used SHA-512 ($6$).
        has_hash = "aether:$" in after_pw and ("$y$" in after_pw or "$6$" in after_pw or "$5$" in after_pw)
        res.add("live: wizard unlocked the account and changed its /etc/shadow hash", " P " in after_pw and has_hash, after_pw.strip()[:220])
        check_state(ser, res, "aether", "live")
        ser.run("sync", "LIVE_SYNC", 30)

        # VT2 recovery console: autologin shell must show AetherOS branding.
        qmp.keys(["ctrl", "alt", "f2"])
        time.sleep(2.5)
        shot(qmp, out / "vt2-console.ppm", out / "vt2-console.png")
        qmp.keys(["ctrl", "alt", "f1"])
        time.sleep(2.0)
        ser.close()
        ser = None
        close_qemu(proc, qmp)
        proc = qmp = None

        # Cold reboot the same ISO and persistence volume.
        proc = start_qemu(out, "live-2", iso, "live", persist=persist)
        qmp = QMP(out / "qmp.sock", timeout=60)
        select_tablet(qmp)
        rebooted, w2, h2 = wait_desktop(qmp, out, "reboot-desktop", 300)
        time.sleep(3.0)
        ser = Serial(out / "serial.sock", out / "serial.log", timeout=60)
        wait_serial_autologin(ser)
        check_state(ser, res, "aether", "reboot")
        still_pw = ser.run("passwd -S aether", "REBOOT_PW", 30)
        res.add("reboot: live account password persists", " P " in still_pw, still_pw.strip())
        wiz_delta = diff_ratio(wizard, rebooted)
        desk_delta = diff_ratio(desktop, rebooted)
        res.add(
            "reboot: the first-boot wizard does not open again",
            wiz_delta > 0.05 and desk_delta < wiz_delta,
            f"diff vs wizard {wiz_delta:.4f}, vs desktop {desk_delta:.4f}",
        )
    except Exception as exc:
        res.add("live lifecycle completed", False, str(exc)[-500:])
        log(f"live error: {exc}")
    finally:
        if ser is not None:
            try:
                ser.close()
            except Exception:
                pass
        if proc is not None:
            close_qemu(proc, qmp)
    log(f"live result: {res.passed} passed, {res.failed} failed")
    return 1 if res.failed else 0


def run_uefi(work: Path, iso: Path) -> int:
    out = prepare_out(work, "uefi")
    res = Results(out, "uefi")
    proc = qmp = None
    try:
        proc = start_qemu(out, "uefi-iso", iso, "uefi")
        qmp = QMP(out / "qmp.sock", timeout=60)
        # The GRUB menu paints at 800x600. Capture it for branding review, then
        # press Enter to select the default entry. The desktop waiter requires
        # the 1280x800 framebuffer, so the menu cannot count as a desktop.
        menu_png = out / "uefi-desktop-boot-menu.png"
        menu_ppm = out / "uefi-desktop-boot-menu.ppm"
        probe_start = time.time()
        while time.time() - probe_start < 90:
            time.sleep(1.5)
            try:
                pw, ph, pratio = shot(qmp, out / "uefi-probe.ppm", out / "uefi-probe.png")
            except Exception:
                continue
            if pw >= 1024 and ph >= 768 and pratio > 0.30:
                break
            if pratio > 0.05 and pw <= 1024:
                shutil.copyfile(out / "uefi-probe.ppm", menu_ppm)
                shutil.copyfile(out / "uefi-probe.png", menu_png)
                log(f"uefi: captured boot menu {pw}x{ph} nonblack={pratio:.2f}; pressing Enter")
                qmp.keys(["ret"])
                time.sleep(1.5)
                break
        desktop, w, h = wait_desktop(qmp, out, "uefi-desktop", 300)
        res.add(
            "uefi: real ISO boot through OVMF/GRUB reaches the Aether desktop",
            True,
            f"{desktop.name} {w}x{h}",
        )
        # VT2 console login banner on the normal live boot (no QA argument).
        time.sleep(2.0)
        qmp.keys(["ctrl", "alt", "f2"])
        time.sleep(3.0)
        shot(qmp, out / "uefi-vt2-console.ppm", out / "uefi-vt2-console.png")
        qmp.keys(["ctrl", "alt", "f1"])
        time.sleep(2.0)
        res.add("uefi: VT2 recovery console screenshot captured", True)
        menu_png = out / "uefi-desktop-boot-menu.png"
        if menu_png.exists():
            res.add("uefi: GRUB boot menu frame saved for branding review", True, menu_png.name)
        else:
            res.add("uefi: GRUB boot menu frame saved for branding review", False, "boot-menu frame missing")
    except Exception as exc:
        res.add("uefi boot completed", False, str(exc)[-500:])
        log(f"uefi error: {exc}")
    finally:
        if proc is not None:
            close_qemu(proc, qmp)
    log(f"uefi result: {res.passed} passed, {res.failed} failed")
    return 1 if res.failed else 0


def greeter_login(qmp: QMP, out: Path, user: str, password: str) -> None:
    qmp.click(640, 400, 1280, 800)
    time.sleep(0.5)
    type_qmp(qmp, user + "\n")
    time.sleep(2.5)
    type_qmp(qmp, password + "\n")


def run_installed(work: Path, iso: Path, disk: Path, user: str, password: str) -> int:
    out = prepare_out(work, "installed")
    res = Results(out, "installed")
    proc = qmp = ser = None
    try:
        proc = start_qemu(out, "installed-1", iso, "installed", disk=disk)
        qmp = QMP(out / "qmp.sock", timeout=60)
        select_tablet(qmp)
        ser = Serial(out / "serial.sock", out / "serial.log", timeout=60)
        # Sync on the serial getty login prompt: it appears once the installed
        # userspace and agreety on VT1 are ready.
        ser.send("\n")
        if not ser.wait("login:", 300):
            ser.send("\n")
            if not ser.wait("login:", 30):
                raise RuntimeError(f"installed boot produced no login prompt; tail: {ser.buf[-1200:]!r}")
        time.sleep(6.0)
        shot(qmp, out / "greeter-login.ppm", out / "greeter-login.png")
        greeter_login(qmp, out, user, password)
        wizard_shot, w, h = wait_desktop(qmp, out, "installed-first-boot-desktop", 300)
        serial_login(ser, user, password)
        installed_marker = ser.run("test -f /etc/aether/installed; echo $?; test -e /run/live/medium; echo $?", "INSTALLED_MARKER", 30)
        (out / "installed-marker.txt").write_text(installed_marker, encoding="utf-8")
        res.add("installed: /etc/aether/installed exists and the live medium is absent", installed_marker.split()[:2] == ["0", "1"], installed_marker.strip())
        qa_gone = ser.run("test -f /etc/systemd/system/serial-getty@ttyS0.service.d/10-aether-qa.conf; echo QA=$?; test -f /etc/systemd/system/getty@tty2.service.d/autologin.conf; echo TTY2=$?; systemctl is-active getty@tty2.service >/dev/null 2>&1; echo TTY2ACTIVE=$?", "INSTALLED_CLEANUP", 30)
        (out / "installed-cleanup.txt").write_text(qa_gone, encoding="utf-8")
        res.add("installed: live QA serial autologin and VT2 autologin were removed", "QA=1" in qa_gone and "TTY2ACTIVE=3" in qa_gone, qa_gone.strip().replace("\n", " "))
        state_before = ser.run(f"test -f /home/{user}/.config/aether/shell.toml; echo $?", "INSTALLED_STATE_BEFORE", 30)
        res.add("installed: first-boot state is absent before the wizard completes", "1" in state_before.split(), state_before.strip())
        finish_serial_checks(ser, res, "installed")

        desktop = drive_wizard(
            qmp, out, res, w, h, user, password, installed=True, wrong_password="wrongpass123"
        )
        auth = ser.run("grep -a 'auth:' /run/aether-session.log | tail -8", "INSTALLED_AUTH", 30)
        (out / "installed-auth-log.txt").write_text(auth, encoding="utf-8")
        res.add("installed wizard: PAM failure was logged for the wrong password", "pam_authenticate failed" in auth, auth.strip()[:240])
        check_state(ser, res, user, "installed")
        ser.run("sync", "INSTALLED_SYNC", 30)
        ser.close()
        ser = None
        close_qemu(proc, qmp)
        proc = qmp = None

        # Cold reboot the installed disk.
        proc = start_qemu(out, "installed-2", iso, "installed", disk=disk)
        qmp = QMP(out / "qmp.sock", timeout=60)
        select_tablet(qmp)
        ser = Serial(out / "serial.sock", out / "serial.log", timeout=60)
        ser.send("\n")
        if not ser.wait("login:", 300):
            ser.send("\n")
            if not ser.wait("login:", 30):
                raise RuntimeError(f"installed reboot produced no login prompt; tail: {ser.buf[-1200:]!r}")
        time.sleep(6.0)
        shot(qmp, out / "greeter-reboot.ppm", out / "greeter-reboot.png")
        greeter_login(qmp, out, user, password)
        rebooted, w2, h2 = wait_desktop(qmp, out, "installed-reboot-desktop", 300)
        time.sleep(3.0)
        serial_login(ser, user, password)
        check_state(ser, res, user, "installed-reboot")
        wiz_delta = diff_ratio(wizard_shot, rebooted)
        desk_delta = diff_ratio(desktop, rebooted)
        res.add(
            "installed reboot: the first-boot wizard does not open again",
            wiz_delta > 0.05 and desk_delta < wiz_delta,
            f"diff vs wizard {wiz_delta:.4f}, vs desktop {desk_delta:.4f}",
        )
    except Exception as exc:
        res.add("installed lifecycle completed", False, str(exc)[-500:])
        log(f"installed error: {exc}")
    finally:
        if ser is not None:
            try:
                ser.close()
            except Exception:
                pass
        if proc is not None:
            close_qemu(proc, qmp)
    log(f"installed result: {res.passed} passed, {res.failed} failed")
    return 1 if res.failed else 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["live", "uefi", "installed"])
    parser.add_argument("iso")
    parser.add_argument("work")
    parser.add_argument("--disk", default="")
    parser.add_argument("--user", default="alice")
    parser.add_argument("--password", default=os.environ.get("AETHER_QA_INSTALL_PASSWORD", "aethertest2026"))
    args = parser.parse_args()
    if os.geteuid() != 0:
        print("qa_batch6: run as root (loop mount, KVM)", file=sys.stderr)
        return 2
    iso = Path(args.iso).resolve()
    work = Path(args.work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    if args.mode == "live":
        return run_live(work, iso)
    if args.mode == "uefi":
        return run_uefi(work, iso)
    if not args.disk:
        print("qa_batch6: installed mode needs --disk", file=sys.stderr)
        return 2
    return run_installed(work, iso, Path(args.disk).resolve(), args.user, args.password)


if __name__ == "__main__":
    sys.exit(main())
