# MISSION LOG

Status vocabulary: **PASS** (verified here), **FAIL** (verified broken), **PARTIAL** (some of
it verified), **BLOCKED** (cannot proceed without something outside this machine), **NOT TESTED**
(written, not run).

Last updated: 19 December 2026.

## Compacted state (this session — Aether OS original design identity directive; Mission 24 started)

Directive received and applied: Aether OS must develop and maintain its own original visual identity across all remaining missions (Missions 24–56). The directive forbids visual imitation of macOS, iOS/iPadOS, Windows, ChromeOS and other established desktop systems, and requires an Aether-native design system (color, typography, iconography, spacing, surfaces, borders/shadows, corner geometry, animation, window/panel behavior, interaction states, component conventions) before new visual features, with per-mission visual QA (rendered inspection, mouse+keyboard, window sizes, alignment/spacing, consistency, accidental-similarity checks, regression fixes).

What was reviewed this session:
- 8 docs read: `docs/DESIGN_DIRECTION.md`, `docs/ADR.md`, `docs/AETHER_AI_SPEC.md`, `docs/AETHER_STORE.md`, `docs/AETHER_ORGANIZATION.md`, `docs/AETHER_ORGANIZATION_BUILDER.md`, `docs/IMPLEMENTATION_ROADMAP.md`, `docs/HOST_INSPECTION.md`.
- Design source of truth re-read: `design/theme.toml`, `design/materials.toml`, `design/materials-spec.md`, `design/tokens-spec.md`, `design/rendering-architecture.md`.
- Shell design layer read: `shell/src/tokens.rs`, `shell/src/materials.rs`, `shell/src/fonts.rs`, `shell/src/branding.rs`, `shell/src/widgets.rs`, `shell/src/app.rs`, `shell/src/screens/settings.rs`, `shell/src/screens/menus.rs`, `shell/src/screens/launcher.rs`, `shell/src/screens/assistant.rs`, `shell/src/screens/skills.rs`, `shell/src/screens/organization.rs`, `shell/src/screens/welcome.rs`, `shell/src/screens/browser.rs`, `shell/src/connect.rs`.
- `design/renders/` index read: 57 SVG/proof PNGs (app-window, assistant, connect, control-center, desktop, files, first-boot, hardware, installer, launcher, lockscreen, menus, monitor, notifications, panel-dock, power, recovery, settings, store) at 1280x800 / 1920x1080 / 2560x1600, plus `design/renders/live/` (248 captures in 249 files) and `design/renders/proof/` and `design/renders/perf/`.

Current Aether design identity (live, as implemented and documented):
- Art direction: "Quiet Precision" — warm graphite/paper grounds, one copper accent, IBM Plex Sans + Plex Mono, 1 px borders instead of shadow stacks, typography doing the hierarchy work. Name is old and stable; it predates this directive.
- Color: dark graphite `#11100E` base → `#302B25` top layer with a brown undertone (not blue-black); light uncoated paper `#F1EAE0` base; copper accent `#D18F5F` / `#8A4F26` at ~25° hue; linter rejects accent hue in the 250–330° violet band. Status colors (danger/success/warning/info) are separate from the accent and paired with words/shapes.
- Type: IBM Plex Sans UI (400/500/600), Plex Mono for paths/versions/shortcuts/metrics; scale [12,13,15,17,20,26,34]; body 15/22, caption 12, meta 13, window title 17, heading 20, section 26, display 34 (installer/first-boot only); floor 12 px.
- Spacing: 4 px grid, 8 px rhythm from 16 up (4,8,12,16,24,32,48,64); window padding 24, panel 16, sidebar 240 (Files) / 260 (Settings) / 188 (Organization rail) / 196 (Spaces) / 208 (Settings sidebar) — the last two are narrower than the settings spec and are the visible inconsistency to note.
- Surfaces/corners: tonal + 1 px border; no blur/translucency as default (Aether Flow materials are available and pre-composed fallback is documented, but the shipped identity is flat surfaces + border); windows/dialogs 12 px, menu/popover/card 8 px, control/input 4 px, thumbnail 2 px, switch/chip/avatar full. Shadow capped at 2 px, under floating window only.
- Motion: 90 ms hover, 140 ms panel/dialog/night-light opacity, 220 ms window/workspace; reduced-motion = opacity-only. Tooltips own the 650 ms delay; focus ring 2 px at 1 px offset, visible only after Tab.
- Icons: monochrome 1.5 px stroke, 16-cell glyph grid in `widgets.rs` (Icon set: Files, Settings, Monitor, Aether, Wifi, Search, Lock, Close, Grid, Folder, Doc, Check, Chevron, Network, Drive, Sun, Trash, Window, ControlCenter, ChevronLeft, Bell, Store, Refresh, Shield, Chip, Bolt, Code, Gamepad). Aether glyph is a ring + center dot + top/bottom stroke.
- Components: button (Primary/Secondary/Ghost by hand, 28/32/40 px classes), switch (36×20), segmented control, slider, tooltip, focus ring, ellipsis, wrap, separators — all parameterized from Theme.
- Windows/panels: title bar 40 px, window radius 12, 1 px border, tab underline accent on active, close only danger-on-hover; content directly under title bar; split 1 px divider.
- Decision recorded: the directive is satisfied by strengthening the existing Quiet Precision system, not by replacing it. Observed near-clone risks already addressed by design: dock is the only floating strip (no second bottom bar, no tray island, no weather widget), no full-screen launcher, no quick-action colored circle grid, no multi-accent scheme, no glassy chat bubbles for the assistant, no donut charts in the monitor, no giant centred headline. Remaining watch items: monitor metric blocks vs any "dashboard tile" look, Skills Flow vertical rail vs side-panel conventions, and the Spaces/Organization narrower rails vs Settings 260 px — flag before using those as new-feature templates.

Release 1 remains **unqualified**. Host: Windows 11 (build 10.0.26300), 23.6 GiB RAM, AMD Ryzen AI 7 445 + Radeon 840M (6C/12T, 12 threads), 606 GB free on C:. No WSL distro, no Docker/Podman, no QEMU, no live-build/debootstrap/xorriso/mksquashfs, no Linux kernel.

Verified on this host (files + live runs):

- Native shell + Liquid Desktop: 248 catalog captures, 18 windows, keyboard/focus verified. Measured 9 December 2026.
- All engine surfaces: Files, Settings, Monitor, Store, Recovery, Hardware, Power, Network,
  Display & Audio, Assistant, Connect, Organization, Builder.
- Aether AI V1 control plane: `ai/aether_ai/` package (21 modules: broker, tools, grammar,
  inference, memory, config, runtime, planner, policy, index, local_server, store, model, agent,
  cli, scheduler, audit, evidence, netguard, theme, __init__/__main__), 143 tests in `ai/tests/`
  (143 tests: 2 symlink tests skip when symlinks are unavailable; 5 real-runtime tests skip
  when the fetched runtime is absent. Measured 17 December 2026: Windows 11 with fetched
  runtime and no symlink privilege, 141 passed + 2 skipped; Linux clean tree, 138 passed +
  5 skipped; 0 fail, 0 error).
  `ai/.runtime/manifest.json` records the pinned llama.cpp b13004 + Qwen2.5-1.5B Q4_K_M runtime.
- Aether Core 0.6B smoke pipeline: Qwen3-0.6B base verified, 2-step LoRA smoke PASS.
- Design lint: 208 checks, 0 warnings.
- Roadmap checker: 23 specifications, 131 paths.
- `tests/run-all.sh`: 31 passed, 0 failed, 1 skipped after the Secure Boot signing follow-up (2 AI symlink tests skipped on Windows; B11 recorded 30 passed, 0 failed, 0 skipped; B10 recorded 30 passed, 0 failed, 0 skipped; B9 recorded 30 passed, 0 failed, 0 skipped; B8 recorded 29 passed; B6 recorded 28 passed; B4 recorded 27 passed with 1 skipped; B1/B2 recorded 25 before the blueprint test; B3 recorded 26; shellcheck 0.12.0 installed and passing).
- `python tests/check_counts.py`: PASS, 46 claims over 16 files. A perturbed
  count exits 1 with a `file:line key: documented X, measured Y` message.

Per-item blocked inventory is in `docs/IMPLEMENTATION_ROADMAP.md` under "Blocked-item inventory":
G1/G2/G3/G10/G7/G8 blocked externally; G4's only locally actionable part (Ed25519 policy
verification) is implemented and tested; G6 residual is a deployment-service step. No queue item is
closed end to end.

### 9 December 2026 — build host (G1) started

- The P0 queue is closed: the build compiles, `v0.1-baseline` is tagged, the CI gate runs, and
  `tests/check_counts.py` fails the gate when a documented count drifts.
- G1 host: WSL was absent. `wsl.exe --install --no-distribution` ran elevated (log:
  `%TEMP%\wsl-install.log`). WSL 3.0.5.0 and the Virtual Machine Platform are installed;
  DISM returned 3010, so **the features are not active until Windows restarts**.
- `wsl.exe --install -d Debian --no-launch` returned 0 and staged the Debian image. It also
  reports that it needs the restart.
- `wsl --status` now runs and says: default version 2; WSL2 cannot start until the machine
  restarts. Firmware virtualization is on (`Win32_Processor.VirtualizationFirmwareEnabled` True).
- Next step after the restart: check `wsl -l -v`, then run `docs/RUNBOOK_BUILD_HOST.md` from
  section 2. WSL gives bookworm, so the plan is `sudo scripts/bootstrap-debian.sh --from-bookworm --yes`,
  or an imported trixie rootfs if the upgrade is too risky.
- Nothing about these steps is claimed as PASS for M1: no package install, no COSMIC build and
  no ISO build has run yet.

**What is implemented vs skeleton vs not exercised (Aether AI side):**
- Implemented and tested: Broker grants/exclusions/protected-data path + mount + symlink checks,
  typed tool registry with no shell/exec tool, BM25 index with exclusion-aware retrieval and docx/pdf
  extraction, scheduler with reminders + zones + persistence, opt-in memory with secret/path refusal,
  approvals (single-use, argument-hash-bound, user-only minting, model-supplied approval rejected),
  planner validation + approval gating + duplicate suppression + verification receipts, grammar-constrained
  tool selection (GBNF, 4 productions), local loopback-only inference client (raw-socket HTTP to
  127.0.0.1, host guard, no HTTP library in package), activity log with double redaction and no delete API,
  CLI (`aether`): doctor, grant, grants, revoke, exclude, index, search, ask, chat, act, remind, reminders,
  unremind, tick, memory, audit, model, privacy dashboard.
- Real inference verified on this host: pinned llama.cpp b13004 + Qwen2.5-1.5B Q4_K_M through
  `LocalServerInference`, with the loopback socket guard active; `test_real_runtime` (5 cases) and the
  `real-roundtrip.py` transcript in `docs/AETHER_AI_TESTS.md` are the evidence.
- Skeleton / partial: memory (opt-in, present but no document extraction), multi-step plans (planner
  validates/executes but plan *synthesis* from a model is not implemented), screen control and voice
  (not implemented — COSMIC portal has no RemoteDesktop interface; whisper.cpp + Piper not bundled).
- Not exercised on this host: long-running socket-activated daemon (each command is a short process),
  AppArmor profile in `ai/packaging/` (written, not loaded/tested — no Linux+AppArmor host),
  systemd timer delivery for reminders (packaged, not installed — no systemd here),
  Linux AF_UNIX inference path, Linux RSS/PSS numbers, real training/eval over the 0.6B adapter,
  encryption-at-rest key management beyond LUKS2 being designed, any real network capture,
  and any fabricated results (none written: no `training_report.json` / `TRAINING_REPORT.md`; no
  `MISSION_REPORT.md`; no ACI doc).

**New files / changes from the last turn:** none that introduced the named ACI deliverables — those
files are absent. The last real AI-side additions on disk are the `ai/training/` Qwen3-0.6B LoRA
pipeline, the verified base model at `ai/models/qwen3-0.6b/model.safetensors`, the 2-step smoke run
and its checkpoint artifacts under `ai/training/artifacts/aether-core-0.6b-lora/`, and the rewrite of
`MISSION_LOG.md`'s top compact to match the actual repo (this session). `MISSION_REPORT.md` was not
created.

**Open items:**
- Reconcile the prior compacted history's "ACI deliverable #4" claims with the repo: the named ACI
  files do not exist. If ACI is the intended next deliverable, it is new work, not compaction.
- `MISSION_REPORT.md` does not exist; nothing to preserve there.
- Existing Aether AI suite still passes end to end. Windows 11 with fetched runtime and no
  symlink privilege: 141 passed + 2 skipped (the symlink tests). Linux clean tree: 138 passed
  + 5 skipped (the real-runtime tests, whose fetched artifacts are not in git).
- The 139-vs-141 test-count gap is resolved: Windows with runtime measured 143 tests, 141
  passed, 2 skipped; the Linux clean tree measured 138 passed, 5 skipped;
  `docs/AETHER_AI_TESTS.md` records both results and the skip rules.

## Mission 24 (this session)

This mission starts from the standing directive that applies to every task from this point forward: preserve important context in `MISSION_LOG.md` and project docs, discard obsolete conversational context where possible, never delete source files, specifications, test results or project documentation, and continue from the actual repository state rather than assumptions.

Mission 24 decision and scope (2026-12-08), done:
- Code change: `shell/src/screens/organization.rs` line 22 changed `const RAIL: f32 = 188.0;` to `const RAIL: f32 = 196.0;`. `const HEADER: f32 = 78.0;` (line 23) left unchanged.
- Verification command: `cd shell && "$HOME/.cargo/bin/cargo" check --message-format=short`. Result: finished successfully — `Finished dev profile [unoptimized + debuginfo] target(s)` after ~1m56s. No errors reported for `organization.rs` (only pre-existing unused-item warnings across the crate, none new or related to this change).
- Scope boundary honored: no Builder, settings, files, design-doc, design-art, icon, wallpaper, or launcher-chrome changes for this mission.
- Open next step (not part of this mission): rendered visual QA of the Organization screen at common window widths, mouse + keyboard, alignment/spacing/consistency vs the other shell side rails; confirm there is no accidental similarity introduced by the rail width change.

## Mission 25 (this session), concrete scope to hand to the agent: recorded.
- Type: code change, mission-only.
- Scope: keep the shell-side rail consistency from Mission 24, and no further label/surface/chrome edits here. Tighten Builder’s rail to match Organization and the other main navigation side rails.
- Concrete change: `shell/src/screens/builder.rs` line 19 `const RAIL: f32 = 188.0;` → `const RAIL: f32 = 196.0;`. Keep `const HEADER: f32 = 78.0;` unchanged.
- Boundaries for this mission: no settings-sidebar change, no files-sidebar change, no design-doc number change, no design-art/icons/wallpaper/launcher-chrome change.
- Verification this mission: focused shell-crate check of `shell/src/screens/builder.rs` after the edit; if it compiles, Mission 25 is done at the code-check level.
- If the shell does not compile, stop and record the exact failure in `MISSION_LOG.md` instead of widening to unrelated fixes.
- Reporting: update `MISSION_LOG.md` with the file changed, before/after RAIL constant (188.0 → 196.0), the verification command and result, and any remaining open items.
- This is a concrete task specification for the agent; do not implement it here. The done-condition for Mission 25 is: `shell/src/screens/builder.rs` has RAIL set to 196.0 with HEADER still 78.0, and the same file compiles under this repo’s toolchain, and `MISSION_LOG.md` records the change, the before/after constant, the verification result, and remaining open items.

## Mission 24 (this session)

This mission starts from the standing directive that applies to every task from this point forward: preserve important context in `MISSION_LOG.md` and project docs, discard obsolete conversational context where possible, never delete source files, specifications, test results or project documentation, and continue from the actual repository state rather than assumptions.

Mission 24 decision and scope (2026-12-08), done:
- Code change: `shell/src/screens/organization.rs` line 22 changed `const RAIL: f32 = 188.0;` to `const RAIL: f32 = 196.0;`. `const HEADER: f32 = 78.0;` (line 23) left unchanged.
- Verification command: `cd shell && "$HOME/.cargo/bin/cargo" check --message-format=short`. Result: finished successfully — `Finished dev profile [unoptimized + debuginfo] target(s)` after ~1m56s. No errors reported for `organization.rs` (only pre-existing unused-item warnings across the crate, none new or related to this change).
- Scope boundary honored: no Builder, settings, files, design-doc, design-art, icon, wallpaper, or launcher-chrome changes for this mission.
- Open next step (not part of this mission): rendered visual QA of the Organization screen at common window widths, mouse + keyboard, alignment/spacing/consistency vs the other shell side rails; confirm there is no accidental similarity introduced by the rail width change.

## 6 December 2026, M3: Aether Power

Aether Power is the second hardware-facing application in the shell, and it follows the same rule as
Hardware: read what the system already reports, change only through the service that owns the interface,
and say plainly when a value is missing.

- `shell/src/power.rs` (engine) reads AC state from
  `/sys/class/power_supply/{AC,ADP1,ACAD,AC0}/online`, batteries `BAT0`-`BAT2`, cpufreq
  governor/EPP/clocks, the backlight class, DRM modes, GPU runtime state, `sensors` and `ps`. Battery
  health is only shown when design capacity exists.
- Four profiles map to `power-profiles-daemon`; Maximum Performance needs a confirmation dialog.
  Automatic switching applies separate AC and battery profiles on a source change, and no profile is
  written to sysfs.
- Low battery warns at a configurable threshold (default 20%, critical 5%), dims through `brightnessctl`
  below it on battery, and restores the previous brightness on AC. Suspend and a `user.slice` CPU cap
  both require approval.
- The Optimize section lists measured CPU shares, stores per-app policies for the session manager, and
  turns an Aether request ("Prepare my laptop for a long trip") into a plan with the exact command behind
  each step; the plan is inert until approved.
- Scans run every ten seconds on a worker, only while the window is open. The charge graph is a 120-sample
  session ring buffer, never a fabricated history.
- `WindowId::Power` is the eighth window (960x640), with launcher entry, desktop and dock menu items,
  Settings > Apps entry, `--screen power`, and three section captures. A battery glyph joined `Icon`.

Verification: `--test-power` 143 passed / 0 failed (AC and battery transitions, profile confirmation
rules, missing services, dim and restore, resume gap, plans, aged battery, hot sensor, wording, command
safety); 183 interaction assertions still pass; `run-all.sh` 20 passed / 0 failed / 1 skipped (shellcheck
not installed); 54 layout proofs and 97 live captures regenerated; `tests/test_power.py` and
`docs/AETHER_POWER.md` added.

Limits: this host is Windows with no battery, no Linux kernel and no measurement equipment. Wattage is only
displayed from the battery's own telemetry; no wall measurement exists. Physical suspend/resume, backlight
control and AC switching have not been observed on hardware; they are exercised against the scripted harness
only.

## 8 December 2026 — Aether Core 0.6B (Qwen3-0.6B foundation, LoRA smoke)

Objective: first genuinely customized Aether-branded language model for OS tasks, lightweight local inference
and reliable tool use. This pass only verified the base model and a 2-step LoRA smoke run; it does **not**
promote the adapter.

**Base model verified:**
- `ai/models/qwen3-0.6b/model.safetensors` downloaded locally from `Qwen/Qwen3-0.6B` at pinned revision
  `c1899de289a04d12100db370d81485cdf75e47ca`.
- Local bytes: 1,503,300,328 (1.5 GB). Local SHA-256:
  `f47f71177f32bcd101b7573ec9171e6a57f4f4d31148d38e382306f42996874b`.
- HF download cache metadata (`ai/models/qwen3-0.6b/.cache/huggingface/download/model.safetensors.metadata`)
  records the same SHA-256 and the same commit id, so local bytes match the pinned revision and the
  runtime-manifest file pattern. No upload happened.
- The base model loads through Transformers + PEFT from local files only.

**Split files produced deterministically:**
- `ai/training/data/train.jsonl` (45 examples) and `ai/training/data/validation.jsonl` (11 examples)
  derived from verified curated seed `ai/training/data/aether_core_seed.jsonl`.
- Deterministic: `seed = 20251208` from config, rule `hash_ids(seed, id) % 7 == 0` becomes validation.
  The 24 held-out eval prompts (`ai/training/data/aether_core_eval.jsonl`) were never used to derive the
  split, so held-out is disjoint from any training/validation row by design.
- `ai/training/data/split_manifest.json` records seed/train/validation SHA-256s.

**Smoke training (local only; no network for training):**
- Command: `python ai/training/train.py --max-steps 2`
- Config: `configs/aether_core_lora.json`; LoRA rank 16, alpha 32, dropout 0.05; target modules
  q_proj/k_proj/v_proj/o_proj/gate_proj/up_proj/down_proj; AdamW lr 0.0002, warmup 4; max_sequence_length
  768; train 45 examples, validation 11 examples.
- Result: **PASS**.
- Wrote adapter and checkpoint artifacts under `ai/training/artifacts/aether-core-0.6b-lora/`:
  - `adapter_config.json`, `adapter_model.safetensors` (40,422,168 bytes), `chat_template.jinja`,
    `tokenizer_config.json`, `tokenizer.json`, `README.md`
  - `checkpoint-epoch-1/` copy of the same files
- Console logs this run actually produced:
  - Step 1: loss 3.04948, lr 9.722e-05, elapsed_s 114.2
  - Step 2: loss 3.1961, lr 0.00014167, elapsed_s 224.5
- **Did not write** `training_report.json` or any `TRAINING_REPORT.md`; not invented.

**Not done this pass (by design):**
- No benchmark over the three configurations (base/aether-core/Qwen2.5-1.5B) yet; GGUF candidate artifact
  not produced here, Qwen3-0.6B Q8_0 base GGUF download not started.
- No promotion. The adapter is still not authorized for privileged operations; security logic, Capability
  Broker, tool registry, and the production Qwen2.5-1.5B runtime are untouched.

## 8 December 2026 — smoke pipeline exact outcome

- Smoke run command: `python ai/training/train.py --max-steps 2`
- Exit code: 0
- Train rows read: 45; validation rows read: 11
- Tokenizer + model loaded from local files; tokens: median 578, max 605
- Trainable params: 10,092,544 / 606,142,464; threads: 12
- Checkpoint written: `ai/training/artifacts/aether-core-0.6b-lora/checkpoint-epoch-1` (the run that
  actually executed wrote the adapter copy inside the checkpoint tree; no top-level `adapter_model.safetensors`
  beside `README.md` was written)
- No top-level `adapter_model.safetensors` beside `README.md` was written; only the checkpoint copy exists.
- No `training_report.json` or `TRAINING_REPORT.md` written.

## 9 December 2026 — missions 24–34 (desktop productivity and terminal)

New library modules under `shell/src/`, each with integration tests in
`shell/tests/`. `cargo test --tests` is **268 passed, 0 failed across 21
test binaries**; the interaction harness is **254 assertions, 0 failed**.

- **M24 command palette** — `palette.rs` (ranked index, recent entries, search
  history, filter, bounded file index) and the palette overlay in `app.rs`.
  `Ctrl+K`. Keyboard: Up/Down, Enter, Tab filter, Esc. Tests: `test_palette.rs`.
- **M25 window management** — `windows.rs`: nine snap zones, four split
  layouts, work-area clamp, minimum size, z-order, minimize and Alt+Tab cycle.
  Wired to drag edges, title double-click, `Cmd::WindowLayout`, `WindowMinimize`.
  Tests: `test_windows.rs`.
- **M26 shortcut manager** — `shortcuts.rs`: 29 defaults in six categories,
  conflict detection per overlapping scope, app-scoped chords, text-field guard,
  reset one/all, atomic save. Editor overlay `screens/shortcuts.rs` captures the
  next chord. Tests: `test_shortcuts.rs`.
- **M27 virtual desktops** — `workspaces.rs`: up to 8 desktops, create, rename,
  delete (windows move to the neighbour), per-desktop window frames, overview,
  persistence. `Ctrl+1..4`, `Ctrl+Alt+Page Up/Down`. Tests: `test_workspaces.rs`.
- **M28 notification centre** — `notifications.rs`: bounded history, unread
  count, categories, dismiss/clear, real timestamps, actions, local JSON.
  Panel rewritten to read it; Mark-all-read added. Tests: `test_notifications.rs`.
- **M29 quick settings** — the existing Control Center already holds theme,
  display, audio, connectivity, brightness and links to preferences. No second
  panel was built; the notification footer and the palette give faster access to
  the same shared state. **PASS (existing surface)**; not re-rendered here.
- **M30 session restore** — `session.rs`: snapshot of windows, frames, desktops;
  `clean` flag written false while running and true on exit; an unclean file is
  reported as an unexpected stop; restore skips missing apps and clamps frames;
  can be switched off. Tests: `test_session.rs`.
- **M31 smart organization** — `groups.rs` extends the Spaces window groups into
  user collections: named groups, pinning, per-desktop binding, add/remove,
  drag-window-onto-group, smart suggestions from related open windows, JSON
  persistence. `screens/groups.rs` overlay, `Ctrl+Shift+G`. Tests:
  `test_groups.rs`. The Spaces per-Space layout engine is unchanged.
- **M32 universal search** — the same palette index covers apps, settings,
  actions, desktops, recent files, terminal commands and an indexed file walk.
  Tests: `test_palette.rs`.
- **M33 activity timeline** — `activity.rs`: app, file, workspace, search and
  session events; search and kind filter; recording pause and clear; bounded
  local JSON. `screens/timeline.rs` window. Tests: `test_activity.rs`.
- **M34 Aether Terminal** — `terminal.rs` + `screens/terminal.rs`: real processes
  through `cmd /C` or `/bin/sh -c`, streamed stdout/stderr on threads, exit code,
  stop, 10-minute warning, tabs with independent cwd/history/aliases, completion,
  history walk, `cd`/`ls`/`pwd`, native `open`, `close`, `theme`, `settings`,
  `workspace`, `search`, `history`, `version`, `help`, `clear`; refuses
  environment dumps, validates paths and tokens, confirms destructive commands,
  caps output. Appearance: font size, cursor, colour set, opacity, persisted.
  Tests: `test_terminal.rs` (includes a real echoed process and a killed one).

### Input pass, 9 December 2026

The interaction harness now drives these surfaces through `ShellCore::draw` with
real `egui::RawInput` key and pointer events (45 new assertions, 228 total):
palette open/filter/arrows/Tab/Enter/Esc; terminal command entry, streamed output
and exit code; `cd`; plus/tab switching and per-tab history; state kept after
switching away and back; drag a window onto a collection and reload it from disk;
chord capture, conflict refusal, and the text-focus guard; a 30 s command started,
left running while frames complete, and stopped with Ctrl+C.

Three defects that pass found and this commit fixes: chord capture only knew a
fixed key list, so most keys could not be bound (keys are now named from the
event, and digits and arrows keep their saved names); the terminal lost Enter
when the text edit surrendered focus in the same frame, so commands were typed but
never sent (the input now remembers it had focus and consumes its keys); and
opening, returning to, or adding a tab in the terminal did not put the caret back
in the prompt. The harness also gets one state folder per suite, because a
snapshot left by another run changed which windows started open.

Limits recorded honestly: the offscreen renderer returns "not implemented" on
this Windows host, so none of the new surfaces could be screenshotted here. The
palette, terminal, timeline and group overlays start and draw for 2 s without a
panic at 1280x800; their look is **not visually verified**. Hardware-dependent
behaviour (real brightness, real workspace compositor) is unchanged and still
**LIMITED**.

## Expansion Wave 2 — missions 35 to 56 (Aether Hub)

The second wave adds an Intelligence Layer and one new window, **Aether Hub**,
with eleven sections. The layer (`shell/src/intel.rs`) owns the action registry,
the event bus and grants, so features call actions and publish events instead of
reaching into each other. The shell registers fifteen actions at boot and runs
them through one executor. Workflows react to events through the same bus.

| Mission | State | Notes |
| --- | --- | --- |
| 35 Files 2.0 | Implemented | `fileops.rs` engine plus the Hub Files section: tabs, two panes, breadcrumbs, filter, sorting, selection, copy/move/delete-to-trash/rename/create folder, undo and redo, search, previews from a capped text read. Drag a row onto a folder to move it, and right-click a row for a menu with Open, Rename, Copy, Move and Delete. |
| 36 Clipboard history | Implemented | `clipboard.rs`: dedupe, pins, retention, search, privacy gate that refuses password-like text, images kept as markers. Real platform read/write on Windows and Linux. On Windows a message-only window listens for `WM_CLIPBOARDUPDATE`, so a copy is kept at once; other platforms keep the slow read timer. Both Windows bridges force UTF-8. |
| 37 Application library | Implemented | `library.rs`: 21 shell apps plus real Start Menu and XDG discovery, categories, favourites, recents, collections, search. Palette entries run through it. |
| 38 Dock | Implemented | Pinning from the Hub Look section, running count, state tooltip, auto-hide, existing position, style and size options. Hovering a running app shows a live thumbnail cut from that app's pane in the shell window, and a click focuses or restores the app. A minimized app, a covered pane, a tiny pane or a failed read is a stated reason in the card, never a blank picture. |
| 39 Multi-monitor | Implemented | `displays.rs` reads the real monitor list natively (`EnumDisplayMonitors` on Windows, `xrandr` on Linux) and keeps a home display in `displays.txt`. The shell puts its window on that display at start, moves and shrinks it when the display is gone or too small, follows a window dragged to another screen, and reads the list every 2 s so an added, removed or resized display is handled without a restart. The Hub System section lists the displays and moves the shell to one. Changing the OS resolution or rotation is still refused, with the reason shown. |
| 40 Automations | Implemented | `automations.rs`: triggers, conditions, sequential and conditional steps, failure handling, history, examples, persistence. Steps call registered actions only. |
| 41 Focus modes | Implemented | `focus.rs`: five built-in profiles plus custom ones, notification, volume, mode, apps and desktop effects, startup rules, persistence. |
| 42 Health center | Implemented | `health.rs`: Windows CIM and Linux `/proc` probes, thresholds, alerts and history. No fabricated numbers; a failed probe reports the error. |
| 43 Backup | Implemented | Reuses `recovery.rs` for preference archives; Hub exports, validates and restores with confirmation. |
| 44 Theme Studio | Implemented | `theme_studio.rs`: five recipes, accent, radius, type scale, motion and wallpaper, applied to the shared `Theme` from the base every time. |
| 45 Widgets | Implemented | `widgets_system.rs`: 12×8 grid, six kinds, add, move, resize, remove, persistence. The desktop paints clock, calendar, note, health, shortcuts and info widgets. |
| 46 Profiles | Implemented | `profiles.rs`: visual profiles with theme, wallpaper, scale, dock, shortcuts and focus; the UI states that these are not OS accounts. |
| 47 Accessibility | Implemented | `a11y.rs`: text scale, contrast, motion, focus ring, larger targets, labels; applied to the shell theme and focus model. Larger targets grow the hit areas of the panel, dock, notifications and clock too, through one `hit_pad()` helper. `a11y_tree.rs` rebuilds a tree every frame from the live state — panel, dock items, open windows, overlays and the painted controls — with role, name, value, bounds, states and an action. A change raises the revision, `--a11y-tree` prints the tree as JSON lines, and the described controls are published through egui's accesskit bridge. |
| 48 Security and privacy | Implemented | `privacy.rs`: permission rows come from the action registry, toggles revoke grants, sensitive actions warn. No score is shown. |
| 49 App Center | Implemented | Reuses `store.rs` for install and remove with real package commands and progress; compatibility text stays generic. |
| 50 Capture studio | Implemented | `capture_studio.rs`: real Windows and Linux screen grabs, PNG files, region, single-window capture through `PrintWindow` with a real window list, frame series, history, export and delete. Video recording is still refused: this build writes PNG frames, not a video container. |
| 51 Update center | Implemented | `updates.rs`: real component versions, version compare, and a signed local channel (Ed25519 over the exact manifest, SHA-256 per package, key trusted once in `updates.txt`). Check, fetch into staging, stage to ready and apply with a `.old` backup; a bad signature, a wrong hash, a missing file or a file that cannot be replaced is refused and leaves the install usable. `--update-demo` prints both paths. There is no network channel and no OS installer, and the running program cannot replace itself on Windows, so a shell update for the running binary still needs an installer. |
| 52 SDK | Implemented | `sdk.rs`: versioned manifest text format, eight primitives, permission list, generated developer docs, example. `--sdk new|check|pack|docs` is the toolchain: it writes a working `.aether` and its note, checks a manifest (refusing one over 256 KiB or with a bad line, naming the reason), reports the actions and permissions and any that are not granted, packs the file with a SHA-256 sidecar, and writes the docs from the live registry. It runs before any window opens, keeps no state, and is gated by the `tool.sdk` module. |
| 53 Extensions | Implemented | `extensions.rs`: discovery of `.aether` files, enable with consent, action and event registration, error isolation, removal, per-extension size in bytes, and lazy loading: the folder is not read at boot, only on the first Find extensions press or the first extension action, once per run, and never while the `tool.extensions` module is off. `extrepo.rs` adds a remote repository: `curl` fetch, an Ed25519 signature over the exact index, a SHA-256 check on each package, and install only after both verify. This build pins no repository key, so the Hub takes the URL and the key. |
| 54 Developer console | Implemented | `devconsole.rs`: bounded log with levels and topics, filters, action list, bus inspection, diagnostics, export, aggressive redaction. The log records only while the console window is open or a person pins it, and only while the `tool.developer-console` module is on; a closed console formats nothing and holds nothing. Caps: 600 lines, 1 MiB in total, 4096 characters per line with a cut marker; withheld and dropped lines are counted. `--console-demo` prints all of it. |
| 55 Audio center | Implemented | `audio_center.rs`: device scan on Windows and Linux, output selection, and a real master volume and mute: the level and the mute state are read from the default output endpoint and written back to it (Windows Core Audio `IAudioEndpointVolume`, Linux `pactl`), then read again so a refusal cannot look like a success. The Hub has Find audio, mute, −/+, and one Apply press that writes. `--audio-demo` sets 37%, mutes, and puts the exact previous value back. Per-app volume is stated as unsupported on this host. |
| 56 Intelligence Layer | Implemented | Action registry with argument checks, grants, event bus with topic globs, duplicate subscription refusal, a re-entrancy guard that refuses a publish while workflows run, console and Hub inspection. Every action call reads its claimed effect back from the shell and fails when the shell does not show it. The `tool.intel` module gates every call, and the Hub hides the quick actions and says the layer is off. `--intel-demo` runs all of this on the release build. |
| 57 Observability | Implemented | `observability.rs`: one source for uptime, frame time, command time, this process's memory and a bounded trace ring of 256 records. The Hub Home row and panel print the same `Report::lines()` the demo prints, and the memory line is a real `WorkingSetSize` reading or "Memory unavailable: <why>; no number is shown". The `tool.observability` module gates collection: off, no frame, action or event is recorded and the report is one sentence. `--observability-demo` draws 90 real frames through an egui context, times two real actions, fills the ring to its cap and exercises the fallback path. |
| 58 Broad hardware compatibility | Implemented in this build; no physical machine tested | `hardware_compat.rs` is the compatibility database: 24 component rows across Intel/AMD CPUs, Intel/AMD/NVIDIA graphics, Intel/MediaTek/Realtek/Broadcom Wi-Fi, Ethernet, audio, USB, Bluetooth, input, webcams, NVMe/SATA and printers, each with its upstream driver, firmware package and a level. VERIFIED is structural: a row returns VERIFIED only when it holds a physical-machine `TestRecord`, and none exists, so every surface prints "0 verified". The Hardware window shows each device's level, a summary, and `Export report`, which writes `hardware-report.txt` (system, firmware, devices, diagnostics, temperatures, problems, untested vendors). fwupd is detected; Check is read-only; Write needs a confirmation and refuses without it. UEFI and legacy BIOS boot come from `--bootloader "syslinux grub-efi"` with a `nomodeset` failsafe entry. Docs: `docs/AETHER_HARDWARE_COMPAT.md`, `docs/HARDWARE_TEST_MATRIX.md` (every slot NOT TESTED). `--compat-demo` prints the database and exports a real report. |
| 59 G8 plan synthesis | Planned — not started | The log's largest open gap is G8: "Zen-Lite has no web engine; voice, screen control and model-driven planning absent". The local llama.cpp runtime and Qwen2.5-1.5B model are present and verified, so planning is the one part that can be built here; the engine, voice models and COSMIC portal are not. This row covers plan synthesis only: a goal becomes JSON tool calls from the local model, validated into `Step`s, gated by grants and single-use approval, with duplicate suppression and verification receipts. Acceptance notes are below the row table. |

Checkpoints: build passes, `cargo test --lib` runs 136 engine tests, the full
suite passes, and the input harness runs 254 assertions. The offscreen renderer
still returns "not implemented" on this Windows host, so the Hub and the desktop
widgets are not visually verified. Known gaps: no window thumbnails, no video
recording, no display arrangement changes, no OS accessibility tree, and no
update channel. The remote extension channel was closed in follow-up 4.

## Wave 2 follow-up — closing the usable gaps

Work from the Wave 2 table that was blocked by design, not by the platform, is now
closed. Files 2.0 in the Hub gets deep search, select-all, and copy or move to the
other pane. Clipboard history gained a slow platform poll (every four seconds,
through the same PowerShell or xclip bridge, stopped when privacy turns history
off), a `clipboard.read` action, a palette command and the `Ctrl+Alt+V` chord that
opens the Hub on Clipboard. The dock shows a text preview card for a hovered app:
desktop number and window state, because window pictures are not available here.

Verified: `--test-interactions` runs 254 assertions, including the new clipboard
chord, the `clipboard.clear` action through the registry, and a deep file search
that finds a real temp file. Limits: the preview card is text, not a thumbnail;
clipboard capture is polled, not a native listener, so a copy that exists for less
than four seconds can be missed; the Hub Files drag-and-drop and right-click
context menus remain engine-level (the engine supports selection and operations,
the Hub does not draw a drag preview).

The same follow-up adds the application library extras and two actions. The Hub
Apps section now filters by real categories, shows recents, and creates, fills and
removes collections; clicking a row moves the library cursor. `session.lock` and
`updates.check` join the registry, and the sidebar still says the update channel is
local only. Verified by the input harness (254 assertions), including the
collection membership, the lock action and the update check action.

Accessibility settings now reach the shell rather than only the saved file: the
focus model draws its ring before the first Tab when "Always show focus" is on, and
the Hub grows its hit areas when "Larger targets" is on. Turning on "Announce
changes" sends a real notification through the `notify` action. Limits: larger
targets applies to Hub controls, not every shell control; the platform exposes no
accessibility tree, so screen-reader announcements are still a desktop
notification, not an assistive-technology bridge.

## Wave 2 follow-up 2 — file drag and shell-wide larger targets

The Hub file listing now has drag and drop and a right-click menu. A drag starts on
a row, grows a small chip that names the file and the folder under the pointer, and
moves the selected items into that folder on release. The menu offers Open, Rename,
Copy to other pane, Move to other pane and Delete, and it closes when an item runs
or when a click lands outside it. Larger targets grew from the Hub to the shell:
the panel buttons, the dock slots, the notification actions and the clock hit area
all take an extra 3 px when the setting is on.

Verified: `--test-interactions` runs 254 assertions. The new ones drag a real temp
file onto a real temp folder and check the file arrived, open the right-click menu
and use its Rename item, and confirm the shell hit pad changes with the setting.
Limits: the drag moves items only within the Hub listing (no drag to the desktop or
to another app); the chip and the menu are not visually checked, because the
offscreen renderer is not implemented on this host.

## Wave 2 follow-up 3 — native clipboard listener

The Windows clipboard history now listens for changes instead of guessing on a
timer. A background thread creates a message-only window and calls
`AddClipboardFormatListener`. On `WM_CLIPBOARDUPDATE` it reads the text through
`OpenClipboard` and `GetClipboardData`, puts the text in a queue, and wakes the
shell, which drains the queue on its next frame. The 4-second PowerShell read
stays as a fallback for platforms without a listener. Text copied while history
is off is dropped, not held for later.

The same work found and fixed a real bug. The PowerShell bridges used the
console code page, so non-ASCII clipboard text came back damaged: an em dash
became a question mark and 12 bytes were lost. Both commands now set the console
encoding to UTF-8.

Verified: `cargo test --lib` runs 137 tests; the new one reads the real
clipboard through Win32 and through PowerShell and they now agree (they did not
before the encoding fix). `--test-interactions` runs 254 assertions; two are new:
the listener is running, and a repeated copy keeps one entry. Limits: the last
hop, from a real copy to the notification to the history, was not driven here,
because a test write would overwrite the user's clipboard. The listener exists
on Windows only. (That last hop was closed in follow-up 4.)

## Wave 2 follow-up 4 — signed extension repository and a real clipboard check

The remaining gap in mission 53 is closed. `extrepo.rs` fetches a repository
over HTTP through the system `curl` (this build links no TLS client, and only
http and https are accepted), verifies an Ed25519 signature over the exact
index bytes, checks each package's SHA-256 against the verified index, and only
then installs the manifest. The index is a small signed line format:
`repo=` and one `extension=id|name|version|file|sha256` per package. The Hub
Developer section takes the repository URL and the hex public key, fetches,
lists what the index holds, and installs one package; the address and key are
saved in `repository.conf`.

Refusals are real: a changed index fails the signature, a changed package fails
the digest, a package whose id differs from the index is refused, and a failed
fetch drops the old index instead of leaving it looking current. The shipped
build pins no key and names no repository, because none is published; a person
enters the key that goes with the URL they trust.

The clipboard work from the last pass now has its end-to-end check.
`--test-clipboard` starts the listener, writes a probe string, waits for the
system notification, reads the queue and admits the text to history.
`scripts/test-clipboard-roundtrip.ps1` saves every clipboard format before the
check, runs it, restores each format byte for byte and verifies the result. On
this host it saved and restored 6 formats and the self-test passed 5 of 5.

That check found a bug: PowerShell can report a non-zero code while the text
did reach the clipboard, so a write is now confirmed by reading the text back
instead of by the exit code alone. A real failure still reports.

Verified: `cargo test --tests` runs 482 tests, 0 failed, including six new
`extrepo` tests; two of them fetch from a real local HTTP server, install a
signed package and refuse a tampered index and a swapped package.
`--test-interactions` runs 254 assertions; three are new: the Hub fetches a
signed repository, the Hub installs a verified package, and a changed index is
refused. Limits: transport needs `curl` on PATH; the update channel is still
local only; the repository rows and the clipboard card are not visually
checked, because the offscreen renderer is not implemented on this host.

## Wave 2 follow-up 5 — real window capture

Mission 50 refused window capture because "this build does not query a window
handle". That was true, and it is now fixed. `capture_studio.rs` asks the
platform for the visible windows (`Get-Process` on Windows) and captures one
through `PrintWindow` with `PW_RENDERFULLCONTENT`, which returns the window's
own pixels even when another window covers it. The Hub Studio section has a
"Find windows" button, lists up to four windows and captures the one chosen. A
missing handle, a window that has gone, or a window with no size is a refusal,
never a blank picture.

Before writing the code I checked the platform: `PrintWindow` flag 2 returned a
1295×837 PNG with 69 distinct colours, while flag 0 returned a flat frame; the
picture was the real shell window with its title bar, Activity Timeline and
welcome dialog.

Verified: `--test-window-capture` lists the windows, captures this shell's own
window and checks the PNG file, its size and that the image is not one flat
colour. It passed 5 of 5 while the release shell was running.
`cargo test --tests` runs 482 tests, 0 failed. `--test-interactions` runs 254
assertions; two are new: the Studio asks the platform for windows, and a window
capture without a handle is refused.

Limits: the window list and `PrintWindow` are Windows only; on Linux the studio
says so and screen or region capture is used instead. Video recording is still
refused, because this build writes PNG frames and bundles no encoder. The dock
still has no thumbnails at that point; follow-up 6 adds them. The new window
rows are not visually checked, because the offscreen renderer is not
implemented on this host.

Remaining open Wave 2 rows, with the specific missing piece:

- **38 Dock thumbnails.** Closed in follow-up 6: the app pane is a real surface
  inside the shell window, and that window's pixels are readable here.
- **39 Display arrangement.** Closed in follow-up 7 for placement: the shell
  reads the real list and moves its own window. It still does not change the OS
  resolution or rotation, because this build has no supported call for that.
- **47 Accessibility tree.** Closed in follow-up 8 for the shell side: the tree
  is built from the real surfaces and the controls that were painted, printed by
  `--a11y-tree` and published through egui's accesskit bridge. The operating
  system asks for it only while a screen reader is attached, so a live
  screen-reader session is not measured on this host.
- **51 Update install.** Closed in follow-up 9 for the file work: a signed
  local channel is checked, verified, staged and applied with a `.old` backup,
  and every refusal leaves the install usable. It still has no network channel
  and no OS installer, and it cannot replace the running program on Windows, so
  a new build of the shell itself still reaches the disk through the installer
  that this project does not have.

## Wave 2 follow-up 6 — live dock thumbnails

Mission 38 was refused because "the shell draws every app inside its one
window, so an app has no separate surface to show". The first part is true; the
conclusion was wrong. Each app has a real pane inside that window, and the
window pixels are readable here (follow-up 5). A picture cut from those pixels
is a real picture of that app.

`dock_thumbs.rs` holds the feature. When the pointer rests on the dock icon of
a running app, the card reads the shell's own window through the capture
pipeline (`PrintWindow` with `PW_RENDERFULLCONTENT`), finds the client origin
with `GetClientRect` and `ClientToScreen`, cuts the app's pane, scales it to
208 px wide and loads it as an egui texture. The read runs on a worker thread
and the picture is kept for two seconds, so no frame waits for it. A click
anywhere on the card focuses the app; a minimized app is restored instead.

The card never shows an empty picture. It states the reason when the app is
minimized, when a higher window covers the pane, when the pane is smaller than
40 points, when the window cannot be read, or when the crop comes back as one
flat colour. Below the picture the card lists each open window with its
desktop and state.

`--dock-demo <app>` is a demo and QA mode: it opens the app, keeps its card on
screen and saves one frame of the real window to the temp folder.

Verified: `--dock-demo files` on the release build made a 208x132 thumbnail
from an 880x560 pane, and the saved frame of the real window (1920x1050) shows
the card above the dock with the Files pane inside it (places, folder list and
file rows) and the line "Window · desktop 1 · open". The thumbnail is not one
colour. `cargo test --tests` runs 486 tests, 0 failed. `--test-interactions`
runs 260 assertions; six are new: at three screen sizes the card states why it
cannot show a picture (this harness has no OS window), and a click on the card
restores a minimized app.

Limits: the read of the shell window is Windows only, because `PrintWindow` is
the call that returns those pixels; on Linux the card states that the window
cannot be read, and the rest of the dock works. A pane that another window
covers outright is refused, not shown stale. The thumbnail is a crop of the
shell window, not a per-process capture, and the card does not claim
otherwise. The picture is taken from the pane rectangle at the moment of the
read, so a pane that moves during the read can be off by a few pixels until
the next read.

## Wave 2 follow-up 7 — the shell places its window per display

Mission 39 said the shell cannot change the display arrangement. That is still
true: this build changes no resolution, rotation or mirroring, and the Hub says
so. What the row also promised — seeing the other displays and putting the
shell on the right one — was missing, and is now real.

`displays.rs` now reads the list itself with `EnumDisplayMonitors` and
`GetMonitorInfoW` instead of a PowerShell helper. The helper runs DPI-unaware,
so on this host it reported 1280×800 for a 1920×1200 screen; the native call
returns the real pixels, because the shell process declares per-monitor DPI
awareness at start.

The shell keeps a home display. On the first frame with a real window it moves
the window to that display when the system put it elsewhere, and a window that
is off every display or larger than its display is moved and shrunk to fit. A
worker reads the display list every two seconds, so a display that is added,
removed, moved or resized is applied on the next frame and stated in a toast
("Display Right is gone. Aether moved to Left."). When the person drags the
window to another screen, that screen becomes home and is saved as `H|<id>` in
`displays.txt`. The Hub System section lists up to three displays, marks the
one the shell is on and offers "Move here" for the others.

A move is one command pair: `OuterPosition` and `InnerSize`. The frame chrome is
measured from `outer_rect` and `inner_rect`, so the content lands where the
placement says and not where the frame lands.

Verified on this host: `--display-demo` printed
`1 display(s): \\.\DISPLAY1 at 0,0 1920x1200`, asked the window system for 40,40,
and printed `window after 40,40 1280x700` — the real window moved. This host has
one display, so the add, remove, move, resize and single-display paths run on
fed layouts through `Cmd::DisplaysDetected` in the interaction suite. Eight
assertions cover it: two displays are listed, a move is sent for the chosen
display, a removed display brings the window home, a smaller display shrinks
it, the same list moves nothing, and the Hub button changes the home display.
The window move runs against the real window; the multi-display geometry runs
through the same code with fed layouts, not a second screen.

Limits: the operating system's resolution, rotation and mirroring are still not
changed, because this build has no supported call for them. Placement means the
shell's own window; the dock and the other surfaces are drawn inside it, so
they follow it. A second physical display was not available here, so a real
two-screen arrangement is not measured.

## Wave 2 follow-up 8 — an accessibility tree from the real surfaces

Mission 47 said the shell paints its own controls, so a platform tree would be
nearly empty. The first part is true: the controls are painted, not egui
widgets. The second part is now false. `a11y_tree.rs` holds a tree the shell
builds itself, and the controls that are painted describe themselves as they
go, so a screen reader has real nodes to read.

Each frame the tree is rebuilt from the live state: the desktop root, the panel,
the dock, every open window (with its title, bounds, focus and minimized state),
the overlays that are showing (menu, dialog, command palette, launcher, control
centre, notifications, calendar) and every control that was described while it
was painted. A node carries a role, a name, a value, bounds, states (focused,
selected, checked, disabled, expanded, hidden) and, where it maps to a shell
command, an action such as `open:files` or `window.close`. A revision number
rises only when the tree really changes, so a stalled UI cannot look busy.

The described controls are: buttons drawn by the shell's button helper, the Hub
buttons and section chips, the dock items, the window frame buttons, the
notifications and calendar controls on the panel, and the window frames. Each
one calls `Response::widget_info`, so with the `accesskit` feature on (it is now
enabled in `Cargo.toml`) egui builds a platform tree update and eframe hands it
to the operating system. Controls are parented to the innermost window that
holds them, so a screen reader hears the dock under the dock and a window's
buttons under that window.

`--a11y-tree` is the probe. It prints the tree as JSON lines at frame 4, opens
the Hub on its Access section, then prints it again at frame 30:

    a11y: snapshot 1 (4 frame(s))
    {"tree":"aether","revision":2,"nodes":10,"controls":7}
    {"id":"desktop", "role":"desktop", "name":"Aether desktop", ...}
    {"id":"dock", "role":"dock", "name":"Dock", "value":"5 app(s), 0 open", ...}
    {"id":"ctl:button:...", "role":"button", "name":"Notifications", "value":"0 unread", ...}
    a11y: snapshot 2 (30 frame(s))
    {"tree":"aether","revision":3,"nodes":41,"controls":37}
    {"id":"window:hub", "role":"window", "name":"Aether Hub", "value":"focused", ...}
    {"id":"ctl:toggle:...", "role":"toggle", "name":"Access", "states":"selected checked"}

The run also found two real defects and fixed them. The dock background was
laid out for four slots whatever the pin count, so a fifth icon drew past the
surface; it now uses the real pin count and is 304 px wide for five slots. And
the lock screen returned from `draw` before the tree was rebuilt, so the tree
described the desktop behind the lock; it is now refreshed on that path too.

The interaction suite drives the same tree through synthetic input: 15
assertions cover the root, panel and dock, the dock items and their actions, an
opened window node, the revision rising on a change and staying still when idle,
Tab moving the focus ring between named controls, a menu node appearing and
leaving, a message node, the Hub window with more than twenty controls under it,
closed windows leaving, the lock screen changing the root and hiding windows,
and egui building a platform tree update from the described nodes.

Limits: the operating system asks for the platform tree only while a screen
reader is attached (accesskit deactivates otherwise), so the probe reports
`platform tree update this frame: false` on an idle desktop and a live
screen-reader session was not measured here; the harness proves egui produces
the update. The tree covers the shell's chrome, its overlays and the controls
that describe themselves. Lists painted inside an app body (Files rows, the
Store grid, terminal output) are not described yet, so a screen reader can read
the window frame for those apps but not their rows. Text inside a window is not
exposed as a label node.

## Wave 2 follow-up 9 — a signed update channel that keeps the install usable

Mission 51 refused the install because "there is no signed channel". That was
true. The channel is now a folder: `update-manifest.txt` lists packages as
`name|version|note|file|sha256`, `channel.sig` is an Ed25519 signature over
those exact bytes, and `channel.key` names the key. A person trusts that key
once with the Hub's "Trust channel key"; it is stored as `K|<hex>` in
`updates.txt`, and a channel that names another key is refused. This is the rule
the extension repository already uses.

The install has four reported steps. Check reads the manifest and compares
versions. Fetch verifies the signature against the trusted key, reads every
package, compares its SHA-256 and copies it into
`<config>/updates-store/staging/<version>`. Stage moves it to `ready/` and
writes `pending.txt`. Apply writes `<install>/<file>.new`, moves the current
file to `.old`, renames the new file into place, drops the pending record and
writes `applied.txt` with the time, version and file. A failed rename puts the
old file back, removes the new one and reports the reason, so no half-written
file is left behind. The Hub Studio section has the four buttons and states the
ready version and the last applied one.

`--update-demo` builds three channels in a temp folder with the real publisher
helper and runs the real code against them. Its output on the release build:

    update-demo: channel key 197f6b23e16c8532c6abc838facd5ea789be0c76b2920334039bfa8b3d368d61
    update-demo: untrusted check says "1 newer component(s) in the local source."
    update-demo: untrusted fetch refused: The channel key is not trusted yet.
    update-demo: altered payload check says "1 newer component(s) in the local source."
    update-demo: altered payload fetch refused: aether-shell.exe does not match its SHA-256; nothing was staged.
    update-demo: staging for 99.0.0 after refusal: absent
    update-demo: install after refusal says "old build"
    update-demo: altered manifest fetch refused: The channel signature does not match the trusted key; nothing was fetched.
    update-demo: install after that refusal says "old build"
    update-demo: check says "1 newer component(s) in the local source." with 1 newer component(s)
    update-demo: fetch staged 16 byte(s) for 99.0.2 in ...\store\good\staging\99.0.2
    update-demo: stage made 99.0.2 ready as aether-shell.exe
    update-demo: apply put 99.0.2 in place
    update-demo: install now says "new build 99.0.2"
    update-demo: previous file kept as aether-shell.exe.old: true
    update-demo: a second apply refused: No update is ready to install.
    update-demo: install after the second apply says "new build 99.0.2"

The interaction suite drives the same commands through the app's handler: 22
assertions cover the refusal before the key is trusted, the trust press, the
staged bytes, the ready state, the replaced file with its `.old` copy, the
recorded version, the saved `K|` and `A|` lines, a second apply with nothing
pending, a package altered after signing, the install staying as it was after
that refusal, the Hub rows and the Hub's Install press.

Limits, stated plainly: the channel is a folder on this disk, not a network
source, because this build has no TLS client and no published release channel.
The QA publisher key in `updates::fixture` is a test key, not a vendor signing
key; a release job would sign with a key that this repository does not hold.
Windows locks a running program, so `apply` refuses to replace the program that
is running and says so; a new build of the shell itself still needs the OS
installer that this project does not have. Apply to any other install folder is
proven above. `cargo test --tests` runs 516 tests, 0 failed, including five new
`updates` tests. `--test-interactions` runs 307 assertions, 0 failed.

## Lightweight directive — measured memory and the module manager

The directive sets a 384 MiB idle target, a 512 MiB idle budget, a 768 MiB
multitasking budget and a 1 GB ceiling for all Aether-owned processes. The rule
that comes before any number is: measure first, name the metric, and report what
is found.

What this build is: one Rust program with the egui paint loop on glow. There is
no daemon, no service, no helper process of its own and no runtime framework.
The release binary is 15.8 MiB, stripped, with thin LTO. A terminal starts one
child shell only while a command runs; nothing else spawns a process.

`memory.rs` reads this process and its children from the operating system, and
`--memory-demo` prints four phases. The metric is named on the first line:
`GetProcessMemoryInfo WorkingSetSize` (resident) and `PagefileUsage` (private
bytes). On this host (Windows, release build, 1280x700 window, fresh state):

    memory: metric GetProcessMemoryInfo WorkingSetSize (resident) and PrivateUsage (private bytes)
    memory: modules: 36 of 36 modules on, 0 turned off · shared binary 15.8 MiB · config ...\mem52
    memory: cold start: 96.4 MiB working set, 176.3 MiB private, peak 159.5 MiB; 1 child process(es) 6.1 MiB, total 102.5 MiB (budget 512.0 MiB: within budget)
    memory: multitasking: Files, Terminal and Hub open: 111.5 MiB working set, 170.2 MiB private, peak 159.5 MiB; 0 child process(es) 0.0 MiB, total 111.5 MiB (budget 768.0 MiB: within budget)
    memory: idle after closing them: 114.5 MiB working set, 170.2 MiB private, peak 159.5 MiB; 0 child process(es) 0.0 MiB, total 114.5 MiB (budget 384.0 MiB: within budget)
    memory: after 10 open/close cycles: 115.0 MiB (+0.5 MiB from idle)
    memory: settled after the cycles: 115.0 MiB working set, 170.2 MiB private, peak 159.5 MiB; 0 child process(es) 0.0 MiB, total 115.0 MiB (budget 384.0 MiB: within budget)

So idle is 114.5 MiB against a 384 MiB target, and the whole process tree is
115.0 MiB against a 1 GB ceiling. Ten open/close cycles add 0.5 MiB and then
settle, which is the allocator keeping a small block, not a per-open leak. The
one or two child processes in the cold-start line are the console helpers that
started the probe; they exit and are counted, not hidden.

The Module Manager is `modules.rs`, with rows in a new Hub Modules section.
36 modules: 6 in the core (desktop, window manager, input, rendering, Hub and
settings) and 30 optional (Files, Terminal, Timeline, Monitor, Store, Browser,
Connect, Network, Display, Gaming, Hardware, Power, Recovery, Spaces, Assistant,
Skills, Organization, Builder, Theme Studio, Widgets, Automations, Capture,
Extensions, Updates, Accessibility, Profiles, Focus, SDK, Developer console,
Intelligence). Each row has an identifier, a version, the modules it needs, the
permissions it uses, the folder that holds its data, a sentence about when it
does work, an on/off state, the real size of its data folder and the file that
holds its saved state.

The core cannot be turned off: a press says it is part of the core and the
desktop needs it to start. A module that another enabled module needs is refused
with the dependants named ("Connect is needed by Network, Organization"), and a
module whose dependency is off refuses to come on and names the dependency. An
app that is off does not open: the window press says so. The off list is saved
in `modules.txt` and comes back after a restart.

Measured effect of turning 28 optional modules off (same probe, same host, only
the saved list differs):

    memory: modules: 8 of 36 modules on, 28 turned off · shared binary 15.8 MiB
    memory: idle after closing them: 114.8 MiB working set ... total 114.8 MiB

That is no change, and the reason is the design: a feature already does nothing
until it is used, so switching it off stops its work (its window cannot open,
its section is not drawn) but cannot free code that is linked into the one
binary. This build therefore has no per-module uninstall: the installed size of
a module is the shared binary, and a real uninstall needs separate module
artifacts that this build does not produce. That is the honest limit, not a
claim of savings.

Limits for the directive: the numbers above are one host, a warm file cache and
a fresh state folder; cold-start wall time is not measured here, only memory.
There is no memory-pressure handler that clears caches on demand. Modules ship
inside one binary, so "installed size" and "uninstall" work at the level of
state and work, not of separate files. `cargo test --tests` runs 534 tests, 0
failed, including six new `modules` tests and three new `memory` tests.
`--test-interactions` runs 321 assertions, 0 failed, 14 of them new.

## Wave 2 follow-up 10 — the SDK as a toolchain, not a format

Mission 52 shipped the manifest format, the eight primitives and the docs text,
but a developer had no way to make, test or package an extension. That is what
this pass adds: `--sdk` with four verbs. It runs before any window opens, loads
no theme, tokens or state and returns at once, so it costs nothing while nobody
calls it.

    sdk: new wrote ...\sdk53\example.notes.aether and example.notes.md
    sdk: check example.notes 1.0.0 api 1: 1 action(s), 1 permission(s), all granted; 143 byte(s) in ...\example.notes.aether
    sdk: action ext.example.notes.note (notify) maps to a shell primitive
    sdk: pack wrote ...\sdk53\out\example.notes.aether (sha256 9bf6d5f9acfa83474855a304a7e57d4237a58ec474ad07e22f4def02fe66e688)
    sdk: docs wrote ...\sdk53\sdk.md (2025 byte(s))

- `new <folder> <id> [name]` writes a working `.aether` file and a short note
  beside it. A second run refuses to overwrite the file.
- `check <file>` reads one file, refuses one over 256 KiB before reading it,
  reports the id, version, API, each action with its primitive, each permission
  and any that the shell does not grant, and exits non-zero when one is missing.
  A broken line is named with its reason ("is not a primitive").
- `pack <file> <folder>` copies the checked file to `<id>.aether` and writes
  `<id>.aether.sha256` in the `sha256sum` format, so a receiver can check it by
  hand. It refuses a manifest that asks for a permission this build does not
  grant.
- `docs <file>` writes the developer page from the live action registry, so the
  docs cannot drift from what the build offers.

The Hub Developer "Write SDK docs" press now follows the same rule as the rest
of the manager: it is disabled while the `tool.sdk` module is off, and the note
says why. With the module on, the press writes the page and the page names the
live `app.open` action.

Resource use: the toolchain keeps no state and holds no cache; each verb reads
at most one 256 KiB file and returns. Measured with `--memory-demo` on the
release build before this pass (commit 24810f7) and after it, same host, fresh
state, 1280x700:

    before: cold 96.4 MiB, multitasking 111.5 MiB, idle 114.5 MiB, after 10 cycles 115.0 MiB
    after:  cold 96.7 MiB, multitasking 112.0 MiB, idle 115.1 MiB, after 10 cycles 115.9 MiB

Idle stays at 115.1 MiB against the 384 MiB target, and the process tree is
115.9 MiB against the 1 GB ceiling. The 0.6 MiB difference is inside the run to
run noise of the allocator; the feature adds no process, no thread and no timer.

Tests: four new `sdk` unit tests cover the scaffold, check and pack round trip,
the size limit, a broken manifest and the command line writing real files. Five
new interaction assertions cover the refused docs press, the written page, the
live registry section, the scaffold check and the pack with its checksum. The
suite is 542 tests across 21 binaries, 0 failed; 326 assertions, 0 failed.

Limits: an extension still cannot call arbitrary code. It declares actions that
map to the eight shell primitives, and that set is unchanged by this pass. Pack
copies and checksums one text file; there is no multi-file bundle, no version
range check and no install-from-package command, because the Hub Developer
section already installs a `.aether` file. The docs page is written on demand,
never held in memory between presses.

## Wave 2 follow-up 11 — extensions load on demand, behind the module gate

Mission 53 read the extension folder at every start: `load_extras` called
`discover` during boot, so the shell parsed every `.aether` file, held every
manifest and registered nothing until a person pressed Start. The directive says
a feature must do no work and hold no resources until it is used, so that load
moved.

`Extensions` now has `ensure(module_on)`: the first call reads the folder once,
a second call returns the same list without a read, and a call with the
`tool.extensions` module off refuses before it touches the disk. Boot calls
nothing. The read happens on the first "Find extensions" press in the Hub
Developer section or on the first `ext.` action, so a calling action cannot
fail with "unknown action" before the folder was ever read. An extension entry
also carries the size in bytes of the file it came from, and `read_bytes` and
`scans` record what the scans cost.

`--extensions-demo` builds a folder with one good file, one broken file and one
`.txt`, then runs the real code:

    extensions: before any use: loaded false · bytes read 0 · scans 0
    extensions: module off refused: The Extensions module is off. Turn it on in the Hub Modules section.
    extensions: after the refusal: loaded false · bytes read 0 · scans 0
    extensions: first ensure: 2 entry(ies), 233 byte(s) read, 1 scan(s) of a 3-file folder (the .txt is ignored)
    extensions: example.notes 1.0.0 · 167 byte(s) · 1 action(s) · 1 permission(s) · off, consent needed
    extensions: broken.aether isolated with an error: "nope" is not a primitive.
    extensions: second ensure: 2 entry(ies), 233 byte(s) read, 1 scan(s) (no new read)

The refusal is real: with the module off, loaded stays false, bytes read stays
0 and scans stays 0, so the gate speaks before any file is touched. The broken
file is isolated with its reason and the good file still loads. The `.txt` in
the folder is not read at all.

Memory, `--memory-demo`, release, same host, 1280x700, fresh state:

    before (4df6521): cold 96.7 MiB, multitasking 112.0 MiB, idle 115.1 MiB, after 10 cycles 115.9 MiB
    after:            cold 97.3 MiB, multitasking 111.6 MiB, idle 114.6 MiB, after 10 cycles 115.2 MiB

Idle is 114.6 MiB against the 384 MiB target and the tree is 115.2 MiB against
the 1 GB ceiling. The difference from the last run is inside the run to run
noise; what changed is that no extension file is parsed or held at start.

Tests: two new `extensions` unit tests cover the lazy path (refusal first, one
scan, no second read) and isolation with the real byte count, where the `.txt`
must not be counted. Seven new interaction assertions cover the unread folder at
boot, the first read, the second no-op, the module refusal with zero scans, the
refused extension action, and the Hub install press. The suite is 544 tests
across 21 binaries, 0 failed; 333 assertions, 0 failed.

The gate also found one defect outside this row and fixed it: the recovery
self-test compared "advice ran no operation" against the call log at a moment
when a worker from the previous step could still write a `snapper ... list`
line, so the check failed once in a full run and passed alone. The test now
waits for the call log to stop moving before it takes the baseline; it passes
115 of 115 in the same full run.

Limits: the folder is read once per run, so a file added while the shell runs
appears after a restart or a second Find extensions press only if the first scan
failed. Extension state (enabled, grants) is still memory only: it is not saved,
so a restart needs Start and consent again. An extension action still maps to
the eight primitives; no extension code runs.

## Wave 2 follow-up 12 — the console records only while it is open

Mission 54 had a bounded log, filters, export and redaction, but it wrote a line
for every action and event from the first frame, whether or not anyone had ever
opened it. That is work and memory for a feature nobody asked for, so it moved
behind two gates.

`Console::set_capture(on)` is the switch. `ShellCore` sets it every frame to
"module on and (window open or pinned)". With recording off, `log` returns
before it formats, redacts or stores anything, and counts the line in
`withheld`. Closing the console clears the kept lines and the byte count, so it
gives the memory back instead of holding a stale log. A "Keep console
recording" button in the Hub Developer section pins it when a person wants the
history of a closed window.

The bounds are now real numbers, not just a line count: 600 lines, 1 MiB of
messages in total, and 4096 characters per line with a "… [cut]" marker. The
log reports lines, held bytes, dropped lines and withheld lines, and the export
carries the same figures.

`--console-demo` on the release build:

    console: caps 600 line(s), 1048576 byte(s), 4096 character(s) per line
    console: recording false
    console: 10000 line(s) while off: kept 0, 0 byte(s) held, 10000 withheld
    console: 10000 line(s) while on: kept 600, 28200 byte(s) held, 9400 dropped
    console: one 100000-character line: kept 4103 character(s) with the cut marker
    console: a secret line is stored as "token= [redacted]"
    console: after closing: kept 0, 0 byte(s) held, withheld 10000

The console module now owns the Dev window, so turning it off in Modules closes
and refuses that window, and nothing is recorded while it is off.

Memory, `--memory-demo`, release, 1280x700, fresh state:

    before (69b75e5): cold 97.3 MiB, multitasking 111.6 MiB, idle 114.6 MiB, after 10 cycles 115.2 MiB
    after:            cold 96.7 MiB, multitasking 111.5 MiB, idle 114.9 MiB, after 10 cycles 115.5 MiB

Idle is 114.9 MiB against the 384 MiB target and the tree is 115.5 MiB against
the 1 GB ceiling. The difference is inside the run to run noise of the
allocator. What changed is that a closed console adds nothing to the process, no
matter how many actions run.

Tests: two new `devconsole` unit tests cover the refused write and the release
on close, and the per-line cut with the byte cap; four existing tests now turn
recording on first, which is the real contract. Seven new interaction assertions
cover the closed console, a withheld line, recording on the first open, a kept
action, the release on close, the pin and the module gate. The suite is 550
tests across 21 binaries, 0 failed; 340 assertions, 0 failed.

Limits: the console is a memory log, not a file; nothing is written to disk, so
a crash keeps no history. The pin keeps at most the same 600 lines and 1 MiB.
Lines are counted as withheld while recording is off, so the counters grow
without limit as numbers, not as memory. The panel shows the log for the frame
after the window opens, because the switch is set at the end of the frame.

## Wave 2 follow-up 13 — the audio center writes the real system volume

Mission 55 listed devices and kept a volume number and a mute flag in its own
memory. The text said the volume was "applied by Aether to its own sound", which
was true only in the sense that nothing was applied at all. That gap is closed.

The level and the mute state now come from the default output endpoint and go
back to it. On Windows the code calls Core Audio directly: `CoCreateInstance`
with the MMDevice enumerator, `GetDefaultAudioEndpoint(eRender, eMultimedia)`,
`Activate` with `IAudioEndpointVolume`, then `GetMasterVolumeLevelScalar`,
`GetMute`, `SetMasterVolumeLevelScalar` and `SetMute`. The interfaces are called
through their real vtables; no new crate was added, because the COM entry points
already in `windows-sys` cover it. On Linux the same four operations go through
`pactl get-sink-volume`, `get-sink-mute`, `set-sink-volume` and `set-sink-mute`.
Every write is read back, so a refused change cannot look like a success, and
Find audio replaces the shown level with the system's real one.

The Hub System section has Find audio, Mute, −, + and one Apply press. Only
Apply writes, so a slider drag or a repeated press never calls the endpoint on
every frame, and the press follows the `app.display` module.

`--audio-demo` on the release build, on this host:

    audio: system before: 61%
    audio: set 37% -> read back 37%
    audio: mute -> read back 37%, muted
    audio: restored -> read back 61%

So the value came from Windows, the write reached the endpoint, the mute took
effect, and the exact previous level and mute state came back. The run leaves
the machine as it found it and fails if it does not.

Memory, `--memory-demo`, release, 1280x700, fresh state:

    before (922c2ee): cold 96.7 MiB, multitasking 111.5 MiB, idle 114.9 MiB, after 10 cycles 115.5 MiB
    after:            cold 97.1 MiB, multitasking 111.6 MiB, idle 114.9 MiB, after 10 cycles 115.5 MiB

Idle is 114.9 MiB against the 384 MiB target and the tree is 115.5 MiB against
the 1 GB ceiling. The endpoint is opened only for a read or an apply, which is
why the idle numbers do not move.

Tests: four new interaction assertions cover the real scan, the state coming
from the system, the Hub rows, the mute press and the module gate on the audio
surface. No unit test touches the endpoint, because a unit test must not change
the sound of the machine it runs on. The suite is 550 tests across 21 binaries,
0 failed; 345 assertions, 0 failed.

Limits: per-application volume still needs an audio session API this build does
not call, and the surface says so. Output selection is a saved preference: the
endpoint used is always the system default, because changing the default device
needs the undocumented policy interface. The display and audio screen keeps its
own preview model, so a level set there is applied when the same person presses
Apply in the Hub. The demo moves the real level for about a second and restores
it; it fails loudly if the restore does not match.

## Wave 2 follow-up 14 — the intelligence layer was not gated and trusted itself

Mission 56 had the registry, the grants, the bus, the globs, the duplicate
refusal, the console and Hub inspection. Three things in that list were not
true enough to stand.

**The module switch did nothing.** `tool.intel` was listed in Modules with a
profile text, a person could turn it off, and every action ran anyway. The
switch now gates `run_action`, so with the layer off no action runs and the
caller gets "The intelligence layer is off. Turn it on in Modules." The Hub
Home surface shows "Layer off" and hides the quick actions behind the sentence
"The intelligence layer is off; actions are refused."

**An action could claim what did not happen.** `execute` returned whatever the
executor said. `run_action` now reads the claimed effect back from the shell:
the notice store for `notify`, the window list for `app.open` and `app.close`,
the workspace index for `desktop.switch`, the active recipe for `theme.set`,
the window list for `hub.open`. When the read-back disagrees, the call fails
with "reported success, but the shell shows …" instead of a green line. That is
what the interaction test proves: with the display module off, `app.open
app=display` reports "Opened Display and sound", the window is not there, and
the call comes back as an error.

**The re-entrancy guard could never fire.** The bus has no callbacks, so its
depth counter was dead code: `publish` could never be re-entered. The real
refusal has always been in the shell's emitter, which refuses to start another
round of workflows while one is running. That refusal now counts on the bus
(`note_refusal`), so the number is real and the demo shows it. The bus keeps
400 records and drops the oldest; a test now proves that.

**A registry argument was declared wrong.** `desktop.switch` declared `index`
as text although the executor needs a number, so the registry could not check
it and the error came from the executor instead. It is declared as a number
now, and `--intel-demo` shows the layer's own refusal.

`--intel-demo`, release build, on this host:

    intel: 18 action(s) in 14 categories, 10 of 10 permissions granted
    intel: notify -> Notified: Layer probe; the notice store now holds "Layer probe"
    intel: nope refused: "nope" is not a registered action.
    intel: app.open refused: Argument "app" is required.
    intel: desktop.switch refused: Argument "index" is not valid: expected a number.
    intel: search refused: Permission denied: Files.
    intel: duplicate listener refused: probe already listens to window.*.
    intel: window.* reached 2 listeners for window.opened and 0 for window.frame.moved
    intel: 425 publishes kept 400 record(s) (cap 400)
    intel: a nested publish was refused 1 time(s)
    intel: layer off -> The intelligence layer is off. Turn it on in Modules.
    intel: layer on -> hub.open accepted, Hub window open: true

The demo exits non-zero when a line does not hold. Two listeners receive
`window.opened` because the shell subscribes its automations to `window.*` and
the demo adds a probe listener; `window.frame.moved` is three parts against a
two-part pattern, so it is correctly not delivered.

Memory, `--memory-demo`, release, 1280x700, fresh state:

    before (1777a25): cold 97.1 MiB, multitasking 111.6 MiB, idle 114.9 MiB, after 10 cycles 115.5 MiB
    after:            cold 96.7 MiB, multitasking 111.2 MiB, idle 114.9 MiB, after 10 cycles 115.7 MiB

Idle is 114.9 MiB against the 384 MiB target; the settled tree is 115.7 MiB
against the 1 GB ceiling. The layer adds no idle work: the registry is data
built once at startup, the bus records only when something happens, and the
read-back costs one pass over a list the shell already keeps.

Tests: four new interaction assertions cover the registry, the read-back that
catches a false claim, the module gate both ways, and the Hub state. Two bus
tests changed or joined the suite (refusals counted, cap trimming). The suite is
550 tests across 21 binaries, 0 failed; 350 assertions, 0 failed.

Limits: the read-back covers the six actions whose effect is a list the shell
holds. `search`, `capture.screen`, `session.lock` and the widget and profile
actions have no such list, so those return a result that is not checked; the
code returns `None` there, not a silent pass. The bus keeps no payload history
on disk, so the console shows the last 400 events of this session only. A
workflow that publishes a topic is refused, not queued: the event is recorded
and does not run anything.

## Wave 2 follow-up 15 — row 57, observability

The queue ended at mission 56. Row 57 was asked for, so it was written and
built: one place that answers how long this run has been up, how long a frame
took, how long a call took, how much memory this process holds, and what it just
did.

**One source.** `observability.rs` holds an `Observability` value: an `Instant`
from startup for uptime, a 240-entry ring of real frame times, a 64-entry ring
of action calls, and a 256-entry trace ring. `Report::lines()` formats all of
it once; the Hub Home row and panel and `--observability-demo` print that same
text, and `ShellCore::observability_lines()` is the only reader.

**A fallback says so.** The memory figure is `memory::sample()` — the same
`GetProcessMemoryInfo` reading the memory directive uses, labelled
`WorkingSetSize`. When the platform refuses it, `memory_line()` returns "Memory
unavailable: <why>; no number is shown" and holds no figure. A test asserts the
fallback line contains no `MiB`.

**The module switch is real.** `tool.observability` is in Modules with a
profile. Off, `draw` records no frame, `run_action` records no command or trace,
`emit` records no event, and the Hub shows "Off" and the one off sentence. On,
recording resumes from that point; nothing is replayed.

**Frame time is measured from real draws.** The demo builds an `egui::Context`,
installs the theme fonts, and calls the same `ShellCore::draw` the window uses
90 times, then reports the percentiles of the 89 samples it kept. The first draw
only starts the clock, and it is the slow one: it loads the font atlas.

`--observability-demo`, release build, on this host:

    obs: Uptime 1s · 89 frame(s) measured
    obs: Frame time p50 460 µs · p95 871 µs · worst 287.9 ms
    obs: Memory 24.2 MiB resident (WorkingSetSize)
    obs: Commands 0 (0 refused) · none yet
    obs: 89 frame(s) recorded; the first draw only starts the clock
    obs: p50 Some(460) µs, p95 Some(871) µs, worst Some(287900) µs
    obs: commands: 2 (1 refused), slowest Some(("notify", 1984))
    obs: 3 trace record(s), newest: Some("1s refused nope: \"nope\" is not a registered action.")
    obs: 256 traces kept (cap 256)
    obs: Memory unavailable: simulated: the platform probe refused; no number is shown
    obs: the fallback names the failure and shows no figure
    obs: a later real reading: Memory 25.3 MiB resident (WorkingSetSize)
    obs: module off -> "The observability module is off; nothing is measured.", commands 2 -> 2
    obs: module on -> Uptime 2s · 89 frame(s) measured

The demo exits non-zero when a line does not hold. Three traces, not two, because
`notify` also emits an event; the ring records actions, refusals and events.

Memory, `--memory-demo`, release, 1280x700, fresh state:

    cold 92.5 MiB · multitasking 103.5 MiB · idle 108.3 MiB · settled 111.8 MiB

Idle is 108.3 MiB against the 384 MiB target and 111.8 MiB against the 1 GB
ceiling. The module adds no idle work: it reads memory once a second and appends
to three arrays that stop at their cap.

Tests: six unit tests cover the percentiles from real samples, the caps and the
oldest-first drop, the memory fallback with no figure, the command tally and the
slowest call, trace text cutting, and the time text. Six interaction assertions
cover real draws being timed, the percentiles, a real action being timed and
traced, an honest memory line, the module switch both ways, and the report
returning. The suite is 562 tests across 21 binaries, 0 failed; 356 assertions,
0 failed. The module appears twice in the test total because the file is built
into both the library and the binary, as every shared module is.

Limits: the trace and both rings live in memory only, so a restart starts empty.
Frame time is the CPU time of `draw`, not the display's presentation interval.
Memory is this process alone, not its children. The worst frame is the first
draw and stays in the window until 240 frames push it out, which is four seconds
at 60 Hz. The trace records actions, refusals and events, not every widget
change. `Cmd::Undo` in `app.rs` is still a dead command with a TODO: nothing
constructs it, and it was left alone because wiring a desktop undo to the Files
journal would claim an undo the desktop does not have.

## Wave 2 follow-up 16 — broad hardware compatibility

Mission 58 asks for a release that works across the major PC and laptop vendors,
with honest levels and no universal-compatibility claim. The parts that can be
built and tested without the physical machines were built; the physical runs are
listed as untested, because they are.

**The database is code, and VERIFIED is structural.** `hardware_compat.rs` holds
24 component rows: Intel and AMD CPUs, Intel/AMD/NVIDIA graphics, Intel, MediaTek,
Realtek and Broadcom Wi-Fi, Ethernet, audio, USB, Bluetooth, touchpads,
keyboards, webcams, NVMe and SATA, printers, fingerprint readers and keyboard
backlight. Each row names its upstream driver, firmware package, level and
reason. `Entry::effective_level` returns VERIFIED only when the row carries a
`TestRecord` from a physical machine. No row has one, so the verified count is
zero everywhere, and a unit test fails if a verified count ever appears without
a record.

**No hardcoded machine.** Lookup matches a driver strongly, then a device name,
then a vendor, so an Intel Wi-Fi card does not match the Intel processor row just
because the vendor is Intel. The first version did exactly that; the test caught
it and the scoring fixed it.

**The Hardware window shows it.** Every device row carries its level, the
overview prints the counts and the rule, and an **Export report** button writes
`hardware-report.txt`: kernel, distribution, board, BIOS, package manager,
firmware state, every device with driver and level, diagnostics, temperatures,
problems and the nine untested vendors. That file is the first step of the
diagnostic collection guide.

**Firmware.** fwupd is detected with `fwupdmgr --version`; when it is absent the
window says so and offers nothing. **Check** runs
`fwupdmgr get-updates --no-reboot-check`, read-only. **Write…** opens a
confirmation dialog, and the engine refuses `firmware_update(false)` before any
command runs. A test proves no `fwupdmgr update` command is issued without
approval. Only signed LVFS offers are written.

**Boot and recovery were already in the build config, and are now documented.**
`build/live/auto/config` sets `--bootloader "syslinux grub-efi"` with
`--binary-images iso-hybrid`, so one image boots on UEFI and on legacy BIOS. The
failsafe entry carries `nomodeset noapic noapm nodma nomce nolapic nosmp
nosplash vga=normal`, which is the fallback graphics path when a driver fails.
The live session boots without install. Missing hardware does not stop the
desktop: the empty-host fixture has no bus, no sensors and no package manager,
and the shell still draws.

**Docs.** `docs/AETHER_HARDWARE_COMPAT.md` is the compatibility contract: target,
levels, every component with driver and firmware, vendor coverage, boot and
recovery, firmware policy, driver rules, diagnostic collection and the limits.
`docs/HARDWARE_TEST_MATRIX.md` lists test slots per vendor and family, separate
VM rows for boot and regression only, and the core functions each physical run
must check. Every slot is NOT TESTED. `docs/AETHER_HARDWARE.md` gained the
levels, the export and the firmware section.

`--compat-demo`, release build, on this host:

    compat: 24 row(s): 18 compatible, 6 partial, 0 unsupported, 0 verified
    compat: rule: VERIFIED needs a recorded run on that machine. An upstream driver alone is COMPATIBLE, not VERIFIED.
    compat: Compatibility: 0 verified · 1 compatible · 0 partial · 0 unsupported · 1 not in the database.
    compat: Dell (Latitude, XPS, Inspiron, Precision): not tested
    ... HP, Lenovo, ASUS, Acer, MSI, Framework, System76 and custom desktop: not tested
    compat: report C:\Users\zaidt\AppData\Local\Temp\aether-hardware-report.txt · 55 line(s) · 2482 byte(s)
    compat: | Kernel: 3.6.10-5a1665c8.x86_64
    compat: devices read: 2 · firmware: fwupd not installed

The demo exits non-zero when a verified row exists without a record or the
export is incomplete. This host is Windows with Git Bash, so the kernel line is
Git Bash's `uname`, and the device count is low because `/sys`, `lspci` and
`lsusb` are not there. The engine reports what the tools returned and marks
nothing as tested, which is the honest outcome on a non-target host.

Tests: six unit tests cover the evidence rule, the cell contents, the scoring
lookup, the vendor list, the counts and the record promotion. Eight self-test
checks cover the derived counts, the zero verified count, a compatible device,
the rule in the summary, the exported report, the firmware approval refusal, the
absence of any firmware command and the fwupd-absent text. Four interaction
assertions cover the summary, the zero verified count, the export file and the
firmware refusal. The suite is 574 tests across 21 binaries, 0 failed; 360
assertions, 0 failed; `--test-hardware` 88 checks, 0 failed.

Memory is unchanged from row 57: the database is a static table, the export runs
only when the button is pressed, and detection still runs only while the window
is open. Idle stays at the 108.3 MiB measured then, against the 384 MiB target.

Limits: no physical machine has been tested, so every level is from upstream
driver support and the verified list is empty. Suspend and resume, brightness
keys and keyboard backlight are untested on every machine; the backlight row is
PARTIAL. Fingerprint readers are PARTIAL. Firmware writes need fwupd, which this
host does not have, so only the refusal path was exercised here. ARM64, 
Thunderbolt docks and vendor-only peripherals are out of scope for v0.0.1. The compatibility matrix is a test plan, not a support claim.

## Wave 2 follow-up 17 — firmware proven end to end, layout checked at 960×640

**Firmware was only proven on its refusal branch.** `fwupdmgr-stub` is now a
cargo binary (`src/bin/fwupdmgr-stub.rs`, `test = false` so it adds no test
target). `--test-hardware` copies it into a temporary folder as `fwupdmgr`, puts
that folder first on PATH for the test process, and drives the real engine with
`RealRunner`, so a real child process runs: PATH lookup, job machinery, history.

What the seventeen new checks prove:

- with a PATH that holds no fwupdmgr, the absence is stated and a check is
  refused with its reason;
- with the stub first on PATH, `fwupdmgr --version` is read and
  `fwupdmgr get-updates --no-reboot-check` runs, and the offered UEFI dbx update
  appears in the job log;
- `firmware_update(false)` is refused, the notice says "Confirm it first", and
  the stub log holds no `update` line;
- `firmware_update(true)` runs exactly `update --no-reboot-check -y`, and the
  job log shows "Successfully installed";
- a stub that exits 3 leaves the job Failed and the history not ok, so a
  failure cannot look like success;
- no URL ever reaches the stub, so no untrusted source is used;
- the folder is removed and PATH is restored before the test returns.

`--test-hardware`: 105 checks, 0 failed, exit 0.

**The window layout was assumed, not checked.** The offscreen renderer still
returns "not implemented", so no screenshot exists. `firmware_layout()` is now
the one computation both the draw and the test use. Two tests at 960×640 assert
the firmware card sits inside the window and its scroll area, both buttons sit
inside the card, `Check` ends before `Write…` begins, the note keeps its 300 px,
no buttons appear without fwupd, and the Export and Rescan header buttons do not
collide. The first run failed on the header check (the buttons sit two pixels
above the content rect by design), and the test was corrected to check the
window bounds; the firmware card passed first time. The precise limit is now in
`docs/AETHER_HARDWARE.md` and `docs/AETHER_HARDWARE_COMPAT.md`: layout is
verified by rect tests, not by pixels.

The four levels are unchanged: `counts()[0]` is 0, every VERIFIED needs a
`TestRecord`, and the docs keep calling the matrix a test plan.

Tests: 579 across 21 binaries, 0 failed; 371 interaction assertions; 105
hardware checks; counts PASS (46 claims over 16 files). The stub adds no test
binary because its bin target sets `test = false`. Its folder is under the
system temp directory and is deleted by the test; the release build still
contains the stub next to the shell, which is a packaging decision for the ISO
build to exclude.

## Wave 2 follow-up 18 — the fake fwupdmgr cannot ship

Follow-up 17 left the stub in `target/release`, which is the artifact set a
release build hands to packaging. A fake `fwupdmgr` on a user's machine is the
leak the mission forbids, so the stub is now behind a cargo feature:
`required-features = ["test-tools"]` in `shell/Cargo.toml`. A plain
`cargo build --release`, which is what `scripts/build-shell.sh` runs, cannot
produce it, and cargo refuses `--bin fwupdmgr-stub` without the feature.

`scripts/check-release-artifacts.sh` proves it on the real folder: it removes a
stale stub and its `.d` file, rebuilds the release set the normal way, fails if
any `*fwupdmgr*` file is present, prints the binaries, and checks cargo's refusal
names the required feature. The second run after fixing the stale-dep-file case
printed:

    artifact-check: release binaries:
    target/release/aether-shell.d
    target/release/aether-shell.exe
    artifact-check: cargo refuses the stub without test-tools, as intended
    artifact-check: PASS. The release set carries the shell only.

`tests/run-all.sh` runs that script before the hardware self-test, so the check
cannot be skipped silently. `tests/test_hardware.py` builds the stub on demand
with the feature before it runs `--test-hardware`, so the firmware proof still
runs without a real fwupd; its old literal "80 checks" assertion became a regex
so it cannot drift again. `docs/RUNBOOK_BUILD_HOST.md` states the exclusion
requirement for packaging, including a warning not to copy the whole release
folder into the ISO stage.

`--test-hardware` after the change: 105 checks, 0 failed, including all firmware
cases against the newly built stub. The four compatibility levels are unchanged:
0 verified, no physical machine, and the matrix is still a test plan. The layout
limitation is still stated the same way: the offscreen renderer returns "not
implemented", so the 960×640 evidence is a rect check, not a screenshot.

## Wave 3 follow-up 19 — the browser session loads only when its module is on

Turning optional modules off saved no memory, and that was structural, not a
bug in the switch: the shell is one binary and `ShellCore::new` built every
engine, including the Browser, which read its whole saved session from disk.
The module switch gated what a person could open, not what was loaded.

The Browser is the largest optional state (tabs, history and bookmarks in one
JSON file). It is now deferred:

- `Browser::deferred` builds an empty browser and records that the session is
  pending; `Browser::ensure_state` reads the file once and is a no-op after;
- `ShellCore::new` uses `deferred`, and `load_extras` calls `ensure_state` only
  when `app.browser` is on, after `modules.txt` is parsed;
- the Hub's On press reads the session at that moment, and the first frame that
  draws the window reads it as a fallback;
- `save()` refuses to write while the state is pending, so an off module cannot
  overwrite a real session with an empty one;
- `--memory-demo` prints `browser session: N tab(s), M history entry(ies), K
  bookmark(s) read from ...` or `browser session: not read (the Browser module
  is off)`, so every figure below is tied to a stated state.

Measured on this host, release build, 6 runs each, alternating on and off, same
1,003,093-byte session (12 tabs, 6,000 history entries, 400 bookmarks):

| Point | On | Off | Difference |
| --- | --- | --- | --- |
| Cold start | 176.9 MiB | 174.8 MiB | +2.1 MiB |
| Idle after closing windows | 194.3 MiB | 192.1 MiB | +2.2 MiB |

Idle runs did not overlap: on 194.1–194.6, off 191.8–192.4. One extra off run
read 156.8 MiB because the platform trimmed the working set between runs; it is
not in the median. The demo stated `12 tab(s), 6000 history entry(ies), 400
bookmark(s) read` in every on run and `not read (the Browser module is off)` in
every off run. With no saved session the difference is not measurable (191.0 on
against 190.5 off), which is the right result: the cost is the state, not the
feature. The full method and its limits are in `docs/ZEN_LITE.md` §3.

## Wave 3 follow-up 20 — the Browser toggle is exercised, not assumed

Follow-up 19 proved the load path through `--memory-demo` and the module list
but never drove the in-app toggle. The interaction suite now does, with real
pointer events on the Hub row `mod-app.browser`:

- `off|app.browser` and a seeded session in the state folder before boot; after
  the window is up the browser has read the file 0 times, holds no history, and
  a `save()` leaves the file byte-for-byte unchanged;
- one click on the row turns the module on and reads the session exactly once:
  5 tabs, 120 history entries and 3 bookmarks become visible;
- `modules.enable` while already loaded leaves `state_reads()` at 1;
- a second click turns it off, the loaded state stays consistent, and a save
  keeps `https://example.com/119` in the file instead of writing an empty one.

`Browser` now counts its session reads (`state_reads()`), so "exactly once" is
an observed number, not an inference. As a negative control, the save guard was
disabled and the same run failed 4 assertions, including "an off module never
overwrites the saved session"; with the guard restored the suite is 371 passed,
0 failed. `README.md` now states 371 synthetic-input assertions.

The numbers were re-measured after the change, 6 runs each: cold start 176.9
against 174.8 MiB (+2.1), idle after closing 194.3 against 192.1 MiB (+2.2),
ranges as above. The change adds a counter and a test, so the state cost is
unchanged and the figure moved only by run-to-run noise.

## Wave 3 follow-up 21 — the module switch prints its own evidence

The module manager was only demonstrable in the UI or through the interaction
suite, so `--modules-demo` now drives it from a terminal. It builds a shell in a
temporary state folder, prints all 37 rows, turns `app.files` off through the
same call the Hub uses, asks the real `open` path for the window, prints the
saved file a restart would read, then turns the module back on and proves the
window opens.

The output is the evidence, not a summary of it:

    modules: 37 row(s): 6 core, 31 optional
    modules: row app.files | Files | on | v0.7.0 | needs nothing | data 0 B
    modules: summary: 37 of 37 modules on, 0 turned off
    modules: disable app.files -> Files is off. Its files stay; its data is kept.
    modules: app.files is off after the switch
    modules: open app.files while off: window open false, answer "Files is off. Turn it on in the Hub Modules section."
    modules: saved: # Aether modules: the ones a person turned off
    modules: saved: off|app.files
    modules: saved file C:\Users\zaidt\AppData\Local\Temp\aether-modules-demo-39132\modules.txt keeps off|app.files (61 bytes)
    modules: open app.files when on: window open true
    modules: saved after on: # Aether modules: the ones a person turned off
    modules: summary after the switch: 37 of 37 modules on, 0 turned off

The probe returns a failure when any check does not hold: the module must start
on, be off after the switch, the open must be refused with the reason, the saved
file must contain `off|app.files`, and the same open must work after the switch
back. The data column reads the demo folder, so it shows 0 B for every row by
design; the real Hub shows the config folder sizes.

`README.md` lists the command beside the other probes. Nothing about the module
format, the rows or the gate changed: this is a reader, not a second code path.

## Wave 3 follow-up 22 — memory per row, with a before and an after

One summary number cannot show what a mission cost. `scripts/measure-memory.sh`
now records one section per queue row and phase in
`design/renders/perf/MEMORY.md`: cold start, multitasking, idle after closing,
and the process tree sampled while the demo runs. It starts the release binary
with `--memory-demo` in a temporary state folder, so it reads the same three
phase lines the binary prints and nothing is estimated.

    bash scripts/measure-memory.sh 19 current
    memory: 19 — current
    memory: cold start 174.4 MiB, multitasking 190.6 MiB, idle 191.5 MiB (working set)
    memory: process tree: 1 process(es) seen
    memory: recorded in design/renders/perf/MEMORY.md

The section it wrote on this host:

| Phase | Working set | Private | Peak | Children |
| --- | --- | --- | --- | --- |
| Cold start | 174.4 MiB | 248.2 MiB | 192.4 MiB | 1, 7.4 MiB |
| Multitasking: Files, Terminal and Hub open | 190.6 MiB | 243.5 MiB | 192.4 MiB | 0, 0.0 MiB |
| Idle after closing them | 191.5 MiB | 243.5 MiB | 192.4 MiB | 0, 0.0 MiB |

The tree in that run was the shell alone (192.8 MiB) plus the parent id; the
sampler records every process it sees under the shell, so a child that appears
is kept even after it exits. `scripts/process-tree.ps1` walks Win32 children
every 500 ms; the Linux branch uses `ps` and is written but not run on this
host, and the record says so when no sampler runs.

A row must be measured twice to be a comparison: `before` before the change and
`after` on the same row. A single measurement is marked `current`, so it cannot
be mistaken for a pair. Mission 19 has only `current` here because its earlier
phases were recorded by hand in follow-ups 19 and 20; the attempt to rebuild
commit `0981a34` in a separate folder failed in `parking_lot_core`, so no second
number was invented.

The script fails with a usage error without a row or phase, rejects an unknown
phase, refuses a missing binary, and fails when any phase line is absent from
the demo output.

## Row 59 — acceptance notes, written before the build

**Numbering.** Row 57 is Observability (table above, commit `386590e`) and row
58 is hardware compatibility (`d5b25c4`). The next free row is 59, so the gap is
written there. Nothing existing is renumbered.

**Gap, quoted from the log.** "Screen control and voice (not implemented — COSMIC
portal has no RemoteDesktop interface; whisper.cpp + Piper not bundled)" and
"multi-step plans (planner validates/executes but plan *synthesis* from a model
is not implemented)". The roadmap names the same set as G8. Planning is chosen
because its runtime is already on this host and verified; the other three need
an engine, bundled models or a portal this host does not have, so they stay
blocked and are not part of this row.

**Deliverable.** A synthesis path next to `Planner.plan_from_actions` that asks
the loopback model for a plan and returns only validated steps. The model gets
the tool catalogue and a grammar-constrained response format; it never gets a
free-form command line. No shell execution, screen control or file write becomes
a tool because of this row.

**Acceptance (each must be shown, not asserted).**

1. A goal plus a fake inference client produces typed `Step`s in order, and the
   plan names every tool it used.
2. An unknown tool, a tool with a missing grant, malformed JSON or a model that
   is not reachable is refused with the reason; no partial plan runs, and no
   step is invented to fill the gap.
3. A consequential step still stops for single-use approval; a destructive tool
   is refused in an autonomous plan; a retried step is suppressed as a duplicate.
4. Every executed step records a receipt whose `verified` field comes from
   reading the effect back, and a refusal cannot look like success.
5. The loopback guard stays active: no request leaves 127.0.0.1, and a host in a
   model response is not obeyed.
6. Tests run in the normal gate: `python -m unittest discover -s ai/tests -t
   ai/tests` passes with new deterministic cases, and the existing real-runtime
   case is still skipped when no daemon is present. A live model run is evidence
   only if it happens; it is never assumed.
7. `docs/AETHER_AI_TESTS.md` gains a plan-synthesis row that says which parts are
   unit-tested, which ran against the real runtime, and which are not run here.
8. No claim about voice, screen control or a web engine moves: all three stay
   listed as not implemented in the row and the docs.

**Not in this row.** Bundling whisper/Piper, a Zen-Lite engine, the COSMIC
RemoteDesktop portal, and any change to the approval policy or tool registry.
If a later row needs those, it gets its own row and its own blocked reason.

**Evidence to record when built.** The sample goal, the model's raw plan, the
validated steps, each refusal case with its message, the test count before and
after, and the exact command that produced them.

## Batch B2 — Linux build, boot, session and failure-path evidence (17 December 2026)

Status: **DONE**. All results in this section are QEMU virtual-machine
observations on one WSL2 Debian 13.5 trixie build host. **No physical hardware
was tested.** Full report and logs: `release/b2-2026-12-17/B2_REPORT.md`.

- **Host and bootstrap.** WSL Debian 13.5 trixie, kernel
  `6.18.58.1-microsoft-standard-WSL2`, 12 CPUs, 7764 MiB RAM, `/dev/kvm`
  writable, QEMU 10.0.13 (Debian 1:10.0.13+ds-0+deb13u1), live-build
  1:20250505+deb13u1, debootstrap 1.0.141, rustc 1.85.1. The existing
  `scripts/bootstrap-debian.sh` was executed for the first time: `bootstrap: 22
  passed, 0 failed`, 35 resolved required packages installed
  (`release/b2-2026-12-17/host/bootstrap.log`).
- **Clean-clone build.** A fresh clone of the tracked tree built with
  `LIVE_WORK=/srv/aetheros-b2-20261217/live bash scripts/build-iso.sh
  --no-cosmic` exited 0, passed `check-iso.sh`, passed the full gate (`run-all:
  25 passed, 0 failed, 1 skipped`), and produced ISO `3718379ba6297ec34456dbd3f8fdbb2ef5e7054dbb261c2721ccbd43ae9cc6d3`
  (1,374,388,224 bytes) with shell SHA-256 `4b3c3c72…`. The 15 December Windows
  ISO `fcb04757…` was not touched. The first ISO is kept in the WSL host's
  `previous-build-20261217T182638Z` directory. Log:
  `release/b2-2026-12-17/build/clean-build.log`.
- **Genuine failure-path defect found.** The first `nomodeset` QEMU run showed
  that the image had no `chvt` binary (so `sudo -n chvt 2` failed silently and
  `/sys/class/tty/tty0/active` stayed `tty1`), and the wrapper ran as the live
  user, so its `/dev/tty1` and `/dev/tty2` redirects failed with `Permission
  denied`; the screen showed a shell error instead of the recovery message. The
  pre-fix evidence is kept in `release/b2-2026-12-17/qa/prefix-failure/`. This
  was fixed as a proven guest defect, not masked in the QA driver.
- **Fix.** Added `kbd` (provides `/usr/bin/chvt` and `/usr/bin/fgconsole`) to
  `build/live/config/package-lists/aether-core.list.chroot`; changed
  `aether-session` to write the VT1/VT2 messages through `sudo -n tee`, and to
  log the VT2 switch line only when `sudo -n chvt 2` succeeds; fixed
  `scripts/build-iso.sh` to replace copied `config`/`auto` directories and
  clear live-build `chroot_*`/`binary_*` stage markers so an incremental rebuild
  uses the current tree (and used `${LIVE_WORK:?}` to satisfy ShellCheck).
- **Post-fix rebuild.** Incremental rebuild on the same host with the cached
  chroot, all chroot and binary stages rerun: gate `run-all: 25 passed, 0
  failed, 1 skipped`, `boot-assets: 96 passed, 0 failed`, design lint 195
  checks with 0 warnings, `check-iso: all checks passed`. Final ISO
  `8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c`
  (1,375,731,712 bytes), `kbd 2.7.1-2`, shell SHA-256 `4b3c3c72…` matched
  cargo output. Log: `release/b2-2026-12-17/build/fixed-build.log`. This was an
  incremental rebuild over the clean-clone build, not a second cold build; both
  logs are included.
- **QEMU results on the final ISO** (QEMU 10.0.13, KVM, 4 vCPU, 4096 MiB,
  `-vga std` bochs-drm `0x1234`, `scripts/qa-b2.py`):
  - UEFI (OVMF) and BIOS (SeaBIOS) boots reached the Aether desktop and Welcome
    wizard at 1280x800 (nonblack 0.9619); boot-menu captures saved.
  - Session mode completed the wizard account step (test password `b2pass7`),
    changed the shadow hash, showed the wrong-password error ("The password did
    not match this account.") with `auth: pam_authenticate failed` in the
    session log, and unlocked with the new password (desktop diff 0.0003).
    Guest checks: kernel `6.12.117+deb13-amd64`, bochs-drm vendor `0x1234`,
    greetd active, `systemctl --failed` 0 loaded units, `/run/aether-session.log`
    names `virtual-gpu-llvmpipe`, `cage` and `aether-shell` at 1280x800.
  - Failure mode (`nomodeset`) wrote `/run/aether-session.log` and a 224-line
    `/run/aether-doctor.log`, moved the console to VT2 (`active=tty2`,
    `fg=2`), kept `systemctl --failed` at 0 loaded units, stayed at one
    `aether-session: start` before and after 8 s (no restart loop), and the VT2
    console showed the recovery message and accepted typed `tty` → `/dev/tty2`.
- **Open items.** No physical hardware was tested. Installer, persistence,
  LUKS2, Secure Boot, COSMIC, shutdown/reboot, Wi-Fi/audio/hardware devices and
  physical failure-path behaviour remain untested. Session and failure guest
  checks used direct-kernel QEMU boot of the same ISO's kernel/initrd; UEFI and
  BIOS captures separately prove firmware-boot desktop/wizard. The final ISO
  stays on the WSL host; the Windows `dist/` ISO remains the untouched 15
  December image.

## Batch B3 — Master blueprint and truth pass (18 December 2026)

Status: **DONE**. This is a documentation and test batch. No code, image or
physical-hardware claim was changed; **no physical hardware was tested**.

- **New root document.** `Aether_OS_Master_Build_Blueprint.md` records the real
  architecture (Debian 13 + Rust/egui shell + greetd + cage, live-build, native
  modules, AI control plane, optional COSMIC, planned installer), the 17 mission
ecosystem additions with purpose, priority, real state and delivery batch, a
  five-label status matrix (`VERIFIED`, `HOST-VERIFIED`, `TARGET-UNVERIFIED`,
  `PARTIAL`, `PLANNED/BLOCKED`), and the required sections: boot chain, live and
  installed disk layouts, service inventory, design system, permission model,
  privacy/no-telemetry policy, update and recovery model, installability plan,
  performance budgets (host and Linux targets separate), known limitations,
  risks, dependencies, decision log, release qualification checklist and the
  B0–B11 roadmap. Hardware rows stay NOT TESTED.
- **New test.** `tests/test_blueprint.py` has 6 tests: required headings,
  every named repository path exists, status labels and B0–B11 roadmap present,
  all 17 ecosystem items listed, hardware rows stay NOT TESTED (apart from the
  labelled QEMU rows), and no positive "implemented" claim lacks an evidence
  link on its line. It is wired into `tests/run-all.sh` and the structural file
  list (35 required files).
- **Truth pass.** `docs/ENGINEERING_PLAN.md` marks B3 done with its evidence;
  `README.md` points to the blueprint; `docs/IMPLEMENTATION_ROADMAP.md`,
  `docs/V0_1_IMPLEMENTATION_MATRIX.md` and `docs/RUNBOOK_BUILD_HOST.md` are
  reconciled to the B3 state. The blueprint marks installer, persistence,
  LUKS2, rescue, Connect service, A/B updates, COSMIC and physical hardware as
  planned, blocked or NOT TESTED exactly as the B2 evidence requires.
- **Verification.** `python tests/test_blueprint.py`, `python scripts/check-roadmap.py`
  (23 specifications, 110 paths) and `python tests/check_counts.py` (46 claims
  over 16 files) pass; `bash tests/run-all.sh` reports 26 passed, 0 failed, 1
  skipped on this Windows host.
- **Open items.** Physical hardware, installer, persistence, LUKS2, Secure
  Boot, COSMIC, Linux service integration, Connect service and rescue remain as
  listed in the blueprint status matrix and roadmap (B4–B11).


## Batch B4 — Control Centre, System Health and Focus integration (18 December 2026)

Status: **PARTIAL — host work done, Linux probe run on WSL, QEMU guest probe not
run**. No physical hardware was tested.

- **Integration audit.** `docs/LINUX_INTEGRATION.md` records the feature →
  service → command → fallback map, the audit of every engine
  (`display_audio`, `network`, `power`, `hardware`, `health`, `focus`, `prefs`,
  `updates`, `security`, `security_support`) and the new `shell/src/integration.rs`
  capability map. It probes 26 tools with `--version`, reports a reason per
  area, and runs mutations with fixed argument lists (`nmcli radio wifi on|off`,
  `bluetoothctl power on|off`, `powerprofilesctl set ...`), prefixing `pkexec`
  when not root and polkit is present. No shell string, no secret in argv or
  logs.
- **Control Centre and Settings.** The Control Centre quick panel now shows a
  System services block (Wi-Fi, Bluetooth, power availability, network name and
  the missing tools) with an Open button to Settings → System. Settings has a
  new System section listing all 15 areas with the answering tool or the reason
  they are off; quick actions are enabled only when their tool answered.
- **System Health.** `shell/src/health.rs` adds real Linux readers for load
  averages, GPU driver (`/sys/class/drm`), temperatures (`/sys/class/hwmon`),
  battery (`/sys/class/power_supply`), network state (`/sys/class/net`), failed
  units (`systemctl --failed`), recent errors (`journalctl -p err -b -n 20`),
  boot time (`systemd-analyze`) and SMART (`smartctl -H`, read-only). History
  stays bounded at 180 samples; sampling runs only while the Hub System section
  is on screen (`Health::set_active`); there is no daemon. New flags
  `--test-health` and `--health-probe`.
- **Focus.** Profiles now carry an optional shortcut set and apply to the real
  notification store (`dnd` and the new `important_only` filter), the shell
  volume and Linux `pactl`, theme mode, desktop and shortcuts. The optional
  schedule is off by default; when enabled it writes one local systemd user
  timer pair (`aether-focus.service`, `aether-focus.timer`) and
  `--focus-schedule-tick` applies the profile inside the window and leaves it
  outside. Disabling removes both files.
- **Fixtures and tests.** `tests/fixtures/linux/` holds 19 recorded file
  formats; `shell/tests/test_health.rs` and `shell/tests/test_focus.rs` add 11
  integration tests; `tests/test_linux_integration.py` (7 tests) runs both
  self-tests and checks the map, fixtures, probe script and fixed-argv rule.
  `tests/run-all.sh` runs it and lists `docs/LINUX_INTEGRATION.md`,
  `tests/test_linux_integration.py` and `scripts/qa-linux-integration.sh` as
  required files (38).
- **Verification (observed).**
  - `cargo test --tests`: 600 passed, 0 failed across 23 binaries.
  - `aether-shell --test-health`: 36 passed, 0 failed.
  - `aether-shell --test-integration`: 21 passed, 0 failed.
  - `aether-shell --test-interactions`: 393 passed, 0 failed.
  - `python tests/test_linux_integration.py`: 7 tests OK.
  - `bash tests/run-all.sh`: 27 passed, 0 failed, 1 skipped (the 2 AI symlink
    tests skipped on this Windows host).
  - WSL Debian 13.5 Linux build of the shell succeeded; the probe
    `scripts/qa-linux-integration.sh` passed with 0 failed and read real values:
    `cpu_percent=4.4`, `memory_percent=6.9`, `loadavg=8.08,6.35,3.39`,
    `gpu=card0 driver=faux_driver`, `battery=BAT1 percent=67 status=Discharging`,
    `network=eth0 state=up`; `wpctl` and `nmcli` were not installed and were
    reported as such; `boot_total_ms` and `smart` were unavailable on WSL.
- **Open items.** The QEMU guest probe of a rebuilt ISO was not run in B4 (the
  B2 ISO predates these flags), so the guest probe stays TARGET-UNVERIFIED.
  Wi-Fi, Bluetooth, audio, temperature, battery and external-display hardware
  stay NOT TESTED. B5–B11 are not started.

## Batch B5 — App Shelf / Store real package backend (18 December 2026)

Status: **PARTIAL — host work done, real APT probe passed on WSL, QEMU guest
probe not run**. No physical hardware was tested.

- **APT backend hardening.** `shell/src/store.rs` runs APT through fixed
  argument lists (no shell string): `apt-cache search --names-only`,
  `apt-cache policy`, `apt-cache show`, `apt-cache depends`, `apt-get -y
  install|remove`, `apt-get -y install --only-upgrade`, `apt-get -y upgrade`.
  Package ids and search words are validated (no leading `-`, no shell
  characters) before any process starts. `RealRunner` sets
  `DEBIAN_FRONTEND=noninteractive` and `LC_ALL=C`.
- **Authentication.** `stream_command_priv` runs directly as root; a normal
  user goes through `pkexec` (policykit prompt). Without root or `pkexec` the
  action fails before a process starts. A dismissed prompt (exit 126 or polkit
  text) is shown as "Authentication was cancelled or refused."
- **Progress and errors.** `apt-get` byte progress comes from `Need to get`
  and `Get: ... [kB]` lines. `classify_failure` explains lock contention,
  offline or failed fetch, missing package, interrupted dpkg, low disk space,
  unmet dependencies and refused authentication, and falls back to the last
  `E:` line.
- **Catalog and trust.** Typing in the Store search box on the APT backend
  queries `apt-cache search --names-only` and merges those results; a new
  search replaces the old remote results. The detail panel shows the candidate
  version, origin repository and URL, signature state from `apt-cache policy`
  ("Signed APT repository, checked by apt (GPG)" or "Installed package; no
  repository candidate"), installed size and Maintainer from `apt-cache show`,
  and dependencies. Publisher, ratings and screenshots are never invented.
- **Flatpak stays optional.** The sandbox filter is drawn only when the Flatpak
  backend is in use; AetherOS ships APT without Flatpak, so Flathub and remote
  controls stay hidden there. A removal bug was fixed: a package removed since
  the last refresh no longer stays marked installed, and a completed refresh
  no longer starts another refresh loop.
- **Tests and fixtures.** `shell/tests/test_store.rs` has 8 parser tests
  against recorded Debian trixie `apt-cache` output in `tests/fixtures/apt/`.
  `--test-store` now has 121 checks (was 50), including scripted APT search,
  detail, fixed argv, `pkexec`, lock/offline/refusal/missing-package failures
  and wrong-id refusal. `tests/test_store.py` has 5 tests. New probe:
  `aether-shell --store-probe [--store-package <name>]`.
- **Verification (observed).**
  - `cargo test --tests`: 608 passed, 0 failed across 24 binaries.
  - `aether-shell --test-store`: 121 passed, 0 failed.
  - `aether-shell --test-interactions`: 393 passed, 0 failed.
  - `python tests/test_store.py`: 5 tests OK; `python tests/test_blueprint.py`:
    6 tests OK; `python scripts/check-roadmap.py`: PASS (23 specifications,
    117 paths).
  - `bash tests/run-all.sh`: 27 passed, 0 failed, 1 skipped.
  - WSL Debian 13.5 (root, real APT 3.0.4): `--test-store` 121 passed, 0
    failed; `--store-probe` 16 passed, 0 failed. The probe read real metadata
    (`hello` 2.10-5, origin `trixie/main (deb.debian.org)`, repository
    `https://deb.debian.org/debian`, signed repository, 280 KB, Maintainer
    Santiago Vila), refused wrong ids, installed `hello` and removed it again.
- **Open items.** The QEMU guest probe of a rebuilt ISO was not run, so the
  guest acceptance stays TARGET-UNVERIFIED. Offline and lock failures were
  tested with scripted output and parser tests, not by cutting a guest's
  network. No physical hardware was tested. B6–B11 are not started.

## Batch B6 — AetherOS Rescue offline environment (18 December 2026)

Branch `mission/aether-os-2026-12`. Goal: a recovery path that works without
the desktop.

- **Rescue script.** New `build/live/config/includes.chroot/usr/bin/aether-rescue`
  (installed as `/usr/bin/aether-rescue`): POSIX sh strict mode, root check,
  numbered menu, no destructive default, no `eval`, no `mkfs`. Modes `--help`,
  `--summary`, `--collect [DIR]`, `--menu`/`--auto`; logs to
  `/var/log/aether-rescue.log` with a `/run` fallback. Menu: 1 summary,
  2 log export (`aether-doctor` bounded to 60 s, journal, dmesg,
  `/run/aether-session.log`), 3 read-only `fsck -n`, 4 unmounted filesystem
  repair with target shown and typed device confirmation, 5 bootloader repair
  (`grub-install`/`update-grub`) with target disk and typed confirmation,
  6 package repair (`dpkg --configure -a`, `apt-get -f install -y`) with
  confirmation on an installed system and an explanation on live media,
  7 snapshot/rollback hook only where snapper or Btrfs subvolumes exist,
  8 network check, 9 rsync user-data backup with source/target shown and
  confirmation, 10 reboot, 11 power off, 0 exit.
- **Boot integration.** `aether-rescue.service` runs the menu on tty1 only
  with `aether.rescue=1` and conflicts with `greetd.service`; the greetd
  drop-in `60-aether-rescue.conf` adds `ConditionKernelCommandLine=!aether.rescue=1`.
  The binary hook `0300-aether-rescue.hook.binary` adds "AetherOS Rescue (no
  desktop)" entries to syslinux (`isolinux/live.cfg`) and GRUB
  (`boot/grub/grub.cfg`) with `aether.rescue=1` and
  `live-config.noautologin` (stops live-config console autologin). Normal
  entries are unchanged; the hook is idempotent. The branding chroot hook
  installs the script as 0755 and enables the unit; `scripts/build-iso.sh`
  requires the script in the image and checks it is executable; boot-asset and
  ISO checks cover the script, unit, drop-in and both boot entries.
- **Recovery window.** `shell/src/recovery.rs` detects `/usr/bin/aether-rescue`
  (`rescue_tool`); the Recovery screen text names AetherOS Rescue and
  `sudo aether-rescue`; `--test-recovery` adds 2 checks (115 → 117).
  `docs/AETHER_RECOVERY.md`, `docs/FIRST_BOOT_QA.md` and
  `scripts/qa-first-boot.sh` (new rescue boot phase) are updated.
- **Verification (observed).**
  - `bash -n` on the script, both hooks, `build-iso.sh`, `check-boot-assets.sh`,
    `check-iso.sh` and `qa-first-boot.sh`: exit 0; `shellcheck -s sh -S warning`
    on the script and binary hook: clean.
  - `python tests/test_rescue.py`: 13 tests OK (script features/syntax/help,
    unit, drop-in, branding, build-iso, hook simulation idempotency, checks,
    shell link, docs/gate).
  - `bash scripts/check-boot-assets.sh`: 129 passed, 0 failed.
  - `aether-shell --test-recovery`: 117 passed, 0 failed; `--test-interactions`:
    393 passed, 0 failed; `cargo test --tests`: 608 passed, 0 failed across 24
    binaries.
  - WSL Debian 13.5 (root): `aether-rescue --summary` exit 0 (system, memory,
    disks, mounts, GPU, failed units); `--collect /tmp/aether-rescue-logs`
    collected 9 files; interactive menu runs with piped input refused a mounted
    device (`/dev/sdd`), refused wrong typed confirmations for filesystem and
    bootloader repair without running `fsck`/`grub-install`, declined package
    repair, backup and reboot with no change, ignored an empty and unknown
    choice (`No action taken.`), reported the network check for `lo`, explained
    that no supported snapshot layout exists, refused a non-block device, and
    collected 9 files through menu option 2.
  - Repacked test ISO: B2 live tree plus the B6 script/unit/drop-in and the
    hook's boot entries (squashfs `mksquashfs -comp xz`, ISO `xorriso` replay).
    `scripts/check-iso.sh`: all checks passed, including the shipped script,
    unit, drop-in and the GRUB and syslinux rescue entries.
  - QEMU/KVM rescue boot of the repacked ISO with `aether.rescue=1
    live-config.noautologin`: `aether-rescue.service` active on tty1,
    `greetd` inactive, loginctl showed only ttyS0 and the manager session (no
    desktop session); `aether-rescue --summary` printed the live-media summary;
    `aether-rescue --collect /tmp/rescue-logs` collected 12 files. (An earlier
    run without `live-config.noautologin` still started the B2 live autologin
    session on tty2 and log collection ran past 130 s; both were fixed and
    re-tested.)
  - QEMU/KVM normal boot of the same ISO: `aether-rescue.service` skipped
    (unmet condition), the live `tty2` session started as before.
  - `python tests/test_blueprint.py`: 6 tests OK; `python scripts/check-roadmap.py`:
    PASS; `python tests/check_counts.py`: PASS; `bash tests/run-all.sh`:
    28 passed, 0 failed, 0 skipped.
- **Open items.** Destructive repair branches (filesystem repair, bootloader
  repair, package repair, snapshot rollback, rsync backup) were not run in the
  guest: there is no installed system on the live media, and no disposable QEMU
  disk with an installed system exists yet, so those branches are
  TARGET-UNVERIFIED. The rescue bootloader menu entry itself was verified in
  the ISO and statically, and the guest was booted with the same kernel command
  line (`aether.rescue=1 live-config.noautologin`); the ISO was a repack of the
  B2 image, not a fresh full live-build. No physical hardware was tested. B7 is
  recorded below; B8–B11 are not started.

## Batch B7 — Aether Connect service (18 December 2026)

Branch `mission/aether-os-2026-12`. Goal: implement the missing
`aether-connect` service so the existing Connect window can discover, pair and
transfer with another Aether device on the local link.

- **New crate.** `services/aether-connect/` (`Cargo.toml`, `Cargo.lock`,
  `src/{lib,main,link,naming,state,transport,discovery,transfer,server}.rs`,
  `tests/loopback.rs`) builds the native `aether-connect` binary. It has
  short-lived commands (`--version`, `devices`, `pair`, `confirm`, `connect`,
  `disconnect`, `revoke`, `capability`, `send`, `fetch`) and one listener mode
  (`aether-connect listen`, no permanent daemon). State lives in
  `~/.config/aether/connect` (directories 0700, files 0600 on Unix):
  `identity.key`, `devices/<id>.json`, `pending.json`; outbox and received
  files live in `~/.local/share/aether/connect/{outbox,received}`.
- **Discovery.** Local link only: a short UDP broadcast query on port 41337
  (`AETHER_CONNECT_DISCOVERY_PORT`) answered by a running listener, plus
  `avahi-browse -rtp _aether-connect._tcp` when available
  (`AETHER_CONNECT_DISCOVERY_MS` bounds the wait). Off-link advertisements are
  counted on stderr and never printed as devices; a changed key for an already
  paired id is ignored. Discovery runs only for the command (`devices`, `pair`,
  reconnect fallback).
- **Pairing and transport.** Noise IK through `snow`
  (`Noise_IK_25519_ChaChaPoly_BLAKE2s`, pinned to `=0.10.0` because the Debian
  13 build host has rustc 1.85.1 and snow 0.10.3 needs 1.87). A six-digit code
  is derived on both sides from the finished handshake hash and both static
  keys; `confirm` requires the same code, allows five attempts, and clears the
  pending code after success or the limit. `revoke` deletes the device record
  and capability state on both sides.
- **Transfers.** Streamed 16 KiB encrypted frames with `progress <done>
  <total>`; SHA-256 through `sha2` on sender and receiver, `sha256 <local>
  <remote>` plus `done` only on a match, mismatch exits 1 and discards the
  partial file. `--resume` continues from the peer `.part` size; cancellation
  exits 130 and keeps the `.part` file. File names must be one basename (no
  separators, `..`, hidden names or NUL); fetch only reads regular files inside
  the outbox after a canonical path check; received files are never marked
  executable and never run. Capabilities default to `files` and `battery` only
  after pairing and are stored per device.
- **Clean-clone line endings.** `.gitattributes` now also pins `*.hook.binary`
  and `build/live/config/includes.chroot/usr/bin/aether-rescue` to LF; the B6
  rescue files were missing there, so `git archive HEAD` on Windows (with
  `core.autocrlf=true`) produced CRLF in a clean export. Found by the host gate
  and fixed here.
- **Build and CI.** `scripts/build-iso.sh` builds the crate in release mode on
  the Linux host, installs `/usr/bin/aether-connect` with a SHA-256 match check
  and runs it inside the finished ISO; `scripts/check-iso.sh` runs `--version`
  and `devices` inside the image; `scripts/check-boot-assets.sh` adds 20 checks
  (129 → 149); `.github/workflows/gate.yml` tests and builds the crate and
  caches its target folder; `.gitignore` ignores the crate target and the
  staged binary. `tests/test_connect.py` adds 5 service tests (10 total) and
  runs the crate tests in the host gate. `services/` is now checked by the
  roadmap and blueprint path checks (121 → 123 roadmap paths).
- **Docs.** `docs/AETHER_CONNECT.md` adds section 9 (service implementation,
  tests, honest limits); `docs/THREAT_MODEL.md` adds the Aether Connect service
  section; `docs/ENGINEERING_PLAN.md`, `docs/IMPLEMENTATION_ROADMAP.md`,
  `docs/V0_1_IMPLEMENTATION_MATRIX.md`, `Aether_OS_Master_Build_Blueprint.md`
  and `README.md` record B7.
- **Verification (observed).**
  - `cargo test --locked` in `services/aether-connect` on the Windows host:
    21 unit tests and 2 loopback integration tests passed, 0 failed.
  - WSL Debian 13.5 with rustc 1.85.1: `cargo test` passed 21 unit + 2
    loopback tests; `cargo build --release --locked` exit 0; `aether-connect
    --version` printed `aether-connect 1.0`; `aether-connect devices` exited 0
    (empty listing, no error).
  - `python tests/test_connect.py`: 10 tests OK; `aether-shell --test-connect`:
    130 passed, 0 failed (unchanged).
  - `bash scripts/check-boot-assets.sh`: 149 passed, 0 failed;
    `python tests/test_blueprint.py`: 6 tests OK;
    `python scripts/check-roadmap.py`: PASS (23 specifications, 123 paths).
  - Repacked image: copied the B6 squash tree, installed the WSL-built
    `aether-connect`, rebuilt `filesystem.squashfs` and repacked the B2 ISO
    with `xorriso` (a repack, not a fresh full live-build).
    `bash scripts/check-iso.sh /srv/aether-b7/aetheros-b7.iso` on WSL: 35 PASS,
    0 failed, including `aether-connect` present/executable and `--version` and
    `devices` running from the mounted squashfs.
  - QEMU/KVM guest boot of that repacked ISO (normal boot, serial console,
    login as aether): `/usr/bin/aether-connect` existed (0755, 1137192 bytes),
    `aether-connect --version` printed `aether-connect 1.0` (exit 0),
    `aether-connect devices` exited 0 with no devices. The Connect window was
    not clicked in the guest; the engine treats a failed `aether-connect
    --version` as the missing-service signal and that command now succeeds.
  - `python tests/test_interactions.py`: passed in 107.9s on rerun; the first
    gate run hit its 180s timeout while WSL `mksquashfs` was using the CPU.
  - `bash tests/run-all.sh`: 28 passed, 0 failed, 0 skipped after the commit
    (the pre-commit run failed only on the clean-clone test because `HEAD` was
    still B6 without the `.gitattributes` fix, on ShellCheck SC2337 in
    `check-iso.sh` fixed here, and the load-slowed interaction rerun above);
    `python tests/check_counts.py`: PASS (46 claims over 16 files).
- **Open items.** A fresh full live-build was not run: the QEMU probe used a
  repacked B2/B6 image carrying the WSL-built binary, and the Connect window
  was not clicked inside the guest. No phone, tablet or second computer was
  paired: real-device pairing, Bluetooth, a real avahi daemon and opened
  firewall ports (the default-deny drop of UDP 41337 was seen in the guest)
  are NOT TESTED. The security review is scheduled for B9. No physical
  hardware was tested. B8 is recorded below; B9–B11 are not started.

## Batch B8 — Installer, persistence, encryption and user creation (18 December 2026)

Branch `mission/aether-os-2026-12`. Goal: make AetherOS installable and
persistent (8A–8D) without regressing the live boot.

- **8A Live persistence.**
  `build/live/config/hooks/live/0400-aether-persistence.hook.binary` adds
  `AetherOS (persistent)` entries to GRUB (`boot/grub/grub.cfg`) and syslinux
  (`isolinux/live.cfg`) with `persistence persistence-label=persistence`;
  normal and rescue entries are unchanged and the hook is idempotent. The live
  image carries Debian `live-boot` `1:20250815~deb13u1`; a separate ext4 volume
  labelled `persistence` with `persistence.conf` (`/ union`) overlays the live
  root. `docs/INSTALL.md` documents the medium and its limits (not encrypted,
  not a backup, tied to the image version).
- **8B Installer.** `build/live/config/includes.chroot/usr/bin/aether-installer`
  (text mode, fixed argv, no `eval`, self-test 15 passed) installs to GPT with
  four partitions: 1 MiB `bios_grub`, 512 MiB FAT32 ESP at `/boot/efi`, 1 GiB
  ext4 `/boot`, and the rest ext4 `/` (or LUKS2+ext4 with `--encrypt`). It
  unpacks `/run/live/medium/live/filesystem.squashfs`, creates the user in the
  standard groups, locks root, removes the live user and every `NOPASSWD`
  sudoers rule, checks sudoers with `visudo`, writes fstab, hostname and
  `/etc/issue`, removes `/etc/debian_chroot`, removes the live-only packages,
  updates initramfs, installs GRUB for UEFI (`EFI/BOOT/BOOTX64.EFI` fallback)
  and best-effort BIOS, and adds the installed GRUB entry `AetherOS Rescue (no
  desktop)`. Calamares 3.3.14 configuration under
  `build/live/config/includes.chroot/etc/calamares/` (branding, partition with
  LUKS2 and erase-disk, mount, unpackfs, users, bootloader, packages,
  shellprocess finish script) is in the image; `aether-installer-launcher`
  starts it from the desktop entry `Install AetherOS`; the Welcome screen and
  desktop have `Install AetherOS` entries. `build/live/auto/config` no longer
  passes `--debian-installer none`; package lists add `squashfs-tools`,
  `grub-pc-bin`, `pkexec`, `cryptsetup-initramfs`, `calamares` and the Qt Quick
  modules. ADR-0017 records the choice.
- **8C LUKS2.** `--encrypt --passphrase-file` formats the root partition with
  `cryptsetup luksFormat --type luks2 --pbkdf argon2id`, writes `/etc/crypttab`
  (mode 0600) and boots through `cryptsetup-initramfs` with the unencrypted
  `/boot`. Calamares offers LUKS2 on its partition page. There is no recovery
  key; a forgotten passphrase cannot be recovered.
- **8D Recovery and rollback truth.** The installed GRUB menu carries `AetherOS
  Rescue (no desktop)`; the installed `aether-rescue.service` is gated on
  `aether.rescue=1` and the greetd drop-in skips greetd in rescue mode.
  Snapshots and A/B rollback are documented as PLANNED and not implemented; the
  supported recovery path is AetherOS Rescue plus restic backups on a separate
  disk.
- **Defects found and fixed by the QA run.** (1) BIOS GRUB needed a BIOS boot
  partition on GPT: the layout gained the 1 MiB `bios_grub` partition. (2)
  greetd did not start on the installed disk: `aether-rescue.service` had
  `Conflicts=greetd.service`, and systemd dropped greetd's start job when the
  rescue unit's condition was unmet. The conflict line was removed (the greetd
  drop-in already skips greetd in rescue mode) and `tests/test_rescue.py` /
  `scripts/check-boot-assets.sh` now reject it. (3) QA driver fixes (not
  installer defects): root-only checks use cached sudo, fstab matches tabs,
  login does not wait twice for the prompt, persistence Wi-Fi keyfile uses live
  sudo, the ISO uses a virtio-scsi CD-ROM, `apt-get update` runs through sudo,
  `/etc/crypttab` is read through sudo after the passwordless-sudo check, the
  desktop process check matches `cage` by process name, and the live stage
  selects the GRUB entry and checks the screendump for a rendered desktop.
- **Verification (observed).**
  - `python tests/test_install.py`: 11 tests OK; `bash
    build/live/config/includes.chroot/usr/bin/aether-installer --self-test`:
    15 passed, 0 failed.
  - `python tests/test_rescue.py`: 13 tests OK;
    `bash scripts/check-boot-assets.sh`: 197 passed, 0 failed;
    `python tests/test_blueprint.py`: 6 tests OK;
    `python scripts/check-roadmap.py`: PASS (23 specifications, 129 paths);
    `python tests/check_counts.py`: PASS (46 claims over 16 files).
  - Repacked image: copied the B7 squash tree, added the B8 packages, repo
    includes and the rebuilt Linux shell, rebuilt `filesystem.squashfs` and
    repacked the B7 ISO with `xorriso` (a repack, not a fresh full live-build).
    ISO `c6376d7f57f04cb447de84643adbc0a3af394700fff585fcb3c20b74ac5aba36`,
    1,495,924,736 bytes. `scripts/check-iso.sh`: 47 passed, 0 failed.
  - `scripts/qa-install.sh` on WSL Debian 13.5 with QEMU 10.0.13/KVM, clean
    work directory: 35 passed, 0 failed. Stages: UEFI install and installed-disk
    boot under OVMF without the ISO (login as `alice`, passwordless sudo
    refused, sudo accepts the password, root locked, live user removed,
    hostname `aether`, `BOOTX64.EFI` present, rescue entry in
    `/boot/grub/grub.cfg`, no `NOPASSWD`, fstab `/` and `/boot/efi`, greetd
    active, agreety login starts cage + aether-shell, the screendump of the
    installed desktop shows a rendered desktop (1280x800, 94 colours, dark
    fraction 0.78), `apt-get update` and `apt-get -s upgrade` succeed, a user
    file and the rescue entry survive a cold reboot); persistence (overlay
    root, saved file, NetworkManager profile and `~/.config/aether/shell.toml`
    survive a reboot); encrypted install (LUKS2 passphrase unlock on serial,
    `/dev/mapper/aether-root`, `/etc/crypttab`, passwordless sudo refused);
    BIOS install (best effort: boots under SeaBIOS and accepts login); live
    UEFI ISO boot reaches the desktop (screendump 1280x800, 93 colours, dark
    fraction 0.78). The installed desktop screendump and the live desktop
    screendump from this clean run were viewed: both show the AetherOS desktop
    with the Welcome wizard and the `Install AetherOS` entry.
  - `bash tests/run-all.sh`: 29 passed, 0 failed, 0 skipped (after commit).
- **Open items.** A fresh full live-build was not run: the QEMU evidence uses a
  repacked B7 image carrying the B8 changes. The Calamares graphical installer
  and its LUKS flow were not clicked through (TARGET-UNVERIFIED). Secure Boot,
  physical installs and all physical hardware are NOT TESTED. BIOS install is
  best effort and passed in QEMU only. Snapshots and A/B rollback are PLANNED.
  B9–B11 are not started.

### 18 December 2026 — Batch B9 (security hardening and security review)

- **What changed.**
  - `SECURITY-REVIEW.md` (new) records the review, scanner results, findings,
    fixes and residual risks. `docs/THREAT_MODEL.md` gains installer/disk,
    rescue, package-install/privilege and dependency/telemetry sections and the
    B9 Connect controls; `docs/AETHER_SECURITY.md` fixes the stale PAM note and
    adds a B9 summary; `docs/AETHER_CONNECT.md` and `docs/INSTALL.md` document
    the hardening and installed-system security defaults.
  - `services/aether-connect`: UDP beacons are dropped unless the packet source
    is on-link (`discovery.rs`); pending pairings expire after 120 s with a cap
    of 32 and a 250 ms delay per wrong code (`server.rs`); `.part` files open
    with `O_NOFOLLOW` on Unix (`transfer.rs`); `is_on_link` no longer accepts
    arbitrary `aether-*` hostnames (`link.rs`); tests added (beacon source,
    expiry/prune, symlink refusal).
  - `shell/src/clipboard.rs` and `shell/src/devconsole.rs`: the redaction
    fixtures build the token-shaped string at run time so no literal sits in
    the tree (they had caused gitleaks hits; not real credentials).
  - `tests/test_no_kiln_klim.py` (new) scans tracked non-Markdown files for
    `kiln`/`klim` (case-insensitive, whole words) and is wired into
    `tests/run-all.sh`; the hook comment about a non-existent
    `aether-firewall.service` is corrected; `.gitleaks.toml` (new) allowlists
    the two documented false positives (historical fixture token and kernel
    boot-log `autogenerated kernel key` lines in VM serial evidence).
- **Review and scanners (observed).**
  - `gitleaks git` 8.30.1 over 48 commits: 6 findings before fixes (3 fixture
    token hits in `shell/src/clipboard.rs`/`devconsole.rs` history, 3 kernel log
    lines in evidence serial logs), all explained; with `.gitleaks.toml`:
    "no leaks found". `gitleaks dir` on the tracked trees: "no leaks found".
  - `osv-scanner` 2.8.0 over both `Cargo.lock` files: 10 packages, 11
    advisories (0 Critical, 2 High, 1 Medium, 0 Low, 8 Unknown). High:
    `quick-xml` 0.30.0 RUSTSEC-2026-0194/0195 — build-time only (proc-macro
    validation and `atspi-common` unit tests), not reachable at runtime.
    Medium: `snow` 0.10.0 RUSTSEC-2026-0626 — fixed upstream in 0.10.2, which
    needs rustc 1.87; the build host has 1.85.1, so stays open with mitigation
    (one-shot IK handshake, no retry, throttles). Low: `curve25519-dalek`
    4.1.3 RUSTSEC-2026-0620 — AVX-512 backend is only compiled by nightly
    rustc; stable builds not affected (an upgrade to `ed25519-dalek` 3.0.0 was
    tried and reverted because `sha2` 0.11 needs rustc 1.88). Unknown/
    unmaintained notices: `chrono`, `paste`, `ttf-parser`, `zbus_names`,
    `zvariant`, `zvariant_derive` (no known vulnerability). No open
    critical/high finding.
  - Manual review of fixed argv/no shell strings, path traversal, 0600 keys and
    secret files, no secrets in logs, no telemetry, installed-system defaults
    (no passwordless sudo, root locked, live user removed), signed APT
    metadata and AppArmor status is in `SECURITY-REVIEW.md`.
- **Verification (observed).**
  - `cargo test --manifest-path services/aether-connect/Cargo.toml` on WSL
    Debian 13.5 (rustc 1.85.1): 25 unit tests + 2 loopback tests pass.
  - `./shell/target/release/aether-shell.exe --test-security`: exit 0
    (security center demo, initial state checked).
  - `python tests/test_no_kiln_klim.py`: ok (no excluded name outside
    documentation).
  - `python scripts/check-roadmap.py`: PASS (23 specifications, 131 paths);
    `python tests/check_counts.py`: PASS; `bash tests/run-all.sh`: 30 passed,
    0 failed, 0 skipped (after commit).
- **Open items.** `snow` 0.10.0 (RUSTSEC-2026-0626) and `curve25519-dalek`
  4.1.3 stay open until the build toolchain moves past rustc 1.87/1.88;
  `quick-xml` 0.30.0 needs a newer egui/accesskit stack (not reachable at
  runtime today); unmaintained-crate notices tracked for B10. AppArmor
  enforcement, the firewall printing toggle and the Connect hardening were not
  re-probed in a fresh QEMU guest; the repacked B8 ISO predates the B9 source
  changes. B10–B11 are not started.

### 19 December 2026 — Batch B10 (performance, regression and release qualification)

- **Build (observed).** Fresh full live-build from the B9 tree
  (`WORK_DIR=/srv/aether-b10/work LIVE_WORK=/srv/aether-b10/live bash
  scripts/build-iso.sh --no-cosmic --clean`) completed exit 0. ISO
  `dist/aetheros-0.0.1-amd64.iso`, 1,413,529,600 bytes, SHA-256
  `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`;
  sidecar `sha256sum -c` OK; kernel `6.12.117+deb13-amd64`; 1093 installed
  packages (`release/b10-2026-12-18/build/iso-verification.txt`); `aether-shell` SHA-256 `b6ae2b7583b9a72eabf3ace365c2649e855d15ffa568ef08cd52ea3b0277972e`;
  `aether-connect` SHA-256
  `16b8f8edfe4982161f9a02a98ffa12f7280379b8653550541ded6c4304269109`.
  Build-time checks: `check-iso.sh` 47 PASS; `check-boot-assets.sh` 197
  passed, 0 failed; `lint-design.sh` 195 checks, 0 warnings; WSL gate
  `run-all: 30 passed, 0 failed, 1 skipped` (real-runtime AI tests skipped;
  fetched runtime not present). Log: `release/b10-2026-12-18/build/build.log`.
- **Changes.** `scripts/qa_perf_driver.py` and `scripts/qa-perf.sh` (new;
  profile mode with serial draining, bench media, idle/disk/launch/window
  measurements; installed-disk login mode via QMP `sendkey`);
  `scripts/qa_install_driver.py` always re-copies kernel/initrd (a stale
  truncated initrd caused an initramfs unpack panic); `scripts/qa-install.sh`
  defaults to `$ROOT/dist/aetheros-0.0.1-amd64.iso` and
  `/srv/aether-qa/install`; `tests/test_store.py` accepts the direct
  privileged path when the gate runs as root (the root WSL build host exposed
  the polkit-only expectation); `bench/README.md` and `bench/bench-idle.sh`
  B10 method wording. No image input changed since `4432d61`.
- **Performance, 4 GB profile (QEMU/KVM, 4 vCPU, 4096 MiB, virtio-vga,
  direct kernel boot, observed).** Boot to serial login 29.49 s; boot to
  painted desktop 46.00 s (1280x800, 94 colours, dark 0.78);
  `systemd-analyze` total 25.156 s (kernel 6.610 + userspace 18.546),
  `graphical.target` 17.760 s; `bench-idle.sh --settle 120 --window 300`:
  used RAM 577 MB (cached 671, buffers 1, zram 0; sum PSS 337 MB, sum RSS
  635 MB), average CPU 1.81 % → RAM verdict PARTIAL (target 550 MB, gate
  1024 MB), CPU verdict PASS (target 3 %, gate 10 %); idle disk window
  422.3 s → 82 KiB read, 0 KiB written (`sr0` 76, `vda` 6); command launch
  `aether-shell --dump-theme` 16/11/10 ms, `aether-connect --version` 18/8/8
  ms; `bench/window-cycles.sh` exit 2 `cosmic-term not found` → window cycles
  NOT MEASURED; idle AI daemon 0 MB. Top PSS: `aether-shell` 112.4, `cage`
  82.4, `Xwayland` 51.2, `NetworkManager` 10.3 MB.
- **Performance, 8 GB profile (same VM, 8192 MiB, observed).** Boot to serial
  login 30.16 s; boot to painted desktop 46.51 s (1280x800, 94 colours, dark
  0.78); `systemd-analyze` total 25.513 s (kernel 6.760 + userspace 18.752),
  `graphical.target` 18.028 s; idle used RAM 603 MB (cached 669, sum PSS 332
  MB, RSS 632 MB), average CPU 1.93 % → RAM PARTIAL, CPU PASS; disk window
  422.6 s → 82 KiB read, 0 KiB written; launch `aether-shell` 15/11/10 ms,
  `aether-connect` 8/8/9 ms; window cycles exit 2 same message.
- **Renderer fallback (observed, both profiles).** Under QEMU `virtio-vga` the
  first session attempt (`virtual-gpu-llvmpipe`) segfaults (`cage exited with
  status 139`; kernel log names `libgallium-25.0.7-2+deb13u1.so`);
  `aether-session` then starts `hardware-gles2`, Mesa falls back to
  `kms_swrast`, and `cage` + `aether-shell` paint the desktop. Raw outputs:
  `design/renders/perf/b10-4gb/`, `b10-8gb/`; baseline:
  `design/renders/perf/LINUX_BASELINE.md`.
- **Installed-disk login timing (observed).** OVMF UEFI boot of the regression
  disk `/srv/aether-b10/regression/disk-uefi.qcow2` (user `alice`), QMP
  `sendkey`: installed boot `systemd-analyze` 35.587 s (kernel 15.671 +
  userspace 19.915; `graphical.target` 19.195 s); password Enter → first
  desktop-looking screendump (2 s poll) 12.50 s; username Enter → desktop
  18.67 s; desktop 1280x800, 103 colours, dark 0.76; `cage` and
  `aether-shell` processes present after login. Raw outputs:
  `design/renders/perf/b10-login/`.
- **Regression on the fresh ISO (observed).** `bash scripts/qa-install.sh
  dist/aetheros-0.0.1-amd64.iso /srv/aether-b10/regression` exit 0 with 35
  PASS, 0 FAIL across all five stages: `uefi` (live login, install --efi,
  installed OVMF boot, locked root, live user removed, no NOPASSWD, rescue
  entry, greetd, agreety login as alice, cage+aether-shell desktop screendump
  1280x800/94 colours, apt update/simulate upgrade, cold-reboot persistence),
  `persistence` (overlay on vda, file/NM keyfile/shell.toml survive reboot,
  Wi-Fi profile survives), `encrypted` (LUKS2 install, passphrase unlock,
  login, `/dev/mapper/aether-root`, `/etc/crypttab`), `bios` (install --bios,
  SeaBIOS boot + login best effort), `live` (UEFI live desktop screendump).
  Results: `release/b10-2026-12-18/regression/qa-results.txt`.
- **Release artefacts.** `release/b10-2026-12-18/`: `B10_REPORT.md`,
  `README.md`, `BUILD_MANIFEST.md`, `REPRODUCIBILITY.md`,
  `HARDWARE_SUPPORT.md` (physical rows NOT TESTED), `KNOWN_LIMITATIONS.md`,
  `INSTALL_AND_RECOVERY_GUIDE.md`, `SHA256SUMS`,
  `aetheros-0.0.1-amd64.iso.sha256`, plus `build/`, `perf/`, `regression/`,
  `host/` evidence.
- **Verification (observed).** `python scripts/check-roadmap.py`: PASS (23
  specifications, 131 paths); `python tests/check_counts.py`: PASS (46 claims
  over 16 files); `python tests/test_blueprint.py`: Ran 6 tests OK;
  `python tests/test_no_kiln_klim.py`: ok;
  `python tests/test_tracked_assets.py`: OK; Windows host gate
  `bash tests/run-all.sh`: 30 passed, 0 failed, 0 skipped after the B10
  changes and with the Windows Cargo caches restored (log
  `release/b10-2026-12-18/host/gate.log`). Temporary WSL Cargo target
  symlinks were removed and `shell/target`, `services/aether-connect/target`
  restored.
- **Open items.** Physical hardware and performance NOT TESTED; Secure Boot
  and signed artifact missing; ISO unsigned and not bit-for-bit reproducible
  (one build only); window cycles and GUI window launch NOT MEASURED; frame
  pacing/GPU not measured in QEMU (software `kms_swrast` after llvmpipe
  segfault); idle RAM PARTIAL (577/603 MB vs 550 MB target); Calamares
  GUI/LUKS flow, Rescue repair branches, Store APT in the QEMU guest,
  Connect click-through/second-device pairing, AppArmor enforcement and
  printing toggle TARGET-UNVERIFIED; `snow` and dependency advisories await a
  newer Rust toolchain. B11 is not started.

### 19 December 2026 — Batch B11 (handoff and final report)

Batch B11 closed the AetherOS mission on branch `mission/aether-os-2026-12`
with local commits only (not pushed). No image or source code changed after
B10; the candidate remains ISO `c9ce2080…` (1,413,529,600 bytes, 1093
packages, unsigned, not bit-for-bit reproducible).

- Wrote `TEST-PLAN.md`, `TEST-REPORT.md` and
  `release/b11-2026-12-19/FINAL_REPORT.md`, covering what changed B0–B11,
  VERIFIED/PARTIAL/NOT TESTED status, blockers and build/install/test
  commands. Browser/Playwright/Lighthouse/axe/responsive/web-preview checks
  from the Convio test brief are recorded as not applicable (Linux desktop
  image, no web pages or web preview).
- Final Windows host gate `bash tests/run-all.sh`: 30 passed, 0 failed, 0
  skipped; raw `release/b11-2026-12-19/final/gate.log`.
- Final docs checks: roadmap PASS (23 specifications, 131 paths); blueprint 6
  tests OK; no_kiln/klim OK; tracked assets OK; `python tests/check_counts.py`:
  PASS, 46 claims over 16 files; release-artifacts PASS; raw
  `release/b11-2026-12-19/final/docs-checks.txt`.
- Final fresh QEMU/KVM UEFI live desktop smoke (`scripts/qa-install.sh --only
  live`) on the candidate ISO: exit 0, `qa-install: OK`; `scripts/check-iso.sh`
  all checks passed; live desktop screendump PASS 1280x800, 94 colours, dark
  0.78; raw `release/b11-2026-12-19/final/qa-live.log`,
  `release/b11-2026-12-19/final/qa-live-results.txt`,
  `release/b11-2026-12-19/final/check-iso.log` and
  `release/b11-2026-12-19/final/qa-live-desktop.png`.
- Committed-tree evidence audit in
  `release/b11-2026-12-19/final/evidence-verify.txt`; worktree clean except
  pre-existing untracked `tmp/`.
- Updated `Aether_OS_Master_Build_Blueprint.md`, `docs/ENGINEERING_PLAN.md`,
  `docs/IMPLEMENTATION_ROADMAP.md`, `README.md`, `docs/RELEASE_v0.0.1.md`,
  `release/aetheros-0.0.1/README.md` and
  `release/b10-2026-12-18/B10_REPORT.md` for the B11 handoff state.
- Commits: B10 `edfe012`, B10 repair `70bf15e`; the B11 handoff commit is
  the branch HEAD that adds this entry.
- Open: physical hardware and physical performance NOT TESTED; Secure Boot
  and signing not started; bit-for-bit reproducibility not measured; window
  cycles, GUI window launch, frame pacing/GPU not measured; idle RAM PARTIAL;
  Calamares GUI/LUKS click-through, Rescue repair branches, Store APT in the
  QEMU guest, Connect click-through/second-device pairing, AppArmor
  enforcement and printing toggle TARGET-UNVERIFIED; `snow`/dependency
  advisories await newer rustc. Release 1 is not qualified.

### 19 December 2026 — Secure Boot signing follow-up

Implemented Secure Boot signing for the release image without hiding the
unsigned baseline or physical-hardware limits:

- Plan and commands: `docs/SECURE_BOOT_SIGNING.md`. The vendor chain is a
  Microsoft-signed shim (UEFI CA 2011/2023) plus Debian-signed GRUB and
  kernel. A signed copy keeps those signatures and appends an AetherOS MOK
  signature (RSA-3072 codeSigning) on GRUB, `/boot/grub/efi.img` and both
  live kernel names; `scripts/sign-release.sh` adds a detached Ed25519
  signature over the whole ISO.
- Scripts/tests/wiring: `scripts/secure-boot-keygen.sh`, `scripts/sign-iso.sh`,
  `scripts/sign-release.sh`, `scripts/check-secure-boot.sh`,
  `scripts/qa-secure-boot.sh`, `scripts/qa_secure_boot_driver.py`,
  `tests/test_secure_boot.py` (5 tests); `tests/run-all.sh` adds the section;
  `scripts/build-iso.sh --sign` needs `AETHER_SIGNING_DIR` and prints an
  UNSIGNED message otherwise; `scripts/bootstrap-debian.sh` adds `sbsigntool`
  and `sbsign`/`sbverify` checks; `.gitignore` excludes `*.key`, `*.p12`,
  `*.pfx`.
- Local keys were generated under `/srv/aether-sb-2026-12-19/keys` and never
  entered the repository. They are evidence/demo keys, not production/HSM
  custody.
- Results: unsigned baseline `dist/aetheros-0.0.1-amd64.iso` stays unchanged
  (`c9ce2080…`, 1,413,529,600 bytes) with 8/0 chain checks. Signed copy
  `dist/aetheros-0.0.1-amd64-signed.iso` (`7ffe0f30…`, 1,428,029,440 bytes)
  passed 12/0 chain checks, 47 check-iso checks and Ed25519 verify. QEMU/KVM
  OVMF Secure Boot (Microsoft + Debian vars) reached the live desktop on both
  images: unsigned 1280x800, 94 colours, dark=0.78; signed 1280x800, 94
  colours, dark=0.77. Evidence: `release/secure-boot-2026-12-19/REPORT.md`.
- **Limits kept visible:** the unsigned baseline stays unsigned; physical
  Secure Boot, physical firmware, MOK enrolment via MokManager,
  installed-system Secure Boot and physical hardware are NOT TESTED; there is
  no Microsoft-signed AetherOS shim; signing changes ISO bytes and
  reproducibility was not measured.
- Docs updated: blueprint, this log, ADR-0010, `docs/ENGINEERING_PLAN.md`,
  `docs/IMPLEMENTATION_ROADMAP.md`, `docs/RELEASE_v0.0.1.md`, `README.md`,
  `TEST-PLAN.md`, `TEST-REPORT.md`, `docs/RUNBOOK_BUILD_HOST.md`,
  `docs/THREAT_MODEL.md`, `docs/INSTALL.md`, `docs/HARDWARE_TEST_MATRIX.md`,
  `docs/V0_1_IMPLEMENTATION_MATRIX.md`, `SECURITY-REVIEW.md`.
- Open: physical Secure Boot/MOK enrolment/installed-system boot, production
  key custody, Release 1 qualification, physical hardware and the earlier
  open items (window cycles, GUI launch, frame pacing, idle RAM PARTIAL,
  Calamares GUI/LUKS, Rescue repair branches, Store APT in guest, Connect
  second device, AppArmor enforcement, printing toggle, newer rustc).

### 21 December 2026 — Batch 7 performance pass and fresh ISO

- **Build (observed).** Clean clone of commit `c4f1400` at
  `/srv/aether-2026-12-21/src`; WSL Debian 13.5, rustc 1.89.0, cargo 1.89.0
  (`RUSTUP_TOOLCHAIN=1.89.0`). `WORK_DIR=/srv/aether-2026-12-21/work
  LIVE_WORK=/srv/aether-2026-12-21/live bash scripts/build-iso.sh --no-cosmic
  --clean` completed **exit 0**. ISO `dist/aetheros-0.0.1-amd64.iso`,
  **1,804,861,440 bytes**, SHA-256
  `06e2ccdc56066ceae310d3cb16875d15ae5e79353e43fd77e99868d6903c2810`,
  copied to `dist/aetheros-0.0.1-amd64.iso` with sidecar (`sha256sum -c` OK).
  `check-iso.sh` exit 0, 60 PASS lines, `check-iso: all checks passed`.
  `aether-shell` SHA-256
  `38d101175bf103cd0716d65bbec1d59ca1d15932610643230ea3880d9258b98d`;
  `aether-connect` SHA-256
  `6c55d0e5a847fd2361d9475550ba35475c0d2b21401cd3ad7878409ffb860027`.
  Build log and ISO evidence: `release/batch7-2026-12-21/`.
- **Gate (observed).** Inside the clean-clone build:
  `run-all: 31 passed, 0 failed, 1 skipped` (AI real-runtime tests skipped);
  `counts: PASS (46 claims over 16 files)`; boot assets 236 passed, 0 failed;
  design lint 208 checks, 0 warnings. On Windows: `cargo test --tests --quiet`
  760 passed, 0 failed, 1 ignored across 25 binaries; lib tests 241 passed.
- **Performance pass (`c4f1400`, Windows host, observed).** Core startup median
  1607.8 → 695.2 ms; GUI startup median 2952.9 → 1584.0 ms; theme dump 116.0 →
  93.0 ms. Frame pacing 600 frames stayed flat (unpaced 6.74–7.47 → 6.70–6.98
  ms mean; paced 16.67–16.81 → 16.68–16.72 ms mean; paced long frames 2–3 → 0
  in this run). Memory demo stayed flat (cold 187.2/185.6 → 187.1/182.8 MiB
  WS/private; idle 195.9/175.4 → 197.9/177.7 MiB). Saved desktop idle RSS and
  private memory were close; idle CPU varied 125–1625 ms baseline and
  1312–2453 ms after per 15 s, so no idle CPU reduction is claimed. Records:
  `design/renders/perf/PASS_2026-12-21.md`, `MEMORY.md` row 21,
  `FRAME_PACING.md`, `release/perf-2026-12-21/`.
- **Changes.** Deferred Files default-pane load; background installed-app scan
  with per-frame poll; one monitor sample at startup instead of ten scans with
  350 ms sleeps; removed extra post-construction refresh; cached breadcrumb and
  cached-key sort; virtualized Files rows/tiles; no whole-list Files clone or
  Settings wallpaper clone; flat launcher list and allocation-free ASCII
  matching; six new tests; idle measurement script uses a temporary saved-state
  file. Gate repairs: synced committed boot theme/tokens copies; regenerated 57
  layout proofs; `check-boot-assets.sh` expects `snow = "=0.10.2"`;
  `services/aether-connect/Cargo.toml` `rust-version = "1.89"`; active Connect
  and Security docs updated; missing power-profile notice states what is not
  installed/available. Documented shell test counts updated 753 → 760.
- **Commits.** `c4f1400` on `mission/aether-os-2026-12` (code, tests, perf
  records, gate fixes); the following docs commit records the ISO in
  `docs/LAUNCH_CHECKLIST.md`, `docs/RELEASE_v0.0.1.md`, this log and
  `release/batch7-2026-12-21/`. Both pushed to origin after the docs commit.
- **Not verified on this image.** No QEMU/KVM boot, UEFI/BIOS boot, first-boot
  wizard, persistence, reboot or installed-disk login was run for
  `06e2ccdc…`. No physical hardware, Secure Boot/MOK, COSMIC, Calamares GUI,
  LUKS2, BIOS install, Aether Connect two-device pairing or bit-for-bit
  reproducibility test was run. The image is unsigned and `--no-cosmic`.
  Installed wizard/PAM remains BLOCKED from Batch 6. `snow 0.10.2` fixes
  RUSTSEC-2026-0626; OSV/gitleaks were not rerun in this batch. Idle CPU not
  claimed; performance numbers are Windows host only.

## 22 December 2026 — Owner-reference desktop redesign (branch `mission/aether-os-2026-12`, uncommitted)

- **Scope.** Rebuilt the AetherOS shell to the owner's `aether-reference-spec.md`:
  dark navy wallpaper with a violet hero ribbon, centered glowing faceted A with
  no ring, thin 44 px top bar (brand left; Wi-Fi, volume, battery, date/time
  right), Home/Trash/Apps desktop icons, 580×470 lower-left frosted launcher
  (search, category sidebar, 4×3 squircle grid), three stacked right cards
  (clock, adaptive calendar, system monitor with CPU/RAM/Disk sparklines),
  132×44 quick pill (moon, bell, chevron), floating pill dock with launcher
  tile, divider, workspace tile and active dot, tracked caption, shared owned
  24-grid icon set, glass window title bars and Control Center anchoring.
- **Kept reachable.** Brand opens the account menu; Wi-Fi opens Network; volume
  opens Display & Audio; battery opens Power; clock toggles Calendar;
  notifications, night light and Control Center stay in the quick pill;
  palette is Ctrl+K; workspaces stay on shortcuts, Ctrl+1–4 and the dock
  workspace tile; lock stays on shortcut, user menu and Control Center.
- **Scaling.** Density buckets now cap unsafe 150% defaults, require a
  1280×800 logical canvas where possible, and re-fit open windows after
  scale/output changes; the 4K frame is fixed and 150% no longer cuts off apps.
- **Verification.** `cargo test --tests --quiet`: 786 passed, 0 failed, 1
  ignored across 25 binaries. `--test-interactions`: 537 passed, 0 failed,
  including 18 new direct synthetic-click checks that exposed and fixed a real
  launcher bug where the outside-click target swallowed category, tile and
  Power clicks. Design lint passed with 0 warnings; token, render and count
  checks green; captures gate green. Visual review of 17 offscreen frames from
  1024×768 to 1920×1080 and 100–200% fixed 11 defects (wallpaper, A mark,
  launcher fit/labels, calendar narrow layout, caption, scrollbars, moon icon,
  clock glow, absent battery, workspace accessibility action).
  Docs: `docs/REDESIGN_AUDIT_2026-12-22.md`,
  `docs/REDESIGN_SYSTEM_2026-12-22.md`,
  `docs/REDESIGN_TEST_PLAN_2026-12-22.md`,
  `docs/REDESIGN_TEST_REPORT_2026-12-22.md`,
  `docs/REDESIGN_SHIP_2026-12-22.md`; review frames in
  `release/redesign-2026-12-22/after/`.
- **Status.** Uncommitted in `.worktree-aether`; working files (`GATES.md`,
  `.unlazy/`) stay untracked. No hosting deploy (native desktop app, not
  requested), no commit or push. Not verified: live target-compositor boot and
  idle CPU/RAM re-measure on Linux; light-mode visual review.

## 22 December 2026 — Redesign committed, chrome pass, fresh ISO

- **Commits.** `e3ed85e` applied the owner-reference desktop redesign, icons,
  materials, scaling, capture jobs, interaction checks, docs and reviewed
  frames; `4ca0259` brought every remaining app shell, rail, toolbar, card and
  modal onto the shared glass chrome (`materials::glass_tokens`), fixed the
  Aether Image Builder layout that painted outside the window, and added
  capture jobs for Hub, Calendar, Terminal, Timeline, Weather, Trash, Tasky,
  Shortcuts and Groups. Both pushed to `origin` on `mission/aether-os-2026-12`.
  The browser/account branch was not merged and `ai/**`, `ai_client.rs`,
  `screens/assistant.rs`, `screens/browser.rs`, `accounts.rs`, `welcome.rs`
  and `tests/test_browser.rs` were not touched by the chrome pass.
- **Chrome audit.** `docs/REDESIGN_CHROME_AUDIT_2026-12-22.md` lists the old-look
  screens found (Dev, Gaming, Network, Display & Audio, Organization, Builder,
  Skills, Hub, Terminal, Timeline, Calendar, Weather, Trash, Tasky, Shortcuts,
  Groups, Monitor, Settings) and their glass fixes; each was re-rendered
  offscreen at 1280×800 and reviewed. Host checks passed: shell suite 786
  passed, 0 failed, 1 ignored across 25 binaries; 537 synthetic-input checks
  passed; lint 208 checks, 0 warnings; documented counts check passed; redesign
  capture gate passed (15 expected files).
- **ISO.** Rebuilt from commit `4ca0259` in a clean clone on WSL Debian 13.5
  with rustc/cargo 1.89.0 using `build-iso.sh --no-cosmic --clean`. Build exit
  0; `check-iso.sh` exit 0 (60 PASS, 0 FAIL); clean-clone gate 31 passed,
  0 failed, 1 skipped; boot assets 236 passed; lint 208 checks. Image:
  `dist/aetheros-0.0.1-amd64.iso`, 1,804,861,440 bytes, SHA-256
  `d4f5eee056fd4bad589a77618785aa3966a82f6ffa8c2393f235c18aca171356`; shell
  `d3a959bc656bd22122fe9cb570c7619c83800625193994d963c9b151bc1581a1`.
  Unsigned, `--no-cosmic`; ISO and logs stay in gitignored `dist/`.
- **Not verified on this image.** No QEMU/KVM, UEFI/BIOS or physical boot; no
  live desktop, first-boot lifecycle, installed-system PAM, Calamares/LUKS,
  COSMIC, Secure Boot or target idle CPU/RAM run.
