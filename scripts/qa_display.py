#!/usr/bin/env python3
"""QEMU/KVM checks for the display gate in aether-session.

Each case boots the ISO kernel directly (QA serial autologin, aether.qa=1) on
QEMU's standard VGA, whose kernel driver is bochs:

  working    no extra arguments: a KMS device exists, the desktop must appear
  nomodeset  `nomodeset`: no GPU driver loads, so there is no KMS device
  blocked    `modprobe.blacklist=bochs`: the GPU's own driver is blocked
  virtio     virtio-vga instead of standard VGA: the virtual-GPU path

For the failure cases the checks are: the session names the cause, no cage
attempt is made, the console moves to VT2 and stays there, greetd does not
restart the session, and no unit failed. Everything is written to OUT/CASE/.

Run as root on the Debian/WSL build host with KVM:
  python3 scripts/qa_display.py ISO OUT [case ...]
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent


def _load(name: str, file: str):
    spec = importlib.util.spec_from_file_location(name, HERE / file)
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


qa_b2 = _load("qa_b2", "qa-b2.py")
qa6 = _load("qa_batch6", "qa_batch6.py")

APPEND = (
    "boot=live components username=aether hostname=aether amdgpu.dcdebugmask=0x10 "
    "i915.enable_psr=0 console=tty0 console=ttyS0,115200 aether.qa=1"
)
CASES = {
    "working": {"extra": "", "vga": ["-vga", "std"], "expect": "desktop"},
    "nomodeset": {"extra": "nomodeset", "vga": ["-vga", "std"], "expect": "fail"},
    "blocked": {"extra": "modprobe.blacklist=bochs", "vga": ["-vga", "std"], "expect": "fail"},
    "virtio": {"extra": "", "vga": ["-vga", "none", "-device", "virtio-vga"], "expect": "desktop"},
}


def start(out: Path, iso: Path, case: dict):
    import subprocess

    for p in (out / "qmp.sock", out / "serial.sock"):
        if p.exists():
            p.unlink()
    # xorriso reads the ISO without a loop device (WSL often has none).
    kernel, initrd = out / "vmlinuz", out / "initrd.img"
    for src, dst in (("/live/vmlinuz", kernel), ("/live/initrd.img", initrd)):
        if dst.exists():
            dst.unlink()
        subprocess.run(["xorriso", "-osirrox", "on", "-indev", str(iso), "-extract", src, str(dst)],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    args = [
        "qemu-system-x86_64",
        "-machine", "q35,accel=kvm,i8042=off,vmport=off",
        "-cpu", "host", "-smp", "4", "-m", "4096",
        *case["vga"],
        "-device", "qemu-xhci", "-device", "usb-kbd,id=kbd", "-device", "usb-tablet,id=tablet",
        "-device", "virtio-rng-pci",
        "-chardev", f"socket,id=ser0,path={out / 'serial.sock'},server=on,wait=off,logfile={out / 'serial-raw.log'}",
        "-serial", "chardev:ser0",
        "-qmp", f"unix:{out / 'qmp.sock'},server=on,wait=off",
        "-display", "none", "-no-reboot",
        "-cdrom", str(iso), "-boot", "d",
        "-kernel", str(kernel), "-initrd", str(initrd),
        "-append", f"{APPEND} {case['extra']}".strip(),
    ]
    (out / "qemu-command.txt").write_text(" ".join(args) + "\n")
    proc = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=(out / "qemu.log").open("wb"),
                            stderr=subprocess.STDOUT, start_new_session=True)
    deadline = time.time() + 20
    while time.time() < deadline and not ((out / "qmp.sock").exists() and (out / "serial.sock").exists()):
        time.sleep(0.2)
    return proc


def run_case(iso: Path, root: Path, name: str) -> dict:
    case = CASES[name]
    out = root / name
    out.mkdir(parents=True, exist_ok=True)
    proc = start(out, iso, case)
    qmp = ser = None
    result: dict = {"case": name, "append_extra": case["extra"], "vga": " ".join(case["vga"])}
    checks: list[str] = []
    try:
        qmp = qa_b2.QMP(out / "qmp.sock", timeout=60)
        ser = qa_b2.Serial(out / "serial.sock", out / "serial.log", timeout=60)
        qa6.wait_serial_autologin(ser)
        run = lambda cmd, tag, t=60: ser.run(cmd, f"QAD_{tag}", timeout=t)  # noqa: E731

        if case["expect"] == "desktop":
            try:
                ppm, w, h = qa6.wait_desktop(qmp, out, f"{name}-desktop", timeout=300)
                result["desktop"] = f"{w}x{h}"
            except RuntimeError as exc:
                # Keep going: the guest logs below say why the desktop is missing.
                result["desktop"] = ""
                result["error"] = str(exc)
            time.sleep(5)
        else:
            deadline = time.time() + 240
            while time.time() < deadline:
                t = run("grep -c 'console is on VT2' /run/aether-session.log 2>/dev/null || true", "WAIT", 30)
                if any(x.strip() == "1" for x in t.splitlines()):
                    break
                time.sleep(4)
            else:
                raise RuntimeError("the failure handler did not reach the VT2 hold within 240 s")

        cmds = {
            "cmdline": "cat /proc/cmdline",
            "dri": "ls -l /dev/dri 2>&1; ls /sys/class/drm 2>&1",
            "session_log": "cat /run/aether-session.log",
            "doctor_tail": "tail -n 40 /run/aether-doctor.log 2>&1",
            "attempts": "grep -c '^aether-session: attempt:' /run/aether-session.log",
            "starts": "grep -c '^aether-session: start' /run/aether-session.log",
            "vt": "cat /sys/class/tty/tty0/active",
            "load": "uptime; nproc",
            "procs": "ps -eo pid,ppid,etimes,pcpu,cmd | grep -E 'greetd|aether-session|cage|aether-shell' | grep -v grep",
            "failed": "systemctl --failed --no-pager --no-legend | wc -l; systemctl is-active greetd getty@tty2",
            "timing": "grep -E '^aether-session: (start|waiting|display devices|no display|the compositor)' /run/aether-session.log | head; "
                      "grep -m1 -n 'console is on VT2' /run/aether-session.log",
        }
        got = {}
        for key, cmd in cmds.items():
            got[key] = run(cmd, key.upper(), 90)
            checks.append(f"===== {key} =====\n{got[key]}")
        if case["expect"] == "fail":
            time.sleep(20)
            got["starts_later"] = run("grep -c '^aether-session: start' /run/aether-session.log", "LATER", 30)
            checks.append(f"===== starts after 20 s more =====\n{got['starts_later']}")
            qmp.type_text("tty")
            qmp.keys(["ret"])
            time.sleep(2)
            qmp.screendump(out / f"{name}-vt2.ppm")
            qa_b2.ppm_to_png(out / f"{name}-vt2.ppm", out / f"{name}-vt2.png")

        def nums(text: str) -> list[str]:
            return [x.strip() for x in text.splitlines() if x.strip().isdigit()]

        result["attempts"] = nums(got["attempts"])[:1]
        result["starts"] = nums(got["starts"])[:1]
        result["vt"] = "tty2" if "tty2" in got["vt"] else ("tty1" if "tty1" in got["vt"] else got["vt"][-40:])
        result["failed_units"] = nums(got["failed"])[:1]
        reason = [l for l in got["session_log"].splitlines() if "no display device" in l or "could not open the display" in l]
        result["reason"] = reason[0] if reason else ""
        ok = True
        if case["expect"] == "desktop":
            ok &= bool(result.get("desktop"))
            ok &= result["attempts"] != ["0"] and "display devices: card" in got["session_log"]
            ok &= "problem:" not in got["session_log"]
        else:
            ok &= result["attempts"] == ["0"]
            ok &= result["vt"] == "tty2"
            ok &= result["starts"] == ["1"] and nums(got["starts_later"])[:1] == ["1"]
            ok &= bool(result["reason"])
            ok &= "renderer matrix and cage tests skipped" in got["doctor_tail"]
        ok &= result["failed_units"] == ["0"]
        result["pass"] = bool(ok)
    except Exception as exc:  # keep the evidence of a failed run
        result["pass"] = False
        result["error"] = str(exc)
    finally:
        (out / f"{name}-guest-checks.txt").write_text("\n".join(checks))
        (out / f"{name}-result.json").write_text(json.dumps(result, indent=2) + "\n")
        if ser is not None:
            ser.close()
        qa_b2.stop_qemu(proc, qmp)
    qa_b2.log(f"{name}: {'PASS' if result['pass'] else 'FAIL'} {json.dumps(result)}")
    return result


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("iso", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("cases", nargs="*", default=list(CASES))
    a = ap.parse_args()
    results = [run_case(a.iso.resolve(), a.out.resolve(), c) for c in a.cases]
    (a.out / "summary.json").write_text(json.dumps(results, indent=2) + "\n")
    return 0 if all(r["pass"] for r in results) else 1


if __name__ == "__main__":
    sys.exit(main())
