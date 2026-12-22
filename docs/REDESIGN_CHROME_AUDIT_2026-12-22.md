# Chrome and in-app design-system audit — 22 December 2026

Branch: `mission/aether-os-2026-12`, after the redesign baseline commit
`e3ed85e`. Scope: every app window frame, title bar, button, toolbar and
in-app shell.

## What was already in line

The 44 px glass window frame in `shell/src/app.rs` is drawn once for all 26
`WindowId`s: app tile, title, maximize, close, active accent, shadow, radius
from `theme.radii().component("window")` and the `glass-regular` material from
`design/materials.toml`. No screen draws its own outer frame or title bar.

Desktop surfaces were rebuilt in the baseline: top bar, quick pill, desktop
icons and caption, centre mark, launcher, dock, right cards, Control Center,
menus/dialogs, Files, Store, Recovery, Hardware, Power, Connect, Spaces,
Settings rebuilding path, and theme/token buttons in `widgets::button_in`.

## Old-look screens found and brought in line

The audit rendered every app screen offscreen at 1280×800 (plus 1920×1080
where jobs existed) and compared them with the redesign system
(`docs/REDESIGN_SYSTEM_2026-12-22.md`). These screens still used flat
`surface(1)` rails, flat cards and plain headers with no glass edge, highlight
or depth. All now use the shared glass paint path.

| Screen | Old look found | Change |
|---|---|---|
| Aether Dev (`screens/dev.rs`) | Flat `surface(1)` rail and foot, flat cards | Glass-clear rail, glass-regular footer and cards |
| Aether Gaming (`screens/gaming.rs`) | Flat rail/foot/cards, flat command box | Glass rail, footer, command box and cards |
| Network Center (`screens/network.rs`) | Flat rail/foot/cards | Glass rail, footer and cards |
| Display & Audio (`screens/display_audio.rs`) | Flat rail/foot/cards | Glass rail, footer and cards |
| Aether Organization (`screens/organization.rs`) | Flat header, rail and panels | Glass header, glass rail and glass panels |
| Aether Image Builder (`screens/builder.rs`) | Flat rail/cards; layout also painted cards outside the visible body (blank window in the offscreen render) | Rebuilt as header glass strip, glass rail summary and four glass cards; adaptive 2×2 grid on short windows; channel buttons keep their actions and accessible names |
| Aether Flow — Skills (`screens/skills.rs`) | Flat rail and cards | Glass rail (rounded card) and glass cards, selected card gets the accent edge |
| Aether Hub (`screens/hub.rs`) | Flat rail (drawn with surface-0) and no content panel | Glass-clear rail and a glass content panel behind every section |
| Aether Terminal (`screens/terminal.rs`) | Flat tab strip | Glass tab strip |
| Activity Timeline (`screens/timeline.rs`) | Plain header on flat background | Glass header bar behind title, recording switch and Clear history |
| Calendar (`screens/calendar.rs`) | Flat side panel | Glass side panel |
| Weather (`screens/weather.rs`) | Flat day cards | Glass day cards |
| Trash (`screens/trash.rs`) | Flat list panel | Glass list panel |
| Tasky (`screens/tasky.rs`) | Flat sidebar | Glass-clear sidebar |
| Keyboard shortcuts (`screens/shortcuts.rs`) | Flat modal with plain border | Glass-thick modal with shadow |
| Window groups (`screens/groups.rs`) | Flat modal with plain border | Glass-thick modal with shadow |
| System Monitor (`screens/monitor.rs`) | Flat tab bar and flat stat/chart cards | Glass toolbar strip and glass stat/chart/storage/network cards |
| Settings (`screens/settings.rs`) | Flat sidebar rail | Glass sidebar rail (theme controls stay the same) |

Shared helper added in `shell/src/materials.rs`: `glass_tokens` resolves the
same `GlassStyle` and calls the same `materials::paint` path (tint, 1 px lighter
border, top highlight, lower lip) from tokens alone. It is used by in-app
shells that do not carry a `Materials` handle, so they follow the new glass
chrome without changing their signatures or behavior. Buttons in these screens
use the existing token `ButtonKind` styles through `widgets::button_in`; no
shortcut, command, approval step or accessibility name was removed.

## Not changed (by instruction or ownership)

- `ai/**`, `shell/src/ai_client.rs`, `shell/src/screens/assistant.rs`: not
  touched, per the owner instruction. The Assistant window keeps its glass
  frame/title bar from `app.rs` and its existing interior; it was not restyled.
- `shell/src/screens/browser.rs`, `shell/src/accounts.rs`,
  `shell/src/screens/welcome.rs`, `shell/tests/test_browser.rs`: owned by the
  `mission/browser-accounts` work; not touched. The Browser and first-run
  setup keep the global glass title bar from `app.rs`.
- `shell/src/screens/accounts.rs`: shared with the account menu; no new edit in
  this pass (the earlier baseline anchor change under the 44 px bar stays).

## Offscreen render check

New capture jobs in `shell/src/capture.rs` cover every remaining app screen and
overlay at 1280×800: `hub-1280x800.png`, `calendar-1280x800.png`,
`terminal-1280x800.png`, `timeline-1280x800.png`, `weather-1280x800.png`,
`trash-1280x800.png`, `tasky-1280x800.png`, `shortcuts-1280x800.png`,
`groups-1280x800.png`. Existing jobs cover Desktop, Launcher, Control Center,
Files, Settings, Monitor, Store, Recovery, Hardware, Power, Connect, Network,
Display & Audio, Dev, Gaming, Spaces, Skills, Organization, Builder, Browser
and the real-window setups.

Render commands used (output kept outside the repository):

```bash
aether-shell --capture-all "$TEMP/aether-audit-after" --capture-filter builder-profile
# ... one filtered run per screen (builder, organization, dev, gaming, network,
# display-audio, skills, hub, calendar, terminal, timeline, weather, trash,
# tasky, shortcuts, groups, monitor, settings, files, store, spaces, connect,
# power, hardware, recovery)
```

Results: every filtered capture exited 0. The rendered sheets were reviewed:
Builder now shows its four cards (specification, builds, channels, deployment
queue) inside the window; rails on Dev, Gaming, Network, Display & Audio,
Organization, Skills, Hub, Tasky and Settings show the glass border/edge;
Timeline, Terminal, Monitor, Organization, Builder and Control Center toolbars
share the same tinted strip; Weather, Trash, Calendar, Skills, Builder and
Monitor cards show the glass edge and subtle top highlight; the Shortcuts and
Groups modals sit on thick glass with a soft shadow. No text clipping or new
overlap was seen at 1280×800. Existing redesign capture gate still passes.
