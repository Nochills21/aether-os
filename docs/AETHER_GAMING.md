# Aether Gaming

Aether Gaming is an optional first-party window for playing, configuring and
measuring Linux games without turning AetherOS into a launcher. It reads the
Steam libraries that already exist, uses Steam's own Proton and per-game
`compatdata` prefixes, and adds approval-gated launch profiles, Gaming Mode,
controller inspection and MangoHud frame-time analysis.

It starts nothing at login. Opening `--screen gaming` (or the **Aether Gaming**
launcher entry) is the opt-in. There is no separate store, account, background
service or overlay process owned by Aether.

![Aether Gaming overview](../design/renders/live/gaming-overview-1280x800.png)

## What was built

| Area | Implementation |
| --- | --- |
| Platform | Steam, Proton, GE-Proton, Wine, UMU, DXVK, VKD3D-Proton, GameMode and MangoHud detection; package-manager install plans for tools that are not Steam-managed |
| Library | `libraryfolders.vdf` and `appmanifest_*.acf` reads across every Steam library; installed apps, size, last played, build ID, per-app prefix, compatibility report and launch profile |
| Launching | `steam -applaunch <appid>` with an approval card; optional GameMode wrapper and MangoHud environment; no shell interpolation |
| Compatibility | Per-game user report (`Unverified`, `Reported working`, `Reported issues`, `Won't launch`); Steam's Proton choice is shown, not rewritten |
| Performance | Gaming Mode, platform power profile selection, GameMode scheduling hints, overlay fields, frame limit, refresh-mode changes, background-workload policy |
| Frame evidence | MangoHud CSV import; average FPS, 1% low, 0.1% low, median/P95/P99 frame time, stutter share, CPU/GPU utilization when logged, frame-time graph |
| Controllers | `/proc/bus/input/devices` discovery, read-only `evtest` button test, stored 12-role mapping profile |
| Privacy | Per-app Steam `compatdata` prefixes; no merges; anti-cheat and DRM limits stated; no security protection is disabled |
| Interface | Six native GPU-painted sections: Overview, Library, Performance, Controllers, Runtimes, Compatibility |

## Current upstream state and packaging

Checked against upstream releases and distribution documentation on
**2026-12-07**. Distribution versions can lag; the window reports what is
actually installed rather than assuming these versions.

| Component | Current state on 2026-12-07 | How Aether handles it |
| --- | --- | --- |
| Steam | Native Steam client and Flatpak data directories are recognised | Reads the library; does **not** install games or download Proton |
| Proton | Valve's Proton 11.0-3 (24 Nov 2026) | Detected under `steamapps/common`; Steam remains the manager |
| GE-Proton | GE-Proton 11-15 (30 Nov 2026), bundling DXVK 3.2 | Detected under `compatibilitytools.d`; outside Steam the supported path is UMU |
| Wine | Distribution Wine, standalone | Optional package install; not used to launch Steam games |
| UMU Launcher | `umu-run`, the supported way to run Proton outside Steam inside the Steam Linux Runtime | Detected; package install offered only where the distribution packages it |
| DXVK | 3.2 (26 Nov 2026), Direct3D 8–11 to Vulkan | Reported as bundled with Proton; not separately replaced |
| VKD3D-Proton | 3.1 (28 Oct 2026), Direct3D 12 to Vulkan | Reported as bundled with Proton; not separately replaced |
| GameMode | 1.8.2 in current Fedora packaging | Package install; user must be in `gamemode` for governor/priority access |
| MangoHud | 0.8.4 (May 2026; 0.8.4 in Ubuntu and Arch at the time of writing) | Package install plus 32-bit companion where available; overlay/logging through environment |

Packaging details Aether uses:

- **Arch:** `steam`, `wine`, `umu-launcher`, `gamemode` + `lib32-gamemode`,
  `mangohud` + `lib32-mangohud`; `multilib` must be enabled for the 32-bit
  packages.
- **Debian/Ubuntu:** `steam-installer`, `wine`, `gamemode`, `mangohud`.
  Ubuntu's MangoHud documentation notes that the Steam snap bundles an
  experimental MangoHud and that normal MangoHud may not activate there.
- **Fedora:** `steam`, `wine`, `gamemode`, `mangohud`; install the `.i686`
  variants for 32-bit games.
- **openSUSE:** package names are probed, but Aether intentionally has no
  hard-coded assumption beyond the distribution package manager it found.
- **UMU:** packaged on Arch as `umu-launcher`; other distributions may require
  the upstream release. Aether does not silently download a binary.
- **Proton, GE-Proton, DXVK and VKD3D-Proton:** not installed by Aether. Proton
  is a Steam-managed runtime; GE-Proton belongs in `compatibilitytools.d` or is
  used through UMU. Replacing translation layers inside a prefix is not a
  supported Aether action.

Primary sources:

- Valve Proton releases: <https://github.com/ValveSoftware/Proton/releases>
- UMU Launcher: <https://github.com/Open-Wine-Components/umu-launcher>
- GE-Proton 11-15 / DXVK 3.2: <https://www.gamingonlinux.com/2026/11/ge-proton-11-15-out-with-dxvk-v3-2-and-numerous-bug-fixes-for-windows-games-on-steamos-linux/>
- DXVK releases: <https://github.com/doitsujin/dxvk/releases>
- VKD3D-Proton releases: <https://github.com/HansKristian-Work/vkd3d-proton/releases>
- Arch GameMode: <https://wiki.archlinux.org/title/GameMode>
- Arch MangoHud: <https://wiki.archlinux.org/title/MangoHud>
- Fedora performance monitoring: <https://docs.fedoraproject.org/en-US/gaming/monitoring>
- Ubuntu MangoHud with Steam: <https://ubuntu.com/docs/steam/howto/configure-mangohud>

## Game library

The engine parses Valve KeyValues directly rather than shelling out to a
library tool. It reads:

- `~/.local/share/Steam/steamapps/libraryfolders.vdf`,
- the Flatpak Steam data directory when present,
- every `path` found there,
- `steamapps/appmanifest_*.acf` in each library,
- `steamapps/compatdata/<appid>` existence.

Runtime manifests (`Steam Linux Runtime`, `Proton`, `Steamworks Common
Redistributables`) are filtered out. Up to 80 games are listed, sorted by last
played. A game's folder, application ID, size, update build and prefix are
shown. Aether does not invent store metadata, play time or a compatibility
rating.

**Launching.** Selecting a game and pressing Launch opens an approval card with
the exact argv. The command is a direct `env` invocation, not a shell string:

```
env MANGOHUD=1 \
  MANGOHUD_CONFIG=fps,frametime,frame_timing,position=top-left,font_size=20,output_folder=<log dir>,autostart_log=1 \
  gamemoderun steam -applaunch 1245620
```

- `MANGOHUD`/`MANGOHUD_CONFIG` are only included when both the global overlay
  and the game's profile enable it.
- `gamemoderun` is only included when Gaming Mode, the game profile and the
  installed GameMode agree.
- The Steam client still owns the actual Proton selection, launch options and
  game prefix. Aether does not rewrite `localconfig.vdf` or
  `CompatToolMapping`.
- For a guaranteed per-game GameMode/MangoHud prefix inside Steam, the user can
  add the equivalent Steam launch option themselves. Aether shows the policy
  instead of silently writing it.
- Aether currently launches **installed Steam apps only**. There is no manual
  executable launcher, Heroic/Lutris library import or store integration.

**Compatibility reports.** Aether cannot verify anti-cheat or DRM status from a
local manifest. The game profile therefore starts at **Unverified** and stores
the user's own report. It never upgrades a game to "works" because Proton exists.
The Compatibility section states the limits directly.

## Gaming Mode and performance

Gaming Mode is opt-in and off only when the user turns it off. On an approved
launch it can:

1. switch the platform power profile through `powerprofilesctl` when available;
2. wrap the Steam launch in `gamemoderun` when GameMode is installed;
3. enable the selected MangoHud overlay fields for the child process;
4. apply the stored frame limit through MangoHud;
5. remember the previous power profile.

When the game process exits, Aether restores the previous power profile. A
session ends by process detection (`pgrep` against the installed game folder),
with a 40-second grace period and eight consecutive misses, or by **End
session**. Ending a session restores settings only; it never terminates the
game, Steam or any other application.

The Performance section also provides refresh-rate changes from the compositor's
reported `wlr-randr` modes. Those changes require approval and are not applied
to a running game automatically.

**What it does not do:**

- no CPU/GPU overclocking, voltage, fan-curve or firmware-limit changes;
- no GPU driver "tuning" beyond the platform power profile;
- no killing background applications or discarding unsaved work;
- no compositor bypass, scheduler replacement or custom kernel parameters;
- no refresh-rate guessing when `wlr-randr` reports nothing.

The CPU scheduling preference is GameMode's maintained daemon path (governor,
priority and I/O hints). Without GameMode, Aether leaves scheduling alone rather
than applying an ad-hoc `nice` value. Background workload reduction is limited
to Aether's own polling: Gaming Mode relies on GameMode for the rest, and the
Game window stops its refresh loop while a session is active.

## Measuring frame times

Aether does **not** estimate frame rate from wall-clock animation or from the
desktop compositor. Metrics come from MangoHud's CSV log, written by the game
process. Aether finds the newest CSV under:

```
${XDG_DATA_HOME:-~/.local/share}/aether/gaming/logs
```

The parser locates columns by name (`fps`, `frametime`, `cpu_load`, `gpu_load`)
and computes:

- mean FPS from mean frame time;
- 1% and 0.1% lows from the slow-tail frame times;
- median, P95 and P99 frame times;
- stutter share (frames over 2× the median);
- duration and average CPU/GPU load when those columns exist.

The graph plots the sampled frame-time series. **Input latency is not
measured.** MangoHud does not expose end-to-end input latency, and Aether does
not fabricate a number. Real GPU/CPU utilization is shown only when the log
contains it.

Logging is enabled by the overlay configuration only for launches made through
Aether; a user can also point Aether at an existing MangoHud CSV directory with
`AETHER_GAMING_LOG_DIR`.

## Controllers

Controllers are discovered from `/proc/bus/input/devices`, requiring a known
controller name or a joystick handler, and paired with their `/dev/input/event*`
device. **Test buttons** asks for approval, runs `evtest` read-only, and shows
button press/release names. It does not grab, remap or detach the device.

The mapping profile stores twelve roles (face buttons, bumpers, triggers,
Select/Start, stick clicks) as evdev key codes. Cycling a role changes the
stored profile. Aether explicitly **does not inject a kernel remap**: applying a
mapping system-wide needs Steam Input or a maintained remapper. The profile is
there for the user's tooling and for documentation, not as a hidden virtual
device.

## Privacy, prefixes and security

- Steam already gives each app its own `steamapps/compatdata/<appid>` prefix.
  Aether displays it and refuses to merge prefixes. This separates Windows
  registry and files, but it is **not** a security sandbox: games run as the
  logged-in user.
- Aether does not expose one game's `WINEPREFIX` to another, and does not run
  compatibility tools with elevated privileges.
- Runtime installation uses the distribution package manager and a signed
  repository. Authentication is delegated to `pkexec`; Aether never sees or
  stores a password.
- No operation disables Secure Boot, SELinux, AppArmor, kernel mitigations,
  firewalls or driver signing.
- Anti-cheat that needs a kernel driver or privileged service generally cannot
  run under Proton. DRM may require Steam or a vendor service. Aether says so
  and does not offer a bypass.
- No command is run through a shell. Overlay values are passed as environment
  arguments to `env`.
- Settings live in `$XDG_CONFIG_HOME/aether/gaming.conf` (or
  `~/.config/aether/gaming.conf`), never in a game folder.

## Interface

The window is 1040×680 and resizable, with a native sidebar and content painted
through Aether Flow tokens. The six sections are:

1. **Overview** — readiness, installed-game count, runtime chips, recent games
   and an active-session card.
2. **Library** — game picker, storage/prefix, compatibility report, launch and
   the per-game profile.
3. **Performance** — Gaming Mode, power profile, overlay, frame limit, refresh
   modes and frame-time evidence.
4. **Controllers** — detected devices, button events and stored mappings.
5. **Runtimes** — Steam libraries, all nine platform components, install plans
   and detected Proton builds.
6. **Compatibility** — security limits, prefix isolation, per-game reports and
   what Aether deliberately does not write.

Approval cards appear above the section content. Launch, install, refresh-mode
and controller-test actions all wait for **Approve**. Cancelling runs nothing.

## Tests and verification

Host-verified on the Windows development machine:

- `cargo test --tests` — **544 tests across 21 binaries, 0 failed**, including all
  15 Gaming integration tests.
- `cargo test --test test_gaming` — **15 passed, 0 failed**.
- `cargo run -- --test-gaming` — **63 passed, 0 failed**.
- `cargo run -- --test-dev` — **77 passed, 0 failed** (regression check).
- Six sections plus approval and empty-library states captured at 1280×800 and
  1920×1080 and visually inspected.
- Parser tests cover library paths, manifests, filtering, overlay arguments,
  launch argv, approval ordering, power restoration, frame-time math, controller
  discovery, button parsing, mappings, refresh argv and config round-tripping.
- Tests assert that a launch does no work before approval, uses no shell, never
  invokes `kill`/`pkill`, and restores the previous power profile.

**Not verified on hardware:** this host has no Linux Steam installation, AMD/
NVIDIA GPU, Proton prefix, GameMode daemon, MangoHud runtime, evdev controller
or Wayland compositor. Therefore the following remain unverified in this
environment:

- real Steam game launch and Proton compatibility;
- actual FPS, frame times, 1%/0.1% lows, CPU/GPU utilization or input latency;
- power-profile changes and GameMode governor effects;
- refresh-mode changes on real outputs;
- controller permissions and live `evtest` events;
- anti-cheat/DRM behavior and multiplayer bans;
- package installation on each distribution.

The frame graph in the capture is generated from a CSV fixture, not from this
host's GPU, and is labelled as demo data. No claim of measured gaming
performance is made for hardware that was not available.

## Deliberate limits

- Steam library only; no manual executables or third-party store imports.
- Steam's own compatibility and launch configuration is never rewritten.
- No automatic Proton/GE-Proton downloads or DXVK replacement.
- No kernel-level controller remapping.
- No overclocking, undervolting or fan control.
- No input-latency measurement.
- No anti-cheat workaround and no security-protection bypass.
- No game process termination by Aether.
- Session end is best-effort process detection against the installed game folder.
  If a game relaunches from another directory, use **End session** to restore
  the previous power profile; Aether still closes nothing.
