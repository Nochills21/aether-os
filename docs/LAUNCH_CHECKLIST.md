# AetherOS Launch Checklist — Batch 6

Date: 19 December 2026. Branch: `mission/aether-os-2026-12`.
Image: `dist/aetheros-0.0.1-amd64.iso`, 1,413,529,600 bytes.
SHA-256: `179c912f6c86596af0594995ee87bf0bde8bce19562b06826cc1a8351b1b5fad`.
Image source commit: `56dcb90` (built from a clean clone of that committed
tree). Later QA-script commits `ca527a7`, `adee89c` and the final docs commit
do not change image inputs. Raw evidence: `release/batch6-2026-12-19/`.

## Status against the done-when conditions

| Condition | Result | Evidence |
|---|---|---|
| Fresh ISO builds from the committed tree | **PASS** (exit 0) | `build-summary.txt`; clean clone gate `31 passed, 0 failed, 1 skipped`; `check-iso: all checks passed` |
| Fresh ISO boots QEMU/KVM to the Aether desktop | **PASS** (real UEFI ISO boot through OVMF/GRUB) | `uefi/uefi-results.txt` (3 passed, 0 failed); `uefi/uefi-desktop.png`; `uefi/uefi-desktop-boot-menu.png` |
| Password-free first-boot setup appears once | **PASS** | `live/live-results.txt`: wizard opens on first start; no login prompt; state file absent before completion |
| First-boot setup completes and persists | **PASS** | `live/live-results.txt`: all six steps complete through QMP input; account unlocked with a new yescrypt hash; `shell.toml` saved; cold reboot keeps password and state and does not reopen the wizard (`20 passed, 0 failed`) |
| No Linux/Debian/GNOME/greetd/boot-message branding in normal startup, login and desktop | **PASS for normal UEFI boot and desktop; recovery-console residual noted** | See "Branding" below. Boot menu and desktop screenshots are AetherOS. The VT2 recovery console still prints the kernel's own `Debian` packager suffix. |
| Installed-system wizard/PAM path | **BLOCKED** | See "Installed-system blocker". Not claimed as verified. |
| Launch checklist records evidence and named blockers | **PASS** | This file, `TEST-REPORT.md`, `SECURITY-REVIEW.md`, `release/batch6-2026-12-19/` |
| Fixes committed locally, nothing pushed, `tmp/` not committed | **PASS** | Local commits on `mission/aether-os-2026-12`; `tmp/` remains untracked |

## Executed checks (Batch 6, final image)

| Check | Command | Result | Raw output |
|---|---|---|---|
| Full clean-clone build | `WORK_DIR=/srv/aether-batch6/work LIVE_WORK=/srv/aether-batch6/live bash scripts/build-iso.sh --no-cosmic` | exit 0 | `build-summary.txt`, `clean-clone-gate.log` |
| Host test gate (inside build) | `bash tests/run-all.sh` | 31 passed, 0 failed, 1 skipped (AI symlink tests on Windows) | `clean-clone-gate.log` |
| Boot asset checks | `bash scripts/check-boot-assets.sh` | 218 passed, 0 failed | `boot-assets.log` |
| ISO content checks | `bash scripts/check-iso.sh dist/aetheros-0.0.1-amd64.iso` | exit 0, all checks passed | `check-iso.log` |
| UEFI OVMF/GRUB boot and branding screens | `python3 scripts/qa_batch6.py uefi dist/aetheros-0.0.1-amd64.iso /srv/aether-batch6/qa/uefi` | 3 passed, 0 failed | `uefi/uefi-results.txt`, `uefi/uefi.log`, `uefi/uefi-desktop-boot-menu.png`, `uefi/uefi-desktop.png`, `uefi/uefi-vt2-console.png` |
| Live first-boot lifecycle, persistence, reboot | `python3 scripts/qa_batch6.py live dist/aetheros-0.0.1-amd64.iso /srv/aether-batch6/qa/live` | **20 passed, 0 failed** | `live/live-results.txt`, `live/live.log`, `live/*.png`, `live/serial-*.txt` |
| Installed disk creation (UEFI) | `bash scripts/qa-install.sh dist/aetheros-0.0.1-amd64.iso /srv/aether-batch6/install --only uefi` | **PARTIAL**: check-iso passed; installer completed; installed disk booted; 14 checks passed through `greetd is active`; wrapper stopped during the desktop login check with no exit code | `installed-attempt1/qa-install.log`, `installed-attempt2/qa-install-results.txt` |
| Installed wizard/PAM path | `python3 scripts/qa_batch6.py installed dist/aetheros-0.0.1-amd64.iso /srv/aether-batch6/qa/installed --disk /srv/aether-batch6/install/disk-uefi.qcow2` | **BLOCKED** (two attempts, 0 passed / 1 failed each) | `installed-attempt1/`, `installed-attempt2/` |
| Python syntax | `python -m py_compile scripts/qa_batch6.py` | exit 0 | local run |
| Focused unit tests (final) | `python -m unittest tests.test_install tests.test_rescue tests.test_blueprint tests.test_tracked_assets` | 36 tests OK, exit 0 | `focused-tests-final.log` |
| Windows clean-export regression | `git archive HEAD` LF check failed on `splash.svg` because Windows converted it to CRLF; added `*.svg text eol=lf` in `.gitattributes` (commit `39c0d6d`), then the focused test passed | fixed and retested | `focused-tests-final.log` |

## Live lifecycle evidence (final image)

`live/live-results.txt` records 20 PASS:

- QA-only serial autologin reaches `uid=1000(aether)` with no password; the
  drop-in is gated on `aether.qa=1`.
- The live account is locked before the wizard (`aether L`).
- The persistence volume provides an overlay root.
- First-boot state is absent before the wizard completes.
- `/etc/os-release`, `/etc/issue`, `/etc/issue.net` and `/etc/motd` are
  AetherOS text with no Debian banner.
- No failed systemd units; `greetd` active; one `aether` graphical session;
  `aether-shell` running.
- The Welcome wizard opens without a login prompt; all six steps complete
  through real QMP pointer and key input (language, account, Wi-Fi, privacy,
  personalize, close).
- The account is unlocked (`P`) and its `/etc/shadow` hash is replaced with
  yescrypt (`$y$j9T$...`); closing the wizard saves
  `~/.config/aether/shell.toml`.
- After a cold reboot of the same ISO and persistence volume, the password
  and state persist, the wizard does not reopen (diff vs wizard 0.4438, vs
  desktop 0.0191), and VT2 shows the AetherOS console.

`live-attempt1/` and `live-attempt2/` are kept as evidence of two QA defects
that were fixed: the serial getty drop-in used the stock login option override
and turned autologin into a password prompt; and the QA hash check required
the older SHA-512 prefix instead of Debian's yescrypt hash. The final run is
20/0.

## Branding

Observed in `uefi/uefi-desktop-boot-menu.png`:

- AetherOS splash: "AetherOS / Calm, focused, yours. / AetherOS 0.0.1".
- Menu entries: `AetherOS Live (amd64)`, `AetherOS Live (amd64 fail-safe
  mode)`, `Utilities...`, `AetherOS Rescue (no desktop)`, `AetherOS
  (persistent)`.
- No Debian swirl, no "Debian GNU/Linux", no "Live system" label.

Observed in `uefi/uefi-desktop.png` and `live/first-boot-desktop.png`:
"AetherOS" title, "Welcome to AetherOS", "Install AetherOS" entry. No Debian,
GNOME, greetd or Linux branding is visible in the desktop or login path.

Observed in `uefi/uefi-vt2-console.png` and `live/vt2-console.png`:
`AetherOS 0.0.1`, AetherOS `/etc/issue` text, `aether login: aether (automatic
login)`, `Welcome to AetherOS 0.0.1.` and `(live)aether@aether:~$`.

**Residual:** the VT2 recovery console also prints the kernel's login line,
`Linux aether 6.12.117+deb13-amd64 #1 SMP PREEMPT_DYNAMIC Debian 6.12.117-1
... x86_64`. This is the packaged kernel version string, not a distribution
banner (`/etc/issue`, `/etc/issue.net`, `/etc/motd` are AetherOS). It is
visible only on VT2, not in the normal desktop or boot menu. Replacing it
needs a custom kernel build; recorded as an open branding residual.

The live image ships no boot password: `check-iso` confirms no `user-password=`
in any boot entry. `grub.cfg`, isolinux configs, `.disk/info` and both
splash images are checked by `check-iso.sh` and `check-boot-assets.sh`.

## Installed-system blocker

`scripts/qa-install.sh ... --only uefi` installed AetherOS to
`/srv/aether-batch6/install/disk-uefi.qcow2` (3.5 GB) and passed these checks:

- live serial QA autologin as `aether`;
- `aether-installer --auto --erase-disk --efi` completed (`INSTALL_OK`);
- installed disk boots under OVMF UEFI without the ISO;
- serial login as `alice`;
- passwordless sudo refused; sudo accepts the password; root locked;
- live user `aether` removed; hostname `aether`;
- `BOOTX64.EFI` exists; installed GRUB has `AetherOS Rescue (no desktop)`;
- no `NOPASSWD` rule remains; fstab has `/` and `/boot/efi`; `greetd` active.

The driver then stopped during the desktop login check. The log has NUL bytes
after `greetd is active` and no exit code was written; the cause of the wrapper
stop was not established. Clean output is in
`installed-attempt2/qa-install-results.txt`.

`scripts/qa_batch6.py installed` then booted the same disk twice. Both runs
captured the installed text login screen (`AetherOS 0.0.1 aether tty1`,
`aether login:`) and then failed:

```
FAIL  installed lifecycle completed -- installed-first-boot-desktop: desktop did not appear within 300s (nonblack=0.0010)
```

Attempt 1 used the live QEMU shape (`i8042=off`, USB keyboard). Attempt 2
enabled the PS/2 controller and removed the USB keyboard, keeping the USB
tablet. In both runs, QMP key events did not register at the installed text
login. Earlier B10 runs drove the installed login with HMP `sendkey` and
passed; Batch 6 did not reproduce that input path in this driver.

**Not verified in Batch 6:** installed graphical wizard, installed PAM
wrong/right password feedback, installed saved state after reboot, and runtime
removal of the QA serial/VT2 autologin drop-ins. These remain **BLOCKED**,
not passed. Static checks in `check-iso.sh` confirm the installer and finish
script remove the drop-ins and write `/etc/aether/installed`.

## Security fixes verified in this image

- **M-01 live password:** removed from boot configs; account locked before
  wizard; wizard unlocks it and sets a new hash that survives reboot.
- **M-03 Linux shell build with vendored `quick-xml 0.41`:** compiled in WSL;
  full gate passed; OSV shows no `quick-xml` advisory.
- **M-04 wizard security behaviour (live):** minimum 8 characters, confirm
  field, saved state, wizard stays closed after reboot. Installed PAM path is
  blocked as above. Non-security choices (language, keyboard, Wi-Fi, AI,
  appearance) still are not applied to system configuration.
- **Boot and image blockers found in Batch 6 and fixed:** the branding hook
  lost `LIVE_USER`/`LIVE_UID`; clean clones lost executable bits; the blueprint
  referenced absent paths; GRUB/syslinux still showed Debian and "Live
  system"; the QA serial drop-in broke autologin on the locked account;
  `splash.svg` became CRLF in a Windows `git archive` until `*.svg text
  eol=lf` was added.
- **M-05 log permissions:** static checks pass; runtime log-permission check
  was not separately measured in Batch 6.

## Named blockers and residual risks

1. **Installed wizard/PAM verification — BLOCKED** (see above). Evidence:
   `installed-attempt1/`, `installed-attempt2/`.
2. **`snow 0.10.0` RUSTSEC-2026-0626 — OPEN MEDIUM.** `rustc 1.85.1` cannot
   build the fixed `snow 0.10.2` (needs newer Rust). Read-only evidence in
   `blockers-evidence.txt` and
   `release/security-audit-2026-12-19/osv-results-after-fix.json`. Mitigations
   from `SECURITY-REVIEW.md` remain: one handshake per connection, short-lived
   opt-in listener, 120 s pending cap, random listener code, opt-in files.
3. **Other dependency risk — OPEN.** `curve25519-dalek 4.1.3`
   RUSTSEC-2026-0620 (low, AVX-512 backend not built); unmaintained crates:
   `chrono`, `paste`, `ttf-parser`, `zbus_names`, `zvariant`,
   `zvariant_derive`.
4. **Physical hardware — NOT TESTED.** Secure Boot/MOK enrolment, real
   GPU drivers, Wi-Fi, Bluetooth, audio, suspend/resume, external displays,
   battery, physical install and real firmware are untested.
5. **COSMIC — NOT BUILT.** Image is `--no-cosmic`: cage + Aether shell.
   COSMIC session path is not on this ISO.
6. **Calamares GUI — NOT TESTED.** Calamares is in the image and checked
   statically; no click-through install was run. The text installer was used
   for the installed disk above.
7. **LUKS2, BIOS and installed-persistence regression — NOT RERUN** on this
   image. Live persistence is covered; B10 results are historical evidence.
8. **Reproducibility — NOT MEASURED.** One fresh build; no bit-for-bit repeat.
9. **Aether Connect real two-device pairing — NOT TESTED.**
10. **Open product/security items:** M-08 developer bootstrap rustup checksum;
    M-09 AI AppArmor profile; M-12 firewall UI; M-04 non-security wizard
    choices; VT2 kernel version line with Debian packager suffix.

## Manual checks still needed before launch

Use `docs/FIRST_BOOT_QA.md` on physical hardware: boot menu entries, desktop,
keyboard/touchpad, network, audio, shutdown, rescue entry, installed login and
LUKS2 unlock. None of these physical checks was executed in Batch 6.
