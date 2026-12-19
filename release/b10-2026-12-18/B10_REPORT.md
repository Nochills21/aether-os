# Batch B10 report — performance, regression and release qualification

Date: 19 December 2026. Branch: `mission/aether-os-2026-12` (local, not pushed).
Base commit: `4432d61d436ccb92d00cdbb233f9fc1138bfc235` (B9). All measurements
below come from saved output files in this folder or under
`design/renders/perf/`. **No physical hardware was tested: every physical row
is NOT TESTED.** QEMU/KVM numbers are virtual-machine numbers on one WSL2
host, not hardware claims.

## 1. Image under test

| Item | Value |
|---|---|
| ISO (not committed; `.gitignore` excludes `dist/` and `release/**/*.iso`) | `dist/aetheros-0.0.1-amd64.iso` |
| Size | 1,413,529,600 bytes |
| SHA-256 | `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f` |
| Sidecar | `dist/aetheros-0.0.1-amd64.iso.sha256` → `sha256sum -c` OK; copy in `aetheros-0.0.1-amd64.iso.sha256`; `SHA256SUMS` matches |
| Build | Fresh full live-build (`scripts/build-iso.sh --no-cosmic --clean`) from the B9 tree; log `build/build.log`, exit 0 (`build/build.rc`) |
| Kernel | `6.12.117+deb13-amd64`; `vmlinuz` SHA-256 `14159c607ad9762133db41e479dafecde1d6a5fe715a8d65d292a3262e4b6bed`; `initrd` SHA-256 `a0b8906979fd32bdf8b5c238a80369a1841bb6e62ba23abb4b26f6bbd8e4158d` |
| Installed packages | 1093 (`package_entries=1093`, `status_install_ok_installed=1093` in `build/iso-verification.txt`) |
| Identity raw check | `build/iso-verification.txt` (ISO size/SHA-256, sidecar `OK`, extracted `vmlinuz`/`initrd.img` hashes, 1093 package entries) |
| First-party binaries | `aether-shell` SHA-256 `b6ae2b7583b9a72eabf3ace365c2649e855d15ffa568ef08cd52ea3b0277972e`; `aether-connect` SHA-256 `16b8f8edfe4982161f9a02a98ffa12f7280379b8653550541ded6c4304269109` |
| Build-time checks | `scripts/check-iso.sh` 47 PASS, 0 failed; `scripts/check-boot-assets.sh` 197 passed, 0 failed; `scripts/lint-design.sh` 195 checks, 0 warnings; WSL build gate `run-all: 30 passed, 0 failed, 1 skipped` (real-runtime AI tests skipped; fetched runtime not present) |
| Host | Windows host `10.0.26300.10251` + WSL2 Debian 13.5 trixie, kernel `6.18.58.1-microsoft-standard-WSL2`, 12 CPUs (AMD Ryzen AI 7 445), 7764 MiB RAM, QEMU 10.0.13 with KVM; full lists in `build/host-info.txt` and `build/host-recheck.txt` |

Details and the package list source are in `BUILD_MANIFEST.md` and
`REPRODUCIBILITY.md`.

## 2. What changed in B10 (code and tooling)

- `scripts/qa_perf_driver.py` (new): QEMU/KVM profile mode (boot timing,
  serial-drained desktop polling, bench media mount, `bench-idle.sh`,
  `/proc/diskstats` deltas, command launch times, `window-cycles.sh`) and
  installed-disk login mode (OVMF + agreety via QMP `sendkey`).
- `scripts/qa-perf.sh` (new): runs the 4 GB (`4096 MiB`) and 8 GB (`8192 MiB`)
  profiles and optional `--login-disk`.
- `scripts/qa_install_driver.py`: `extract_kernel` always re-copies
  kernel/initrd (a stale truncated initrd had caused an initramfs panic).
- `scripts/qa-install.sh`: defaults are `$ROOT/dist/aetheros-0.0.1-amd64.iso`
  and `/srv/aether-qa/install` (overridable by arguments).
- `tests/test_store.py`: when the gate runs as root, `aether-shell
  --test-store` takes the direct privileged path, not polkit; the test now
  expects the root-aware message. This was a gate defect exposed by the
  root WSL build host.
- `bench/README.md`, `bench/bench-idle.sh`: B10 guest method and verdict
  wording; no image source changed. Image inputs are identical to `4432d61`.

## 3. QEMU/KVM performance profiles

Method and raw outputs: `design/renders/perf/LINUX_BASELINE.md`; raw files in
`design/renders/perf/b10-4gb/`, `design/renders/perf/b10-8gb/` and copies in
`perf/4gb/`, `perf/8gb/`. Setup: 4 vCPU, KVM, q35, `virtio-vga`, 4096 or
8192 MiB, direct kernel boot (`vmlinuz` + `initrd` extracted from the ISO;
firmware/GRUB time excluded), read-only bench media ISO on `/dev/vda`,
`-display none`, frames captured by HMP `screendump`. Run log: `perf/run.log`
(both profiles exit 0).

| Metric | 4 GB profile | 8 GB profile |
|---|---|---|
| Wall clock to serial login prompt | **29.49 s** | **30.16 s** |
| Wall clock to painted desktop (first desktop-looking frame, 3 s poll) | **46.00 s** | **46.51 s** |
| `systemd-analyze` total | **25.156 s** (kernel 6.610 + userspace 18.546) | **25.513 s** (kernel 6.760 + userspace 18.752) |
| `graphical.target` (userspace) | 17.760 s | 18.028 s |
| Idle RAM, 5-min window (`MemTotal - MemAvailable`) | **577 MB** | **603 MB** |
| Idle verdict vs 550 MB target / 1024 MB gate | **PARTIAL** (above target, under gate) | **PARTIAL** (above target, under gate) |
| Cached / buffers / zram | 671 / 1 / 0 MB | 669 / 1 / 0 MB |
| Sum PSS / sum RSS | 337 / 635 MB | 332 / 632 MB |
| Average CPU over 300 s | **1.81 %** | **1.93 %** |
| CPU verdict vs 3 % target / 10 % gate | **PASS** | **PASS** |
| Idle window disk activity (`/proc/diskstats`, 422.3 s / 422.6 s) | 82 KiB read, 0 written (`sr0` 76, `vda` 6) | 82 KiB read, 0 written (`sr0` 76, `vda` 6) |
| Command launch `aether-shell --dump-theme` (3 runs) | 16, 11, 10 ms | 15, 11, 10 ms |
| Command launch `aether-connect --version` (3 runs) | 18, 8, 8 ms | 8, 8, 9 ms |
| Window cycles (`bench/window-cycles.sh`) | exit 2, `cosmic-term not found` → NOT MEASURED | exit 2, `cosmic-term not found` → NOT MEASURED |
| AI daemon resident while idle | 0 MB (no daemon installed) | 0 MB |

Top PSS (4 GB): `aether-shell` 112.4 MB, `cage` 82.4 MB, `Xwayland` 51.2 MB,
`NetworkManager` 10.3 MB, `wireplumber` 7.8 MB, `udisksd` 6.6 MB; 8 GB values
differ by at most 2.4 MB (Xwayland 48.9 MB vs 51.2 MB).

**Session renderer fallback (observed in both profiles).** Under QEMU
`virtio-vga`, the first session attempt (`virtual-gpu-llvmpipe`) segfaults:
`libEGL warning ...`, `Segmentation fault`, `cage exited with status 139`,
kernel log `segfault ... in libgallium-25.0.7-2+deb13u1.so` (raw serial logs
`b10-4gb/serial.log`, `b10-8gb/serial.log`, `b10-login/serial.log`). `aether-session`
then attempts `hardware-gles2`; Mesa prints `NEEDS EXTENSION: falling back to
kms_swrast` and `cage` + `aether-shell` paint the desktop (1280x800, 94
colours, dark 0.78). The boot-to-desktop wall clock includes the failed first
attempt. The crash is inside Mesa/QEMU software rendering and is recorded as a
limitation; the desktop itself is verified painted in both profiles
(`b10-4gb/desktop-boot.png`, `b10-8gb/desktop-boot.png`).

**Not measured:** window cycles, GUI window launch latency, frame pacing/GPU
acceleration, network throughput, long-run idle drift, thermals, battery, any
physical hardware, firmware/GRUB time in the profile boot numbers.

## 4. Installed-disk login-to-desktop

Measured on `/srv/aether-b10/regression/disk-uefi.qcow2` (installed UEFI disk
from the regression run, installer user `alice`) with OVMF UEFI firmware,
QEMU/KVM 4 vCPU, 4096 MiB, `virtio-vga`. Raw outputs:
`design/renders/perf/b10-login/`; summary copy `perf/login-results.txt`.
Driver: `scripts/qa_perf_driver.py login`.

| Metric | Value |
|---|---|
| Installed boot (`systemd-analyze` total, includes OVMF + GRUB + kernel + userspace) | **35.587 s** (kernel 15.671 s + userspace 19.915 s; `graphical.target` 19.195 s userspace) |
| Greeter before login | agreety text console on VT1, 1280x800, 2 colours, dark 1.00; no `cage` running (`before-greeter-login.txt` = `0`) |
| Password Enter → first desktop-looking screendump (2 s poll) | **12.50 s** |
| Username Enter → first desktop-looking screendump (includes the 2.5 s wait before password keys) | **18.67 s** |
| Desktop frame | 1280x800, 103 colours, dark 0.76 (`b10-login/login-desktop.png`) |
| Session after login | `cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml` (pid 989) and `aether-shell` (pid 1001); session log `start ... user=alice tty=/dev/tty1` |

Caveats: one boot, first greeter login; password/username typed with QMP
`sendkey`; timer starts when the Enter command is sent; 2 s poll resolution
(about ±2 s plus key-injection time). Physical login is NOT TESTED.

## 5. Five-stage installer regression on the fresh ISO

Command: `bash scripts/qa-install.sh dist/aetheros-0.0.1-amd64.iso
/srv/aether-b10/regression` (QEMU/KVM on the WSL host). Result:
**exit 0, 35 PASS, 0 FAIL, 0 BEST-EFFORT-FAIL**; the log lists all five stages
and ends with `qa-install: OK`.
Full output: `regression/qa-results.txt`; driver log
`regression/regression-run.log`; check-iso log `regression/check-iso.log`;
screenshots `regression/uefi-desktop.png` and `regression/live-desktop.png`.

| Stage | Result | Evidence highlights |
|---|---|---|
| `uefi` | PASS | live serial login as `aether`; `aether-installer --auto --erase-disk --efi`; installed disk boots under OVMF; root locked, live user removed, no NOPASSWD sudoers, hostname `aether`, UEFI fallback loader exists, GRUB has AetherOS Rescue, `greetd` active; agreety login as `alice`; `cage` + `aether-shell` desktop session runs; screendump 1280x800, 94 colours, dark 0.78; `apt-get update` and `-s upgrade` exit 0; user file survives a cold reboot; rescue entry present after reboot |
| `persistence` | PASS | live overlay root on `/run/live/persistence/vda`; saved file, NetworkManager keyfile and `~/.config/aether/shell.toml` setting survive reboot; Wi-Fi profile survives reboot |
| `encrypted` | PASS | `aether-installer --auto --erase-disk --efi --encrypt`; installed disk unlocks with passphrase, accepts login; passwordless sudo refused; root is `/dev/mapper/aether-root`; `/etc/crypttab` maps `aether-root` |
| `bios` | PASS | live serial login; `aether-installer --auto --erase-disk --bios`; installed disk boots under SeaBIOS and accepts login (best effort) |
| `live` | PASS | UEFI boot of the ISO reaches a live desktop (screendump 1280x800, 94 colours, dark 0.78) |

Not covered by this regression: Calamares GUI/LUKS click-through, Secure Boot
(the image is unsigned), physical installs, shutdown/reboot behaviour beyond
the scripted cold reboot.

## 6. Gates and checks

- **Windows host gate** (`bash tests/run-all.sh`, after the B10 changes and
  restored Cargo caches): **30 passed, 0 failed, 0 skipped**; log
  `host/gate.log`.
- **WSL build gate** (inside `scripts/build-iso.sh`, recorded in
  `build/build.log`): **30 passed, 0 failed, 1 skipped** (5 AI real-runtime
  tests skip because the fetched runtime is absent on the build host);
  `check-iso: all checks passed` (47 checks).
- **Docs checks:** `python scripts/check-roadmap.py` PASS (23 specifications,
  131 paths); `python tests/check_counts.py` PASS (46 claims over 16 files);
  `python tests/test_blueprint.py` OK; `python tests/test_no_kiln_klim.py` OK;
  `python tests/test_tracked_assets.py` OK; `bash
  scripts/check-release-artifacts.sh` OK (raw outputs in `host/docs-checks.txt`
  and `host/gate.log`).
- **Boot assets / design lint:** 197 passed, 0 failed; 195 checks, 0 warnings
  (raw output in `build/build.log`).

## 7. Release artefacts in this folder

| File | Contents |
|---|---|
| `B10_REPORT.md` | This report |
| `BUILD_MANIFEST.md` | What is inside the fresh ISO and how it was built |
| `REPRODUCIBILITY.md` | Commit, Debian base, package list, kernel, firmware, build command; no bit-for-bit claim |
| `HARDWARE_SUPPORT.md` | Hardware status: every physical row NOT TESTED |
| `KNOWN_LIMITATIONS.md` | Known limitations including the QEMU renderer fallback, idle RAM PARTIAL, unmeasured window cycles/GUI launch, unsigned image |
| `INSTALL_AND_RECOVERY_GUIDE.md` | How to write USB, boot, install (text installer), recover (Rescue/Recovery snapshot) |
| `aetheros-0.0.1-amd64.iso.sha256`, `SHA256SUMS` | SHA-256 `c9ce2080…` matching `dist/aetheros-0.0.1-amd64.iso` and its sidecar |
| `build/` | `build.log`, `build.rc`, `host-info.txt`, `host-recheck.txt`, `iso-verification.txt` |
| `perf/` | `run.log`, `login-results.txt`, raw `4gb/` and `8gb/` outputs |
| `regression/` | `qa-results.txt`, `regression-run.log`, `check-iso.log`, desktop screenshots |
| `host/` | `gate.log`, `gate.rc`, `docs-checks.txt` |

## 8. Open items after B10

- Physical hardware and performance: NOT TESTED (all physical rows).
- Secure Boot and signed artifact: not started; the ISO is unsigned.
- Bit-for-bit reproducibility: not measured (one build only).
- Window cycles and GUI window launch latency: NOT MEASURED (`cosmic-term`
  absent; input automation for shell views not built).
- Frame pacing and GPU acceleration: host tools only; QEMU used software
  `kms_swrast` after the first llvmpipe attempt segfaulted.
- Idle RAM PARTIAL: 577 MB (4 GB) / 603 MB (8 GB) against the 550 MB target
  (under the 1024 MB hard gate).
- Calamares GUI/LUKS click-through, Aether Rescue repair branches, Store APT
  inside the QEMU guest, Connect click-through and second-device pairing,
  AppArmor enforcement, printing toggle: TARGET-UNVERIFIED.
- `snow` (RUSTSEC-2026-0626) and dependency advisories await a newer Rust
  toolchain (rustc ≥ 1.87); unmaintained-crate notices remain tracked.
- B11 handoff and final report completed: `release/b11-2026-12-19/FINAL_REPORT.md`.
