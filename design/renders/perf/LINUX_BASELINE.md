# Linux performance baseline — AetherOS 0.0.1 in QEMU/KVM (Batch B10)

**All numbers here are QEMU/KVM virtual-machine measurements on one WSL2
Debian 13 host. No physical hardware was tested: every physical row is NOT
TESTED.** They are not a claim about laptops, desktops, real GPUs, battery or
thermals. There is no earlier Linux benchmark to compare against; B2 and B8
QEMU runs were functional checks only.

## 1. Image under test

| Item | Value |
|---|---|
| ISO | `dist/aetheros-0.0.1-amd64.iso` (fresh full live-build, `--no-cosmic`) |
| Size | 1,413,529,600 bytes (1.32 GiB) |
| SHA-256 | `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f` |
| Sidecar check | `sha256sum -c dist/aetheros-0.0.1-amd64.iso.sha256` → OK |
| Kernel | `6.12.117+deb13-amd64` |
| Installed packages | 1093 (`package_entries` and `status_install_ok_installed` in `release/b10-2026-12-18/build/iso-verification.txt`) |
| Identity raw check | `release/b10-2026-12-18/build/iso-verification.txt`: ISO size 1,413,529,600 bytes, SHA-256 `c9ce2080…`, sidecar `OK`, extracted `vmlinuz`/`initrd.img` hashes, 1093 packages |
| Shell binary | `aether-shell` SHA-256 `b6ae2b7583b9a72eabf3ace365c2649e855d15ffa568ef08cd52ea3b0277972e` |
| Built from | base commit `4432d61` image inputs; build command and full record in `release/b10-2026-12-18/REPRODUCIBILITY.md` |
| Build log | `release/b10-2026-12-18/build/build.log` (exit 0; gate 30 passed, 0 failed, 1 skipped) |

## 2. Host and VM method

Host (recorded in `release/b10-2026-12-18/build/host-info.txt`; host re-check in
`release/b10-2026-12-18/build/host-recheck.txt`):

| Item | Value |
|---|---|
| Host OS | Windows host `10.0.26300.10251`, WSL2 Debian GNU/Linux 13.5 (trixie) |
| Host kernel | `6.18.58.1-microsoft-standard-WSL2` x86_64 |
| CPUs / RAM | 12 CPUs (AMD Ryzen AI 7 445), 7764 MiB RAM (host-info), 847 GiB free on `/srv` (host-recheck) |
| QEMU | 10.0.13 (Debian `1:10.0.13+ds-0+deb13u1`) with KVM |
| OVMF (installed-disk test) | 2025.02 (`OVMF_CODE_4M.fd` SHA-256 `624e06de…`) |
| Date | 19 December 2026 (UTC), evidence folder `release/b10-2026-12-18/` |

VM profiles (same for both, RAM differs):

| Item | Value |
|---|---|
| vCPU | 4 |
| RAM | profile `4gb`: 4096 MiB (`MemTotal` 3921 MiB); profile `8gb`: 8192 MiB (`MemTotal` 7947 MiB) |
| Machine / accelerator | `-machine q35,accel=kvm -cpu host` |
| GPU | `-device virtio-vga` (vendor `0x1af4`, kernel driver `virtio-pci`), no host GPU passthrough |
| Boot | direct kernel boot: `vmlinuz` + `initrd` extracted from the ISO; **firmware/GRUB time is not included in the wall-clock boot numbers** |
| Disk | virtio-scsi CD-ROM with the ISO (`/dev/sr0`); virtio-blk read-only bench ISO (`/dev/vda`, volume label `AETHERBENCH`); no writable disk |
| Network | `-nic user,model=virtio-net-pci` |
| Other devices | virtio-rng-pci, virtio-balloon-pci, serial console to a Unix socket |
| Display | `-display none`; frames captured with HMP `screendump` |
| Kernel append | `boot=live components username=aether user-password=aether hostname=aether console=tty0 console=ttyS0,115200 systemd.journald.forward_to_console=1 amdgpu.dcdebugmask=0x10 i915.enable_psr=0` |
| Driver | `scripts/qa-perf.sh` → `scripts/qa_perf_driver.py profile` |
| Idle protocol | log in on serial as `aether`; leave the VGA session untouched; `bench-idle.sh --settle 120 --window 300` (5-minute CPU/RAM window) |
| Host RAM note | the host has 7764 MiB and the 8 GB guest is 8192 MiB; KVM allocates guest memory lazily, so the 8 GB profile ran with the host's remaining memory. This is a host limit, not a guest measurement artifact. |

Exact QEMU argv and per-step method are saved with the raw outputs in
`design/renders/perf/b10-4gb/method.txt`, `qemu-cmd.txt` and
`design/renders/perf/b10-8gb/method.txt`, `qemu-cmd.txt`. Installed-disk
login timing uses a different setup (OVMF UEFI disk boot, no direct kernel
boot) and its raw outputs are in `design/renders/perf/b10-login/`.

### Session start in QEMU (observed, both profiles)

The session log (raw in `b10-4gb/system-info.txt`) shows:

1. `virtual-gpu-llvmpipe` attempt: `libEGL warning: Not allowed to force
   software rendering when API explicitly selects a hardware device.` then
   `Segmentation fault`; `cage exited with status 139`; the kernel log records
   `cage[...]: segfault at 8 ... in libgallium-25.0.7-2+deb13u1.so` (raw
   serial logs: `b10-4gb/serial.log`, `b10-8gb/serial.log`).
2. `hardware-gles2` attempt: `libEGL warning: egl: failed to create dri2
   screen` then `NEEDS EXTENSION: falling back to kms_swrast`; `cage` +
   `aether-shell` start and the desktop paints (1280x800).

The fallback works in both RAM profiles: the desktop is verified by a
screendump that passes the desktop test (colours ≥ 20, dark < 0.90). The first
attempt's llvmpipe segfault under virtio-gpu is recorded as a known limitation;
`aether-session` recovers on its own. No physical GPU was involved.

## 3. Cold boot

Wall clock is from QEMU process start; `systemd-analyze` is from the guest.

| Metric | 4 GB profile | 8 GB profile |
|---|---|---|
| Wall clock to serial login prompt (`aether login:`) | **29.49 s** | **30.16 s** |
| Wall clock to painted desktop (first desktop-looking frame, 3 s screendump poll, 1280x800, 94 colours, dark 0.78) | **46.00 s** | **46.51 s** |
| `systemd-analyze` total | **25.156 s** (kernel 6.610 s + userspace 18.546 s) | **25.513 s** (kernel 6.760 s + userspace 18.752 s) |
| `graphical.target` reached (userspace) | 17.760 s | 18.028 s |

Raw `systemd-analyze` output (blame and critical chain): `b10-4gb/systemd-analyze.txt`
and `b10-8gb/systemd-analyze.txt`. Largest blame items in the raw output:
`ldconfig.service` 10.210 s (4 GB) / 10.204 s (8 GB); `live-config.service`
3.851 s (4 GB) / 3.839 s (8 GB).

Caveats: direct kernel boot excludes firmware and bootloader time. The desktop
wall clock includes the failed first renderer attempt and the fallback; the
screendump poll adds a small load to the VM and gives ±3 s resolution.

## 4. Idle RAM and idle CPU (5-minute window)

`bench-idle.sh --settle 120 --window 300` was run from the read-only bench
media (`/mnt/bench/bench-idle.sh`) after the session settled. Raw output:
`b10-4gb/bench-idle.txt`, `b10-8gb/bench-idle.txt` (kernel printk lines from
the serial console are interleaved in those files; the table and verdicts are
intact).

| Metric | 4 GB profile | 8 GB profile | Bench target / hard gate |
|---|---|---|---|
| Used RAM (`MemTotal - MemAvailable`) | **577 MB** | **603 MB** | target ≤ 550 MB / gate < 1024 MB → **PARTIAL** (under gate, above target) |
| Cached | 671 MB | 669 MB | reported separately |
| Buffers | 1 MB | 1 MB | reported separately |
| Zram occupied | 0 MB | 0 MB | reported separately |
| Sum PSS (all processes) | **337 MB** | **332 MB** | reported separately |
| Sum RSS (double counts) | 635 MB | 632 MB | reported separately |
| Average CPU over 300 s | **1.81 %** | **1.93 %** | target ≤ 3 % / gate < 10 % → **PASS** |
| AI daemon resident while idle | 0 MB | 0 MB | expected 0 (no AI daemon is installed) |

Top processes by PSS, 4 GB profile (8 GB values differ by at most 2.4 MB;
Xwayland is 48.9 MB at 8 GB vs 51.2 MB at 4 GB): `aether-shell`
112.4 MB (RSS 159.3), `cage` 82.4 MB (RSS 129.6), `Xwayland` 51.2 MB (RSS 88.4),
then `NetworkManager` 10.3, `wireplumber` 7.8, `udisksd` 6.6, `systemd` 6.0,
`pipewire` 5.5, `systemd` 4.3, `systemd-journal` 4.1 MB. Raw tables:
`b10-4gb/top-pss.txt`, `b10-8gb/top-pss.txt`.

The idle figure includes the software-rendered compositor stack (`cage` +
`Xwayland` + `aether-shell`) and the full Debian desktop service set. The
`bench/README.md` target of 550 MB was set before any Linux measurement; the
measured result is reported as PARTIAL, not PASS. No earlier QEMU baseline
exists, so there is no regression delta to compute; the difference from the
`ARCHITECTURE.md` estimate (~455 MB) is explained by that compositor stack and
the services, not by a code change.

## 5. Installed-disk login-to-desktop

Measured on the installed UEFI disk `/srv/aether-b10/regression/disk-uefi.qcow2`
left by the five-stage `scripts/qa-install.sh` run on this same fresh ISO
(installer-created user `alice`, OVMF UEFI firmware, QEMU/KVM, 4 vCPU,
4096 MiB, `virtio-vga`, `-display none`). Driver:
`python3 scripts/qa_perf_driver.py login <disk> /srv/aether-b10/perf --label login`.
Raw outputs are in `design/renders/perf/b10-login/` (`perf-login-results.txt`,
`method.txt`, `systemd-analyze.txt`, `session-after-login.txt`,
`before-greeter-login.txt`, `greeter.png`, `login-desktop.png`).

| Metric | Value |
|---|---|
| Boot (OVMF firmware + GRUB + kernel + userspace, `systemd-analyze` total) | **35.587 s** (kernel 15.671 s + userspace 19.915 s; `graphical.target` 19.195 s userspace) |
| Greeter before login (screendump after serial login) | 1280x800 text console, 2 colours, dark 1.00; no `cage` process running (`before-greeter-login.txt` = `0`) |
| Login → desktop: password Enter sent by QMP `sendkey` to first desktop-looking screendump (2 s poll) | **12.50 s** |
| Username Enter sent → first desktop-looking screendump (includes the 2.5 s wait before the password keys) | **18.67 s** |
| Desktop screendump after login | 1280x800, 103 colours, dark 0.76 (`login-desktop.png`) |
| Session after login | `cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml` (pid 989) and `/usr/bin/aether-shell --tokens /etc/aether/theme.toml` (pid 1001); session log start line `user=alice tty=/dev/tty1` |

Method notes and caveats: after the serial console login the driver waits 4 s,
records a greeter screendump, sends `alice` + Enter, waits 2.5 s, sends
the password + Enter, then polls a screendump every 2 s (serial drained
before each poll) until the frame passes the same desktop test as the live
profiles. The 12.50 s value therefore has about ±2 s polling resolution plus
HMP key-injection time; the timer starts when the password Enter command has
been sent, not when the key reaches the compositor. The installed disk had
been through the regression login/boot sequence before this run; the disk was
booted once for this measurement and the first greeter login was timed. The
boot total includes OVMF and GRUB time (unlike the direct-kernel profile
boots) and one boot only was measured. No physical hardware was involved.

## 6. Disk activity

`/proc/diskstats` was read before and after the bench-idle window (422.3 s
total with settle and setup; 4 GB) / 422.6 s (8 GB). Raw:
`b10-4gb/diskstats-before.txt`, `diskstats-after.txt`, `disk-activity.txt`
(same for 8 GB).

| Device | 4 GB profile | 8 GB profile |
|---|---|---|
| `sr0` (live ISO CD-ROM) | 76 KiB read, 0 KiB written | 76 KiB read, 0 KiB written |
| `vda` (bench media ISO) | 6 KiB read, 0 KiB written | 6 KiB read, 0 KiB written |
| Total | **82 KiB read, 0 KiB written** | **82 KiB read, 0 KiB written** |

There is no writable guest disk: the live root overlay is in RAM, so writes
during the idle window are not expected on a block device. `iostat`/host disk
counters for the parent disk were not available inside the guest and are not
reported.

## 7. First-party command launch times

Three runs each, milliseconds, wall clock inside the guest (`date +%s%N`),
output suppressed. Raw: `b10-4gb/launch-times.txt`, `b10-8gb/launch-times.txt`.

| Command | 4 GB profile | 8 GB profile |
|---|---|---|
| `aether-shell --dump-theme` (shell binary start + theme load) | 16, 11, 10 ms | 15, 11, 10 ms |
| `aether-connect --version` | 18, 8, 8 ms | 8, 8, 9 ms |

**GUI window launch latency is NOT MEASURED.** The desktop is the single
`aether-shell` cage client; opening Files/Settings/Terminal windows requires
input automation inside the shell (QMP clicks at fixed coordinates), which was
not built or validated in this batch. No GUI launch claim is made.

## 8. Window cycles

`bench/window-cycles.sh` was present on the bench media and was run in both
guests. Raw: `b10-4gb/window-cycles.txt`, `b10-8gb/window-cycles.txt`.

```
exit 2
window-cycles: cosmic-term not found
```

**Window cycles are NOT MEASURED.** The script opens and closes `cosmic-term`
inside a COSMIC session (`cosmic-comp`). The AetherOS 0.0.1 core image is
built `--no-cosmic` and runs the Aether shell as the single `cage` client, so
the script exits with its documented message. `bench/window-cycles.sh` still
runs (and fails cleanly) in the guest; a real window-cycle run needs the
COSMIC build or a shell-view input harness.

## 9. What was not measured

- Any physical hardware (CPU/GPU/disk/Wi-Fi/audio/battery/suspend/USB) — NOT
  TESTED.
- Firmware/GRUB time in the boot numbers (direct kernel boot).
- GUI window open latency inside the shell, and input-to-pixel latency.
- Frame pacing or GPU acceleration: QEMU used software rendering
  (`kms_swrast` after the llvmpipe attempt segfaulted); no 60 Hz claim.
- Network throughput, long-run (1 hour+) idle drift, thermal behaviour, and
  battery life.
- A second live-build: no bit-for-bit reproducibility check was made.

## 10. Budget impact (recorded in the blueprint)

- Idle RAM budget: measured 577 MB (4 GB) / 603 MB (8 GB) against the 550 MB
  target and 1024 MB hard gate → PARTIAL. Physical target unchanged and still
  NOT TESTED.
- Idle CPU budget: measured 1.81 % / 1.93 % over 300 s against the 3 % target
  and 10 % gate → PASS in QEMU/KVM.
- Boot, installed login, disk activity and command launch now have first
  QEMU/KVM numbers (above) with no physical target set.
- Window cycles and GUI launch remain unmeasured and are labelled so.
