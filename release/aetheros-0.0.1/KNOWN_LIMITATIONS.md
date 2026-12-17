# AetherOS 0.0.1 — known limitations

## Not implemented

- **No persistence.** Every boot starts clean. There is no overlay, no saved
  home directory and no option to keep files between boots.
- **No installer.** The image is a live session only. It does not install to a
  disk.
- **No SSH server.** Remote login is not possible.
- **No VMware Tools.** VMware cannot run guest commands, read files or take a
  guest screenshot. Time is not synced by VMware.
- **No COSMIC desktop in this build.** The desktop is the native Aether shell
  under `cage`.
- **No audio test.** The image contains the normal Debian audio stack, but
  sound output was not played or measured.
- **No wireless test.** Wi-Fi fields exist in the wizard, but no wireless
  hardware was tested.
- **No suspend or hibernation test.**
- **Only x86-64.** No arm64 image.

## Boot verification

- The desktop, the first-boot wizard, input, one application launch and a
  clean shutdown were seen in VMware Workstation 17 (UEFI, VNC display of the
  headless VM) and in QEMU with UEFI. The screenshots are in `evidence/`.
- BIOS boot of this exact image was not run.
- **No physical machine was booted.** The image contains the drivers and firmware
  for common graphics cards, but a real laptop or desktop was not tested.
  The December 15 image also fixes a build defect that corrupted the shipped
  shell binary; see `docs/RELEASE_v0.0.1.md`.

## Graphics

- **The desktop needs a kernel graphics driver (KMS).** If the kernel cannot
  drive the GPU, no Wayland compositor can start. The login screen then shows
  `AetherOS: the desktop session could not start` and the path of the session
  log. A text console is available on Ctrl+Alt+F2.
- **VMware's virtual GPU needs software OpenGL.** vmwgfx exports the client
  buffers in a form the compositor cannot import, so every GPU client is
  dropped and the screen stays black. The session detects this and restarts the
  shell with Mesa's software rasterizer (llvmpipe). The desktop works, but it
  is drawn on the CPU: it is slower, and video playback is not smooth. The same
  fallback covers other drivers with the same defect.
- **Virtual machines without 3D acceleration** were not tested. The image tries
  software OpenGL on a virtual GPU first, then hardware OpenGL, then Vulkan,
  then llvmpipe, then the pixman renderer, then each DRM card.
- **Laptops were not tested.** The kernel command line disables panel
  self-refresh (`amdgpu.dcdebugmask=0x10`, `i915.enable_psr=0`), which fixes a
  black screen after the compositor starts on many AMD and Intel laptops. It
  is not a proof for any one machine. See `docs/ACER_BOOT_FAILURE.md`.
- **Hybrid NVIDIA laptops** were not tested. The image has no NVIDIA driver;
  it relies on the kernel driver that binds the display adapter.

## Behaviour to know

- **No login prompt at boot.** greetd starts the session as `aether` directly.
  The account name is fixed in this live image; the first-boot wizard only sets
  its password, and that password is what the lock screen checks. Anyone at the
  machine can use the desktop, so do not treat it as a secure system.
- If the desktop session fails, the reason goes to `/run/aether-session.log`,
  the console moves to VT2 by itself, and `aether-doctor` writes the graphics
  facts to `/run/aether-doctor.log`. The session stays alive on purpose: if it
  exited, greetd would start it again every 15 s and take the console back. To
  try again, run `sudo systemctl restart greetd`.
- The unit that starts the desktop is `greetd`, not `display-manager`. The
  `display-manager` alias belongs to gdm, lightdm and sddm, so
  `journalctl -u display-manager` is empty on AetherOS. Use
  `journalctl -b -u greetd`.
- When the desktop does not start on real hardware, read
  `docs/ACER_BOOT_FAILURE.md`: it lists the commands that name the cause.
- The account step in the wizard accepts only the account that exists in the
  image, `aether`. A live image cannot rename the account that its running
  session already uses.
- The image is read-only. Nothing you make in a session survives a reboot.

## Build

- The ISO is not bit-for-bit reproducible; build timestamps differ.
- The build needs a native Linux filesystem; a Windows drive cannot host the
  live-build chroot.
