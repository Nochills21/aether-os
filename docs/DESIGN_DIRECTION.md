# AetherOS design direction: Quiet Precision

This is the art direction for the shell and the first-party apps, and the
reasoning behind the numbers in `design/theme.toml`. The screen specifications
here are the ones `scripts/render-screens.py` lays out as proofs. Read the
proofs as layout evidence at three window sizes; they are not screenshots of a
running shell, because COSMIC cannot be built on this host (see
`docs/HOST_INSPECTION.md`).

## The idea

AetherOS should feel like a working instrument that someone cared about. Warm
paper in daylight, warm graphite at night, one copper accent used where the
system needs attention. Type carries the hierarchy. Borders do the separating.
Nothing glows, nothing floats without a reason, and no screen is decorated to
fill space.

Four rules follow from that:

1. The work is the brightest thing on screen. Chrome recedes to `surface-1` and
   `surface-2`; documents and content sit on the lower, calmer tone.
2. One accent. Copper marks focus, selection, and the single primary action in
   a view. It is never a background wash, never a gradient, never a badge colour.
3. Geometry is quiet. Corners are 4 px on controls, 8 px on cards and menus,
   12 px on windows and dialogs. Pills exist only where the shape means
   something: switches, chips, avatars.
4. Motion explains a change or does not happen. 90 ms for hover, 140 ms for a
   panel, 220 ms for a window or workspace. Reduced motion keeps opacity changes
   and drops everything else.

What it refuses: magenta-violet and blue "AI" gradients, glass panels, glowing borders,
a card for every sentence, statistic tiles as a layout, full-screen launchers
that hide the desktop, six accent colours, and the giant headline that eats a
third of a window before any content appears.

## Identity

### Colour

Warm neutrals with a copper signal. The dark palette is graphite with a brown
undertone (`#11100E` base, `#302B25` top layer), not the blue-black that ships
with most dark themes. The light palette is uncoated paper (`#F1EAE0` base),
not white; white is reserved for the highest layer.

| Role | Dark | Light |
|---|---|---|
| Window base | `#11100E` | `#F1EAE0` |
| Content panel | `#181613` | `#F7F2EA` |
| Card, list row | `#1F1C18` | `#FBF7F1` |
| Popover, menu | `#27231E` | `#FEFCF8` |
| Dialog, top layer | `#302B25` | `#FFFFFF` |
| Accent | `#D18F5F` | `#8A4F26` |
| Text primary | `#F2EDE4` | `#1C1813` |

The accent is violet, about 254 degrees, approved by the owner on 2026-12-20.
The linter rejects an accent whose hue falls between 290 and 330 degrees, the
magenta-violet band most generated interfaces land in, so the identity cannot
drift back to that default by accident.

Status colours are separate from the accent and are never reused for emphasis:
`danger` for destructive confirmation, `success` for a completed action,
`warning` for a state that needs a decision, `info` for neutral system notes.
Every status is paired with a word or a shape, never carried by hue alone.

### Type

IBM Plex Sans for interface and display, IBM Plex Mono for paths, versions,
shortcuts and metrics. Both are SIL Open Font License 1.1 and ship in the image
as `fonts-ibm-plex`; the licence files travel with them. Plex was drawn for
screens, has a humanist skeleton, and carries a few deliberate quirks (the open
R, the flat-topped a) that keep it from reading as the default grotesque.

| Role | Size / line | Use |
|---|---|---|
| Body | 15 / 22 | running text, list rows, form values |
| Meta | 13 / 18 | secondary rows, button labels, timestamps |
| Caption | 12 / 16 | section labels, hints, column headers |
| Window title | 17 / 24 | window and panel titles |
| Heading | 20 / 28 | screen titles inside a window |
| Section | 26 / 32 | empty-state and first-boot section heads |
| Display | 34 / 40 | installer and first-boot headline only |

Weights are 400, 500 and 600. There is no 300: thin text at 12 px on a warm grey
fails the contrast and legibility bar this project set for itself. Body text
never sits below 12 px, and the linter enforces the floor.

Numbers in tables use Plex Sans with tabular alignment; file sizes, versions and
durations use Plex Mono so columns stay steady.

### Geometry and elevation

Spacing is a 4 px grid with 8 px rhythm from 16 upward: 4, 8, 12, 16, 24, 32,
48, 64. Window padding is 24. Panel padding is 16. The sidebar is 240 px in the
file manager and 260 px in Settings, where category names are longer.

Elevation is tonal plus a 1 px border. A menu on a card is one step lighter and
one border stronger. Shadows are capped at 2 px and used only under a floating
window, never under every card. Blur is zero; translucency is `none`.

Radii by component class, all drawn from the closed scale:

| Component | Radius |
|---|---|
| Window, dialog | 12 |
| Menu, popover, card | 8 |
| Button, input, row highlight | 4 |
| Thumbnail, swatch | 2 |
| Switch, chip, avatar | full |

### Icons

Monochrome, 1.5 px stroke, 24 px optical box, square joins, no filled shapes
except status dots. Icons are drawn or taken from one ISC-licensed set; no emoji
appears in the interface, including the AI panel. A control with only an icon
gets an accessible name; a destructive icon gets a text label next to it.

### Wording

Sentences, not fragments. Buttons name the action they perform: "Move to Trash",
not "OK". Empty states say what will appear and how to start. Errors state what
happened and what the user can do next; they never blame the user and never
apologise twice. Times use the user's locale and a 24-hour clock by default.
"Local model" and "No network" are stated as facts, without reassurance
language.

## The screens

Each specification gives the composition, the states that must exist, and the
keyboard path. Measurements are logical pixels at 1280×800 unless stated.

### 1. Desktop and wallpaper

A flat graphite or paper field. One horizon rule at 62% height marks the visual
resting line without becoming a decorative band. Desktop items sit on a 16 px
grid, top-right by default, with the icon at 20 px and two lines of text. The
wordmark sits bottom-left at section size in tertiary ink, 26 px above the
description. No abstract circles, no gradient mesh, no logo repeated.

States: no items (say "Nothing on the desktop"), one selected item (fill
`surface-2`, border `border-subtle`), drag target (1 px accent outline, no
glow). Keyboard: Tab reaches desktop items, Enter opens, Shift+F10 opens the
context menu, F5 refreshes.

### 2. Panel and dock

The top panel is 36 px (40 px on displays wider than 1800). It holds
workspaces, the focused window title, and the status cluster: network, volume,
battery, clock. The dock floats 16 px above the bottom edge, 44 px icons with
10 px gaps, one accent underline under the running app. It hides on full-screen
video and returns on pointer-to-edge or Super.

The dock is the only floating strip. There is no second bottom bar, no tray
island, no weather widget. Status items are text-first where space allows:
"14:32", "Wi-Fi", "64%".

### 3. Application launcher

A 720 px panel anchored 24 px from the top-left, not a full-screen takeover.
Search field at the top, four or five app tiles per row at 92 px, then a recent
files column on screens 1800 px and wider. Pinned apps are labelled once; no
"Suggested" shelf, no promotional tile.

States: empty query (pinned grid), no results (message plus "Search files" as a
second action), loading (a single 2 px indeterminate rule, not a spinner
parade). Keyboard: Super opens, typing filters, arrows move, Enter launches,
Escape closes and returns focus to the previous window.

### 4. Control Center

A 380 px panel anchored top-right under the clock. Rows are 56 px: label,
current value, and a 36×20 switch. Volume and brightness use 4 px tracks with an
8 px handle; values are shown as text only when they are not obvious. Power mode
is a segmented control, not a dropdown. "Lock screen" is the only wide button.

No quick-action grid of coloured circles. No media player unless something is
playing, and then it is one flat row with title, artist and transport.

### 5. Notification Center

Same 380 px width and anchor as Control Center; opening one closes the other.
The header is the date with a "Clear all" text action. Each notification is a
92 px block on `surface-2`: app name in caption caps, relative time at the right,
title at body weight 500, one line of body, actions revealed on hover and always
reachable by keyboard. "Do not disturb" is a single switch at the bottom with
the end time stated.

Stacking: newest at the top, maximum five visible, the rest behind "Earlier".
A notification never covers the pointer's current target when it appears; it
slides in 12 px and cross-fades over 140 ms, and reduced motion uses opacity
only.

### 6. Lockscreen

Clock at 34 px, 30% from the top, date below in secondary ink. The account block
is 360 px wide, centred at 52%: avatar, name, "Password required", input, and a
text "Unlock" action aligned right. No frosted wallpaper, no blurred user photo;
the wallpaper dims by one tonal step.

States: wrong password (input border `danger`, message below, field keeps
focus), caps lock on (inline note), locked out (countdown, input disabled),
no password set (single "Sign in" button and an explanation). The lock screen
never shows notifications or AI content.

### 7. File Explorer

Sidebar 240 px on `surface-1`, content on the window base. The toolbar carries
the breadcrumb and search, not a row of unlabeled icons. Column headers are 12 px
caps with 8 px above the first row. Rows are 44 px; the selected row is
`surface-2` with a 2 px accent edge on the leading side. Name column takes 46%
of the content width, size 16%, modified 22%, kind 16%.

States: empty folder ("This folder is empty" plus "Open Terminal here" as a
secondary action), search with no matches (term quoted, clear action), loading
(a 2 px rule under the toolbar), permission denied (explain the grant, offer
"Choose another folder"), and a broken preview ("Preview unavailable" with the
file type, not a blank pane).

Keyboard: Ctrl+L focuses the path, Ctrl+F search, arrows move selection, Enter
opens, Space previews, Delete moves to Trash with confirmation, F2 renames in
place. Truncation is one line with an ellipsis; the full name is in a tooltip
after 650 ms.

### 8. Settings Center

Sidebar 260 px, content 32 px inset. A screen title, one sentence of context,
then grouped rows separated by 1 px rules. Each row is label, optional helper
line, control at the right. Controls are 32 px high; switches are 36×20. There
are no cards inside cards, and no setting is a tile.

States: unsaved change (the affected row gets a 2 px accent edge and "Apply"
appears at the bottom of the group), applying (control disabled, inline
progress), failure (message under the row with a retry action), and
policy-managed (control disabled with the reason stated).

Settings changes real services; if a change cannot be applied on this build,
the row says so instead of pretending.

### 9. System Monitor

Overview: three 96 px metric blocks (memory, CPU, disk) with a label, a value,
and a 3 px proportion rule. No donut charts. Below, a process table with 38 px
rows, sortable headers, and a "sample data" note when the view is a proof.
Processes tab: search, sort, end-process with confirmation naming the process.
Storage: one bar per filesystem with used/total in mono. Network: current
throughput and per-interface counters.

Memory is reported as used, cached, and compressed separately, because hiding
cache is the oldest trick in system monitors. PSS and RSS are separate columns.

### 10. Aether AI assistant

A native panel, 408 px wide (440 on wide displays), anchored bottom-right at
24 px, 560 px tall. It is an overlay on the window you were using, not a page.

The header is "Aether", a status dot, and the model line in caption: "Local ·
1.5B · 26 MB", with a "Stop" button at the right. Below, the conversation is
plain text on the panel, not a stack of bubbles: your line in secondary ink, the
answer in primary, citations as a caption link. An action is a distinct 54 px
receipt block with a 2 px accent edge, the action name, its scope, and its
result. A permission request is a `surface-4` block with a border, the exact
scope, and three buttons: "Allow once" (primary), "Always allow", "Not now".
Task progress appears as a single line with a 2 px progress rule, not a
spinner.

States: model not installed (the panel says so and offers installation, it does
not answer), generating (Stop is enabled and always visible), refused (the
reason and the capability that refused it), completed action (receipt with
"done"), failed action (receipt with "failed" and a retry that is not automatic),
and reduced motion (opacity only).

Keyboard: Ctrl+Space opens and focuses the input, Escape closes, Ctrl+. stops
generation, Tab reaches receipt actions, and every approval is operable without
a pointer. The panel never takes focus on its own and never appears on the lock
screen.

### 11. Context menus and dialogs

Menus are 320 px wide on `surface-4`, 30 px rows, 16 px padding, radius 8, one
border. Shortcuts are right-aligned in caption ink. Separators are 1 px
`border-subtle` with 8 px above and below. Destructive items are last, in
`danger`, never adjacent to a routine item without a separator.

Dialogs are 440 px wide, 12 px radius, title at 17 px, body at 15 px, actions
right-aligned with the primary last. Escape cancels; Enter activates the
default. A destructive confirmation names the object and the count ("Move 3
files to Trash?") and says how to undo it. No "Are you sure?" without an object.

### 12. Installation wizard

A 280 px step rail on `surface-1`, five steps: Language, Disk, Encryption,
Account, Summary. The content column starts 48 px after the rail with a 34 px
headline, one explanatory paragraph, then the form. The primary action is
bottom-right; Back is secondary. The step rail marks the current step with a
2 px accent edge and keeps completed steps in primary ink.

Encryption is a single switch with the real consequence written next to it:
"You will enter this passphrase at every boot." Passphrase strength is stated in
words and a 4 px rule, not a rainbow meter. Errors appear under the field; the
Continue button stays enabled only when the form is valid.

### 13. First boot

A centred 560 px column: 34 px welcome, one sentence, then three 68 px rows
(Appearance, Aether AI, Online accounts), each with a value and a text action.
One primary button, "Finish setup". No carousel, no confetti, no account
requirement, no telemetry question disguised as a feature tour.

Skipping is a real option: "Set up later" is a text action under the button and
the same rows remain in Settings.

### 14. Application windows and title bars

Title bar 40 px on `surface-2`, window radius 12, one 1 px border. Title at
17 px weight 600 on the left; tabs follow at 76 px spacing with a 2 px accent
underline on the active tab. Window controls are 10 px glyphs with 22 px
targets, right-aligned; close is the only one that turns `danger` on hover.
Content begins directly under the title bar with no second toolbar unless the
app needs one.

Split views use a 1 px divider, not a shadow. The content pane scrolls
independently; the sidebar does not. Resizing below 720 px collapses the
sidebar to icons, and below 560 px it becomes a slide-over. Multi-monitor: a
window opens on the display where the pointer is, panels stay on the primary
display, and the dock appears on the display with the focused window.

## Components and micro-details

Buttons come in three heights: 28 px for inline row actions, 32 px for forms,
40 px for dialogs and onboarding. Horizontal padding is 16. Radius 4. Hover
raises the surface one step; press uses `selection`; focus adds the 2 px ring
with a 1 px offset; disabled uses `text-disabled` and keeps its size. Buttons
never change width on hover.

Inputs are 32 or 36 px, 1 px `border-strong`, radius 4, 12 px horizontal
padding. Focus replaces the border with the 2 px ring. Placeholder text is
`text-tertiary` and never the only label. Validation messages sit under the
field, in `danger`, with the field border in `danger` and the message tied by
`aria-describedby`.

Scrollbars are 12 px wide with a 4 px inset track and a 32 px minimum thumb in
`border-strong`; they appear on hover and while scrolling, and never overlay
content. Tooltips appear after 650 ms, hide after 120 ms, and never contain the
only copy of a label. Truncation is single-line with an ellipsis; two-line
clamping is allowed in notification bodies only.

Empty, loading and error states are designed per screen, not generated from a
template. Every list has an empty message that names the object and the next
action. Loading is a 2 px indeterminate rule inside the content area, placed so
it does not shift layout when it disappears. Errors keep the user's input.

Focus order follows visual order. Skip targets exist for the sidebar and the
main content. `outline: none` without a replacement is a defect. Under
`prefers-reduced-motion`, transitions cross-fade opacity with no translation,
scale or parallax; progress indicators still animate because they report state.

## Responsive and multi-monitor

Three reference sizes, all rendered by `scripts/render-screens.py`:

- 1280×800: the compact case. Dock 44 px, sidebar 240, AI panel 408, content
  columns 3 at most.
- 1920×1080: the default desktop. Panel 40 px, sidebar 260 in Settings, 5 app
  columns in the launcher, AI panel 440.
- 2560×1600: high-DPI logical size. Chrome does not grow with the canvas; the
  content column widens to a maximum of 1180 px and extra space becomes margin.
  Sidebars stay 240–260.

Fractional scaling is supported at 125%, 150% and 200%; the layout uses logical
pixels and never rounds icon boxes to half pixels. On two displays the panel and
dock live on the primary, windows open on the pointer's display, and the
lockscreen covers every display with the password field on the primary.

## The AI, visually

The assistant is part of the system, so it borrows the system's grammar: a flat
panel, one accent, receipts instead of chat bubbles, and permission blocks that
look like the rest of the OS's confirmations. It never becomes a full-window
chat product with a centred column and a giant composer. Ordinary answers are
text; actions are receipts; permission requests are bordered blocks; task
progress is one line. Stop is always present while generating. The panel can be
pinned open or dismissed with Escape; it does not summon itself.

## Accessibility

Body text meets 4.5:1 on every surface; controls, focus rings and borders meet
3:1. The linter measures 195 pairs on every run and fails the build. Focus is a
2 px ring at 1 px offset, visible in both themes. Every interactive control is
reachable by Tab and operable by Enter or Space, dialogs close on Escape, and
menus are keyboard-navigable. Text can scale to 200% without clipping because
layouts use logical pixels and wrap; fixed-height rows grow with the type ramp.
Colour is never the only carrier of state. Motion respects the system setting.

## Evidence: the shell is running

The design is no longer only laid out in SVG. `shell/` is a compiled Rust
binary (eframe/egui on glow) that draws the desktop, panel, dock, launcher, Control Center, Files, Settings,
System Monitor, Aether panel and menus from `design/theme.toml` and really reacts to input. The captures in
`design/renders/live/` come from that binary at 1280x800, 1920x1080 and 2x;
they are the shell's own offscreen renders, not operating-system screenshots
(ADR-0016).

What the running shell actually does, all exercised while producing the set:

- **Surfaces.** Desktop with wordmark and folder shortcuts, top panel with
  workspaces, clock and network, dock with running indicators, floating windows
  with drag, resize, maximize and close, modal scrim and dialogs.
- **States.** Hover on dock and list rows, 2 px Tab-only focus ring that appears
  only after a keyboard press and clears on pointer press, pressed buttons,
  list and sidebar selection, scrollbars that appear with content, tooltips
  after the 650 ms token delay (owned by the shell, not the toolkit), ellipsis,
  empty, loading (skeleton) and error panes, and a context menu/dialog that
  flips above the pointer near the screen edge. Focus is captured on the dock,
  a sidebar, a list row and a dialog button.
- **Measured contrast.** `scripts/measure-contrast.py` reads the theme the
  widgets resolved and samples the focus ring from the captures; the table is
  in `design/renders/live/CONTRAST.md`.
- **Live theme.** Control Center switches Dark→Light in the same process with
  no restart; `design/renders/live/theme-switch-dark-1280x800.png` and
  `theme-switch-light-1280x800.png` are consecutive frames from one run.
- **Token edits.** Changing the accent and window radius in `theme.toml` changes
  the next frame with no rebuild: `design/renders/proof/` holds the `#7E9BB0`,
  24 px-corner variant, next to the committed copper/12 px set.
- **Reduced motion.** The switch and the host animation setting both suppress
  the 140 ms transitions; the Control Center frame is identical with motion on
  or off because opacity changes are the only animation.
- **Reflow.** Every screen is captured at 1280x800 and 1920x1080 from the same
  layout code, and the desktop at 2x. Nothing is scaled after the fact.
- **Honest AI.** The Aether panel shows a recorded answer marked "Local - model
  not loaded"; sending a prompt displays a real error telling you to start
  `aether-ai serve`. No fabricated replies.

`scripts/lint-design.sh` still gates the tokens (195 contrast, scale, type and
radius checks), and `tests/test_shell_tokens.py` fails on a hex literal or
`Color32::from_rgb` outside `tokens.rs`, so the palette cannot drift back into
widget code.

Not done, and not claimed: no COSMIC or Wayland session has run, so window
decorations, compositor tiling, portals and GPU behaviour are unverified; the
offscreen 2x image is a rasterisation test, not a real HiDPI monitor; frame
time and input latency have not been measured; the ISO does not exist.
