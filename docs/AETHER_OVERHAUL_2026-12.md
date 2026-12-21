# AetherOS desktop overhaul — December 2026

This pass follows the Aether reference image (`design/reference/aether-desktop-reference.png`)
and fixes the items that could be implemented and checked in this checkout. Everything
that was not done, or that needs Linux hardware, is listed at the end.

## What changed

### Visual identity ("Aether Violet")
- `design/theme.toml` v2.0.0: deep navy and near-black surfaces, electric violet accent,
  card/menu radii 12, control/input radii 8, thumbnails 4, and `app-blue/violet/teal/amber/rose/green`
  tile tokens. The design lint stays green (208 checks).
- `shell/src/materials.rs`: wallpaper generated from tokens (`backdrop_variant`) with ribbons,
  glow and vignette; no image files.
- `shell/src/app.rs`: new desktop — top bar, left column of coloured shortcut tiles
  (Home, Documents, Downloads, Music, Trash, Apps), centred Aether mark, bottom-centred dock
  with coloured tiles and an active accent dot, install chip, right-side frosted widgets.
  The full-screen desktop background is now registered **before** the shortcuts; it used to
  steal their clicks.
- `shell/src/screens/desktop_widgets.rs`: frosted clock card, month calendar with the current
  day marked, System Monitor card with CPU/RAM/Disk bars. Clock and calendar open the Calendar
  app, the monitor card opens System Monitor.
- `shell/src/screens/launcher.rs`: 21 entries including Calendar; shell apps are drawn with the
  same coloured tiles as the dock and the desktop.
- `shell/src/widgets.rs`: `Icon::Calendar`, `app_color`, `app_ink`, `app_tile`.

### Calendar (new)
- Store `shell/src/calendar.rs` (`calendar.json`): events with title, date, start/end, location,
  notes, reminder lead time; add/update/delete, per-day lookup, upcoming list, due reminders
  with de-duplication. 6 unit tests.
- App `WindowId::Calendar` / `shell/src/screens/calendar.rs`: month navigation, Today, day
  selection, event list, create/edit/delete (with confirmation), reminders and upcoming list.
  The widget and the app read the same store, so changes appear in both; due reminders are
  pushed as system notifications.

### Tasky AI and Assistant
- `shell/src/ai_client.rs`: loopback-only (`127.0.0.1:8137`, `AETHER_AI_SERVER` override)
  client for llama-server `/completion`, background job with stop and timeout. 3 unit tests.
- Tasky: `Ai Planner` and `AI Meeting` views with prompts, response parsing (action items) and
  tests in `shell/src/tasky.rs`; UI in `shell/src/screens/tasky.rs`; action items can be added
  to Tasky in one click.
- Assistant panel: sends the question to the same local endpoint; shows the question, the
  answer or the error, a Stop button, and an empty state that names the required server.
- `ai/aether_ai/cli.py`: new `aether-ai serve` subcommand that runs `llama-server` on
  `127.0.0.1` with the local GGUF model. `AETHER_LLAMA_SERVER` and `AETHER_AI_MODEL` override
  the binary and model paths; errors state exactly what is missing.

### First-run experience
- `shell/src/screens/welcome.rs`: the card and its rows now scale with the logical screen
  (the old fixed 380 px minimum and 172 px header clipped on short screens); steps 1, 2 and 4
  switch to compact/inline rows or squeeze field pitch so controls never cross the footer.
- After the wizard closes, the shell shows a 1.8 s "Setting up your desktop" screen with a
  progress bar and the phase being prepared before the desktop settles.

### Brightness, sound and power profiles
- Control Center volume and brightness tracks are real sliders (click or drag), the +/- buttons
  stay.
- `shell/src/power.rs`: brightnessctl is probed with `--version` and then `-m`; when it is
  missing, brightness is written directly to the first writable
  `/sys/class/backlight/*/brightness`. Power profiles fall back to
  `/sys/firmware/acpi/platform_profile` (`low-power` / `balanced` / `performance`) when
  power-profiles-daemon is not installed; the window enables profile changes when either path
  exists and automatic switching uses the same fallback.

### Documentation
- Updated the lint-check and shell-test counts the gates check (208 checks, 720 tests).

## What was not done in this pass
- **Browser**: no visual redraw or feature rebuild. The existing Zen-Lite browser already has
  tabs, address bar, bookmarks, history, downloads, start page, error and security pages
  (see `docs/ZEN_LITE.md`); it keeps its own identity for now.
- **Account system**: no new account manager, avatar editor, password-change screen or
  per-user application preferences. First-run account setup still goes through the existing
  `apply_account` path (PAM on installed systems, `chpasswd` on the live image), and the lock
  screen and greeter keep using the system accounts. Profiles remain visual profiles.
- **Full application audit**: not completed. Only the launcher, calendar, widgets, Tasky,
  Assistant and the power/display paths were worked on; other apps were only built and
  covered by the existing test suites.
- The desktop calendar widget does not show event markers yet.
- The step 1 compact layout (inline label + control) was not captured at a 640x360 logical
  screen; it is only exercised by the layout math and the 1280x720 captures show the tall
  layout.

## Verification done in this run (Windows host)
- `cargo check`, `cargo build --release`: pass.
- `cargo test --tests`: 720 passed, 0 failed across 24 test binaries.
- `aether-shell --test-interactions`: 518 passed, 0 failed.
- `bash scripts/lint-design.sh`: PASS, 208 checks, 0 warnings.
- `python tests/test_shell_tokens.py`: 7 tests OK. `python tests/test_materials.py`: 6 OK.
- `python tests/check_counts.py`: PASS, 46 claims over 16 files.
- `python -m unittest discover -s tests -t tests` in `ai/`: 143 tests, OK (2 skipped).
- Offscreen captures reviewed: desktop, launcher and Control Center at 1920x1080; first-run
  steps 2 and 3 at 1280x720.

## Hardware and external dependencies (not verified here)
- Real brightness changes (brightnessctl and sysfs fallback), keyboard brightness keys,
  `platform_profile` and power-profiles-daemon switching, Wi-Fi and audio backends need a
  Linux AetherOS install or VM. They are covered by unit tests with fake runners only.
- Tasky AI and the Assistant need `aether-ai serve` running with a llama.cpp `llama-server`
  binary and a GGUF model (the model is not present in this checkout). No live model answer
  was observed; request building and parsing are unit tested.
- The ISO was not rebuilt, as instructed.
