# AetherOS

A Debian 13 based Linux desktop: minimal base, COSMIC Wayland desktop built from
pinned source, a design system enforced by a linter, a local AI assistant, and
A/B atomic updates with rollback.

Status: **M0 done, M1 partial (live ISO boots in QEMU; installer, persistence,
LUKS2 and installed-disk boot verified in QEMU, while Secure Boot and physical
boot are not tested), M3 partial (native shell runs under cage), M2/M7 blocked.** Architecture, tokens, threat
model, AI spec and build harness exist and are checked, and a real Rust shell in
`shell/` renders every screen from `design/theme.toml` and the Aether Flow
material table in `design/materials.toml`, with live theme switching, keyboard
focus and four adaptive rendering modes. Batch B2 (17 December 2026) built ISO
`8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c`
(1,375,731,712 bytes, `--no-cosmic`) on WSL Debian 13.5 trixie and verified it
in QEMU/KVM under UEFI and BIOS: desktop and Welcome wizard, wizard account
setup, lock-screen wrong-password rejection and new-password unlock, and the
`nomodeset` failure path (session/doctor logs, active usable VT2, no restart
loop). The 15 December image `dist/aetheros-0.0.1-amd64.iso` (SHA-256
`fcb04757…`, 1,374,388,224 bytes) is preserved unchanged. **No physical machine
has been tested**; the Calamares graphical installer, Secure Boot,
COSMIC/Wayland, physical hardware and VM benchmarks are not verified. Evidence:
[release/b2-2026-12-17/B2_REPORT.md](release/b2-2026-12-17/B2_REPORT.md),
[release notes](docs/RELEASE_v0.0.1.md),
[boot test report](release/aetheros-0.0.1/BOOT_TEST_REPORT.md) and
[BOOT_READINESS.md](BOOT_READINESS.md). Details are in `MISSION_LOG.md`; the
host report is `docs/HOST_INSPECTION.md`. Batch B3 (18 December 2026) adds
[Aether_OS_Master_Build_Blueprint.md](Aether_OS_Master_Build_Blueprint.md) at
the root as the evidence-based source of truth, checked by
`tests/test_blueprint.py` in the host gate; it keeps installer, persistence,
LUKS2, COSMIC, rescue, the Connect service and all physical hardware as
planned, blocked or NOT TESTED. Batch B4 (18 December 2026) adds
[docs/LINUX_INTEGRATION.md](docs/LINUX_INTEGRATION.md): the feature → service →
command → fallback map, real System Health readers, the Focus schedule and the
Control Centre / Settings → System capability rows. A control whose tool is
missing is disabled with a reason. The Linux probe ran on the WSL Debian host;
the QEMU guest probe of a rebuilt ISO was not run, and no physical hardware was
tested. Batch B7 (18 December 2026) adds the native `aether-connect` service in
`services/aether-connect/`: local-link discovery, Noise IK pairing with a
six-digit code, streamed send/fetch with resume, cancel and SHA-256 checks,
per-device capabilities and revoke, with 24 unit tests (B9 adds three) and a two-process
loopback test (host and WSL Debian 13.5). A repacked image passed
`scripts/check-iso.sh` (35 checks) and a QEMU/KVM guest ran `aether-connect
--version` and `devices`. A fresh full live-build and a real second device were
not tested. Batch B8 (18 December 2026) adds installability: a repacked ISO
(`c6376d7f…`, 1,495,924,736 bytes) with the text installer `aether-installer`,
Calamares 3.3.14 configuration, live persistence (`AetherOS (persistent)` boot
entry), optional LUKS2 root encryption, an installed GRUB `AetherOS Rescue (no
desktop)` entry, and desktop/Welcome `Install AetherOS` entries.
`scripts/qa-install.sh` ran in QEMU/KVM on that image: UEFI and best-effort
BIOS installs, installed-disk boot under OVMF with the greetd/agreety desktop
login, cold-reboot file persistence, live persistence across reboot (saved
file, NetworkManager profile and shell setting), LUKS2 passphrase unlock, and
a live desktop screendump; `scripts/check-iso.sh` passes 47 checks,
`tests/test_install.py` passes 11 tests and `scripts/check-boot-assets.sh`
passes 197 checks. The ISO was a repack of the B2/B7 image, not a fresh full
live-build; physical installs, the Calamares GUI/LUKS flow and Secure Boot are
not tested. Batch B9 (18 December 2026) is the security hardening and review
batch, recorded in [SECURITY-REVIEW.md](SECURITY-REVIEW.md): Connect
discovery/pairing/transfer hardening, runtime-assembled redaction fixtures, a
`gitleaks` clean scan with documented allowlists, `osv-scanner` advisories
classified with owners (no open critical or high finding), an extended threat
model, and the `tests/test_no_kiln_klim.py` exclusion check in the gate. The B9
source changes are not in the repacked B8 ISO. Batch B10 (19 December 2026) is
performance, regression and release qualification: a fresh full live-build of
the B9 tree produced ISO `c9ce2080…` (1,413,529,600 bytes, 1093 packages,
kernel `6.12.117+deb13-amd64`, `check-iso.sh` 47 checks passed, WSL gate 30
passed / 0 failed / 1 skipped), which passed all five `scripts/qa-install.sh`
QEMU/KVM stages (UEFI install, installed login and reboot persistence,
LUKS2, BIOS best effort, live OVMF desktop). `scripts/qa-perf.sh` measured
4 GB and 8 GB profiles in QEMU/KVM: boot to serial login 29.49 s / 30.16 s,
boot to painted desktop 46.00 s / 46.51 s, 5-minute idle RAM 577 MB / 603 MB
(PARTIAL: above the 550 MB target, under the 1024 MB gate) and idle CPU
1.81 % / 1.93 % (PASS). Window cycles and GUI window launch were not measured
(`window-cycles.sh` needs COSMIC; the image runs cage). Release artefacts are
in `release/b10-2026-12-18/` and the baseline is
`design/renders/perf/LINUX_BASELINE.md`. **No physical hardware was tested;
the image is unsigned and not bit-for-bit reproducible.** Batch B11
(19 December 2026) closes the handoff: `TEST-PLAN.md`, `TEST-REPORT.md` and
[release/b11-2026-12-19/FINAL_REPORT.md](release/b11-2026-12-19/FINAL_REPORT.md)
record the final status, final host gate (30 passed, 0 failed, 0 skipped),
docs checks and a fresh QEMU/KVM UEFI live desktop smoke on the candidate ISO
`c9ce2080…`. No image or source code changed after B10. **Release 1 is not
qualified:** physical hardware is NOT TESTED, the image is unsigned, and the
open items are listed in the final report.

Secure Boot signing follow-up (19 December 2026): the unsigned baseline
`dist/aetheros-0.0.1-amd64.iso` (`c9ce2080…`) is unchanged, and a signed copy
`dist/aetheros-0.0.1-amd64-signed.iso` (`7ffe0f30…`, 1,428,029,440 bytes)
keeps the Microsoft-signed shim and Debian-signed GRUB/kernel chain and adds
AetherOS MOK signatures on GRUB and the live kernels plus a detached Ed25519
release signature. `scripts/check-secure-boot.sh` passed 12/12 and
`scripts/check-iso.sh` passed 47 checks; QEMU/KVM OVMF Secure Boot booted both
the unsigned baseline and the signed copy to the live desktop. **Physical
Secure Boot, the MOK enrolment screen, installed-system Secure Boot and
physical hardware remain NOT TESTED; the keys are local test keys, not a
production signing service.** See `docs/SECURE_BOOT_SIGNING.md` and
`release/secure-boot-2026-12-19/REPORT.md`.

## Liquid Desktop

The shell now carries the full Aether Flow desktop, not only the material table:
three generated wallpapers (Aether Flow, Copper Dusk, Quiet Meadow) cached per
appearance; a clean shortcut grid with a desktop context menu, optional clock
widget and a hide-icons action; and a glass Dock that floats or spans the screen
on any of four edges, compact or expanded, with animated hover enlargement,
pinned dots and running indicators plus its own context menu. Window frames fade
in and out, snap to the left/right half or the top edge, tile into columns, and
belong to one of up to eight virtual desktops, each with its own windows and
frames, through a short transition. Panels cover notifications with quick
settings, a real month calendar, volume/brightness overlays, an Alt+Tab
switcher and a lock screen.

## Desktop redesign (22 December 2026)

The 22 December pass on branch `mission/aether-os-2026-12` rebuilds the desktop
to the owner's reference: dark navy wallpaper with one violet ribbon and a
centered glowing faceted A (no ring), 44 px top bar (brand left; Wi-Fi, volume,
battery, date/time right), Home/Trash/Apps desktop icons, 580×470 lower-left
launcher (search, 140 px sidebar, 4×3 grid), three stacked right cards (clock,
calendar, system monitor with CPU/RAM/Disk sparklines), floating pill dock with
launcher tile, divider and workspace tile, 132×44 bottom-right pill (moon, bell,
chevron) and the tracked bottom-left caption. Icons use one owned 24-grid glyph
set plus squircle jewel tiles; window title bars and Control Center share the
glass material; auto scaling now caps by density and a 1280×800 logical floor
and re-fits open windows.

- Run: `scripts/run-shell.sh` or `shell/target/release/aether-shell.exe` as above.
- Verify: `node .unlazy/verify.mjs scale|layout|icons|design|tests|captures` (working file kept untracked) and `aether-shell --test-interactions`.
- Evidence: `docs/REDESIGN_AUDIT_2026-12-22.md`, `docs/REDESIGN_SYSTEM_2026-12-22.md`, `docs/REDESIGN_CHROME_AUDIT_2026-12-22.md`, `docs/REDESIGN_TEST_PLAN_2026-12-22.md`, `docs/REDESIGN_TEST_REPORT_2026-12-22.md`, `docs/REDESIGN_SHIP_2026-12-22.md`, and review frames in `release/redesign-2026-12-22/after/`.
- In-app chrome: every app shell (Dev, Gaming, Network, Display & Audio, Organization, Builder, Skills, Hub, Terminal, Timeline, Calendar, Weather, Trash, Tasky, Shortcuts, Groups, Monitor and Settings) now uses the shared glass tokens and paint path; see `docs/REDESIGN_CHROME_AUDIT_2026-12-22.md`.
- Deploy: none. This is a native desktop shell in the repo, not a hosted site; no secrets, analytics or accounts change. Nothing is committed or pushed from this pass; working files stay untracked.
- Rollback: discard the working-tree edits on `mission/aether-os-2026-12` (`git restore shell/src README.md docs/IMPLEMENTATION_ROADMAP.md docs/AETHER_DEV.md docs/AETHER_GAMING.md docs/AETHER_DISPLAY_AUDIO.md docs/HOST_INSPECTION.md`, then remove new `shell/src/redesign.rs`, `shell/src/icons.rs`, `docs/REDESIGN_*_2026-12-22.md` and `release/redesign-2026-12-22/` if a full rollback is wanted), or reset the branch to `ef3c941`.
- Accounts: local profiles and PAM authentication are unchanged; the top-bar brand opens the existing account/session menu.
- ISO: rebuilt from commit `4ca0259` on 22 December 2026 (`dist/aetheros-0.0.1-amd64.iso`, 1,804,861,440 bytes, SHA-256 `d4f5eee056fd4bad589a77618785aa3966a82f6ffa8c2393f235c18aca171356`); `check-iso.sh` passed. See `docs/REDESIGN_SHIP_2026-12-22.md`. Not booted; unsigned `--no-cosmic`.

## Aether Hub

One new window, `WindowId::Hub`, holds the second wave behind eleven sections:
Home, Files, Clipboard, Apps, Focus, Automate, System, Look, Access, Studio and
Developer. It opens from the palette command "Aether Hub". The sections run on
library modules in `shell/src/` (file manager, clipboard, app library, focus,
automations, health, theme studio, widgets, profiles, accessibility, privacy,
extensions, console, updates, capture, displays, audio) and reach the shell
through the Intelligence Layer: an action registry with argument checks and
grants, and an event bus that workflows subscribe to.

New windows: a command palette with system-wide search, an activity timeline,
window groups, a shortcut editor and Aether Terminal. The terminal runs real
commands through the platform shell, streams stdout and stderr, shows an exit
code, keeps tabs, history and aliases, and asks before a destructive command.
Session restore is on by default and can be switched off from the palette or
the terminal.

Keyboard: `Ctrl+K` palette, `Ctrl+Alt+Enter` terminal, `Ctrl+N` notifications,
`Ctrl+Shift+A` activity, `Ctrl+Shift+G` window groups, `Ctrl+Alt+T` tile,
`Ctrl+Alt+L` lock, `Ctrl+Alt+V` clipboard history, `Ctrl+Alt+↑/↓` volume, `Ctrl+Alt+←/→` brightness,
`Ctrl+Alt+Shift+←/→` snap, `Ctrl+Alt+Page Up/Down` desktops, `Ctrl+1..4`
desktops, `Alt+Tab` switcher, `Esc` closes panels, and the lock screen needs the account password (Windows or PAM) before it opens. All of
these can be changed in the shortcut editor.

```bash
scripts/run-shell.sh --dock left --dock-style taskbar --dock-size compact
scripts/run-shell.sh --wallpaper dusk --widgets --hide-icons
shell/target/release/aether-shell.exe --state S --write-state --dock right --wallpaper meadow
```

## What is verified right now

```bash
scripts/build-shell.sh              # cargo build --release (needs rustup + a linker)
scripts/run-shell.sh --capture-all design/renders/live   # every capture setup in one session
scripts/run-shell.sh --bench-glass 300                    # CPU paint per glass mode
shell/target/release/aether-shell.exe --bench-frames 600 --report design/renders/perf/FRAME_PACING.md
powershell -File scripts/measure-gpu.ps1                  # frame pacing + real GPU counters
shell/target/release/aether-shell.exe --state S --print-state  # saved appearance readback
shell/target/release/aether-shell.exe --glass-status         # blur request vs support per material
python scripts/measure-contrast.py --write design/renders/live/CONTRAST.md
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/measure-shell-idle.ps1
bash scripts/measure-memory.sh 19 current      # cold, multitasking, idle and the process tree -> design/renders/perf/MEMORY.md
bash scripts/lint-design.sh         # 208 contrast/scale/type/radius checks -> PASS
python tests/test_contrast.py       # 7 unit tests -> OK
python tests/test_materials.py      # 6 Aether Flow material tests -> OK
python tests/test_state_persistence.py  # 4 restart/readback tests -> OK
shell/target/release/aether-shell.exe --test-interactions  # 537 synthetic-input assertions
shell/target/release/aether-shell.exe --observability-demo # uptime, frame and command time, memory, trace
shell/target/release/aether-shell.exe --compat-demo      # compatibility levels and an exported hardware report
shell/target/release/aether-shell.exe --modules-demo     # module rows, one switch off, the refused open, saved state
python tests/test_interactions.py   # fails when an interaction assertion regresses
python tests/test_design_renders.py # 5 layout-proof tests -> OK
bash scripts/check-packages.sh      # 104/104 names resolve in trixie -> PASS
bash tests/run-all.sh               # everything that works on any host
```

The design direction is in `docs/DESIGN_DIRECTION.md`: warm graphite and paper
surfaces, one copper accent, IBM Plex, borders instead of shadows. The screens
are laid out from the same tokens as 57 SVG proofs in `design/renders/`, and the
native shell's own captures are in `design/renders/live/` (248 captures: every
screen at 1280x800 and 1920x1080, light theme, 2x, hover, pressed, Tab focus,
per-app empty/approval/no-hardware states, Zen-Lite's six places and browser
states, Aether Organization's six administration places plus approval, BYOD,
exam and personal-mode states, Aether Image Builder's eight places plus
blocked, ready, custom, publish, deploy-failed and rollback states, one Control Center per glass mode, reduced
transparency, higher contrast, a forced-blur fallback, a same-process theme
switch, and the Liquid Desktop set: dock on all four edges, taskbar and compact
modes, three wallpapers, clock widget, hidden icons, notification center,
calendar, lock screen, app switcher, tiling, snapping, workspaces and OSD). The material contract is `design/materials-spec.md`; the paint path,
persistence, frame-pacing and GPU evidence are in
`design/rendering-architecture.md`, with raw tables in `design/renders/perf/`. Offscreen captures
prove the widgets and layout; they are not desktop screenshots. The AI package
has its own suite; see `ai/README.md`.

## What is not verified

Not verified on physical hardware: physical boot, physical installs, Wi-Fi,
Bluetooth, touchpad, audio, suspend, external displays and Secure Boot. The
15 December ISO booted in QEMU/KVM, not on a physical machine. Still unverified
on Linux: COSMIC/Wayland, the Calamares graphical installer and its LUKS flow,
portals, the AI daemon and every memory and CPU number. Frame time and input latency are unmeasured. They are labelled NOT
TESTED, BLOCKED or UNVERIFIED in every document that mentions them.

## Layout

```
Aether_OS_Master_Build_Blueprint.md  evidence-based master blueprint: architecture, status, gaps, ecosystem, roadmap
ARCHITECTURE.md            boot chain, disk layout, services, memory budget
MISSION_LOG.md             milestone status, commands, blockers, next steps
design/theme.toml          the only place colour, type, spacing, radii live
design/materials.toml      Aether Flow materials: opacity, border, blur, fallback
design/materials-spec.md   material roles, modes, fallback and accessibility
design/rendering-architecture.md  paint path, persistence, pacing and GPU evidence
design/renders/perf/        FRAME_PACING.md (600 frames/mode) and GPU.md counters
design/tokens-spec.md      token semantics and the contrast contract
design/renders/            57 layout proofs plus a contact sheet
design/renders/live/       248 captures from the compiled shell (offscreen)
design/renders/proof/      token-edit proof (accent + radius changed at runtime)
shell/                     native shell: tokens, widgets, screens, capture
scripts/run-shell.sh       build/run/capture the shell
docs/DESIGN_DIRECTION.md   Quiet Precision: identity, 14 screen specs, states
scripts/render-screens.py  deterministic layout proofs from the tokens
tests/test_design_renders.py  fails when a proof drifts from the tokens
docs/ADR.md                17 architecture decisions with alternatives and costs
docs/INSTALL.md            installer, live persistence, LUKS2 and recovery guide
docs/THREAT_MODEL.md       assets, adversaries, mitigations, residual risks
docs/AETHER_AI_SPEC.md     AI V1 capabilities, injection defence, eval plan
docs/AETHER_ORGANIZATION.md  modes, console, policy trust, offline cache, BYOD, limits
docs/AETHER_ORGANIZATION_BUILDER.md  editions, image specification, release gate, channels, limits
docs/IMPLEMENTATION_ROADMAP.md  the 23 specifications mapped to milestones, modules, tests and status
scripts/check-roadmap.py   fails when the roadmap cites a missing specification, module or test
docs/HOST_INSPECTION.md    M0 inspection of this machine
scripts/lint-design.sh     design gate
scripts/build-iso.sh       reproducible ISO build (Debian 13, root)
scripts/vm-run.sh          QEMU/KVM at 4 vCPU / 4 GB / VirtIO
bench/                     idle 60 s window, 100 window cycles
tests/                     unit tests + static gate
build/live/                live-build config, package lists, chroot hooks
```

## Build (requires Debian 13)

```bash
sudo scripts/bootstrap-debian.sh   # installs and verifies the build host
sudo scripts/build-iso.sh
scripts/vm-run.sh --disk
```

The bootstrap is not tested yet; `docs/RUNBOOK_BUILD_HOST.md` covers getting a
trixie host, what the script changes, and the expected first-run failures.

The build runs the design gate and the static gate first, then builds COSMIC at
`epoch-1.12.0`, then `lb build`, then writes a sha256 next to the ISO. It refuses
to run on a non-trixie host rather than producing a subtly wrong image.

## Continuous integration

`.github/workflows/gate.yml` runs on every push and pull request. It installs
the Rust toolchain and the desktop libraries egui needs, builds the shell in
release mode, then runs `bash tests/run-all.sh`. The gate's exit status is the
job's exit status: a failed check fails the pipeline.

Local equivalent:

```bash
cd shell && cargo build --release && cd ..
bash tests/run-all.sh
```

### Documented counts are checked

`python tests/check_counts.py` recomputes every number this repository quotes
and fails when a document disagrees. It runs inside `tests/run-all.sh`, so the
CI gate covers it.

| Count | Measured from |
| --- | --- |
| 786 shell tests, 25 test binaries, 0 failures | `cargo test --tests` |
| 537 on Windows, 536 on Linux synthetic-input assertions | `aether-shell --test-interactions` |
| 248 live captures, 249 files | `design/renders/live/` |
| 21 browser captures | `design/renders/live/browser-*.png` |
| 57 SVG layout proofs | `design/renders/*.svg` |
| 17 architecture decisions | `docs/ADR.md` headings |
| 14 screen specifications | `docs/DESIGN_DIRECTION.md` headings |
| 195 design lint checks | `scripts/lint-design.sh` |
| 23 specifications, 131 paths | `scripts/check-roadmap.py` |
| 143 AI tests (2 symlink tests skip without symlink privilege; 5 real-runtime tests skip without the fetched runtime) | `ai/tests` suite |
| 111 organization, 118 builder, 130 connect, 63 gaming, 77 dev, 105 hardware, 50 store, 117 recovery self-test checks | `aether-shell --test-*` |

The checker also fails when a quoted count is deleted, and when a measured
value is not stated in any document. Counts may not be removed to pass it.

## Principles

- Mature upstream components over new ones we would have to maintain.
- One token file, generated per toolkit, gated by a linter.
- Measured numbers or no numbers.
- No telemetry, no ads, no uploads without an explicit action.
- Nothing destructive outside a VM.
