#!/usr/bin/env python3
"""QEMU/KVM performance driver for Batch B10 (Linux/WSL, root, KVM).

Two modes:

  profile  Boot the live ISO with a direct kernel boot (4 vCPU, 4 GB or 8 GB
           RAM profile), time cold boot to the painted desktop, log in on the
           serial console, capture systemd-analyze and session facts, attach
           bench/ as a read-only ISO, run bench-idle.sh and record diskstats
           deltas across the idle window and first-party command launch times.

  login    Boot an installed disk under OVMF, log in through the agreety
           greeter on VT1 with QMP sendkeys and time password submit to the
           first desktop-looking screendump.

This measures QEMU/KVM with virtio-vga, not physical hardware. The exact
arguments are written to argv.txt in the output directory.
"""

import argparse
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import qa_install_driver as qa  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

LIVE_APPEND = (
    "boot=live components username=aether hostname=aether "
    "console=tty0 console=ttyS0,115200 systemd.journald.forward_to_console=1 "
    "amdgpu.dcdebugmask=0x10 i915.enable_psr=0"
)


def log(message):
    print(message, flush=True)


def save(out_dir, name, text):
    path = os.path.join(out_dir, name)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(text)
        if not text.endswith("\n"):
            handle.write("\n")
    return path


def send_paced(vm, text, chunk=16, delay=0.02):
    """Send slowly enough that the 16550 UART does not drop characters on a
    long command line. An unpaced 400-character line arrived with a dropped
    character once (aether-connect became aethher-connect)."""
    for index in range(0, len(text), chunk):
        vm.sock.sendall(text[index:index + chunk].encode("utf-8"))
        time.sleep(delay)


def capture(vm, command, label, timeout=120):
    """Run command on the serial shell and return (exit code, output body)."""
    tag = "QA" + re.sub(r"[^A-Za-z0-9]", "", label).upper()
    start_marker = tag + "_START"
    end_marker = tag + "_END"
    before = len(vm.buf)
    send_paced(
        vm,
        "printf '\\n%s\\n'; %s; printf '\\n%s_%%s\\n' \"$?\"\n"
        % (start_marker, command, end_marker),
    )
    rx = re.compile(re.escape(end_marker) + r"_(\d+)")
    deadline = time.time() + timeout
    while time.time() < deadline:
        vm.read_once()
        window = vm.buf[before:]
        match = rx.search(window)
        if match:
            segment = window[: match.end()]
            idx = segment.rfind(start_marker)
            if idx < 0:
                raise qa.VMError("start marker missing for " + label)
            body_start = idx + len(start_marker)
            body_end = segment.find(end_marker, body_start)
            body = segment[body_start:body_end].strip("\n")
            return int(match.group(1)), body
        time.sleep(0.1)
    raise qa.VMError("timeout running %r; tail: %s" % (command, vm.buf[-900:]))


def build_bench_iso(dst):
    proc = subprocess.run(
        [
            "xorriso", "-as", "mkisofs", "-R", "-J",
            "-V", "AETHERBENCH", "-o", dst, os.path.join(ROOT, "bench"),
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    if proc.returncode != 0:
        raise qa.VMError("xorriso failed: " + proc.stdout[-800:])
    return dst


def parse_diskstats(text):
    devices = {}
    for line in text.splitlines():
        fields = line.split()
        if len(fields) < 14:
            continue
        name = fields[2]
        if name.startswith("loop") or name.startswith("ram") or name.startswith("zram"):
            continue
        devices[name] = {
            "sectors_read": int(fields[5]),
            "sectors_written": int(fields[9]),
        }
    return devices


def disk_delta(before_text, after_text):
    before = parse_diskstats(before_text)
    after = parse_diskstats(after_text)
    rows = []
    read_kib = write_kib = 0
    for name in sorted(set(before) | set(after)):
        b = before.get(name, {"sectors_read": 0, "sectors_written": 0})
        a = after.get(name, {"sectors_read": 0, "sectors_written": 0})
        r = max(0, a["sectors_read"] - b["sectors_read"]) // 2
        w = max(0, a["sectors_written"] - b["sectors_written"]) // 2
        read_kib += r
        write_kib += w
        rows.append("  %-6s read %8d KiB  written %8d KiB" % (name, r, w))
    return read_kib, write_kib, rows


def parse_systemd_total(text):
    match = re.search(r"=\s*([0-9.]+)(min|s)\s*$", text, re.MULTILINE)
    if not match:
        match = re.search(r"=\s*([0-9.]+)(min|s)", text)
    if not match:
        return None
    value = float(match.group(1))
    if match.group(2) == "min":
        value *= 60
    return value


def metric(text, label, unit=None):
    pattern = re.escape(label) + r"\s+([0-9.]+)"
    if unit:
        pattern += r"\s+" + re.escape(unit)
    match = re.search(pattern, text)
    return float(match.group(1)) if match else None


def profile_mode(args):
    iso = os.path.abspath(args.iso)
    work = os.path.abspath(args.work)
    label = args.label or ("8gb" if args.ram == 8192 else "%dmb" % args.ram)
    out_dir = os.path.join(work, label)
    os.makedirs(out_dir, exist_ok=True)
    save(out_dir, "method.txt", "\n".join([
        "profile: " + label,
        "iso: " + iso,
        "ram_mib: %d" % args.ram,
        "vcpu: 4",
        "accelerator: kvm",
        "machine: q35",
        "gpu: virtio-vga",
        "disk: bench media ISO (read-only, virtio-blk)",
        "network: virtio-net user mode",
        "settle_s: %d" % args.settle,
        "window_s: %d" % args.window,
        "append: " + LIVE_APPEND,
        "driver: scripts/qa_perf_driver.py profile",
    ]))

    bench_iso = build_bench_iso(os.path.join(out_dir, "bench.iso"))
    kernel_work = os.path.join(work, "kernel")
    os.makedirs(kernel_work, exist_ok=True)
    vmlinuz, initrd = qa.extract_kernel(iso, kernel_work)

    os.environ["QA_MEM"] = str(args.ram)
    extra = [
        "-device", "virtio-scsi-pci,id=scsi0",
        "-drive", "file=%s,if=none,id=cd0,format=raw,readonly=on,media=cdrom" % iso,
        "-device", "scsi-cd,drive=cd0,bus=scsi0.0",
        "-drive", "file=%s,if=virtio,format=raw,readonly=on" % bench_iso,
        "-nic", "user,model=virtio-net-pci",
        "-device", "virtio-rng-pci",
        "-device", "virtio-balloon-pci",
        "-kernel", vmlinuz,
        "-initrd", initrd,
        "-append", LIVE_APPEND,
    ]

    results = {"profile": label, "ram_mib": str(args.ram)}
    fails = []

    def record(key, value):
        results[key] = "" if value is None else str(value)
        log("perf[%s]: %s=%s" % (label, key, results[key]))

    t0 = time.monotonic()
    vm = qa.VM(out_dir, "vm", extra)
    try:
        save(out_dir, "qemu-cmd.txt", " ".join(vm.proc.args) if isinstance(vm.proc.args, list) else str(vm.proc.args))

        # Cold boot to the serial login prompt (system up, getty ready).
        deadline = time.time() + 300
        login_prompt_s = None
        prompt_rx = re.compile(r"aether login: ", re.IGNORECASE)
        while time.time() < deadline:
            vm.read_once()
            if "Kernel panic" in vm.buf or "No working init found" in vm.buf:
                raise qa.VMError("kernel panic during boot: " + vm.buf[-900:])
            if prompt_rx.search(vm.buf):
                login_prompt_s = time.monotonic() - t0
                break
            if vm.proc.poll() is not None:
                raise qa.VMError("QEMU exited (%s) during boot: %s" % (vm.proc.returncode, vm.buf[-900:]))
        if login_prompt_s is None:
            raise qa.VMError("boot: serial login prompt did not appear; tail: " + vm.buf[-900:])
        record("boot_login_prompt_s", "%.2f" % login_prompt_s)

        # Cold boot to a painted desktop: spaced screendumps until the frame
        # looks like the desktop (same test as scripts/qa_install_driver.py).
        # The first virtual-GPU llvmpipe attempt can segfault; aether-session
        # then tries the next renderer, so allow up to 4 minutes for the
        # painted desktop. Drain the serial socket on every poll: if the
        # unread chardev socket fills up, QEMU stalls writing serial output.
        ppm = os.path.join(vm.dir, "desktop.ppm")
        desktop_s = None
        desktop_detail = ""
        for _ in range(80):
            vm.read_once()
            if vm.proc.poll() is not None:
                desktop_detail = "QEMU exited (%s)" % vm.proc.returncode
                break
            if "Kernel panic" in vm.buf:
                desktop_detail = "kernel panic"
                break
            try:
                vm.screendump(ppm)
                width, height, colors, dark = qa.ppm_stats(ppm)
                desktop_detail = "%dx%d colours=%d dark=%.2f" % (width, height, colors, dark)
                if qa.looks_like_desktop(ppm):
                    desktop_s = time.monotonic() - t0
                    qa.ppm_to_png(ppm, os.path.join(out_dir, "desktop-boot.png"))
                    break
            except (qa.VMError, OSError) as exc:
                desktop_detail = str(exc)[-160:]
            time.sleep(3)
        if desktop_s is None:
            fails.append("desktop not rendered during boot")
            record("boot_desktop_s", "")
            record("desktop_detail", desktop_detail)
        else:
            record("boot_desktop_s", "%.2f" % desktop_s)
            record("desktop_detail", desktop_detail)

        vm.login("aether", os.environ.get("AETHER_QA_PASSWORD", ""), timeout=180, prompt_seen=True)

        code, info = capture(
            vm,
            "uname -r; grep -E '^(PRETTY_NAME|VERSION_ID)=' /etc/os-release; "
            "nproc; free -m; echo ---session-log---; "
            "head -n 80 /run/aether-session.log 2>/dev/null; echo ---procs---; "
            "pgrep -a cage; pgrep -a aether-shell; echo ---failed-units---; "
            "systemctl --failed --no-pager --plain",
            "INFO",
            60,
        )
        save(out_dir, "system-info.txt", info)

        code, analyze = capture(
            vm,
            "systemd-analyze; echo ---blame---; systemd-analyze blame | head -n 15; "
            "echo ---critical-chain---; systemd-analyze critical-chain | head -n 30",
            "ANALYZE",
            90,
        )
        save(out_dir, "systemd-analyze.txt", analyze)
        total = parse_systemd_total(analyze)
        record("systemd_total_s", "%.3f" % total if total is not None else "")

        # Bench media: the ISO volume label is AETHERBENCH; it appears as a
        # virtio-blk device (usually /dev/vda since the CD is on virtio-scsi).
        code, mounted = capture(
            vm,
            "sudo -n mkdir -p /mnt/bench && "
            "(sudo -n mount -o ro -L AETHERBENCH /mnt/bench 2>/dev/null || "
            "sudo -n mount -o ro /dev/vda /mnt/bench 2>/dev/null || "
            "sudo -n mount -o ro /dev/vdb /mnt/bench 2>/dev/null); "
            "ls -l /mnt/bench",
            "BENCHMOUNT",
            60,
        )
        save(out_dir, "bench-mount.txt", mounted)
        if code != 0 or "bench-idle.sh" not in mounted:
            raise qa.VMError("bench media did not mount: %s" % mounted[-500:])

        # Binary launch times for the tools that exist in the image. GUI window
        # open latency is not scriptable headlessly and is recorded as not
        # measured.
        code, launch = capture(
            vm,
            "t(){ s=$(date +%s%N); \"$@\" >/dev/null 2>&1; e=$(date +%s%N); "
            "echo $(( (e-s)/1000000 )); }; echo shell; "
            "for i in 1 2 3; do t /usr/bin/aether-shell --dump-theme; done; "
            "echo connect; "
            "for i in 1 2 3; do t /usr/bin/aether-connect --version; done",
            "LAUNCH",
            120,
        )
        save(out_dir, "launch-times.txt", launch)

        # window-cycles.sh needs a COSMIC session (cosmic-term, cosmic-comp).
        code, cycles = capture(vm, "bash /mnt/bench/window-cycles.sh", "CYCLES", 180)
        save(out_dir, "window-cycles.txt", "exit %d\n%s" % (code, cycles))
        record("window_cycles_exit", str(code))

        code, before_disk = capture(vm, "cat /proc/diskstats", "DISKBEFORE", 30)
        save(out_dir, "diskstats-before.txt", before_disk)
        t_idle_before = time.monotonic()
        try:
            code, bench = capture(
                vm,
                "sudo -n bash /mnt/bench/bench-idle.sh --settle %d --window %d"
                % (args.settle, args.window),
                "BENCHIDLE",
                args.settle + args.window + 240,
            )
            save(out_dir, "bench-idle.txt", "exit %d\n%s" % (code, bench))
            record("bench_idle_exit", str(code))
            used = metric(bench, "used (MemTotal-Avail)", "MB")
            pss = metric(bench, "sum PSS (processes)", "MB")
            rss = metric(bench, "sum RSS (double counts)", "MB")
            zram = metric(bench, "zram occupied", "MB")
            cpu = metric(bench, "avg CPU", "%")
            ai = metric(bench, "AI daemon (idle, expect 0)", "MB")
            record("idle_used_mb", "%d" % used if used is not None else "")
            record("idle_pss_mb", "%d" % pss if pss is not None else "")
            record("idle_rss_mb", "%d" % rss if rss is not None else "")
            record("idle_zram_mb", "%d" % zram if zram is not None else "")
            record("idle_cpu_pct", "%.2f" % cpu if cpu is not None else "")
            record("idle_ai_mb", "%d" % ai if ai is not None else "")
            for line in bench.splitlines():
                if line.startswith("PASS:") or line.startswith("FAIL:") or line.startswith("PARTIAL:"):
                    record("bench_verdict", line)
            # Keep the top-10 PSS table in its own file for readability.
            lines = bench.splitlines()
            table = []
            for idx, line in enumerate(lines):
                if line.strip().startswith("top 10 by PSS"):
                    table = lines[idx + 1: idx + 12]
                    break
            save(out_dir, "top-pss.txt", "\n".join(table))
        finally:
            idle_elapsed = time.monotonic() - t_idle_before
        code, after_disk = capture(vm, "cat /proc/diskstats", "DISKAFTER", 30)
        save(out_dir, "diskstats-after.txt", after_disk)
        read_kib, write_kib, rows = disk_delta(before_disk, after_disk)
        record("idle_disk_window_s", "%.1f" % idle_elapsed)
        record("idle_disk_read_kib", str(read_kib))
        record("idle_disk_write_kib", str(write_kib))
        save(out_dir, "disk-activity.txt", "\n".join(rows))

        # Final session log and desktop frame after the idle window.
        try:
            vm.screendump(ppm)
            if qa.looks_like_desktop(ppm):
                qa.ppm_to_png(ppm, os.path.join(out_dir, "desktop-after-idle.png"))
        except (qa.VMError, OSError):
            pass
        code, tail = capture(vm, "tail -n 20 /run/aether-session.log 2>/dev/null", "SESSIONTAIL", 30)
        save(out_dir, "session-log-tail.txt", tail)
        code, uptime = capture(vm, "cat /proc/uptime; free -m", "UPTIME", 30)
        save(out_dir, "uptime-free.txt", uptime)
    finally:
        vm.stop()

    save(out_dir, "perf-results.txt", "\n".join("%s=%s" % item for item in results.items()))
    if fails:
        log("perf[%s]: FAIL " % label + "; ".join(fails))
        return 1
    return 0


def login_mode(args):
    disk = os.path.abspath(args.disk)
    work = os.path.abspath(args.work)
    out_dir = os.path.join(work, args.label or "login")
    os.makedirs(out_dir, exist_ok=True)
    save(out_dir, "method.txt", "\n".join([
        "mode: login-to-desktop on installed disk",
        "disk: " + disk,
        "firmware: OVMF UEFI",
        "user: " + qa.USER,
        "greeter: agreety on VT1, input via QMP sendkeys",
        "timer: password Enter sent -> first desktop-looking screendump (2 s poll)",
        "driver: scripts/qa_perf_driver.py login",
    ]))
    results = {}
    fails = []

    def record(key, value):
        results[key] = "" if value is None else str(value)
        log("perf-login: %s=%s" % (key, results[key]))

    vm = qa.uefi_vm(out_dir, "vm", disk)
    try:
        vm.wait(r"login: ", 240, "installed serial login prompt")
        vm.login(qa.USER, qa.PASSWORD, timeout=120, prompt_seen=True)
        code, analyze = capture(vm, "systemd-analyze", "ANALYZE", 60)
        save(out_dir, "systemd-analyze.txt", analyze)
        total = parse_systemd_total(analyze)
        record("systemd_total_s", "%.3f" % total if total is not None else "")
        code, before = capture(vm, "pgrep -x cage; grep -c 'aether-shell 0' /run/aether-session.log 2>/dev/null || true", "BEFOREDESK", 30)
        save(out_dir, "before-greeter-login.txt", before)
        time.sleep(4)
        greeter_ppm = os.path.join(vm.dir, "greeter.ppm")
        try:
            vm.screendump(greeter_ppm)
            qa.ppm_to_png(greeter_ppm, os.path.join(out_dir, "greeter.png"))
            width, height, colors, dark = qa.ppm_stats(greeter_ppm)
            record("greeter_frame", "%dx%d colours=%d dark=%.2f" % (width, height, colors, dark))
        except (qa.VMError, OSError) as exc:
            record("greeter_frame", "error: " + str(exc)[-120:])

        t_user = time.monotonic()
        vm.type_keys(qa.USER + "\n")
        time.sleep(2.5)
        vm.type_keys(qa.PASSWORD + "\n")
        t_submit = time.monotonic()
        ppm = os.path.join(vm.dir, "login.ppm")
        desktop_s = None
        detail = ""
        for _ in range(75):
            if vm.proc.poll() is not None:
                detail = "QEMU exited (%s)" % vm.proc.returncode
                break
            try:
                vm.read_once()
                vm.screendump(ppm)
                width, height, colors, dark = qa.ppm_stats(ppm)
                detail = "%dx%d colours=%d dark=%.2f" % (width, height, colors, dark)
                if qa.looks_like_desktop(ppm):
                    desktop_s = time.monotonic() - t_submit
                    qa.ppm_to_png(ppm, os.path.join(out_dir, "login-desktop.png"))
                    break
            except (qa.VMError, OSError) as exc:
                detail = str(exc)[-160:]
            time.sleep(2)
        if desktop_s is None:
            fails.append("no desktop after greeter login")
            record("login_submit_to_desktop_s", "")
            record("desktop_detail", detail)
        else:
            record("login_submit_to_desktop_s", "%.2f" % desktop_s)
            record("login_user_to_desktop_s", "%.2f" % (time.monotonic() - t_user))
            record("desktop_detail", detail)
        code, procs = capture(
            vm,
            "pgrep -a cage; pgrep -a aether-shell; echo ---; "
            "grep -m1 'start ' /run/aether-session.log 2>/dev/null; "
            "tail -n 5 /run/aether-session.log 2>/dev/null",
            "PROCS",
            30,
        )
        save(out_dir, "session-after-login.txt", procs)
    finally:
        vm.stop()

    save(out_dir, "perf-login-results.txt", "\n".join("%s=%s" % item for item in results.items()))
    if fails:
        log("perf-login: FAIL " + "; ".join(fails))
        return 1
    return 0


def main():
    parser = argparse.ArgumentParser(description="Batch B10 QEMU/KVM performance driver")
    sub = parser.add_subparsers(dest="mode", required=True)

    prof = sub.add_parser("profile", help="live ISO idle/boot profile")
    prof.add_argument("iso")
    prof.add_argument("work")
    prof.add_argument("--ram", type=int, default=4096)
    prof.add_argument("--label", default="")
    prof.add_argument("--settle", type=int, default=120)
    prof.add_argument("--window", type=int, default=300)

    login = sub.add_parser("login", help="installed-disk login-to-desktop timing")
    login.add_argument("disk")
    login.add_argument("work")
    login.add_argument("--label", default="login")

    args = parser.parse_args()
    if args.mode == "profile":
        return profile_mode(args)
    return login_mode(args)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except qa.VMError as exc:
        print("qa_perf_driver: ERROR: %s" % exc, file=sys.stderr, flush=True)
        sys.exit(2)
