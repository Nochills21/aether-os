# AetherOS feature inventory

Everything the repository builds, and whether a person can reach it on the
desktop. Reconciled 23 December 2026 against the recovery branch and tracked package inputs.

How each app was checked: the shell was started with nothing seeded (the same
state a fresh machine has), the window was opened, and the result was looked
at. Each app was also put through the automated overlapping-text check at
1280×720, 1920×1080 and 1440×900 at 2×. "Not tested on hardware" means the
check ran on the Windows build of the shell, not in a booted ISO. The next
ISO's end-to-end test covers those.

## Apps in the launcher (21)

| App | What it does on a real machine | Status |
| --- | --- | --- |
| Zen-Lite | Aether browser management UI that currently launches the external Firefox ESR process; its tab/session model is not synchronized with the engine and it is not yet a custom Zen fork. | In launcher and dock; real integration is open |
| Files | Browse and preview files; the context menu can open items, copy paths, open containing folders and move selected items to Trash. Undo/Redo is available with Ctrl+Z / Ctrl+Shift+Z while Files is focused. Rename and copy/move between folders remain unavailable in the visible interface. | In launcher and dock |
| Tasky | Native task app: lists, Today, Upcoming, Starred, due dates, priority, steps, repeating tasks, notes. Saved on this computer. | New. In launcher and dock |
| Calendar | Month view and local events/reminders, also exposed through the desktop calendar panel. | In launcher; widget opens the calendar panel |
| Settings | 12 pages: appearance, display, sound, network, power, pointer, keyboard, accounts and others. | In launcher and dock |
| Aether Terminal | Built-in terminal. | In launcher and dock |
| Aether Store | Installs apps through apt or Flatpak when they are present. | In launcher and dock |
| System Monitor | Processor, memory, storage, processes. | In launcher |
| Network | Wi-Fi, Ethernet, VPN, DNS and proxy, diagnostics, through NetworkManager. | In launcher; opens from the top-bar Wi-Fi icon |
| Displays & Audio | Screens, scale, outputs, volume. | In launcher; opens from the top-bar volume icon |
| Aether Power | Battery, power profiles, what is using power. | In launcher; opens from the top-bar battery icon |
| Aether Hardware | Devices and drivers, Bluetooth. | In launcher |
| Aether Recovery | Read-only system diagnostics, independent backups and restores, plus recovery-boot tools. Snapshot creation and rollback are available only on supported Btrfs, NixOS or atomic foundations; the current ext4 image has no system-snapshot or A/B rollback support. | In launcher; ext4 snapshot rollback unavailable |
| Aether AI | The on-device assistant. | In launcher |
| Weather | Forecast for a chosen place (needs internet). | In launcher |
| Aether Connect | Pairs with other AetherOS computers on the same network and sends files between them (`aether-connect` ships in the image). There is no phone app yet. | Brought back today |
| Aether Spaces | Activity profiles (Study, Work, Gaming…) that keep their own window layout and pinned apps. | Brought back today |
| Activity | A searchable history of what was opened, recorded on this computer only, with a switch to stop and clear it. | Brought back today |
| Aether Gaming | Finds Steam games and Proton, and turns on the gaming power profile. Shows "no games found" when there are none. | Brought back today |
| Aether Dev | Finds Git projects and installed toolchains, and runs build and test commands. | Brought back today |
| Trash | Restore or permanently delete trashed files. | In launcher |

Planned image package outside the shell: **Neritium** (music player). The recovery build now stages pinned v1.2.29 with SHA-256 verification; clean ISO installation and launch verification are pending. The **AetherOS graphical installer** uses Calamares.

## Built but kept out of the launcher

| App | Why it stays out |
| --- | --- |
| Aether Organization | A school/company admin console. It has no server to talk to, so on a personal computer it can only say "this device is not managed". |
| Aether Image Builder | Builds custom AetherOS images for organizations. Its window draws badly on a fresh machine (heading over heading, empty panes). It needs a rework before anyone should see it. |
| Aether Flow (Skills) | Automations. The engine plans steps and records what they would do, but nothing applies those steps to the real system yet. Showing it would mean showing buttons that do nothing. |
| Aether Hub | A developer overview (frame timings, permission counts, internal actions). Useful for debugging, not for everyday use. |

These four are still in the code. They can be opened by name from the
command palette (Ctrl+K).

## System pieces

| Piece | Status |
| --- | --- |
| Session (greetd → labwc → Aether shell) | Previously booted on the Zenbook with ISO 4e8150b. The current recovery branch has not yet been booted as a fresh ISO or revalidated on the physical machine. |
| Lock screen | Fixed today: no longer asks for a password on an account that has none. |
| Power menu (Lock, Sign out, Restart, Shut down) | New today. |
| First-run setup (account, password) | Exists. Wi-Fi step and online accounts are still to do. |
| Graphical installer with disk picker | Calamares is in the image. Fixed today: "Install AetherOS" now opens it instead of the text installer. Not tested on hardware. |
| Dual boot with Windows | os-prober added and turned on, so GRUB lists Windows after the install. Not tested on hardware. If Windows uses BitLocker, shrink its partition from Windows first and use manual partitioning in the installer. |
| Text installer (`aether-installer`) | Kept as the fallback. Erases a whole disk only. |
| Rescue boot entry (`aether-rescue`) | In the image. |
| Diagnostics (`aether-doctor`) | In the image. |
| Boot menu and splash | The recovery branch restores the two-piece Aether mark in the boot splash. The full boot-menu palette and end-to-end boot appearance still need screenshot and live-boot review. |
| Zenbook Wi-Fi and screen brightness | Wi-Fi/firmware remains unverified. A shared writable AMD/sysfs backlight fallback is implemented on the recovery branch; a fresh ISO and physical ASUS brightness test are still required. |
