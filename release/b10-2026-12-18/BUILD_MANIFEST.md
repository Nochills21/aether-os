# AetherOS 0.0.1 — build manifest (Batch B10)

This manifest describes the fresh full live-build candidate produced in Batch
B10. It replaces the 15 December manifest for release qualification purposes;
the old image and its documents stay in `release/aetheros-0.0.1/` unchanged.

## Image

| Item | Value |
|---|---|
| File | `dist/aetheros-0.0.1-amd64.iso` (not committed; `.gitignore` excludes ISOs) |
| Size | **1,413,529,600 bytes** (1.32 GiB) |
| SHA-256 | `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f` |
| Sidecar | `aetheros-0.0.1-amd64.iso.sha256` (copy in this folder and in `dist/`); `sha256sum -c` → OK |
| Format | hybrid ISO 9660, BIOS El Torito (isolinux) + UEFI El Torito (GRUB EFI) + hybrid MBR |
| Filesystem inside | squashfs (`live/filesystem.squashfs`), read-only |
| Installed packages in live root | **1093** (`release/b10-2026-12-18/build/iso-verification.txt`: `package_entries=1093`, `status_install_ok_installed=1093`) |
| Kernel | `6.12.117+deb13-amd64` (`linux-image-6.12.117+deb13-amd64 6.12.117-1`) |
| Initramfs | `live/initrd.img-6.12.117+deb13-amd64` (copied to `live/initrd.img`); SHA-256 `a0b8906979fd32bdf8b5c238a80369a1841bb6e62ba23abb4b26f6bbd8e4158d` |
| Kernel image | `live/vmlinuz-6.12.117+deb13-amd64` (copied to `live/vmlinuz`); SHA-256 `14159c607ad9762133db41e479dafecde1d6a5fe715a8d65d292a3262e4b6bed` |
| Build date | 19 December 2026 01:19 UTC (WSL host local 04:19 +03:00) |
| Build result | exit 0, fresh clean build (`--no-cosmic --clean`) |
| Previous ISO | 15 December image `fcb04757…` moved to `dist/previous-build-20261219T011909Z/`; `release/aetheros-0.0.1/` untouched |

## Boot chain

1. Firmware (UEFI or BIOS) starts the ISO; `isolinux` (BIOS) or GRUB EFI
   (UEFI) loads the kernel and initramfs.
2. Debian live-boot mounts the squashfs and switches to the live root.
3. `systemd` starts the units; `greetd` starts `/usr/bin/aether-session`
   directly as `aether`, with no login prompt on the desktop.
4. `/usr/bin/aether-session` checks for COSMIC (absent in this core image) and
   starts `cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml`.
   It tries renderers from a clean environment: virtual GPU (software OpenGL
   first), hardware OpenGL, no-modifiers, no-atomic, Vulkan, software OpenGL,
   pixman, each DRM card, no-input. On failure it logs the reason, runs
   `aether-doctor`, moves the console to VT2 and stays alive.
5. The QEMU run in `design/renders/perf/LINUX_BASELINE.md` shows the first
   attempt (`virtual-gpu-llvmpipe`) segfaulting in `libgallium` and the second
   attempt (`hardware-gles2`, Mesa `kms_swrast` fallback) painting the desktop.

## Desktop and first-party binaries

| Item | Value |
|---|---|
| Shell binary | `/usr/bin/aether-shell`, SHA-256 `b6ae2b7583b9a72eabf3ace365c2649e855d15ffa568ef08cd52ea3b0277972e` (matches cargo output and the copy in `build/live/config/includes.chroot`) |
| Compositor | `cage 0.2.0-2` (kiosk Wayland compositor; single client) |
| Session entry | `/usr/bin/aether-session` (wrapped by `greetd`), desktop entries for Aether Shell and Install AetherOS |
| Connect service | `/usr/bin/aether-connect`, SHA-256 `16b8f8edfe4982161f9a02a98ffa12f7280379b8653550541ded6c4304269109`, version 1.0 |
| Theme | `/etc/aether/theme.toml` + `/etc/aether/materials.toml` from `design/` |
| COSMIC | not included in this image (`--no-cosmic`) |
| Installer | text installer `/usr/bin/aether-installer` (+ launcher), `calamares 3.3.14-1` config under `/etc/calamares/`, `grub-efi-amd64-bin 2.12-9+deb13u4`, GRUB/rescue entries |
| AI runtime | not installed; no model file is staged (`WARN: model not staged` in the build log) |

## Live system defaults

| Item | Value |
|---|---|
| Hostname | `aether` |
| Live user | `aether`; password `aether` on the serial console; desktop session starts automatically |
| Groups | adm, sudo, audio, video, plugdev, users, netdev, render, input, systemd-journal |
| Passwordless sudo | yes, live user only; the installer removes the rule, the live user and locks root |
| Persistence | none by default; optional `persistence` partition with `persistence.conf` (`/ union`) adds the `AetherOS (persistent)` boot entry |
| Encryption | optional LUKS2 root via installer (`--encrypt`); `/boot` stays unencrypted |
| Rescue | `AetherOS Rescue (no desktop)` live and installed GRUB entries; `aether-rescue.service` |
| Network | DHCP on the first wired interface; no SSH server; no telemetry |

## Build

| Item | Value |
|---|---|
| Command | `WORK_DIR=/srv/aether-b10/work LIVE_WORK=/srv/aether-b10/live bash scripts/build-iso.sh --no-cosmic --clean` |
| Build host | WSL2 Debian 13.5 (trixie), kernel `6.18.58.1-microsoft-standard-WSL2`, 12 CPUs, 7764 MiB RAM; QEMU 10.0.13; live-build `1:20250505+deb13u1`, debootstrap 1.0.141, squashfs-tools 1:4.6.1-1, xorriso 1.5.6-1.2+b1, rustc/cargo 1.85.1 |
| Package lists | `build/live/config/package-lists/aether-core.list.chroot`, `build/live/config/package-lists/aether-desktop.list.chroot` |
| live-build config | `build/live/auto/config` (mirror `https://deb.debian.org/debian`, trixie, amd64, iso-hybrid, bootloader `syslinux grub-efi`) |
| Build log | `release/b10-2026-12-18/build/build.log` |

## Checks run before the ISO was accepted

| Check | Result |
|---|---|
| `scripts/check-boot-assets.sh` | 197 passed, 0 failed |
| `scripts/lint-design.sh` | 195 checks, 0 warnings |
| Shell build | `cargo build --release --locked`; binary SHA-256 matches every copy |
| Connect build | `cargo build --release --locked`; `--version` runs; hash matches copy |
| Full gate in build (`tests/run-all.sh` in WSL) | **30 passed, 0 failed, 1 skipped** (5 AI real-runtime tests skipped: runtime not fetched) |
| `scripts/check-iso.sh` | all checks passed (47 PASS lines) |
| `sha256sum -c` | OK |
| Shell inside ISO | complete, runnable binary; hash equals built binary |
| QEMU/KVM performance profiles | 4 GB and 8 GB complete (`design/renders/perf/LINUX_BASELINE.md`) |
| QEMU/KVM install regression (`scripts/qa-install.sh`) | see `regression/qa-results.txt` in this folder |
| Host gate on Windows after commit | see `host/` in this folder for the closing gate log |

## Reproducibility

Not bit-for-bit reproducible; not measured with a second build. Full record:
`REPRODUCIBILITY.md`.

## Not in the image

- No COSMIC session (core image, `--no-cosmic`).
- No default persistence overlay; no SSH server; no VMware guest tools.
- No AI runtime or model weights; no Secure Boot signing (image is unsigned).
- No web browser engine; no voice or screen-control stack; no Arabic
  shaping/bidi/RTL support.
