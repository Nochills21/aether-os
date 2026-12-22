# AetherOS redesign system — 22 December 2026

Status: settled in Convio Stage 2 and amended by the owner's
`aether-reference-spec.md` before Stage 3 finished. The reference layout wins
over the earlier 56 px shelf / 62 px island plan and over Convio Design
defaults and web-only skill rules, because AetherOS is a native egui desktop
with an existing brand. Every earlier feature stays reachable.

## Direction

**Aether Violet, made deliberate.** Very dark navy to near-black atmosphere;
one electric violet accent; cool soft-white ink; frosted dark-violet glass
cards and panels with a 1 px lighter border, soft shadow and large rounded
corners; satin violet ribbons in the cached wallpaper; one clean faceted
Aether "A" mark with no ring; one squircle jewel-tile family for every app
icon. The shell reads as one instrument: top bar, desktop, launcher, widgets,
dock, system pill, windows and Control Center share the same glass, radii,
type ramp and accent logic. It is not a Windows or macOS clone, and not the
Convio Design default.

## Tokens

`design/theme.toml` remains the single colour, type, spacing, radius and motion
source. No palette rewrite was needed; the existing dark/light violet palettes
pass the design lint. New geometry constants live in `shell/src/redesign.rs`
and compose existing spacing tokens:

| Component | Size / geometry | Basis |
|---|---|---|
| Top bar | 44 px high, full-width translucent dark strip | reference |
| Brand (top bar) | 20 px A mark + `AetherOS` wordmark, left aligned | reference |
| Status cluster | Wi-Fi, volume, battery, date/time (`Tue, 22 Dec 18:21`) | reference |
| Quick pill | 132 × 44 px, 14 px from bottom, 16 px from right, full radius | reference |
| Desktop icons | 54 px tiles in a left column at x ≈ 126; Home, Trash, Apps | reference |
| Center emblem | glowing A, width ≈ 0.22 × screen height (112–200 px), optical centre | reference |
| Launcher | 580 × 470 px (clamped to the screen), lower-left, radius ≤ 22, 88 px dock clearance | reference |
| Launcher sidebar | 140 px; eight category rows + Power row | reference |
| Launcher grid | 4 columns × 3 visible rows of 52 px squircle tiles; further apps scroll | reference |
| Right cards | 3/12 widget columns, capped rail so cards stay ≈ 250–300 px wide, radius ≤ 20 | reference |
| Dock | existing 50 / 62 px sizes, 14 px floating margin; launcher tile, pinned apps, divider, workspace tile | unchanged preference |
| App tile | squircle gradient: top cap, eight blended bands, bottom cap; glyph 24-grid | owned icon set |
| Window | 44 px glass title bar with app tile, title, minimize/maximize/close; radius 12; body `surface-0` | existing component map |
| Caption | `AETHEROS • BEYOND THE ORDINARY`, muted lavender, tracked (≤ 1.8 px, clamped to 22% width) | reference |

Typography stays IBM Plex Sans / Mono, weights 400 / 500 / 600. Hierarchy comes
from weight and tone: 15–17 px semibold titles, 13 px medium actions, 12 px
captions in `text-tertiary`, large 30–46 px numerals for the clock card. No
tracked uppercase labels outside the bottom-left caption, no gradient text, no
emoji.

Motion stays short and state-driven: 90 ms hover feedback, 140–220 ms window
and workspace fades, dock lift, night-light fade. `reduce_motion` is respected;
there are no looping ambient animations and no per-frame texture work. Glass
depth uses a cheap two-layer offset shadow, top edge light and a 1 px border,
not runtime blur. Material fallback floors are 0.72 / 0.82 / 0.90 (clear /
regular / thick), so the cached wallpaper shows through while text contrast
remains above AA. The wallpaper is generated once (640 × 400, five ribbons,
centre glow, dark corners, grain, one build-time box blur) and cached.

## Scaling policy

`compositor::auto_scale` is density- and resolution-aware. It maps DPI to a
density step (1.0 below 125, 1.25 below 150, 1.5 below 165, 1.75 below 185,
else 2.0) and then takes the largest step not above it whose logical canvas is
at least 1280 × 800. If none fits, it stays at 1.0. Results: 1920 × 1080 at
~161 dpi gets 1.25 (never 1.5); 1366 × 768 at high density gets 1.0;
1920 × 1200 at ~161 dpi gets 1.5 (exactly 1280 × 800); 2560 × 1600 at 200% is
1280 × 800 logical; 2560 × 1440 caps at 1.75 by height; 3840 × 2160 caps at
2.0. Scale or mode changes re-fit every open window into the work area via
`fit_all_windows`. Windows, popovers, widgets, top bar, launcher and quick pill
stay inside the screen across the tested size matrix.

## Core components

### Brand
`icons::brand_mark` draws one faceted "A": violet left leg and crossbar, a
light lavender right leg (violet mixed with primary ink), and one light facet.
There is no circle, ring or disc. The top bar uses the small mark at 20 px with
the `AetherOS` wordmark; clicking the brand opens the account/session menu.
The desktop draws the large mark at the optical centre (`redesign::brand_center`)
with three faint violet mono-mark glow layers behind a 0.90-opacity mark. Lock
and setup screens reuse the same mark.

### Top bar
44 px translucent dark bar. Left: small A mark + `AetherOS` wordmark; clicking
opens the existing account/user menu (anchored under the brand). Right: Wi-Fi,
volume, battery and date/time only. Wi-Fi opens Network; volume opens Display &
Audio; battery opens Power (always drawn; muted with a "No battery" tooltip
when absent); date/time opens Calendar. No menus, CPU numbers, search, avatar
or lock clutter in the bar. Command palette stays on Ctrl+K; lock stays on the
lock shortcut, user menu and Control Center power tile; workspaces stay on
Ctrl+1–4, the dock workspace button and shortcuts; notifications and night
light moved into the quick pill.

### Quick pill
132 × 44 px glass pill at the bottom-right, matching the dock height and
material. Three 36 px controls: crescent moon (night light, active accent
fill), bell (notifications, unread count badge) and upward chevron (Control
Center). All keep their existing commands, tooltips, focus rings and accessible
names. It renders above a bottom taskbar and shifts left of a right-side dock.

### Icons
System glyphs live in `shell/src/icons.rs` on a 24 px grid with 1.85 px
equivalent strokes, rounded caps/joins and consistent optical margins;
`widgets.rs` re-exports them. Applications use one **Aether jewel tile**
(`icons::app_tile`): deep face from the decorative `app-*` tokens, rounded
top cap, eight blended horizontal bands from lit to deep, rounded bottom cap,
a light sheen, 1 px edge light, offset shadow and a unique emblem per app
(`app_icon`). Settings, AI, Network, Connect, Hardware and Builder each have
their own emblem. Home/Trash/Apps desktop icons and the dock launcher use the
same tile family. Third-party `.desktop` icons still load when available.

### Desktop
Left column (top-left, generous 104 px pitch): Home (blue folder), Trash
(metallic bin tile) and Apps (3 × 3 lavender dots on a dark tile), with white
labels below; Docs/Downloads/Pictures/Music remain reachable in Files/Home.
The glowing A sits behind everything at the screen optical centre with no
circle. Bottom-left caption uses measured glyph tracking clamped to 22% of the
screen width so it never runs under the dock at 1024 × 768. Docs/Downloads/
Pictures/Music shortcuts remain in Files; secondary desktop shortcuts stay
reachable through the same desktop menu and tests.

### Wallpaper
`materials::backdrop_variant` keeps its cached single-texture design: dark
navy base, five satin violet ribbons (the front hero ribbon sweeps from lower
centre to upper right; back folds stay quiet via squared ridge strength), a
soft purple glow behind the centre emblem, a second upper-right pool, dark
corners (stronger bottom-right and top-left falloff) and fine deterministic
grain. Light mode and Copper Dusk / Quiet Meadow variants remain.

### Desktop widgets and wallpaper cards
Right rail uses the existing 12 × 8 widget grid, capped so cards stay roughly
250–300 px wide, with three default cards stacked full height:
- **Clock:** large time, `Tue, 22 December` date line, three faint nested discs
  for the bottom-right violet glow.
- **Calendar:** month title with left/right chevrons, `Mo Tu We Th Fr Sa Su`
  header, 7-column day grid, today in a filled violet disc; steps down fonts,
  pad and chevrons below 210 px card width so 1024 × 768 does not collide.
- **System Monitor:** chip icon in a violet circle + title; CPU, RAM and Disk
  rows with labels left, live gradient-filled sparklines (violet, teal, green)
  and percent right, fed by `monitor.history`, `mem_history` and the new
  `disk_history`.
Notes, shortcuts and info widgets remain available in arrange mode.

### Launcher
580 × 470 px frosted glass panel (radius ≤ 22, shadow, scrim) at the lower-left
above the dock with a 12 px gap at 1600 × 900. Top search row: magnifier,
`Search applications...` placeholder, `Ctrl K` keycap, accent focus border.
Left 140 px sidebar: All Apps (violet translucent pill when selected),
Internet, Productivity, Media, Graphics, Games, Utilities, System, then a
separated Power row at the bottom (opens the power menu). Right grid: four
columns × three visible rows of 52 px squircle tiles with labels; remaining
apps scroll without a heavy scrollbar. Search still covers shell apps, installed
apps and Settings sections. Keyboard arrows, Enter, Tab focus, Esc/outside
click, hover selection, accessible names and all existing launcher tests are
kept. Launcher labels are short (`Browser`, `Terminal`, `Displays`, `Aether AI`,
`Activity`, `Aether Dev`) while window titles keep their full names.

### Dock, Control Center and windows
Dock keeps its pinned-app model and geometry (pinned ids `("dock", index)`,
50/62 px, 14 px margins) and adds the Apps launcher tile first, a divider, and
a workspace tile that cycles desktops (`open:workspace`); running apps show a
violet dot. Control Center is anchored under the 44 px top bar with shadow and
keeps every existing control. Windows get a 44 px glass title bar with app tile,
title, close hover and restrained shadow; size/position re-fit when the scale
or screen changes; working body surfaces stay legible.

## Skills set aside or adapted

- **Convio Design** (Inter, black, pill buttons, Convio palette) was not copied;
  the owner's brand decides colours and type, per the Stage 2 decision. Its
  restraint, hierarchy and spacing guidance was used.
- **Taste Design** targets Google Stitch web documents, bans violet and asks
  for perpetual micro-motion; set aside for this native violet OS. Its
  no-overlap and anti-cliché rules were kept.
- **Hallmark** is web-page oriented (hero, sections, CSS tokens, browser render
  tier, `/` labels, gradient bans that conflict with the owner's atmospheric
  wallpaper). Its app-screen rules (density, states, no invented figures, no
  emoji, focus/contrast, short state motion) were kept. Sloplint/Playwright is
  not applicable to a Rust egui binary; screenshots and synthetic input take
  its place.
- **desktop-app-design**, **frontend-ui-engineering** and
  **anthropics/frontend-design** are web/Python-toolkit oriented; their
  applicable parts (tokens first, hit targets, states, real values, one primary
  action, restrained decoration, plain copy) were kept.
- Owner-supplied code, the reference spec and existing tokens are the source of
  truth; no third-party icon pack, font or service is added.

## Component checks

- Scaling: unit tests in `compositor.rs` cover the density × resolution matrix.
- Layout: `redesign.rs` tests cover top bar, quick pill, dock, center emblem
  and window bounds at 1024×768, 1280×800, 1366×768, 1920×1080 and 2560×1440/1600.
- Icons: `shell/src/icons.rs` tests prove every shell app has a unique emblem
  (run with `cargo test --bin aether-shell app_icon_`).
- Captures: `redesign-*` jobs render real offscreen frames at every target size
  and scale into `release/redesign-2026-12-22/after/`; screenshots were reviewed
  at 1024×768, 1280×800, 1366×768, 1600×900, 1920×1080 and 200%/150%/125% scales.
- In-app chrome: `docs/REDESIGN_CHROME_AUDIT_2026-12-22.md` records the
  screen-by-screen audit and the glass-chrome updates applied to every old-look
  app shell through `materials::glass_tokens`.
