# AetherOS 0.0.1 — hardware support statement (Batch B10)

**No physical hardware was tested. Every physical row is NOT TESTED.**

This statement describes the fresh B10 ISO
(`c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`,
1,413,529,600 bytes). The test matrix in `docs/HARDWARE_TEST_MATRIX.md`
keeps every physical row **NOT TESTED**; no row moved to PASS or PARTIAL.

## Physical hardware

| Area | Status | Evidence |
|---|---|---|
| Physical UEFI boot | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Physical BIOS/CSM boot | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Physical install (UEFI or BIOS) | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Secure Boot | NOT TESTED | Image is unsigned; `SECURITY-REVIEW.md` |
| AMD GPU (amdgpu) | NOT TESTED | QEMU used virtio-gpu only |
| Intel GPU (i915/xe) | NOT TESTED | QEMU used virtio-gpu only |
| NVIDIA GPU (nouveau or proprietary) | NOT TESTED | No NVIDIA driver in the image |
| Hybrid graphics | NOT TESTED | — |
| Wi-Fi and Bluetooth | NOT TESTED | QEMU used wired user-mode networking |
| Suspend and resume | NOT TESTED | — |
| Audio output, microphone, headphone jack | NOT TESTED | No sound played or recorded |
| Touchpad, keyboard, backlight | NOT TESTED | QEMU used emulated input only |
| External displays (HDMI, DisplayPort) | NOT TESTED | — |
| Battery and charging | NOT TESTED | — |
| Webcam, printer, storage SMART | NOT TESTED | No such device was passed to QEMU |
| USB boot from a written stick | NOT TESTED | Only the ISO file was booted in QEMU |

The image contains amdgpu/i915 firmware and Mesa drivers, and its kernel
command line carries `amdgpu.dcdebugmask=0x10 i915.enable_psr=0`. Their
presence is not a compatibility claim. See `docs/ACER_BOOT_FAILURE.md` and
`docs/HARDWARE_TEST_MATRIX.md`.

## Virtual machines (boot and regression only)

A VM proves that the image boots, installs and runs the desktop in QEMU. It
never proves physical compatibility.

| Check on this ISO | Status | Evidence |
|---|---|---|
| Direct-kernel live boot, 4 vCPU / 4096 MiB, KVM, virtio-vga | Desktop rendered (see baseline) | `design/renders/perf/LINUX_BASELINE.md` |
| Direct-kernel live boot, 4 vCPU / 8192 MiB, KVM, virtio-vga | Desktop rendered (see baseline) | `design/renders/perf/LINUX_BASELINE.md` |
| UEFI (OVMF) install, installed-disk boot, greetd/agreety desktop, cold reboot, LUKS2, live persistence | Passed on this ISO | `release/b10-2026-12-18/regression/qa-results.txt` |
| Best-effort BIOS (SeaBIOS) install and boot | Recorded in the regression log | `release/b10-2026-12-18/regression/qa-results.txt` |
| Live ISO boot under OVMF with desktop screendump | Recorded in the regression log | `release/b10-2026-12-18/regression/qa-results.txt` |
| QEMU/KVM suspend | NOT TESTED | No suspend test exists |

## GPU note for QEMU

In QEMU with `-device virtio-vga` (vendor `0x1af4`, driver `virtio-pci`), the
first session attempt (`virtual-gpu-llvmpipe`) segfaults inside
`libgallium-25.0.7-2+deb13u1.so` (cage exit status 139). `aether-session` then
tries `hardware-gles2`; that attempt starts `cage` + `aether-shell` on Mesa's
`kms_swrast` fallback and paints the desktop. This was seen in both B10 RAM
profiles. It is a QEMU/llvmpipe defect, not a physical-hardware result, and it
is recorded with raw output in `design/renders/perf/LINUX_BASELINE.md`.
