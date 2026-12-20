# AetherOS VM validation

## Run of 2026-12-20, ISO `aetheros-2026-12-20-63a2511.iso`

- ISO: `dist/aetheros-2026-12-20-63a2511.iso`, sha256 `2ba1c1b64bb9a2b6e53ee00d51e26c69186cf9cfc889b5f72195afedfbda1e6c`, built from commit 63a2511.
- Build: the full test gate and the ISO's own checks passed.
- VM: VMware Workstation, `AetherOS-Val2` (UEFI, 8 GB, 1280×800), driven over VNC. The VM has no sound card configured.
- Time spent: about 10 minutes, ending at 20:10 UTC. The owner set a hard stop for this session, so this was a smoke test, not the full end-to-end pass.

| Area | Result | Evidence |
|---|---|---|
| Boot menu | PASS | Violet splash with the AetherOS mark; five entries; "AetherOS Live (amd64)" boots |
| First-run setup | PASS | Steps 1 to 4 shown; the password was set to an 8+ character test value; the network step reports "This computer is connected." |
| Desktop | PASS | Sidebar, clock, calendar, system monitor and dock all drawn at 1280×800, with no overlap seen |
| Control Center | PASS with a bug | Network, Bluetooth, volume ("No sound output found", because the VM has no sound card), brightness ("can't be changed from here", as expected in a VM) and night light all show. **Bug:** the Night light caption sits under the All settings and Power buttons |
| Power menu | PASS | Lock, Sign out, Restart and Shut down tiles |
| Launcher | PASS | 20 AetherOS apps plus Office and Media; "32 applications" |
| Tasky | PASS | Opened from the dock; adding "Test Aether" with Enter shows the task with its detail pane |
| Lock screen | PASS | Super+L locks; the password set in setup unlocks it. This was the old sign-in bug |
| Install AetherOS | **FAIL** | Calamares opens, then stops with "Calamares Initialization Failed: bootloader-config could not be loaded" |
| Neritium | **FAIL** (build) | Not in this image. The build copied the .deb but no package list named it, and live-build only installs local packages that a list names |
| Sign-in screen (installed system) | UNVERIFIED | Needs a finished install |
| Dual boot, os-prober | UNVERIFIED | Needs a finished install next to Windows |
| Wi-Fi join in setup | UNVERIFIED | The VM has wired networking only |
| Brightness on the Zenbook | UNVERIFIED | Needs the hardware |

## Fixes made after this run (they need the next ISO)

1. Installer: `bootloader-config` is not part of Debian's calamares package; it comes from calamares-settings-debian. It is removed from `etc/calamares/settings.conf`. GRUB for EFI and BIOS, shim and efibootmgr are already in the image, so the bootloader module needs nothing installed before it runs. `tests/test_install.py` now asserts that the module is not in the sequence.
2. Control Center: the panel is taller (452 → 528, still capped by the screen height), so the Night light caption clears the bottom buttons.
3. Neritium: the WSL build script (`/srv/aether-desk.sh`, outside the repository) now writes `config/package-lists/aether-extra.list.chroot` from each extra .deb's package name.
