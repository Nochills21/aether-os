# AetherOS 0.0.1 — known limitations (Batch B10)

Applies to the fresh B10 ISO
(`c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`,
1,413,529,600 bytes). The 15 December list stays in
`release/aetheros-0.0.1/KNOWN_LIMITATIONS.md`.

## Not tested (must not be claimed as working)

- **No physical hardware was tested. Every physical row in
  `docs/HARDWARE_TEST_MATRIX.md` is NOT TESTED.** No physical boot, install,
  USB stick, GPU (AMD/Intel/NVIDIA), Wi-Fi, Bluetooth, audio, microphone,
  touchpad, backlight, battery, suspend/resume, external display, webcam or
  printer run was done. See `HARDWARE_SUPPORT.md`.
- **Secure Boot:** the image is unsigned; no shim or MOK enrolment was tested.
- **Calamares graphical installer:** configuration is present, but the
  click-through and its LUKS flow were not run in headless QEMU
  (TARGET-UNVERIFIED). Only the text installer `aether-installer` path was
  verified in QEMU.
- **Aether Rescue repair branches** (`--repair-*`) and Aether Recovery actions
  against real snapper/restic were not run in the guest (TARGET-UNVERIFIED).
- **Connect with a real second device:** the service is tested with loopback
  processes and `--version`/`devices` in QEMU; no phone or second computer was
  paired, the Connect window was not clicked, and no firewall port was opened.
- **Linux service actions** (NetworkManager, PipeWire, UPower, polkit,
  nftables, AppArmor enforcement, APT in the QEMU guest, Flatpak) remain
  TARGET-UNVERIFIED; the Store APT path was probed on WSL only.
- **AI daemon and model:** not installed; the model is not staged; five
  real-runtime AI tests skip in the gate (host control-plane tests pass).
- **Physical performance, battery life, thermals, suspend and 60 Hz frame
  pacing:** not measured. QEMU uses software rendering, not a GPU.

## Measured QEMU/KVM limitations (see `design/renders/perf/LINUX_BASELINE.md`)

- **Idle RAM is above the 550 MB bench target:** 577 MB (4 GB profile) and
  603 MB (8 GB profile) used (`MemTotal - MemAvailable`) after a 5-minute idle
  window; both are under the 1024 MB hard gate, so the verdict is PARTIAL.
  Sum PSS is 337 MB / 332 MB. The largest consumers are `aether-shell`
  (~112 MB PSS), `cage` (~82 MB) and `Xwayland` (~51 MB) plus the Debian
  service set. No earlier Linux baseline exists, so no regression can be
  computed; the gap to the design estimate (~455 MB) comes from the
  software-rendered compositor stack and services.
- **First renderer attempt segfaults under QEMU `virtio-vga`:** the session
  log shows `virtual-gpu-llvmpipe` crashing with `cage exited with status 139`
  in `libgallium-25.0.7-2+deb13u1.so`; `aether-session` then starts
  `hardware-gles2`, which falls back to Mesa `kms_swrast` and paints the
  desktop. Boot-to-desktop wall clock (46.00 s / 46.51 s) includes that failed
  attempt. The crash is inside Mesa/QEMU software rendering and is recorded as
  a limitation; it is not a physical-GPU result.
- **Window cycles are NOT MEASURED:** `bench/window-cycles.sh` needs a COSMIC
  session with `cosmic-term`/`cosmic-comp`. This image has no COSMIC and runs
  the shell as the single `cage` client, so the script exits with
  `cosmic-term not found` (exit 2) in both profiles.
- **GUI window open latency is NOT MEASURED:** only command launch times
  (`aether-shell --dump-theme`, `aether-connect --version`) were measured;
  opening shell views needs input automation that was not built.
- **Boot numbers exclude firmware/GRUB time:** the profiles used direct kernel
  boot.
- **8 GB profile on a 7.6 GiB host:** runs through lazy KVM allocation; the
  host limit is recorded with the numbers.

## Image and build

- **No persistence by default.** The live image is read-only with an overlay
  in RAM; the optional persistence partition must be created on a disk. The
  live user `aether` has passwordless sudo on the live medium and the fixed
  password `aether` on the serial console; the installer removes the rule, the
  live user and locks root on an installed disk. Do not treat the live
  medium as a secure system.
- **ISO is not bit-for-bit reproducible.** Only one fresh B10 build exists; no
  second build was compared. live-build records timestamps and the Debian
  mirror moves.
- **The desktop session depends on kernel KMS.** If no graphics driver binds,
  the session shows the failure reason on screen, moves the console to VT2 and
  runs `aether-doctor`; `amdgpu.dcdebugmask=0x10` and `i915.enable_psr=0` are
  on the kernel command line but are not proof for any specific laptop.
- **No COSMIC desktop**, no web engine, no voice/screen control, no Arabic
  localisation, no A/B update or AI daemon installation, no signed packages.
- **Open security advisories** (owner and mitigation in `SECURITY-REVIEW.md`):
  `snow 0.10.0` medium (fix needs rustc ≥ 1.87; build host has 1.85.1),
  `curve25519-dalek 4.1.3` low (AVX-512 nightly-only backend), `quick-xml
  0.30.0` high CVSS but build-time only and not reachable at runtime, six
  unmaintained-crate notices. No open critical/high finding.
- **The build host is a 7.6 GiB WSL2 guest.** The Linux gate skipped the 5 AI
  real-runtime tests because the model runtime is not fetched there; the
  Windows host gate runs all sections with no skip.
