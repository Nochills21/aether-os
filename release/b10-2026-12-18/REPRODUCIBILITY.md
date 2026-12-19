# AetherOS 0.0.1 — reproducibility record (Batch B10)

## Identity

| Item | Value |
|---|---|
| Git branch | `mission/aether-os-2026-12` |
| Base commit (B9) | `4432d61d436ccb92d00cdbb233f9fc1138bfc235` |
| B10 commit | The commit that adds this record (run `git log --oneline -1`; it is the B10 commit titled `Add performance baseline, regression and release qualification (Batch B10)`) |
| Image-input tree | Image inputs (`shell/`, `services/aether-connect/`, `build/live/`, `design/`) are identical to `4432d61`. B10 changes QA scripts, bench docs, one root-host gate test (`tests/test_store.py`), release evidence and documentation; none of these are shipped in the image. |
| Branch state | Local only; nothing pushed |

## Build inputs

| Item | Value |
|---|---|
| Distribution base | Debian 13.5 `trixie` (debootstrap + live-build 1:20250505+deb13u1), amd64 |
| Kernel | `6.12.117+deb13-amd64`, package `linux-image-6.12.117+deb13-amd64 6.12.117-1` |
| Initramfs | `live/initrd.img-6.12.117+deb13-amd64` (copied to `live/initrd.img`) |
| Firmware | `firmware-linux-nonfree 20250410-2`, `firmware-misc-nonfree 20250410-2`, plus AMD/Intel/Marvell/MediaTek firmware packages from trixie |
| Package lists | `build/live/config/package-lists/aether-core.list.chroot` and `build/live/config/package-lists/aether-desktop.list.chroot` |
| live-build config | `build/live/auto/config` (`--mode debian --distribution trixie --binary-images iso-hybrid --bootloader syslinux grub-efi --bootappend-live ... --no-cosmic` path) |
| Hooks / includes | `build/live/config/hooks/live/` and `build/live/config/includes.chroot/` |
| Installed packages in the live root | 1093 (raw check: `release/b10-2026-12-18/build/iso-verification.txt`) |
| Shell binary | `aether-shell` SHA-256 `b6ae2b7583b9a72eabf3ace365c2649e855d15ffa568ef08cd52ea3b0277972e` (built by cargo 1.85.1 with the tree's `shell/Cargo.lock`) |
| Connect binary | `aether-connect` SHA-256 `16b8f8edfe4982161f9a02a98ffa12f7280379b8653550541ded6c4304269109` |
| OVMF (test only) | `ovmf 2025.02-8+deb13u1`; `OVMF_CODE_4M.fd` SHA-256 `624e06de18b4fa535e90db7160d00d3d07d206422b89999bf1e27d920264e4e0` |
| Key image packages | `cage 0.2.0-2`, `greetd 0.10.3-4`, `live-config 11.0.5`, `live-boot 1:20250815~deb13u1`, `calamares 3.3.14-1`, `mesa-libgallium 25.0.7-2+deb13u1`, `libegl1 1.7.0-1+b2`, `grub-efi-amd64-bin 2.12-9+deb13u4` |

## Build command and host

```bash
# In WSL Debian 13.5, as root, from the repository root:
WORK_DIR=/srv/aether-b10/work LIVE_WORK=/srv/aether-b10/live \
  bash scripts/build-iso.sh --no-cosmic --clean
```

- Host: Windows 11 host running WSL2 Debian GNU/Linux 13 (trixie), kernel
  `6.18.58.1-microsoft-standard-WSL2`, 12 CPUs (AMD Ryzen AI 7 445),
  7764 MiB RAM (the 7.6 GiB host is a note for the 8 GB VM profile).
- Tools: QEMU 10.0.13 (`1:10.0.13+ds-0+deb13u1`), live-build
  `1:20250505+deb13u1`, debootstrap `1.0.141`, squashfs-tools `1:4.6.1-1`,
  xorriso `1.5.6-1.2+b1`, rustc/cargo 1.85.1.
- Build environment note: for the B10 build only, the Linux Cargo target dirs
  `shell/target` and `services/aether-connect/target` were temporary symlinks
  to ext4 paths under `/srv/aether-b10/` to avoid slow 9p linking of test
  binaries. This changes where build artefacts are written, not what is built.
  The symlinks were removed and the Windows Cargo caches restored before the
  final host gate.
- Build log: `release/b10-2026-12-18/build/build.log` (exit 0; gate
  `run-all: 30 passed, 0 failed, 1 skipped` because the AI real-runtime model
  is not fetched on the build host; `check-iso.sh` all checks passed).

## Output

| Item | Value |
|---|---|
| ISO | `dist/aetheros-0.0.1-amd64.iso` (not committed; `.gitignore` excludes `dist/` and `release/**/*.iso`) |
| Size | 1,413,529,600 bytes |
| SHA-256 | `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f` |
| Sidecar | `dist/aetheros-0.0.1-amd64.iso.sha256`; copy in `release/b10-2026-12-18/aetheros-0.0.1-amd64.iso.sha256`; verified with `sha256sum -c` (raw output: `build/iso-verification.txt`) |
| ISO identity raw check | `build/iso-verification.txt` (size, SHA-256, sidecar OK, extracted `vmlinuz`/`initrd.img` hashes, 1093 package entries) |
| Previous ISO | The 15 December image (`fcb04757…`) was moved to `dist/previous-build-20261219T011909Z/` by the build script; the tracked copy in `release/aetheros-0.0.1/` is unchanged |

## Reproducibility claim

**Not bit-for-bit reproducible: not claimed and not measured.** The command
above rebuilds the same inputs from the same commit and the same Debian
trixie archive state, but live-build records build timestamps and the Debian
mirror moves over time, so two builds are not expected to produce identical
bytes. Only one fresh build was made for B10; no second build was compared.

## Measurement and regression commands

```bash
# Performance profiles (4 GB and 8 GB, live ISO, QEMU/KVM, 4 vCPU, virtio-vga):
bash scripts/qa-perf.sh dist/aetheros-0.0.1-amd64.iso /srv/aether-b10/perf \
  --settle 120 --window 300

# Installed-disk login-to-desktop timing (after the regression creates the disk):
python3 scripts/qa_perf_driver.py login /srv/aether-b10/regression/disk-uefi.qcow2 \
  /srv/aether-b10/perf --label login

# Full installer regression (5 stages: uefi, persistence, encrypted, bios, live):
bash scripts/qa-install.sh dist/aetheros-0.0.1-amd64.iso /srv/aether-b10/regression
```

Raw outputs: `design/renders/perf/` and `release/b10-2026-12-18/perf/`.
Regression results: `release/b10-2026-12-18/regression/`.
