# Redesign test report — 22 December 2026

Companion to `docs/REDESIGN_TEST_PLAN_2026-12-22.md` for Convio project
`prj_c55ab207a010b559579b` (Redesign, Stage 4 Test thoroughly). Branch
`mission/aether-os-2026-12`; worktree `.worktree-aether`.

## What was tested and the results

| Check | Command | Result |
|---|---|---|
| Full shell suite | `cargo test --tests --quiet` (via `tests/check_counts.py`) | **786 passed, 0 failed, 1 ignored across 25 binaries** |
| Unit: scaling | `cargo test --lib auto_scale` | **8 passed** (density × resolution matrix) |
| Unit: layout geometry | `cargo test --lib layout_fit` | **passed** (top bar, pill, dock, emblem, launcher, widget bounds at 1024×768, 1280×800, 1366×768, 1920×1080, 2560×1440/1600) |
| Unit: icon coverage | `cargo test --bin aether-shell app_icon_` | **2 passed** (every shell app has a unique emblem) |
| Synthetic-input journeys | `aether-shell.exe --test-interactions` | **537 passed, 0 failed** (519 existing + 18 new redesign-control checks) |
| Design lint | `bash scripts/lint-design.sh` | **PASS, 208 checks, 0 warnings** |
| Runtime theme / tokens | `python tests/test_shell_tokens.py` | **OK** (7 tests) |
| Design renders | `python tests/test_design_renders.py` | **OK** (5 tests) |
| Documented counts | `python tests/check_counts.py` | **PASS, 46 claims over 16 files** |
| Redesign captures | `node .unlazy/verify.mjs captures` | **PASS, 15 expected files + 2 extra 1600×900 review frames** (17 PNGs) |
| Design gate | `node .unlazy/verify.mjs design` | **REDESIGN_DESIGN_OK** |

The 18 new synthetic-input checks in `redesign@1280x800` click the real nodes
for the redesigned layout: top-bar brand (account menu open/close), Wi-Fi →
Network, volume → Display & Audio, battery → Power, date/time → calendar,
quick-pill moon (night light), bell (notifications), chevron (Control Center),
Escape closing each overlay, dock Apps tile → launcher, sidebar category
selection, launcher tile → Browser and launcher close, dock workspace tile
cycling desktop, launcher reopen, and launcher Power row → power menu. All 18
pass after the fix recorded below.

## Screenshot results (real offscreen renders)

Directory: `release/redesign-2026-12-22/after/`. Captures use the release binary
and the same paint path as the live shell. Expected pixel dimensions were
verified by the captures gate.

| File | Dimensions | Reviewed |
|---|---|---|
| `redesign-desktop-1024x768@1.png` | 1024×768 | yes — narrow calendar/pill/caption fit verified |
| `redesign-desktop-1280x800@1.png` | 1280×800 | yes |
| `redesign-desktop-1280x800@1.25.png` | 1600×1000 | size verified |
| `redesign-desktop-1280x800@1.5.png` | 1920×1200 | yes — crisp 150% layout |
| `redesign-desktop-1366x768@1.png` | 1366×768 | yes |
| `redesign-desktop-1920x1080@1.png` | 1920×1080 | yes |
| `redesign-desktop-1920x1080@1.25.png` | 2400×1350 | size verified |
| `redesign-desktop-2560x1600@2.png` | 2560×1600 | size verified (logical 1280×800@2) |
| `redesign-launcher-1280x800@1.png` | 1280×800 | yes |
| `redesign-launcher-1280x800@1.5.png` | 1920×1200 | yes |
| `redesign-files-1280x800@1.png` | 1280×800 | yes |
| `redesign-files-1024x768@1.png` | 1024×768 | yes |
| `redesign-settings-1280x800@1.5.png` | 1920×1200 | yes (after scrollbar fix) |
| `redesign-settings-1920x1080@1.25.png` | 2400×1350 | yes (preview) |
| `redesign-control-center-1280x800@1.png` | 1280×800 | yes |
| `redesign-desktop-1600x900@1.png` | 1600×900 | yes — reference composition |
| `redesign-launcher-1600x900@1.png` | 1600×900 | yes — reference composition |

Reference match verified in the 1600×900 and 1280×800 frames: dark navy
wallpaper with one bright violet ribbon sweeping from lower centre to upper
right and dark corners; centered glowing faceted A with no ring; 44 px top bar
with only brand left and Wi-Fi/volume/battery/date-time right; Home/Trash/Apps
left column; 580×470 frosted launcher with search row, 140 px category sidebar
and 4×3 squircle grid clear of the dock; three stacked right cards (clock with
soft corner glow, calendar with today disc, system monitor with violet/teal/
green sparklines); floating pill dock with launcher tile, divider, workspace
tile and running dot; 132×44 bottom-right pill with crescent moon, bell and
chevron; tracked bottom-left caption.

## Defects found during review and fixed

1. **Launcher overlapped the dock and its capture showed a Files window
   behind.** Launcher bottom margin now clears the dock by 12 px at
   1600×900; the legacy launcher capture no longer opens Files behind it.
2. **Aether mark read as two disconnected shards with a pale glow box.**
   Replaced with a full faceted "A" (violet left leg + crossbar, lavender right
   leg, light facet) and violet-only mono glow layers; no ring or disc.
3. **Wallpaper was too bright with five equally bright ridges.** Reworked to
   five satin ribbons with one bright hero ribbon, squared ridge strength for
   the back folds, violet centre glow, darker corners, and preserved grain.
4. **Launcher labels truncated and a fourth row was clipped.** Short launcher
   labels keep full names on one line; tile height fills three rows exactly
   (4×3 visible, remaining apps scroll); the scrollbar is hidden in the grid.
5. **Default light scrollbars on dark glass screens.** Scroll style now uses
   a quiet dark handle with a dark trough; verified in the Settings 150% frame.
6. **Calendar title/chevrons collided and weekdays were cramped at 1024×768.**
   Cards below 210 px switch to smaller fonts, tighter pad and shorter chevron
   spacing; verified in both 1024 desktop and Files captures.
7. **Caption ran under the dock at 1024 px wide.** Caption now uses measured
   glyph tracking clamped to 22% of screen width; complete and clear at
   1024×768 and wider.
8. **Night-light icon looked like a sun, not a moon.** Added a filled crescent
   `Icon::Moon` and used it in the quick pill.
9. **Apps grid dots were too small; clock corner glow had a hard edge; absent
   battery was barely visible.** Dots enlarged, clock glow split into three
   faint nested discs, absent battery uses `text_tertiary`.
10. **Launcher mouse clicks were swallowed by the full-screen outside-click
    target** (registered after the panel controls, so category rows, tiles and
    the Power row never received clicks). The outside target is now registered
    before the panel controls; the 18 new redesign interaction checks pass.
11. **Dock workspace tile failed the accessibility action convention**
    (`workspace.next` instead of `open:*`). Changed to `open:workspace`; the
    dock-item accessibility check passes (537/537).

## Accessibility

- 208 design-lint checks pass; palette contrast remains AA in dark and light.
- Accessibility tree checks pass for root, panel, dock and every dock item
  (now 8 named controls with `open:` actions), windows, menus and lock screen.
- Keyboard focus, Tab order, Escape closing overlays, tooltips and focus rings
  are covered by interaction tests; the launcher keeps arrow/Enter/Escape and
  focus rings.
- Web-only axe/Playwright WCAG scans do not apply to a native egui binary.
- Remaining note: some compact icon targets are 34–36 px inside 44 px bars;
  they keep a larger hit pad option via the existing accessibility setting.

## Performance

- No per-frame texture creation or image decoding: wallpaper remains one
  640×400 cached texture; glass is flat fills plus a two-layer offset shadow;
  app tiles are at most 10 flat rounded fills; sparklines draw 24-point
  polylines and quads; no blur or animation loop is added.
- No new dependency, service, network call or background worker is added.
- Target-compositor idle CPU/RAM was **not** re-measured on Linux in this
  pass; the previous release baseline stands. The host suite and capture gate
  complete in their normal time. A live QEMU/KVM Linux boot of this branch is
  the remaining performance check before claiming lower CPU/RAM on target.

## Still open / not verified

- Live interactive boot on the Linux target compositor was not run here; this
  pass used the compiled shell's real paint path (offscreen captures) and the
  synthetic-input harness. A QEMU/KVM smoke boot is recommended before merge.
- Light mode retains the existing token palette and tests; redesign captures
  are dark mode (the owner's reference).
- No commit or push was made; changes stay in `.worktree-aether` and working
  files (`GATES.md`, `.unlazy/`) remain untracked.
