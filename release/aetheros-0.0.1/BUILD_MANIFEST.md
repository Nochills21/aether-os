# AetherOS 0.0.1 — build manifest

## Image

| Item | Value |
|---|---|
| File | `aetheros-0.0.1-amd64.iso` |
| Size | 1,374,388,224 bytes |
| SHA-256 | `fcb04757be7955d069154429e12bb122a20d36ee806d8b5cec5761e7ad4a4ef5` |
| Format | hybrid ISO 9660, BIOS El Torito + UEFI El Torito + hybrid MBR |
| Filesystem inside | squashfs (`live/filesystem.squashfs`), read-only |
| Installed packages in the live root | 1004 |
| Kernel | `6.12.117+deb13-amd64` |
| Initramfs | `live/initrd.img-6.12.117+deb13-amd64` |

## Boot chain

1. Firmware (UEFI or BIOS) starts the ISO.
2. `isolinux` (BIOS) or GRUB EFI (UEFI) loads the kernel and initramfs.
3. Debian live-boot mounts the squashfs and switches to the live root.
4. `systemd` starts the units; `greetd` starts the session directly as `aether`,
   with no greeter and no login prompt.
5. `cage` starts `aether-shell`, which draws the Aether desktop. On VMware's
   virtual GPU the session starts with Mesa's software OpenGL, because the
   vmwgfx driver cannot hand its client buffers to the compositor.
6. If every attempt fails, the session writes the reason to
   `/run/aether-session.log`, runs `aether-doctor`, moves the console to VT2 and
   stays alive. greetd cannot restart it, so the console stays usable.

## Desktop

| Item | Value |
|---|---|
| Shell binary | `/usr/bin/aether-shell` in the image |
| Shell SHA-256 | `ed36623edde9a3227bc348d8e5d40c872c9091357be186b9489c23f9aa4640ad` |
| Compositor | `cage` (kiosk Wayland compositor) |
| Session entry | `/etc/xdg/autostart/aether-shell.desktop`, `/usr/share/applications/aether-shell.desktop` |
| Theme | `/etc/aether/theme.toml` + `/etc/aether/materials.toml` |
| COSMIC | not included in this image (built with `--no-cosmic`) |

## Live system

| Item | Value |
|---|---|
| Hostname | `aether` |
| Live user | `aether`, automatic session, no password prompt at boot |
| Password | Set in the first-boot wizard (`chpasswd`); the lock screen checks it with PAM |
| Groups | sudo, adm, systemd-journal, audio, video, plugdev, users, netdev, render, input |
| Session log | `/run/aether-session.log`, written by the live user |
| Failed session | The reason is written to the session log; console on VT2 logs in by itself |
| Desktop graphics | Hardware OpenGL, then software OpenGL (llvmpipe), then pixman, then each DRM card. VMware GPUs start with software OpenGL |
| Network | DHCP on the first wired interface |

## Build

| Item | Value |
|---|---|
| Command | `bash scripts/build-iso.sh --no-cosmic` |
| Build host | Debian 13 (trixie), native filesystem, 15 GiB RAM, 12 CPUs |
| Tool | live-build 2025, `lb bootstrap`, `lb chroot`, `lb binary` |
| Working copy | project tree copied to a Linux filesystem before the build |

## Checks run before the ISO was accepted

| Check | Result |
|---|---|
| `scripts/check-boot-assets.sh` | 96 passed, 0 failed |
| `scripts/lint-design.sh` | tokens valid |
| Shell unit tests | 579 passed |
| Synthetic-input desktop suite (`aether-shell --test-interactions`) | 392 passed, 0 failed |
| `tests/run-all.sh` | 24 passed, 0 failed, 0 skipped |
| `scripts/check-iso.sh` | all checks passed (boot entries, shell runnable, GPU firmware and Mesa drivers, session fallbacks, panel fixes) |
| Squashfs shell hash vs built binary | equal |

## Reproducibility

The command above rebuilds the same components from this tree. The ISO is not
bit-for-bit reproducible: live-build records build timestamps.

## Not in the image

- No persistence partition or overlay.
- No SSH server.
- No VMware Tools or guest agents.
- No installer (live session only).
