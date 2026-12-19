# AetherOS 0.0.1: "Found 0 GPUs" on the Asus Zenbook 14 (Ryzen AI 7 445)

Date: 19 December 2026
Machine reported: Asus Zenbook 14, AMD Ryzen AI 7 445, Radeon 840M (integrated)
Symptom: graphical.target reached, user manager started, cage exits 1 with
`Found 0 GPUs, cannot create backend` / `Failed to open any DRM device` /
`Unable to create the wlroots backend`, through every renderer attempt.

## Outcome on the Zenbook (19 December 2026)

1. The first fixed ISO (kernel 7.3.4 and firmware 20261019 from backports) got
   amdgpu working: card0 and renderD128 appeared. The screen stayed black
   anyway. trixie Mesa 25.0 compiles radeonsi shaders with LLVM 19, and LLVM 19
   rejected the chip with `'gfx1153' is not a recognized processor`. The Vulkan
   attempt then ran forever, logging `Format XR24 ... can't be used with
   modifier INVALID`. Wi-Fi also failed: NetworkManager could not activate
   wpa_supplicant, because it was not installed.
2. Commit cb3cb52 fixed these:
   - Mesa is pinned to trixie-backports 26.1.6, where radeonsi uses ACO.
   - The session stops an attempt that cannot import the shell's buffers.
   - The doctor gives each cage test a fresh runtime directory.
   - wpasupplicant is installed.

   Commit ea30914 makes the build fail unless all of the following hold:
   - Mesa is 26 or newer.
   - radeonsi and RADV both name gfx1153.
   - radeonsi uses ACO.
   - wpa_supplicant is in the image.
3. That ISO (SHA-256 ff6a7354…6b0a94) booted to the Aether desktop on the
   Zenbook at about 19:10 local time, as the owner reported.

## 1. Root cause

Two facts together make the desktop impossible on that laptop with the
image built before this change.

1. **The kernel has no driver for this GPU.** The Ryzen AI 7 445 is a
   Gorgon Point part with a 2+4 core layout and a 4-CU Radeon 840M. The
   kernel's own AMD hardware table lists the sibling Gorgon Point parts
   with that layout (Ryzen AI 5 440/435) and the Krackan Point 2 die they
   come from as **GC 11.5.3, DCN 3.6.0, MP 14.0.5, SDMA 6.1.3**. The image
   shipped Debian trixie's 6.12.117 kernel. Its `amdgpu.ko` declares
   firmware up to `gc_11_5_2_*` and `psp_14_0_4_*` only: no `gc_11_5_3`, no
   `dcn_3_6`, no `psp_14_0_5`. The trixie `firmware-amd-graphics`
   (20250410-2) has none of those files either. So amdgpu cannot bring up
   the GPU and creates no `/dev/dri/card*`.
   *Inference, not yet confirmed on the laptop:* the 445 row is not in the
   kernel table, so GC 11.5.3 is inferred from its die. The laptop's
   `lspci -nnk` and kernel log settle it (section 5).

2. **There is no fallback display device.** Debian builds neither
   `CONFIG_DRM_SIMPLEDRM` nor `CONFIG_SYSFB_SIMPLEFB` (checked in the 6.12
   config inside the ISO and in the 7.3 backports config). The firmware
   framebuffer is driven by `efifb`, which gives `/dev/fb0` only. With no
   GPU driver there is therefore no DRM/KMS device at all.

wlroots (cage 0.2.0, wlroots 0.18.2) shows pictures only through a DRM/KMS
device; it has no fbdev backend. `Found 0 GPUs` is printed by
`wlr_session_find_gpus` when no KMS card can be opened on the seat.

### Why the software fallback could never work

`WLR_RENDERER=pixman`, `WLR_RENDERER_ALLOW_SOFTWARE=1`, llvmpipe and the
other variables choose how a frame is **drawn**. They do not change where
it is **shown**: wlroots still has to scan the frame out through a KMS
device (dumb buffers on `/dev/dri/cardN`). With no KMS device, every
renderer fails in the backend, before rendering is reached. The old session
ran up to 12 cage attempts, each spending wlroots' 10 s "waiting for a KMS
device", and every one failed identically. pixman is a valid fallback only
for a GPU whose KMS works and whose 3D driver does not.

### What was ruled out

| Candidate | Evidence | Verdict |
|---|---|---|
| `/dev/dri` permissions / seat | QEMU runs of the same image: logind session `Seat=seat0 Active=yes Type=tty`, cage opens the card through libseat and draws the desktop | not the cause |
| Module blacklist or `modules_disabled` | `/etc/modprobe.d` blacklists only old fbdev drivers; no sysctl or lockdown setting | not the cause |
| amdgpu missing from the image | `amdgpu.ko.xz` is in the rootfs; it is not in the initrd, which is normal (udev loads it after switch_root) | not the cause |
| Mesa too old for the 840M | Mesa 25.0.7 in the image knows gfx1153 (radeonsi and RADV) | not the cause |
| Boot-order race (driver slower than greetd) | the old session retried for over 2 minutes and never saw a card | not the cause |
| `nomodeset` (fail-safe entry) | gives exactly the reported log in QEMU; on the laptop the boot entry used is unknown | possible on its own, now reported by name |

## 2. The fix

### 2a. Kernel and firmware that know the GPU

| File | Change |
|---|---|
| `build/live/auto/config` | `--backports true` |
| `build/live/config/archives/aether-backports-kernel.pref` (new) | pins `linux-image-*`, `linux-modules-*`, `linux-binary-*`, `linux-base*` and `firmware-*` to trixie-backports (kernel 7.3.4, firmware-nonfree 20261019) |
| `scripts/build-iso.sh` | the finished ISO must contain an amdgpu with `gc_11_5_3` support and the `gc_11_5_3_me` and `dcn_3_6_dmcub` firmware, or the build fails |

Only the kernel and firmware move. Mesa, wlroots, cage, systemd, greetd and
the Aether shell stay on trixie. The backports kernel is signed by Debian
(`linux-signed-amd64`), so the shim and Secure Boot chain is unchanged. The
pin file is also installed in the image, so an installed system keeps
getting kernel and firmware updates from the same suite.

### 2b. A session that names the cause instead of looping

| File | Change |
|---|---|
| `build/live/config/includes.chroot/usr/lib/aether/display-check.sh` (new) | `aether_kms_cards`, `aether_wait_for_kms` (udev settle, then up to 30 s), `aether_display_report` (each PCI display controller: id, bound driver, the module its modalias needs, whether that module is loaded/blocked/failed, kernel lines), `aether_seat_report` (logind session, seat, VT, `/dev/dri`) |
| `build/live/config/includes.chroot/usr/bin/aether-session` | waits for a KMS device before starting cage; with none, logs the report and fails with the exact cause and **starts no cage at all**; if an attempt fails in the backend (`Found 0 GPUs`, `Failed to open any DRM device`, `Unable to create the wlroots backend`, device-take errors) it stops the cascade with the seat facts, because no renderer variable can change a backend failure |
| `build/live/config/includes.chroot/usr/bin/aether-doctor` | includes the display report and skips its cage matrix when there is no KMS device |
| `scripts/check-boot-assets.sh` | gates for all of the above |
| `scripts/qa_display.py` (new) | QEMU/KVM checks: working GPU, `nomodeset`, blocked driver, virtio-gpu |

Unchanged: cage stays the compositor, the Aether shell is the desktop,
greetd starts it with no greeter, the renderer attempts still run when a
KMS device exists, permissions are unchanged, and the failure path still
holds the session (no greetd restart loop), writes `/etc/issue`, switches
to the VT2 recovery console and runs the doctor. The rescue boot entry is
unchanged.

## 3. Test results

Evidence: `release/display-fix-2026-12-19/`. QEMU/KVM, q35, 4 vCPU, 4 GB,
`scripts/qa_display.py`.

### Reproduction on the old image (6.12, old session)

`nomodeset` on QEMU standard VGA (driver bochs blocked, so no KMS device)
gives the reported log exactly: 7 cage attempts (hardware-gles2, no-modifiers,
no-atomic, vulkan, llvmpipe, pixman, no-input), each
`Found 0 GPUs, cannot create backend` / `Failed to open any DRM device` /
`Unable to create the wlroots backend` after a 10 s wait.
(`before-nomodeset-guest-checks.txt`)

### Session fix (old 6.12 ISO with only the three session files replaced)

| Case | Result | Facts |
|---|---|---|
| `nomodeset` | PASS | 0 cage attempts; reason "the kernel was started with nomodeset (fail-safe boot entry), which stops the 1234:1111 GPU driver (bochs) from loading"; console on VT2 with the reason on screen; 1 session start, still 1 after 20 s more; 0 failed units (`nomodeset-vt2.png`) |
| `modprobe.blacklist=bochs` | PASS | 0 cage attempts; reason "driver bochs for 1234:1111 is blocked on the kernel command line"; VT2; no restart; 0 failed units |
| working GPU (std VGA, bochs) | PASS | `display devices: card0`; cage started on the first attempt; desktop drawn at 1280x800 (`working-desktop.png`) |
| working GPU, old ISO (baseline) | desktop drawn | same harness, so the harness itself is sound |

One working-GPU run and one virtio-gpu run under the session fix showed cage
up with a black shell for 300 s. Both ran while the ISO build was using
every CPU core. The same working-GPU case passed when re-run with the
machine idle. The virtio case was not re-run.

### New ISO (kernel 7.3.4 from backports)

`scripts/build-iso.sh --no-cosmic --clean` from commit `ebbf6fa`: exit 0,
all test gates passed (`run-all`, `check-boot-assets`, shellcheck), and
`check-iso: all checks passed`. The new post-build gates also passed: the
amdgpu in the image has GC 11.5.3 support, and the `gc_11_5_3_*`,
`dcn_3_6_dmcub` and `psp_14_0_5_*` firmware is present. The image has
`linux-image-7.3.4+deb13-amd64 7.3.4-1~bpo13+1`, `firmware-amd-graphics
20261019-1~bpo13+1`, Mesa 25.0.7 and cage 0.2.0. GRUB boots
`/live/vmlinuz-7.3.4+deb13-amd64`.

**This ISO was not boot-tested.** The owner chose to test it on the Zenbook
directly, so no QEMU boot of this exact image was run.

ISO: `dist/aetheros-0.0.1-amd64.iso`, SHA-256
`d2ba0390739e77fef85b865d890a3383c2ef715b15e00c172b9d1d094fba3226`,
1,694,498,816 bytes. It is unsigned by the AetherOS MOK (no signing key on
the build host); the Debian shim, GRUB and kernel signatures are intact.

## 4. Remaining limitations

- No physical-hardware result yet, and the new ISO was not boot-tested in QEMU. The session fix is proven in QEMU only; the
  Zenbook test in section 5 is the deciding one.
- Debian ships no simpledrm/efidrm, so a GPU that no kernel driver supports
  still has no desktop. The session now says so precisely and lands on the
  recovery console; it cannot draw without a KMS device.
- The fail-safe boot entry keeps `nomodeset`, so it never starts the
  desktop with this kernel. It reaches the recovery console with that
  reason in under a minute.
- Kernel and firmware now follow trixie-backports, which moves faster than
  stable.

## 5. Test on the Zenbook

1. Write the new ISO to the USB stick and boot **AetherOS Live** (not
   fail-safe).
2. If the desktop appears: on VT2 (Ctrl+Alt+F2) run
   `grep -E 'display devices|attempt|kernel:' /run/aether-session.log | head`
   and `lspci -nnk | grep -A3 -Ei 'vga|display'`, photograph both, then
   Ctrl+Alt+F1 back to the desktop.
3. If it does not: the screen shows the reason on VT2. Photograph it, then run
   `sudo aether-doctor` and photograph the `display:` lines from
   `/run/aether-doctor.log`.
