# AetherOS desktop redesign audit — 22 December 2026

Branch: `mission/aether-os-2026-12` at `ef3c941`. Evidence: the `before-*.png`
captures in `release/redesign-2026-12-22/audit/`. These are real offscreen
renders from the compiled shell. No web tooling applies: AetherOS is a native
egui desktop, not a web page, so Playwright, axe, Lighthouse, linkinator and
Hallmark/browser checks are set aside as not applicable.

> **Owner reference amendment (22 December 2026):** before Stage 3 finished,
> the owner supplied `aether-reference-spec.md` and asked the desktop,
> launcher, top bar, system cards, dock and icons to match it closely. It
> supersedes the earlier 56 px shelf and 62 px command-island goals in this
> audit. Final geometry: 44 px top bar (brand left; Wi-Fi, volume, battery,
> date/time right), 132 × 44 px bottom-right pill (moon, bell, chevron),
> centered glowing A with no ring, left desktop icons Home/Trash/Apps, 580 × 470
> launcher at lower-left with search, 140 px category sidebar and 4 × 3 grid,
> three stacked right cards (clock, calendar, system monitor with three
> sparklines), floating pill dock with launcher tile, divider and workspace
> tile, and the tracked bottom-left caption. Features that used to sit in the
> bar remain reachable: brand opens the account menu; notifications, night
> light and Control Center are in the quick pill; palette is Ctrl+K; workspaces
> are on Ctrl+1–4, shortcuts and the dock workspace tile; lock stays on its
> shortcut, user menu and Control Center power tile. `REDESIGN_SYSTEM_2026-12-22.md`
> records the final component table; `release/redesign-2026-12-22/after/` holds
> the reviewed screenshots.

## What works and must stay

- **Direction:** atmospheric liquid-glass surfaces over a dark violet field,
  IBM Plex Sans/Mono, and one violet accent. The owner likes this direction.
- **Function:** the shell boots fast, the dock and launcher open real apps,
  the panel controls open the right windows, widgets use live data, and all
  existing tests pass. Nothing is removed for appearance.
- **System:** token-driven colour, typography, radii and contrast; Aether Flow
  material fallbacks; reduced-motion and reduced-transparency support; focus
  rings and accessibility labels; no network, AI or account changes are needed.

## Problems found (priority order)

### P0 — Automatic 150% scale can cut off the interface

`compositor::auto_scale` looks only at pixel density. A 1920×1080 laptop panel
at about 141 dpi selects 150%, which leaves 1280×720 logical pixels. A 1366×768
panel at 150% leaves 910×512. Settings and other full-height windows do not fit
that height, and the shell does not re-fit open windows after a scale change.
The 150% Settings capture (`before-settingsv2-p00-1280x800@1.5.png`) shows the
window reaching the dock and losing its bottom edge. Auto scale must choose a
step from both density and resolution, and must keep a safe logical canvas
(1280×800 minimum) so every panel, window, widget and control fits.

### P1 — Branding is a badge, not a mark

The desktop draws a large purple filled circle behind the logo. The mark uses
different proportions and colours in the panel than on the desktop, and sits
alone in the middle of the screen. The owner explicitly rejects the circle.
Remove the halo completely and use one clean faceted Aether mark with shared
geometry in the panel, desktop and lock surface.

### P1 — Icons are generic coloured tiles

Every application icon is the same rounded coloured square with a white thin
line glyph. Several different apps reuse the same glyph (`Settings` and
`Aether AI`, `Network` and `Connect`, `Grid` for Hub/Spaces, `Chip` for
Hardware/Builder). The squares use six bright decorative colours at equal
weight, so the dock and launcher look like a generic icon pack. Build one
owned icon language: consistent optical box and stroke weight for system
glyphs, a custom squircle material and a unique, recognisable emblem for each
app.

### P1 — Top bar is a flat strip with scattered controls

The 48 px panel is a nearly opaque flat band. Brand, status icons, clock,
avatar and lock have no grouping or hierarchy; status hit areas are 26 px
wide; icons are 14–15 px; hover fills are flat dark rectangles. The bar looks
like system controls placed on a line instead of part of Aether. Rebuild it as
a 56 px glass shelf with a clear left brand/workspace cluster, grouped status
capsules, a two-line clock/date target, notification badge, account and lock
actions, all with 32–36 px hit areas and consistent spacing.

### P1 — Bottom-right system strip is a second, weaker dock

The current bottom-right panel is a 164×48 flat pill with four 34 px icon
targets and no hierarchy, labels or persistent state. It sits at the same
height as the dock but looks unrelated to it. Replace it with a 62 px glass
command island that matches the dock material and radius: three quick toggles
(applications, night light, notifications) and a primary Control Center
action, clear active states, unread badge and tooltips.

### P1 — Composition feels assembled, not designed

- The desktop wallpaper is flat across most of the screen; the logo circle and
  separate flat cards dominate the centre and right rail.
- Desktop widgets are opaque flat boxes with thin bars; the monitor widget
  repeats static bars instead of using live history; the clock widget wastes
  vertical space.
- Default windows overlap the widget rail and their chrome (title bar, close
  controls) is nearly the same tone as the app body.
- The launcher is a plain dark rectangle with generic tiles and a flat search
  box; it does not feel like the same liquid-glass product as the desktop.
- Material fallback floors (`0.86`/`0.985`) make panels almost opaque on this
  host, so the liquid-glass direction disappears in real captures.
- Hover/press feedback is sparse; there is no purposeful entrance or state
  motion beyond the dock lift.

### P2 — Typography, spacing and detail

- Panel and quick-strip text is tiny relative to the clock widget; labels do
  not use the medium/semibold faces enough for hierarchy.
- Button/control radii are consistent, but shadows are absent and borders do
  not separate layers clearly enough.
- Widgets use fixed padding that does not adapt well from 1024 to 1920 px;
  launcher and desktop need a clearer responsive rhythm.

### Accessibility and performance

- Contrast tokens pass WCAG AA; focus rings exist. Several panel and quick
  targets are below the 44 px comfort size the Apple HIG skill recommends.
- No web accessibility tooling applies. Static design lint covers 208 checks;
  keyboard/focus and synthetic input tests cover the shell.
- Startup, frame pacing and memory were improved in the previous pass. The
  redesign must not add per-frame texture work, background loops or heavy
  blur. Wallpapers stay cached; glass uses cheap layered fills; motion is short
  and respects reduced motion.

## Agreed goals for the redesign

The owner supplied these constraints; recommended-mode choices fill the rest.

1. **Scaling:** auto scale uses density and resolution, caps at a logical
   canvas of at least 1280×800, defaults safely on boot, re-fits windows and
   widgets after a scale change, and passes at 1024×768, 1280×800 (100%, 125%,
   150%), 1366×768, 1920×1080 (100%, 125%) and 2560×1600 at 200%.
2. **Brand:** remove the purple circle; draw one clean faceted Aether mark;
   integrate it in panel, desktop and lock screen with intentional scale and
   spacing.
3. **Icons:** one owned vector icon language and unique app emblems; no new
   icon-pack dependency; no emoji.
4. **Top bar:** 56 px translucent shelf, grouped controls, 32–36 px targets,
   refined type and a persistent brand presence; every existing action stays.
5. **Bottom-right system area:** a 62 px glass command island that matches the
   dock and panel; clear active, hover, focus and unread states.
6. **Wow:** richer cached atmospheric wallpaper, layered glass surfaces with
   subtle shadow and edge light, redesigned widgets, polished dock, restyled
   launcher and window chrome, restrained purposeful motion.
7. **Quality:** keep every feature and integration; keep tests green; keep CPU
   and RAM low; inspect screenshots at the scale matrix and iterate on defects.

## Answers for Convio

- **why:** The owner says the current OS looks unattractive and unfinished.
  Keep Aether Violet, IBM Plex, the atmospheric liquid-glass direction, all
  features, integrations and low CPU/RAM. Fix the 150% cut-off, remove the
  purple logo circle, remake icons, redesign the top bar and bottom-right
  system area, and raise the whole desktop to a premium standard without
  cloning Windows or macOS.
- **design:** The owner's existing Aether brand and Aether Flow direction:
  deep midnight-violet atmosphere, refined luminous glass, one violet accent,
  a clean faceted Aether mark, and a custom Aether glyph language. Not the
  Convio Design default, not Apple HIG styling, not a Windows/macOS copy.
