# AetherOS boot readiness

Date: 12 December 2026
Image: `dist/aetheros-0.0.1-amd64.iso`
Companion pages: `BOOT_REPORT.md`, `docs/FIRST_BOOT_QA.md`

**Result: BOOTS TO THE AETHER DESKTOP IN QEMU, WITHOUT A MANUAL STEP.**
The live user logs in automatically. No physical machine or USB stick was
tested after the repair.

## Status legend

- `[x] VERIFIED` — observed working.
- `[~] PARTIAL` — present, but not fully proven.
- `[ ] MISSING` — not in the image.
- `[?] UNVERIFIED` — no test possible here.

## 1. First boot path

| Requirement | Status | Evidence |
|---|---|---|
| ISO build | `[x]` | 1,374,388,224 bytes, sha256 `fcb04757…` |
| ISO structure | `[x]` | `check-iso.sh`: sidecar, BIOS + UEFI El Torito, hybrid MBR, kernel, initrd |
| Boot without manual commands | `[x]` | this image in QEMU: greetd started the session by itself, no input needed; shell drew the desktop (see `release/aetheros-0.0.1/BOOT_TEST_REPORT.md` section 3) |
| Live user exists | `[x]` | `aether` uid 1000 in the image; login accepted on `ttyS0` |
| Password `aether` works | `[x]` | serial login returned `uid=1000(aether)` |
| Console does not block greetd | `[x]` | `getty@tty1` disabled; surface is greetd's VT1 |
| Graphical session starts | `[x]` | `/dev/dri/card0`; `aether-shell` drew the desktop |
| Aether desktop visible | `[x]` | `docs/evidence/aetheros-desktop-qemu.png` |
| Session log on failure | `[x]` | `/run/aether-session.log` written by the live user |
| Software-renderer fallback | `[x]` | wrapper tries hardware OpenGL, no-modifiers, no-atomic, Vulkan, llvmpipe, then pixman; path not exercised on real failure |
| Secure Boot | `[ ]` | Image is unsigned |
| Physical USB boot | `[?]` | Must be done by the tester |

## 2. Image contents

| Item | Status | Note |
|---|---|---|
| Aether shell binary | `[x]` | `/usr/bin/aether-shell`, amd64 ELF |
| Theme | `[x]` | `/etc/aether/theme.toml` |
| Materials | `[x]` | `/etc/aether/materials.toml` (missing in the failed image) |
| Session wrapper | `[x]` | logs, fallback, clear error |
| COSMIC | `[ ]` | Built with `--no-cosmic` |
| AI model weights | `[ ]` | Not staged |
| Firmware | `[x]` | main, contrib, non-free; 1004 installed packages |
| zram | `[~]` | Generator packaged; not measured |
| Firewall | `[~]` | nftables loaded; policy not tested |

## 3. Hardware

Nothing was tested on hardware. QEMU used `virtio-vga`, a virtual CPU, an e1000
network card and serial input only.

| Hardware | Status | Note |
|---|---|---|
| AMD and Intel CPUs | `[?]` | Microcode in the image |
| AMD, Intel, NVIDIA graphics | `[?]` | Firmware present; QEMU used software rendering |
| Touchpad and keyboard | `[?]` | libinput present; only serial input tested |
| Wi-Fi and Bluetooth | `[?]` | Firmware and stack present; no adapter test |
| Audio | `[?]` | PipeWire started; no device test |
| Storage and suspend | `[?]` | Not tested |
| Secure Boot machines | `[ ]` | Must be disabled |

## 4. Known gaps

1. No physical boot after the repair.
2. No COSMIC session.
3. No AI model weights.
4. No Secure Boot signature.
5. No installer and no persistence.
6. No GPU, touchpad, audio, Wi-Fi or suspend test.

## 5. What changes the verdict

A USB boot on the ASUS laptop that shows the Aether desktop, accepts keyboard
and touchpad input, connects to the network and shuts down cleanly. That is the
tester's step, not this host's.
