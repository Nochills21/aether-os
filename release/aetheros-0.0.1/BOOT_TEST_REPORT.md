# AetherOS 0.0.1 — boot test report

Image: `aetheros-0.0.1-amd64.iso`
Size: 1,374,388,224 bytes
SHA-256: `fcb04757be7955d069154429e12bb122a20d36ee806d8b5cec5761e7ad4a4ef5`
Date: 15 December 2026

## 1. Summary

This build fixes a defect that broke every earlier image's desktop, and makes
the graphics startup driver-aware.

| Change | Where |
|---|---|
| The shell binary is no longer corrupted during the build (see section 2) | `scripts/build-iso.sh` |
| Every shell copy is compared by sha256 with the cargo output | `scripts/build-iso.sh`, `scripts/check-iso.sh` |
| Eight renderer attempts, each from a clean environment | `/usr/bin/aether-session` |
| Virtual GPUs (VMware, virtio-gpu, QEMU std VGA) start with software OpenGL | `/usr/bin/aether-session` |
| `amdgpu.dcdebugmask=0x10`, `i915.enable_psr=0` on the kernel command line | `build/live/auto/config` |
| `aether-doctor` runs a renderer matrix and names the working renderer | `/usr/bin/aether-doctor` |
| No login at boot: `greetd` starts the session directly as `aether` | `/etc/greetd/config.toml` in the image |
| A failed session moves the console to VT2, runs `aether-doctor` and stays alive instead of restarting in a loop | `/usr/bin/aether-session` |

**Nobody has booted this image on hardware yet.** The QEMU proof in section 3
shows the desktop up in a virtual machine. It does not prove the desktop on
the Acer or the Asus.

## 2. The defect that broke the desktop

Every image built before 15 December 2026 shipped an `aether-shell` 496 bytes
shorter than the one cargo produced, with the missing bytes taken out of the
middle of the file. The first difference from the real binary is at byte
1,338,048. The file still passed `file` as an ELF, so the old checks passed,
and the loader then segfaulted on load (status 139). cage returns the exit
status of its client, so the screen showed a black screen or
`cage exited with status 139`.

Cause: `scripts/build-iso.sh` ran its CR-stripping pass over

```bash
find ... -o -path '*/usr/bin/aether-*'
```

That pattern matched `/usr/bin/aether-shell` as well as the two shell scripts.
`sed -i` treats the binary as text and deletes every CR byte that sits before a
newline byte, then rewrites the file.

Fix: the pass now matches only text files, and the shell is compared by sha256
at five points, including inside the finished ISO. In this image the shipped
shell has sha256
`ed36623edde9a3227bc348d8e5d40c872c9091357be186b9489c23f9aa4640ad`, the same as
the cargo output, and it runs (`--dump-theme` returns 0).

Verification of the defect on the previous image: the shipped shell was copied
out of the squashfs, hashed, and run. It segfaulted with status 139, and its
bytes differed from the cargo output from byte 1,338,048.

## 3. Checks on this image

| Check | Result |
|---|---|
| `sha256sum -c aetheros-0.0.1-amd64.iso.sha256` | OK, `fcb04757…` |
| `scripts/check-iso.sh` | all checks passed: El Torito and UEFI entries, shipped shell runnable, doctor present, AMD and Intel GPU firmware, radeonsi and iris drivers, swrast, libgallium, RADV and ANV Vulkan libraries, `radeon_icd.json`, cage, all eight session flags, AMD and Intel panel fixes in both `boot/grub/grub.cfg` and `isolinux/live.cfg` |
| Squashfs `/usr/bin/aether-shell` SHA-256 | `ed36623e…`, equal to the cargo output; runs with `--dump-theme` |
| Squashfs `/usr/bin/aether-doctor` | present and executable |
| `scripts/check-boot-assets.sh` | 96 passed, 0 failed |
| `tests/run-all.sh` (in the build) | all passed |
| `scripts/lint-design.sh` | PASS (195 checks, 0 warnings) |

### QEMU boot test — desktop up (15 December 2026, final run)

QEMU ran with `-vga std` (bochs-drm, vendor `0x1234`), the ISO as a CD-ROM, the
kernel and initrd from this image, and the shipped kernel command line. The
accel was KVM (the host has `/dev/kvm`). The run was driven over the serial
console and the QEMU monitor.

Result: the desktop came up and stayed up. The guest session log shows:

```
aether-session: start 2026-12-15T17:34:48Z user=aether tty=/dev/tty1
aether-session: drm nodes: by-path card0
aether-session: gpu card0: driver bochs-drm vendor 0x1234 device 0x1111
aether-session: virtual GPU detected: software OpenGL first (it cannot import client buffers)
aether-session: attempt: virtual-gpu-llvmpipe (LIBGL_ALWAYS_SOFTWARE=1 MESA_LOADER_DRIVER_OVERRIDE=llvmpipe GALLIUM_DRIVER=llvmpipe WLR_RENDERER_ALLOW_SOFTWARE=1 WLR_RENDERER=gles2 WLR_DRM_NO_MODIFIERS=1 WLR_NO_HARDWARE_CURSORS=1)
aether-shell 0.1.0 tokens=/etc/aether/theme.toml version=1.1.0 mode=dark screen=desktop size=1280x800
```

The process list at the end of the run: `greetd` (pid 940), `greetd` session
leader (944), `aether-session` (983), `cage` (1019), `aether-shell` (1078).
The screendump taken at that moment (`evidence/final-desktop.png`) shows the
Aether desktop: top bar, clock and folder widgets, dock, and the centered
"Welcome to AetherOS" wizard dialog with its Next button. The frame is 985,022
non-black pixels of 1,024,000.

Evidence files (in the project `evidence/` folder):

| File | SHA-256 | What it is |
|---|---|---|
| `final-desktop.png` | `f787e80eb174d305de90d5c723fbc347277bc4f270bd3fe2b259bd2449b64c2a` | Monitor screendump of the running desktop, converted from PPM |
| `final-desktop.ppm` | `a328b947d63a36e8cd505014520dbc30c3f1d1a5b5d44571a9f88e3ae5ba5148` | The raw QEMU screendump (1280x800 PPM) |
| `qemu-final-serial-clean.txt` | `c5817da3a6ed7a7fd94e6917d72dde2bbe416f1fe2c7b246b78e759892460134` | Cleaned serial log of the final run, including the guest session log and the process list |

This proof is tied to `aetheros-0.0.1-amd64.iso`, SHA-256
`fcb04757be7955d069154429e12bb122a20d36ee806d8b5cec5761e7ad4a4ef5`. The
`dist/` and `release/` copies are byte-identical (same hash verified).

#### Why the first QEMU runs missed the desktop

The earlier runs booted under TCG (software emulation) without `/dev/kvm`, so
the guest was very slow. In those runs `cage` started but the shell process
only appeared after a long wait, and one run switched the console to VT2 and
back, which stopped the desktop output. The final run used KVM, took no
console action, and the shell started seconds after `cage` and drew the
desktop. So the image itself was not changed for this proof; the test
method was.

The session log also records two harmless notes on this virtual GPU:
`kmsro: driver missing` and `EGL setup failed, disabling glamor`. The shell
still draws under llvmpipe.

The failure path (doctor log, VT2 console, no restart loop) was **not**
exercised in this run, because the first renderer worked. `aether-doctor`
was not run in the guest either; it is proven present and executable in the
image (`check-iso.sh`), and its renderer matrix is checked by the boot-asset
gates. Run `sudo aether-doctor` on a machine where the desktop does not
start and send `/run/aether-doctor.log`.

## 4. What remains unproven

- Boot of this image on the Acer or the Asus.
- That the desktop comes up by itself on real hardware, with keyboard and
  touchpad input.
- That the wizard sets the password, and that the lock screen accepts it
  (the wizard is up in QEMU; its password step was not completed).
- The failure path in a guest: doctor log written, no restart loop, console on
  VT2. `aether-doctor` was not run in the guest.
- BIOS boot of this exact image.
- Audio output, suspend, wireless networking.
- Physical hardware boot and USB writing (not authorised, not done).

## 5. Earlier fault: silent login loop (fixed)

A tester reported a login prompt, a password that was not accepted, and a prompt
that kept coming back.

### Cause

The account and password were correct. The desktop session failed, greetd
started the greeter again, and the greeter cleared the screen. It looked like a
rejected password, in a loop, with no message.

Reproduction: the ISO's kernel was booted with `nomodeset`, so there was no
graphics driver. The session log showed:

```
aether-session: starting cage (hardware rendering)
[ERROR] [backend/backend.c:253] Found 0 GPUs, cannot create backend
[ERROR] [backend/backend.c:428] Failed to open any DRM device
aether-session: cage exited with status 1; retrying with the software renderer
[ERROR] [backend/backend.c:253] Found 0 GPUs, cannot create backend
aether-session: the desktop session could not start (cage status 1)
```

Logging in as `aether` / `aether` on the console worked (`uid=1000(aether)`),
which shows the password was never the problem.

### Fix

| Change | Why |
|---|---|
| `aether-session` sets `WLR_RENDERER_ALLOW_SOFTWARE=1` for the pixman fallback | wlroots refuses the software renderer without it |
| `aether-session` tries each `/dev/dri/card*` device | a machine with two GPUs can list the wrong one first |
| `scripts/check-boot-assets.sh` gates | software rendering allowed, DRM fallback, VMware vendor test, no greeter |
| greetd runs the session directly, with no greeter | removes the login prompt and the loop with it |
