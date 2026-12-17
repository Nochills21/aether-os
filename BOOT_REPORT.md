# AetherOS boot report

Date: 12 December 2026
Image: `dist/aetheros-0.0.1-amd64.iso`

> This report covers the image `0376cf2e…`, which had a login prompt, and is kept
> as history. The 15 December image `fcb04757…` is covered by
> `release/aetheros-0.0.1/BOOT_TEST_REPORT.md` and is preserved unchanged. The
> Batch B2 17 December image `8b9d117b…` is covered by
> `release/b2-2026-12-17/B2_REPORT.md`; it passed QEMU/KVM UEFI and BIOS boot,
> wizard/lock-screen and `nomodeset` failure-path checks. **No physical hardware
> was tested.**
Build host: Debian 13 (trixie) under WSL2, 15 GiB RAM, 12 CPUs
Companion pages: `BOOT_READINESS.md`, `docs/FIRST_BOOT_QA.md`

## 1. Overall result

**THE IMAGE BUILT, BOOTED IN QEMU, LOGGED ITS LIVE USER IN, AND DREW THE AETHER
DESKTOP WITHOUT A MANUAL STEP.** No physical machine or USB stick was used.

| Item | Value |
|---|---|
| File | `dist/aetheros-0.0.1-amd64.iso` |
| Size | 1,369,014,272 bytes (1.27 GiB) |
| SHA-256 | `0376cf2e9222e48dec1c0969c213962b12b43f800cdf9b3df02b8b0d876329c8` |
| Kernel | 6.12.117+deb13-amd64 |
| Installed packages in the live root | 1004 |
| Bootloaders | syslinux (BIOS), GRUB EFI (UEFI) |
| Desktop payload | Aether shell under `cage`; no COSMIC |
| Live user | `aether` / `aether`, created in the image, automatic session |

The previous image (`b50896ea…`) reached a text login and rejected every
password. This report lists the four defects that caused that and the evidence
for each fix.

## 1a. Account input fix in this image

The first-boot wizard painted field values instead of creating text widgets,
so no field could take typing. Tab and Enter were also taken by the text
widget or by the window toolkit's focus order. The wizard now uses real text
fields with a focus ring, its own Tab and Shift+Tab movement, Enter to
continue, and validation only on Next. The message line sits below the
buttons, where it can be read. Verified in QEMU with the release ISO: typing,
caret and selection, Tab between Name and Email, a blocked empty name with a
visible message, the complete wizard through Close, and Settings opening from
the dock. Screenshots: `release/aetheros-0.0.1/evidence/`. The release ISO is
in `release/aetheros-0.0.1/`; the copy in `dist/` is the same file.

## 2. Checks run on this build

| Check | Result |
|---|---|
| `scripts/check-boot-assets.sh` | 56 passed, 0 failed |
| `tests/run-all.sh` | 24 passed, 0 failed, 0 skipped |
| `scripts/check-iso.sh` | structure OK: sidecar, BIOS and UEFI El Torito, hybrid MBR, kernel, initrd, isolinux, grub |
| QEMU boot of the ISO kernel and initrd | live root mounted; `graphical.target`; greetd started the session as `aether` at 21.9 s |
| QEMU serial login | `aether` / `aether` accepted; `uid=1000(aether)`; groups sudo, adm, systemd-journal, audio, video, plugdev, users, netdev, render, input |
| QEMU graphical session | `/dev/dri/card0` present; `aether-shell` drew the desktop; screenshot `docs/evidence/aetheros-desktop-qemu.png` |
| Session log | `/run/aether-session.log` written by the live user, no panic |
| `systemctl --failed` in the live system | 0 units |
| Release ISO in QEMU (final image) | desktop, typing, Tab, validation, full wizard, Settings — `release/aetheros-0.0.1/evidence/` |

The desktop screenshot shows the Aether panel, clock, dock, wallpaper and the
"Welcome to AetherOS" window. It is a real frame from the running image, not a
mock-up.

## 3. Root causes of the failed first boot

### 3.1 The live user did not exist

`live-config` creates the live user in its `0030-user-setup` component. That
component returns early when the `user-setup` package is absent:

```sh
if ! pkg_is_installed "user-setup" || component_was_executed "user-setup"
then
    exit 0
fi
```

`user-setup` was not in any package list, and the image was built with
`--apt-recommends false`, so nothing pulled it in.

Evidence from the old live root:

- `dpkg-query -W user-setup` printed an empty version.
- `/etc/passwd` had no `aether` line, only `root` and `greeter`.
- `/etc/sudoers.d/` held only `README`; `0040-sudo` never ran.

No account means no password can work. greetd's `[initial_session]` also needs
an existing user, so it skipped the desktop and started the greeter.

### 3.2 `user-password=` is ignored by live-config

`build/live/auto/config` passes `user-password=aether`, but the same component
reads only `username`, `user-fullname` and `user-default-groups` from the kernel
command line, then writes a hardcoded hash:

```sh
# Default password is: live
_PASSWORD="8Ab05sVQ4LLps"
```

`perl -e 'print crypt("live","8A")'` returns `8Ab05sVQ4LLps`; the hash for
`aether` is different. Even with `user-setup` installed, the account password
would have been `live`, not `aether`.

### 3.3 getty and greetd fought for VT1

`getty@tty1.service` was enabled by live-build, and greetd was configured with
`[terminal] vt = 1`. The screen the tester saw was an agetty prompt ("AetherOS
0.0.1 aether tty1" from `/etc/issue`, then `aether login:`), not greetd's
greeter and not the desktop.

### 3.4 The shell panicked on a missing asset

With the account fixed, the session still ended. The session log showed:

```
thread 'main' panicked at src/app.rs:554:33:
Aether Flow materials: cannot read /etc/aether/materials.toml: No such file or directory (os error 2)
aether-session: cage exited with status 101
```

`scripts/build-iso.sh` installed `design/theme.toml` but not
`design/materials.toml`. `Materials::locate()` reads the materials file from the
theme's directory, so the shell aborted about eight seconds after start.

## 4. Fixes in this build

| File | Change | Why |
|---|---|---|
| `build/live/config/hooks/live/0100-aether-branding.hook.chroot` | Creates `aether` (uid 1000, home, groups, SHA-512 password hash for `aether`, sudoers rule) in the image | Login works without depending on live-config, and greetd finds its user at any boot order |
| same hook | Disables `getty@tty1`, enables `getty@tty2`, adds `After=live-config.service` to greetd, writes a branded `/etc/issue` with the password and log path | greetd alone owns VT1; a text console stays available on VT2 |
| `build/live/config/package-lists/aether-core.list.chroot` | Adds `user-setup` | live-config's own user component can work |
| `scripts/build-iso.sh` | Installs `design/materials.toml` to `/etc/aether/materials.toml`; fails the build when it is missing | Removes the shell panic |
| `build/live/config/includes.chroot/usr/bin/aether-session` | Logs to `/run/aether-session.log`, sets `XDG_RUNTIME_DIR`, retries with `WLR_RENDERER=pixman`, prints the error and the last log lines on VT1 | No more silent black screen or bare login prompt |
| `build/live/config/includes.chroot/etc/tmpfiles.d/aether-session.conf` | Creates the log file mode 0666 at boot | The live user can write the log |
| `build/live/auto/config` | Failsafe kernel line now carries `username=aether user-password=aether hostname=aether` | The failsafe entry behaved like a different system |
| `scripts/qa-first-boot.sh` | New: boots the ISO, logs in on the serial console, photographs the session, prints the session log | Repeatable first-boot test |
| `scripts/check-boot-assets.sh` | 13 new gates: user creation, getty, greetd order, log file, renderer fallback, materials, failsafe user | These defects now fail the build, not the USB stick |

The password stays `aether` / `aether`, as the release notes state. The live
user gets no password expiry, and sudo is passwordless, as in a normal Debian
live image.

## 5. How the session starts now

1. syslinux or GRUB starts the kernel; live-boot mounts the squashfs.
2. systemd starts `live-config`, then greetd (`After=live-config.service`).
3. greetd opens VT1 and starts `[initial_session]` as `aether`.
4. `/usr/bin/aether-session` starts the Aether shell under `cage`.
5. If cage fails, the wrapper retries with the software renderer, then prints the
   cause and the last log lines on VT1. It never stays silent.

## 5a. VMware Workstation check

On 12 December 2026 the same ISO booted in VMware Workstation 26.0.1 on
Windows: EFI firmware, GRUB menu, kernel, and the Aether desktop with the
first-boot wizard. A mouse click advanced the wizard. DHCP gave the guest
`192.168.69.128` with hostname `aether`. Keyboard input, guest disk read/write,
service checks and the BIOS boot were not completed. Details and screenshots:
`docs/VMWARE_TEST_v0.0.1.md`.

## 6. Remaining problems

- **No physical boot since the fix.** The tester must write this image and boot
  the ASUS laptop. The earlier failure was on that machine.
- **No Secure Boot.** The image is unsigned; Secure Boot must be off.
- **No COSMIC.** The image was built with `--no-cosmic`.
- **No AI model weights.** The local model is absent.
- **Virtual graphics only.** QEMU used `virtio-vga` with software rendering
  (`kms_swrast`). Real AMD, Intel and NVIDIA paths are untested.
- **No input, audio, Wi-Fi, suspend or hotplug test.** Only serial input was
  exercised.
- **Screen size.** The shell opened at 1280x800 in QEMU. Laptop scaling is
  untested.
- **No installer and no persistence.** The image is live-only.

## 7. Build this image

On Debian 13 as root:

```bash
bash scripts/build-iso.sh --no-cosmic
bash scripts/check-iso.sh dist/aetheros-0.0.1-amd64.iso
bash scripts/qa-first-boot.sh
```

`scripts/build-iso.sh` keeps `/srv/aetheros-live` unless `--clean` is given.
live-build skips stages whose `.build` stamps are present; after a hook or
package change, remove the matching `.build/chroot_*` and `.build/binary_*`
entries or use `--clean`. A full run takes about 45 minutes cold; the rebuild
in this report took about 15 minutes with a warm cache.

## 8. Limits of this report

Everything above was observed on the build host or in QEMU, or is marked as not
verified. A QEMU boot is not a hardware boot. The desktop was photographed, but
no keyboard, touchpad, GPU, Wi-Fi or audio device was exercised.
