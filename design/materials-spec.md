# Aether Flow — material specification

`design/materials.toml` is the source of truth for translucent surfaces. It names
colour tokens from `design/theme.toml`; it never contains hex. Opacity, blur
ceiling, border, edge highlight, fallback and the text-contrast floor live here,
so a surface cannot be hand-tuned into an arbitrary alpha in widget code.

The shell loads the file at startup (`shell/src/materials.rs`) and paints every
glass surface through one function, `materials::panel` / `paint`.

## Materials

| Material | Role | Dark / light opacity | Blur ceiling | Fallback opacity |
| --- | --- | --- | --- | --- |
| `glass-clear` | Floating controls, tooltips, dock chrome, sidebars | 0.28 / 0.42 | 18 px | 0.94 / 0.96 |
| `glass-regular` | Taskbar, Dock, launcher, navigation panels, menus | 0.44 / 0.56 | 22 px | 0.95 / 0.97 |
| `glass-thick` | Dialogs, Control Center, information overlays | 0.68 / 0.76 | 26 px | 0.97 / 0.98 |
| `surface-solid` | Document content and large working surfaces | 1.00 / 1.00 | 0 px | 1.00 / 1.00 |
| `glass-active` | Focused or hovered glass control (accent border) | 0.55 / 0.66 | 20 px | 0.96 / 0.98 |

Each entry also records `border` (token), `border-opacity`, `highlight-opacity`,
`min-text-contrast = 4.5` and its `role`. The depth order is tested:
clear < regular < thick, and solid content is fully opaque with no blur.

### Where glass is allowed

Glass is limited to chrome: panel/taskbar, Dock, launcher, Control Center,
menus, dialogs, tooltips, window title bars, and the Files/Settings sidebars.
File lists, document bodies, forms and the Settings content column stay on
`surface-solid`; the window body is painted opaque before glass chrome is drawn
on top.

## Rendering modes

| Mode | Blur ceiling | Reflection | Transition | Opacity boost |
| --- | --- | --- | --- | --- |
| Enhanced Glass | 24 px | 0.060 | 220 ms | 0.00 |
| Balanced | 12 px | 0.035 | 160 ms | 0.06 |
| Lightweight | 0 px | 0 | 110 ms | 0.14 |
| Instant | 0 px | 0 | 0 ms | 0.22 |

A material's own blur is clamped to the mode ceiling. Blur is only ever active
when the compositor reports backdrop-blur support (`AETHER_COMPOSITOR_BLUR=1`,
set by the COSMIC/Wayland session once integrated). There is no simulated blur.

## Fallback (no compositor blur)

On this Windows test bed there is no compositor backdrop blur. The shell
therefore composites a tint + border + one 1 px edge highlight, and holds a
per-material opacity floor so content behind a floating panel does not ghost
through its text: `glass-thick` (launcher, menus, dialogs, Control Center)
0.985, `glass-regular` (panel, Dock) 0.86, `glass-clear` (sidebars, tooltips)
0.80. The taskbar and Dock still reveal the backdrop; overlays that carry
search results or menu rows are effectively frosted. This is the precomposed
fallback the brief asks for, not a blur claim, and the Control Center says so
in place.

A blur request is not the same as blur support. `AETHER_COMPOSITOR_BLUR=1`
asks for the compositor path; the shell checks for a blur-capable Wayland
compositor and, when that is absent, reports `requested true, supported false,
active false`, logs once, and uses the floors below. On the Windows test bed the
forced path renders within 0.02% of the normal fallback, which is the evidence
that the degradation is real rather than a second visual mode.

`reduce-transparency` and `higher contrast` switch every glass material to its
`fallback-opacity` (0.94–0.98) with a stronger border and no highlight;
`Instant` does the same through its opacity boost. Text contrast is then the
same as on a solid surface, which the palette already measures (see
`design/renders/live/CONTRAST.md`).

## Automatic recommendation

`host_recommendation()` reads available RAM and compositor capability:

- no compositor blur → **Balanced** (or **Lightweight** below 4 GB)
- compositor blur and ≥ 8 GB → **Enhanced Glass**
- otherwise **Balanced**

The recommendation is shown in Control Center → Aether Flow, never forced:
manual choice persists for the session and is overridable with
`--glass <enhanced|balanced|lightweight|instant>` or `AETHER_GLASS_MODE`.

## Accessibility

- Light and Dark are both first-class; all five materials have separate values.
- Reduced transparency and higher contrast are toggles in Control Center and
  CLI flags (`--reduce-transparency`, `--high-contrast`).
- Reduced motion (`--reduce-motion`) keeps material opacity changes but removes
  movement; transitions are opacity-only by design.
- `min-text-contrast = 4.5` is recorded per material and guarded by
  `tests/test_materials.py`; resolved palette pairs are measured by
  `scripts/measure-contrast.py`.

## Rules for new surfaces

1. Pick a material by role, not by look; do not invent an alpha in widget code.
2. Glass chrome only. If it holds body text or rows, it is `surface-solid`.
3. Never stack two translucent materials; paint the lower one solid first.
4. New colour needs a token in `theme.toml`; new material needs an entry here
   and a row in the tests.
