# AetherOS design tokens

`design/theme.toml` is the only place colour, type, spacing, radii, elevation and
motion are defined. Nothing in the shell or the apps hard-codes a hex value, a
radius or a duration. `scripts/lint-design.sh` reads the file and fails CI when a
token breaks the contract, and `scripts/render-screens.py` lays the screens out
from the same values, so a token edit that breaks a composition shows up as a
diff in `design/renders/`.

The direction these tokens serve is in `docs/DESIGN_DIRECTION.md`.

## Why a token file

Six surfaces (session shell, file manager, settings, monitor, AI panel, lock
screen) drawn by three toolkits (iced, GTK, Qt) diverge within weeks. A single
machine-readable file plus per-toolkit generators keeps them identical, and a
linter turns "consistent" from a review opinion into a build gate.

## Token semantics

### Surfaces

Five tonal steps per theme, warm rather than blue-grey. `surface-0` is the
window background; `surface-4` is the highest layer.

| Token | Dark | Light | Use |
|---|---|---|---|
| `surface-0` | #11100E | #F1EAE0 | window background |
| `surface-1` | #181613 | #F7F2EA | content panel, sidebar |
| `surface-2` | #1F1C18 | #FBF7F1 | card, list row, selection |
| `surface-3` | #27231E | #FEFCF8 | popover, raised menu |
| `surface-4` | #302B25 | #FFFFFF | modal dialog, permission block |

Elevation changes the surface tone and adds a 1 px `border-subtle`. It never adds
blur, glow or a shadow larger than 2 px. Two adjacent layers differ by one step,
so a dialog on a card stays legible without a heavy outline.

### Text

`text-primary` for body and headings, `text-secondary` for supporting copy,
`text-tertiary` for captions and metadata, `text-disabled` for inactive controls.
Tertiary is text, not decoration: it meets 4.5:1 on the three lower surfaces, so
it is not a licence to use pale grey labels.

`text-disabled` is the one token allowed below the body-text threshold. It still
holds 3:1, because a disabled control that cannot be seen is a defect. WCAG
exempts disabled text; the linter does not.

### Accent

One accent family, copper. Hue is about 25 degrees in both themes.

| Token | Dark | Light |
|---|---|---|
| `accent` | #D18F5F | #8A4F26 |
| `accent-hover` | #E0A273 | #6F3D19 |
| `accent-muted` | #3A2A1E | #EADDCB |
| `on-accent` | #201207 | #FFFFFF |

Accent marks selection, focus, a single primary action and the AI action
receipt's leading edge. It is not a decorative wash: no accent-tinted headers, no
accent border on every card, no gradient. The accent is violet (about 254 degrees),
the owner's choice of 2026-12-20. The linter rejects an accent whose hue falls
between 290 and 330 degrees, the magenta-violet band most generated interfaces
use, so a generated-looking accent cannot slip in.

Status colours (`danger`, `success`, `warning`, `info`) are separate tokens and
are never borrowed for emphasis.

### Borders and focus

`border-subtle` separates same-tone layers. `border-strong` is for control
boundaries at 3:1. `focus-ring` is drawn at 2 px with a 1 px offset and never
removed: `:focus-visible` is mandatory on every interactive element, and it is
the only indicator that survives keyboard-only use.

## Contrast contract

The linter runs 208 checks per run, 48 of them colour pairs (24 per theme).
Representative results, measured rather than asserted:

| Pair | Theme | Ratio | Requirement |
|---|---|---|---|
| text-primary on surface-0 | dark | 16.31:1 | 4.5 |
| text-primary on surface-0 | light | 14.78:1 | 4.5 |
| text-secondary on surface-0 | dark | 8.95:1 | 4.5 |
| text-tertiary on surface-2 | dark | 5.46:1 | 4.5 |
| text-tertiary on surface-2 | light | 5.76:1 | 4.5 |
| on-accent on accent | dark | 6.78:1 | 4.5 |
| on-accent on accent | light | 6.51:1 | 4.5 |
| accent on surface-0 | dark | 7.07:1 | 3.0 |
| accent on surface-0 | light | 5.45:1 | 3.0 |
| focus-ring on surface-1 | dark | 9.50:1 | 3.0 |
| focus-ring on surface-1 | light | 7.18:1 | 3.0 |
| border-strong on surface-2 | dark | 3.53:1 | 3.0 |
| border-strong on surface-2 | light | 3.58:1 | 3.0 |

The first palette this project shipped failed three pairs and the linter caught
it before any app used the tokens. The warm palette was measured the same way:
every pair above is output from `scripts/lint-design.sh`, not a calculation done
in a document.

## Type

| Role | Family | Licence | Sizes |
|---|---|---|---|
| UI, display | IBM Plex Sans | OFL-1.1 | 12, 13, 15, 17, 20, 26, 34 |
| Monospace | IBM Plex Mono | OFL-1.1 | 12, 13 |
| Fallback | Noto Sans | OFL-1.1 | matches UI |

Body is 15 px on a 22 px line. Captions are 12 px with a 16 px line, metadata 13
/ 18, window titles 17 / 24. The ramp is strictly ascending and the floor is 12
px; both are lint rules. Weights are 400, 500 and 600, and the linter rejects
anything else. The families ship as `.ttf` in the ISO with their OFL licence
files (`fonts-ibm-plex`), not fetched at runtime.

## Spacing and radii

Spacing is a 4 px grid: 4, 8, 12, 16, 24, 32, 48, 64. Steps of 16 px and above
land on an 8 px rhythm so panels align to the window grid.

Radii come from a closed set: 0, 2, 4, 8, 12, 999. The component map is part of
the file, so a control cannot invent a corner:

| Component | Radius |
|---|---|
| window, dialog | 12 |
| menu, popover, card | 8 |
| control, input | 4 |
| thumbnail, swatch | 2 |
| switch, avatar | 999 |

A 6 px or 10 px radius is a lint failure, which is the point: the set is small
enough to stay consistent across six surfaces. `full` is restricted to shapes
where the pill carries meaning.

## Motion

90 ms for hover and press, 140 ms for menus and panes, 220 ms for window and
workspace transitions, with `cubic-bezier(0.2, 0, 0, 1)`. Nothing animates longer
than 240 ms.

Under `prefers-reduced-motion` the shell switches to `opacity-only`: no
translation, no scale, no parallax, no auto-advancing content. A progress rule
still animates, because it communicates state.

## Interaction constants

`[interaction]` fixes the values that otherwise drift per app: 2 px focus ring
with a 1 px offset, 650 ms tooltip delay, 120 ms hide delay, 12 px scrollbar with
a 32 px minimum thumb, 400 ms double-click window. These are read by the shell
and by the layout proofs; they are not advisory.

## Iconography

Monochrome, 1.5 px stroke, square joins, 24 px optical box, from one ISC-licensed
set with additions drawn to the same grid. Icons are never filled, never
colour-coded by app, and never emoji. Status is paired with text or a shape
change, never colour alone.

## Generated toolkit files

`scripts/generate-theme.py` reads this file and writes three files for one mode:

- `aether.css` for GTK 4: `@define-color` entries, with hyphens mapped to
  underscores (`surface_0`). No widget rules; the shell's own CSS references
  these names.
- `aether.qss` for Qt 6: QSS has no variables, so the palette is inlined in a
  small base stylesheet and repeated as comments.
- `aether.ron` for iced/libcosmic: a token document (colours, fonts, spacing,
  scalar radii, the component radius map, the type scale and motion). It is not
  iced's native `Palette` struct; the loader maps it.

```bash
python3 scripts/generate-theme.py --mode dark  --out build/theme
python3 scripts/generate-theme.py --mode light --out build/theme-light
```

Output is deterministic and covered by `tests/test_theme_generator.py`, which
runs in `bash tests/run-all.sh`.

## Layout proofs

`scripts/render-screens.py` lays out fourteen screens at 1280×800, 1920×1080 and
2560×1600 from these tokens and writes 57 SVGs plus a contact sheet
(`design/renders/index.html`). `tests/test_design_renders.py` re-renders and
fails on any drift from the committed files, and the renderer refuses a
composition whose box leaves the canvas.

These are layout proofs, not screenshots. The shell is COSMIC/iced and cannot be
built on this host, so no running interface exists to photograph. What the
proofs do prove is that the tokens produce the intended composition at the three
reference sizes, and that edits to spacing, radii or colour change them
visibly.

**Implemented in the native shell:** `shell/src/tokens.rs` parses this file at
startup and on demand (Control Center → Reload, or `--tokens`), builds the
palette, type ramp, spacing and radius map from it, and refuses to start when a
required key is missing. Nothing is hardcoded in widget code; the drift test
`tests/test_shell_tokens.py` fails on a hex literal or `Color32::from_rgb` in
`shell/src/screens/` or `shell/src/widgets.rs`.

Proof that the file is the source, not decoration: `design/renders/proof/`
holds captures taken with `accent`, `accent-hover`, `radii.component.window`,
`card` and `menu` edited (`#7E9BB0`, window 24, card/menu 14). The shell picked
them up with no code change and no rebuild, because they are read at runtime.
The same tree was then restored and the `design/renders/live/` set recaptured
against the committed tokens. Theme regeneration for GTK/Qt (ADR-0014) is still
a separate, unwired step.

## What this deliberately avoids

Neon gradients, violet or blue "AI" accents, arbitrary per-screen colours, heavy
blur, glass, skeuomorphism, more than one accent family, rounded-everything, and
shadow stacks used to fake depth. Each one is a lint failure or an explicit
absence: gradients and magenta-violet accents (290-330 degrees) are rejected by rule, blur is capped at 0,
translucency must be `none`, shadows at 2 px, and the radius scale is closed.
