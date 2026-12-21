# AetherOS 0.0.1 — release notes

> **Batch 7 performance pass and fresh ISO — 21 December 2026:** A fresh
> unsigned image was built from commit `c4f1400` on
> `mission/aether-os-2026-12` in WSL Debian 13.5 with rustc 1.89.0 and cargo
> 1.89.0 (requirement: rustc >= 1.87; `snow 0.10.2` needs 1.88/1.89). Image:
> `dist/aetheros-0.0.1-amd64.iso`, **1,804,861,440 bytes**, SHA-256
> `06e2ccdc56066ceae310d3cb16875d15ae5e79353e43fd77e99868d6903c2810`.
> Build exit 0; clean-clone gate 31 passed, 0 failed, 1 skipped; counts PASS
> (46 claims over 16 files); `check-iso.sh` exit 0 (60 PASS, all checks
> passed); `sha256sum -c` OK. Shell SHA-256
> `38d101175bf103cd0716d65bbec1d59ca1d15932610643230ea3880d9258b98d`;
> connect SHA-256
> `6c55d0e5a847fd2361d9475550ba35475c0d2b21401cd3ad7878409ffb860027`.
> The pass cuts Windows-host core startup 1607.8 → 695.2 ms and GUI startup
> 2952.9 → 1584.0 ms; frame pacing is flat, memory is flat, and idle CPU is
> not claimed. Shell tests are 760 passed, 0 failed, 1 ignored across 25
> binaries. **NOT RERUN on this image:** QEMU boot, first-boot lifecycle,
> installed wizard/PAM, Calamares/LUKS, Secure Boot signing, physical hardware
> and COSMIC (`--no-cosmic`). See `docs/LAUNCH_CHECKLIST.md`,
> `release/batch7-2026-12-21/` and `release/perf-2026-12-21/`.

> **Secure Boot signing — 19 December 2026:** The unsigned candidate
> `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f` above is
> unchanged, and `dist/aetheros-0.0.1-amd64.iso` stays the unsigned baseline. A
> signed copy was produced at `dist/aetheros-0.0.1-amd64-signed.iso`
> (1,428,029,440 bytes, SHA-256
> `7ffe0f30f958b71b34b033f88c77b1064f48c63bcfd0e80acc56299ba05a4e05`) with
> additive AetherOS MOK signatures on GRUB, `/boot/grub/efi.img` and the live
> kernels, plus a detached Ed25519 release signature. The vendor chain is a
> Microsoft-signed shim (UEFI CA 2011/2023) plus Debian-signed GRUB and kernel.
> Secure Boot checks passed (12/0), ISO structure checks passed (47), and the
> unsigned baseline and signed copy both reached the live desktop under QEMU/KVM
> OVMF Secure Boot. **Physical Secure Boot, MOK enrolment, installed-system
> Secure Boot and physical hardware are NOT TESTED; the keys are local test
> keys, not a production signing service.** See `docs/SECURE_BOOT_SIGNING.md`
> and `release/secure-boot-2026-12-19/REPORT.md`.

> **Batch B11 handoff — 19 December 2026:** No new image was built after Batch
> B10; the candidate remains `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`
> (1,413,529,600 bytes; `--no-cosmic`; 1093 packages). Batch B11 delivers the
> final handoff report `release/b11-2026-12-19/FINAL_REPORT.md`, the test plan
> and report `TEST-PLAN.md` / `TEST-REPORT.md`, the final host gate (30 passed,
> 0 failed, 0 skipped), docs checks and a fresh QEMU/KVM UEFI live desktop
> smoke check on the candidate. **Release 1 is not qualified:** no physical
> hardware was tested, the unsigned baseline remains unsigned and not
> bit-for-bit reproducible, and the open items remain as listed in the final
> report.

> **Batch B10 update — 19 December 2026:** The image described on this page
> (`fcb04757…`, 15 December 2026) and the B2 candidate stay preserved. Batch
> B10 built a fresh candidate from the B9 tree:
> `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`
> (1,413,529,600 bytes; `--no-cosmic`; 1093 packages; kernel
> `6.12.117+deb13-amd64`); `check-iso.sh` passed 47 checks and the WSL gate
> reported 30 passed, 0 failed, 1 skipped. `scripts/qa-install.sh` passed all
> five QEMU/KVM stages on that ISO and `scripts/qa-perf.sh` measured 4 GB and
> 8 GB profiles (boot to desktop 46.00 s / 46.51 s, idle RAM 577 MB / 603 MB
> PARTIAL, idle CPU 1.81 % / 1.93 % PASS; window cycles and GUI launch not
> measured). **No physical hardware was tested; the image is unsigned and not
> bit-for-bit reproducible.** See `release/b10-2026-12-18/B10_REPORT.md` and
> `design/renders/perf/LINUX_BASELINE.md`.

> **Batch B2 update — 17 December 2026:** The image described on this page
> (`fcb04757…`, 15 December 2026) is preserved unchanged. Batch B2 built and
> tested a newer candidate,
> `8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c`
> (1,375,731,712 bytes; `--no-cosmic`), on WSL Debian 13.5 trixie. QEMU/KVM
> results cover UEFI and BIOS boot, the Welcome wizard, lock-screen
> wrong-password rejection and new-password unlock, and the `nomodeset` failure
> path to a usable VT2 with one session start. **No physical hardware was
> tested.** See `release/b2-2026-12-17/B2_REPORT.md`.

## Batch 7 image (21 December 2026)

| Item | Value |
|---|---|
| File | `dist/aetheros-0.0.1-amd64.iso` |
| Size | 1,804,861,440 bytes |
| SHA-256 | `06e2ccdc56066ceae310d3cb16875d15ae5e79353e43fd77e99868d6903c2810` |
| Shell SHA-256 | `38d101175bf103cd0716d65bbec1d59ca1d15932610643230ea3880d9258b98d` |
| Connect SHA-256 | `6c55d0e5a847fd2361d9475550ba35475c0d2b21401cd3ad7878409ffb860027` |
| Source commit | `c4f1400` (plus the docs commit) |
| Base | Debian 13 (trixie), kernel 6.12.117+deb13-amd64 |
| Desktop | Aether shell under `cage` (COSMIC not included, `--no-cosmic`) |
| Build host | WSL Debian 13.5, rustc/cargo 1.89.0 |
| Verification | `check-iso.sh` exit 0 (60 PASS); gate 31 passed, 0 failed, 1 skipped; QEMU boot NOT RERUN; unsigned |

## Image

Original 15 December 2026 image:

| Item | Value |
|---|---|
| File | `dist/aetheros-0.0.1-amd64.iso` (also in `release/aetheros-0.0.1/`) |
| Size | 1,374,388,224 bytes |
| SHA-256 | `fcb04757be7955d069154429e12bb122a20d36ee806d8b5cec5761e7ad4a4ef5` |
| Shell SHA-256 | `ed36623edde9a3227bc348d8e5d40c872c9091357be186b9489c23f9aa4640ad` |
| Base | Debian 13 (trixie), kernel 6.12.117+deb13-amd64 |
| Desktop | Aether shell under `cage` (COSMIC not included, `--no-cosmic`) |

Check before use:

```bash
sha256sum -c aetheros-0.0.1-amd64.iso.sha256
```

## What was wrong

The December 14 image shipped an `aether-shell` 496 bytes shorter than the one
cargo produced, with bytes missing from the middle. The file still looked like
an ELF, so the old checks passed, and the loader segfaulted on load. cage
reported the dead client as its own exit status, so the screen showed a black
screen or `cage exited with status 139`.

Cause: `scripts/build-iso.sh` ran its CR-stripping `sed -i` over the pattern
`*/usr/bin/aether-*`, which matched the 23 MB shell binary as well as the two
shell scripts. sed treats the binary as text, deletes every CR byte that sits
before a newline byte, and rewrites the file. The first difference from the
real binary is at byte 1,338,048.

Fix in this build:

- the CR pass matches only text files (`*.sh`, `config`, `*.hook.chroot`), and
  the two session scripts are cleaned by name;
- every copy of the shell is compared by sha256 with the cargo output: after
  the build, after install, after the CR cleanup, in the live work tree, and
  inside the finished ISO;
- `scripts/check-iso.sh` runs the shipped shell (`--dump-theme`), and proves
  the GPU firmware, the Mesa OpenGL and Vulkan drivers, the session fallbacks
  and the kernel panel fixes are inside the image.

## Graphics fallbacks

`/usr/bin/aether-session` now tries, each from a clean environment:

1. virtual GPU (VMware, virtio-gpu, QEMU std VGA): software OpenGL first;
2. hardware OpenGL (`WLR_RENDERER=gles2`);
3. hardware OpenGL with `WLR_DRM_NO_MODIFIERS=1`;
4. hardware OpenGL with `WLR_DRM_NO_ATOMIC=1`;
5. Vulkan (`WLR_RENDERER=vulkan`, RADV on AMD, ANV on Intel);
6. software OpenGL (llvmpipe);
7. pixman renderer;
8. each DRM card by name;
9. no input devices.

Every attempt also disables hardware cursors (`WLR_NO_HARDWARE_CURSORS=1`).

The kernel command line carries `amdgpu.dcdebugmask=0x10` and
`i915.enable_psr=0`, which switch off panel self-refresh. On many AMD and Intel
laptops PSR leaves a black screen after the compositor starts even when every
renderer works.

If every attempt fails, the session runs `aether-doctor`, writes
`/run/aether-doctor.log`, moves the console to VT2, and stays alive so greetd
cannot restart it in a loop. `aether-doctor` runs the compositor alone under
every renderer and names the one that returns status 0.

## Proven

- QEMU boot of this image, `-vga std` (bochs-drm, vendor `0x1234`), KVM accel:
  the guest session log shows the `virtual-gpu-llvmpipe` attempt, the shell
  drew the desktop (1280x800), and the monitor screendump shows the Aether
  desktop with the Welcome wizard. Evidence: `evidence/final-desktop.png`,
  `evidence/final-desktop.ppm`, `evidence/qemu-final-serial-clean.txt`.
  Full details: `release/aetheros-0.0.1/BOOT_TEST_REPORT.md` section 3.
- `scripts/check-iso.sh` on this exact ISO: all checks passed.
- `scripts/check-boot-assets.sh`: 96 passed, 0 failed.

## Not proven

- No boot on the Acer or the Asus was run for this image.
- The failure path was not exercised in QEMU: the first renderer worked, so
  `aether-doctor` was not run in the guest. Run `sudo aether-doctor` on a
  machine where the desktop does not start and send `/run/aether-doctor.log`.
- The panel fixes help the symptom; they do not prove the cause on either
  laptop. See `docs/ACER_BOOT_FAILURE.md` section 6 for the commands to run on
  the machine.
