# Batch B2 report — Linux build, QEMU boot, session and failure path

Date: 17 December 2026
Branch: `mission/aether-os-2026-12`
Plan: `docs/ENGINEERING_PLAN.md`, Batch B2

**All results in this report are QEMU virtual-machine observations on one WSL2
Debian 13 build host. No physical hardware was tested. No physical machine or
USB stick was used.**

## 1. Summary

| B2 item | Result |
|---|---|
| Debian trixie build host verified | PASS — WSL Debian 13.5 trixie, kernel `6.18.58.1-microsoft-standard-WSL2`, 12 CPUs, 7764 MiB RAM, `/dev/kvm` writable, QEMU 10.0.13 |
| Old 15 December ISO preserved | PASS — Windows `dist/aetheros-0.0.1-amd64.iso` and `release/aetheros-0.0.1/aetheros-0.0.1-amd64.iso` unchanged, SHA-256 `fcb04757…` |
| Clean-clone Linux build, `--no-cosmic` | PASS — first build produced ISO `3718379b…` (1,374,388,224 bytes); full gate 25 passed, 0 failed, 1 skipped; `check-iso.sh` passed; shell SHA-256 matched |
| Failure-path fix and rebuild | PASS — first `nomodeset` run exposed a real guest defect; wrapper, package list and build script fixed; rebuilt ISO `8b9d117b…` (1,375,731,712 bytes); full gate 25 passed, 0 failed, 1 skipped; `check-iso.sh` passed; shell SHA-256 matched |
| QEMU UEFI boot of final ISO | PASS — OVMF boot reached the Aether desktop and Welcome wizard (1280x800, nonblack 0.9619) |
| QEMU BIOS boot of final ISO | PASS — SeaBIOS boot reached the Aether desktop and Welcome wizard (1280x800, nonblack 0.9619) |
| Welcome wizard and lock screen | PASS in QEMU — wizard account step, lock screen, wrong-password rejection with PAM failure, unlock with the new password |
| Session guest checks | PASS in QEMU — kernel, bochs-drm `0x1234`, greetd active, `systemctl --failed`: 0 loaded units, cage + aether-shell session log |
| `nomodeset` failure path | PASS in QEMU — session log, doctor log (224 lines), console on VT2 (`active=tty2`, `fg=2`), `systemctl --failed`: 0 loaded units, one session start and still one after 8 s, VT2 accepts input and `tty` prints `/dev/tty2` |
| Physical hardware | **NOT TESTED** — no physical machine, GPU, laptop or USB boot was used |

## 2. ISO built

| Item | Value |
|---|---|
| File | `dist/aetheros-0.0.1-amd64.iso` on the WSL host (`/srv/aetheros-b2-20261217/src/dist/`) |
| Size | 1,375,731,712 bytes |
| SHA-256 | `8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c` |
| Shell SHA-256 in squashfs | `4b3c3c727e58eeec090aaf7d6cce4f74e4c39223000b614e87070c46cfc35ec7` (matches cargo output) |
| Kernel | `6.12.117+deb13-amd64` |
| `live/filesystem.packages` entries | 1011 |
| Key packages | `kbd 2.7.1-2`, `greetd 0.10.3-4`, `cage 0.2.0-2`, `live-config 11.0.5` |
| VT tools inside squashfs | `/usr/bin/chvt`, `/usr/bin/fgconsole` (from `kbd`) |
| Build mode | `--no-cosmic`; greetd → `/usr/bin/aether-session` → `cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml` |
| Checksum file | `build/iso.sha256`; full ISO facts in `build/iso-info.txt` |

Preserved images, not overwritten:

| Image | SHA-256 | Where |
|---|---|---|
| 15 December Windows ISO | `fcb04757be7955d069154429e12bb122a20d36ee806d8b5cec5761e7ad4a4ef5` | Windows `dist/` and `release/aetheros-0.0.1/`, untouched |
| First 17 December clean-clone build (pre-fix) | `3718379ba6297ec34456dbd3f8fdbb2ef5e7054dbb261c2721ccbd43ae9cc6d3` | WSL `/srv/aetheros-b2-20261217/src/dist/previous-build-20261217T182638Z/` |

## 3. Build host

Recorded in `host/host-check.txt`, `host/build-host-packages.txt` and
`host/bootstrap.log`:

- Debian GNU/Linux 13.5 (`trixie`), kernel
  `6.18.58.1-microsoft-standard-WSL2`, x86_64, 12 CPUs, 7764 MiB RAM,
  1007 GiB root filesystem with 918 GiB free, `/dev/kvm` writable.
- QEMU emulator version 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1); OVMF 2025.02.
- `live-build 1:20250505+deb13u1`, `debootstrap 1.0.141`,
  `squashfs-tools 1:4.6.1-1`, `xorriso 1.5.6-1.2+b1`, `rustc`/`cargo`
  1.85.1, `just 1.40.0`, `mold 2.37.1`, `clang 19`, `shellcheck 0.10.0`,
  `python3 3.13.5`.
- Existing bootstrap script executed on the host: `bootstrap: 22 passed, 0
  failed`, 35 resolved required packages installed.

## 4. Build history and the defect found by B2

### 4.1 Clean-clone build

A fresh clone of commit `82657fd` on the WSL host was built with
`scripts/build-iso.sh --no-cosmic` (`build/clean-build.log`). It exited 0,
passed `check-iso.sh`, passed the full gate (`run-all: 25 passed, 0 failed, 1
skipped`) and produced `3718379b…`. The session run against that ISO passed
(desktop, wizard, lock screen) and its UEFI/BIOS captures showed the desktop
with the Welcome wizard. The first ISO is kept in the WSL host's
`previous-build-20261217T182638Z` directory.

### 4.2 Genuine guest defect on the `nomodeset` failure path

The first failure-mode run against `3718379b…` exited 0 from the old QA
driver, but its artifacts showed a real image defect; the old driver did not
assert the active console and the old wrapper logged success unconditionally:

- `/sys/class/tty/tty0/active` was still `tty1`; `fgconsole` was not installed;
  `sudo -n chvt 2` failed silently and no VT switch happened.
- The splice `/dev/tty1`/`/dev/tty2` redirects run as the live user and fail
  with `Permission denied` (the console devices are root-owned), so the
  intended failure message was not written.
- The captured screen showed `/usr/bin/aether-session: 33: cannot create
  /dev/tty1: Permission denied` plus one stderr line instead of the recovery
  console message.
- Pre-fix evidence is kept in `qa/prefix-failure/` (`failure-guest-checks.txt`
  has `active=tty1`, `fg=sudo: fgconsole: command not found`; `failure-vt2.png`
  is the VT1 error screen).

This was a guest-side defect, not only a QA-driver problem. It was fixed
because the B2 completion criteria require a usable VT2 on a failed session.

### 4.3 Fixes

- `build/live/config/package-lists/aether-core.list.chroot`: added `kbd` (provides
  `/usr/bin/chvt` and `/usr/bin/fgconsole`). It is not installed as a
  dependency because live-build uses `--apt-recommends false`.
- `build/live/config/includes.chroot/usr/bin/aether-session`:
  - write the VT1 and VT2 failure messages through `sudo -n tee /dev/tty1` and
    `sudo -n tee /dev/tty2`, so the live user can write to the consoles;
  - log "the console is on VT2" only when `sudo -n chvt 2` succeeds; log the
    failure truthfully if the switch fails.
- `scripts/build-iso.sh`:
  - remove the existing `config`, `auto` and optional items under `LIVE_WORK`
    before `cp -a`, instead of copying into an existing directory (which
    created `config/config` and silently left stale config, package lists and
    wrapper in place on an incremental build);
  - clear `chroot_*` and `binary_*` live-build stage markers on each run so
    changed files and package lists are actually rebuilt;
  - use `${LIVE_WORK:?}` in the `rm -rf` paths (ShellCheck SC2115).
- `scripts/qa-b2.py` (new B2 driver): QMP input fixes (`i8042=off,vmport=off`,
  USB tablet selected with `mouse_set`), wizard-before-serial-login ordering,
  a `nomodeset` failure mode that asserts `active=tty2`, `fg=2`,
  `systemctl --failed` clean, `starts=1` before and after 8 s, types `tty` in
  the VT2 console and saves the screenshot.

### 4.4 Rebuild after the fix

After the fixes, the same WSL build host ran an incremental rebuild with the
existing cached chroot (all chroot and binary stages rerun from the freshly
copied live tree; `build/fixed-build.log`). The final ISO is
`8b9d117b…` above. Its log shows:

- `boot-assets: 96 passed, 0 failed`
- `lint-design: PASS (195 checks, 0 warnings)`
- `run-all: 25 passed, 0 failed, 1 skipped` (the skip is the 5 AI
  real-runtime tests when the fetched runtime is absent)
- `check-iso: all checks passed`
- `shell inside the ISO is a complete, runnable binary`
- squashfs contains `/usr/bin/chvt`, `/usr/bin/fgconsole`, and the updated
  `aether-session` lines (`sudo -n chvt 2`, `sudo -n tee /dev/tty2`).

The final ISO is therefore an incremental rebuild over the clean-clone build,
not a second cold build. Both logs are included.

## 5. QEMU environment

Every boot used:

- QEMU 10.0.13, `-machine q35,accel=kvm` (plus `i8042=off,vmport=off` for the
  session and failure modes), `-cpu host`, 4 vCPU, 4096 MiB RAM,
  `-vga std` (bochs-drm, vendor `0x1234`, device `0x1111`),
  `-device qemu-xhci -device usb-kbd,id=kbd -device usb-tablet,id=tablet`,
  `-device virtio-rng-pci`, `-device virtio-net-pci,netdev=n0`,
  `-display none`, `-no-reboot`, `-cdrom <ISO> -boot d` (UEFI and BIOS).
- UEFI used OVMF (`/usr/share/OVMF/OVMF_CODE_4M.fd` + fresh VARS copy); BIOS
  used SeaBIOS.
- Session and failure modes booted the same ISO's extracted `vmlinuz` and
  `initrd` directly with `-kernel`/`-initrd` and
  `console=ttyS0,115200 systemd.show_status=0` so the guest shell is reachable
  over the serial socket for checks. Failure mode appends `nomodeset`.
  Firmware-boot evidence is provided separately by UEFI and BIOS desktop
  captures; the serial guest checks were not taken under firmware boot.

Input blocker resolution: on q35, QMP pointer events first went to the PS/2 and
VMMouse handlers, so the USB tablet cursor moved but clicks did not reach the
Welcome wizard. Session and failure machines now use
`-machine q35,accel=kvm,i8042=off,vmport=off`, and the QA driver selects the
absolute USB tablet with QMP `query-mice` plus HMP `mouse_set <index>`. The
driver also waits for the wizard screenshot before opening the serial login
session, avoiding the greetd/Xwayland startup race. No shell or driver change
was needed for input.

Exact commands are in `qa/<mode>/qemu-command.txt`. The QA script is
`qa/qa-b2.py` (same file as `scripts/qa-b2.py`) and `qa/logs/iso-used.sha256`
records the ISO hash used for every run (`8b9d117b…`).

## 6. QEMU results

### 6.1 UEFI boot (`qa/uefi/`)

- `uefi-desktop.png`: UEFI boot reached the Aether desktop with the Welcome
  wizard; `uefi-result.txt`: `nonblack=0.9619`, `size=1280x800`.
- `uefi-desktop-boot-menu.png`: GRUB boot menu captured during the same run.
- The QA driver waited for the desktop without manual input.

### 6.2 BIOS boot (`qa/bios/`)

- `bios-desktop.png`: BIOS boot reached the Aether desktop with the Welcome
  wizard; `bios-result.txt`: `nonblack=0.9619`, `size=1280x800`.
- `bios-desktop-boot-menu.png`: isolinux boot menu captured during the run.

### 6.3 Session, wizard and lock screen (`qa/session/`)

Screenshots (`1280x800`):

- `session-wizard.png`, `wizard-1-language.png`, `wizard-2-account.png`,
  `wizard-2-typed.png` (account `aether`, password field shows 7 dots),
  `wizard-3-wifi.png`, `wizard-4-privacy.png`, `wizard-5-personalize.png`,
  `desktop-after-wizard.png`.
- `lock-locked.png`, `lock-wrong-password.png` (red error "The password did not
  match this account."), `lock-unlocked.png`.

Guest checks (`session-guest-checks.txt`, `session-result.txt`):

- Kernel `6.12.117+deb13-amd64`; `/dev/dri/card0` with bochs-drm vendor
  `0x1234`; `greetd` active; `systemctl --failed`: `0 loaded units listed`.
- `/run/aether-session.log`: `virtual-gpu-llvmpipe` renderer, then
  `aether-shell 0.1.0 ... size=1280x800`; processes show `greetd` →
  `greetd --session-worker` → `/bin/sh /usr/bin/aether-session` → `cage -s --
  /usr/bin/aether-shell --tokens /etc/aether/theme.toml` → `/usr/bin/aether-shell`.
- Wizard changed the shadow hash away from the live default (`aether:` with a
  yescrypt `$y$j9T$…` hash); `/home/aether/.config/aether/` contains
  `session.json` and `shell.toml`.
- Wrong password: screenshot shows the error and log contains
  `auth: pam_authenticate failed: 7: Authentication failure`.
- New password: desktop returns; pixel diff vs before lock is `0.0003`;
  locked diff vs before lock is `0.1819`.

The test password used by the QA script is `b2pass7`; wrong-password input was
`wrongpass`. These are QEMU test values only.

### 6.4 `nomodeset` failure path (`qa/failure/`)

`failure-guest-checks.txt`, `failure-result.txt` and `failure-vt2.png` show:

- `/run/aether-session.log` starts once
  (`aether-session: start 2026-12-17T18:32:36Z user=aether tty=/dev/tty1`),
  tries renderers, reports `Found 0 GPUs` / `Failed to open any DRM device`,
  runs `aether-doctor`, and records `the console is on VT2; the session stays
  alive so greetd does not restart it`.
- `/run/aether-doctor.log` exists, is 224 lines (`/run/aether-session.log` is
  6255 bytes), and ends with the expected
  `cage-with-true status=1` / `cage-with-shell status=1` results for a guest
  with no DRM device.
- `vt`: `active=tty2`, `fg=2`.
- `getty@tty2.service`: active (running), autologin session on tty2.
- `systemctl --failed`: `0 loaded units listed`; `greetd` active.
- Processes stay `greetd` → `greetd --session-worker` → `/bin/sh
  /usr/bin/aether-session`; no cage/aether-shell process and no restart loop.
- `starts=1` before the wait and `starts_after_wait=1` after 8 seconds.
- `failure-vt2.png` is the 720x400 text console on VT2; it visibly shows the
  recovery message (`AetherOS: the desktop did not start.`, `Reason: the
  desktop session could not start (last cage status 1)`, log path, diagnosis
  and retry commands), the automatic login shell `(live)aether@aether:~$`,
  and the typed command `tty` with output `/dev/tty2` (proving the VT2 console
  is usable).

The pre-fix failure artifacts in `qa/prefix-failure/` show the earlier
`active=tty1` result; they are retained to document the defect and the fix
above.

## 7. What was not tested / remains open

- **No physical hardware was tested.** Nothing here is a physical-hardware
  result; hardware, GPU, touchpad, Wi-Fi, audio and suspend remain unverified.
- No installer, persistence, LUKS2, Secure Boot signing or COSMIC session was
  tested or built (COSMIC is excluded by `--no-cosmic`).
- UEFI and BIOS runs prove the desktop and Welcome wizard appear under firmware
  boot; the serial guest shell checks (session/failure) used direct-kernel
  boot of the same ISO's kernel and initrd, not a firmware-booted serial
  console.
- The final ISO was an incremental rebuild over the clean-clone build after the
  failure-path fix, not a second cold clean-clone build.
- The final ISO file remains on the WSL host at
  `/srv/aetheros-b2-20261217/src/dist/aetheros-0.0.1-amd64.iso`; the Windows
  `dist/` ISO remains the untouched 15 December image `fcb04757…`. Evidence is
  committed under `release/b2-2026-12-17/`.

## 8. Evidence index

```
release/b2-2026-12-17/
  B2_REPORT.md
  host/
    host-check.txt, build-host-packages.txt, bootstrap.log
  build/
    clean-build.log, fixed-build.log, iso-info.txt, iso.sha256
  qa/
    qa-b2.py
    logs/{uefi,bios,session,failure}-run.log, iso-used.sha256
    uefi/{uefi-desktop.png, uefi-desktop-boot-menu.png, uefi-result.txt, qemu-command.txt}
    bios/{bios-desktop.png, bios-desktop-boot-menu.png, bios-result.txt, qemu-command.txt}
    session/*.png, session-result.txt, session-guest-checks.txt, serial.log, qemu-command.txt
    failure/{failure-vt2.png, failure-result.txt, failure-guest-checks.txt, serial.log, qemu-command.txt}
    prefix-failure/{failure-vt2.png, failure-guest-checks.txt, qemu-command.txt}
```

## 9. Commands used

On the WSL Debian host (`/srv/aetheros-b2-20261217/src`):

```bash
bash scripts/bootstrap-debian.sh                      # host check, 22 passed
LIVE_WORK=/srv/aetheros-b2-20261217/live bash scripts/build-iso.sh --no-cosmic
sha256sum dist/aetheros-0.0.1-amd64.iso
python3 /srv/aetheros-b2-20261217/qa/qa-b2.py uefi    /srv/aetheros-b2-20261217/src/dist/aetheros-0.0.1-amd64.iso /srv/aetheros-b2-20261217/qa/uefi
python3 /srv/aetheros-b2-20261217/qa/qa-b2.py bios    /srv/aetheros-b2-20261217/src/dist/aetheros-0.0.1-amd64.iso /srv/aetheros-b2-20261217/qa/bios
python3 /srv/aetheros-b2-20261217/qa/qa-b2.py session /srv/aetheros-b2-20261217/src/dist/aetheros-0.0.1-amd64.iso /srv/aetheros-b2-20261217/qa/session
python3 /srv/aetheros-b2-20261217/qa/qa-b2.py failure /srv/aetheros-b2-20261217/src/dist/aetheros-0.0.1-amd64.iso /srv/aetheros-b2-20261217/qa/failure
```

`qa/logs/iso-used.sha256` records that all four runs used
`8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c`.
