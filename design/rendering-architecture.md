# Aether Flow — rendering architecture

## Path

```
app::draw
  ├─ desktop: one cached backdrop texture per appearance (Light and Dark,
  │           both built on the first frame) drawn as a single quad
  ├─ panel / dock / launcher / control center / menus / dialogs / tooltips
  │     └─ materials::panel(painter, glass, rect, radius, material, active)
  │           ├─ GlassContext::style(): mode + appearance fade + fallback
  │           └─ paint(): fill → 1 px edge highlight → border
  └─ windows: opaque body → glass-clear title bar → per-screen content
```

Everything is drawn by the same egui paint list as the rest of the shell; there
is no separate glass renderer, no offscreen blur pass and no shader.

## Cost control

- **Two cached backdrops.** Light and Dark are both generated once at startup
  (480×300, box-blurred at build time) and uploaded once, so a theme switch is a
  texture swap. Frame pacing found the original single-cache version
  regenerating a backdrop mid-interaction; that was the largest frame spike
  (about 40–60 ms). With both cached, the unpaced maximum fell to 30–35 ms in
  600 frames, with one outlier per run.
- **No full-screen blur.** The shell never blurs the screen. A material's blur
  is a request to the compositor, capped by the render mode; the fallback never
  blurs.
- **No stacked translucency.** Window bodies are filled solid before chrome is
  painted, so glass is one layer over an opaque backdrop.
- **Static highlights.** A 1 px top edge carries the reflection token; there is
  no per-frame lighting or refraction. A wide sheen band was removed because
  without real refraction it read as a bevel.
- **Damage tracking.** The shell does not animate continuously. It repaints on
  input, on an active transition, or on the tooltip timer.
- **Bounded work.** A material picks its opacity/border/blur from the loaded
  table; `style()` allocates nothing per surface.

## State persistence

Appearance state lives in the per-user config file:

- Linux: `$XDG_CONFIG_HOME/aether/shell.toml` or `~/.config/aether/shell.toml`
- Windows: `%APPDATA%\aether\shell.toml`
- override: `--state PATH` or `AETHER_STATE_PATH`

```toml
schema = 1
glass = "instant"
reduce-transparency = true
high-contrast = true
```

The shell writes the file whenever the mode or either toggle changes
(`ShellCore::save_state`, called from the real commands), using a temporary file
and rename. On start it loads the file; precedence is CLI flag, then
`AETHER_GLASS_MODE` environment, then the saved file, then the hardware
recommendation. A missing file is a normal first run. A malformed file is
reported on stderr and ignored; the next change rewrites a valid one. The file
holds no secrets.

Proof is a two-process check, not an in-process reload:

```
aether-shell --state S --write-state --glass instant --reduce-transparency --high-contrast
aether-shell --state S --print-state      # separate process reads it back
```

The second process prints `state.glass instant`, `state.reduce_transparency
true`, `state.high_contrast true`. `tests/test_state_persistence.py` automates
this and also checks that a CLI override does not rewrite the saved choice.

## Frame pacing (measured)

`aether-shell --bench-frames N --report PATH` drives the real shell offscreen at
1280×800 through a repeated interaction sequence: pointer over the Dock, launcher
open/close, Control Center open/close, desktop menu, window refocus, night-light
toggle and a Light/Dark switch every 120 frames. It times each frame through
layout, tessellation, the GL draw and `glFinish`, in every mode, unpaced and
paced against 16.67 ms. Twenty warm-up frames are discarded.

Host: Windows 11 laptop, AMD Radeon 840M (hardware GL renderer), release build,
600 frames per mode per condition. Full tables in
`design/renders/perf/FRAME_PACING.md`; GPU counters in
`design/renders/perf/GPU.md`.

| Mode | Unpaced mean / p95 / max | Paced mean / p95 / max | Paced jank |
| --- | --- | --- | --- |
| Enhanced Glass | 1.98 / 3.01 / 30.11 ms | 17.03 / 16.67 / 34.99 ms | 14 / 600 |
| Balanced | 1.99 / 3.01 / 29.70 ms | 17.05 / 16.67 / 36.83 ms | 14 / 600 |
| Lightweight | 2.05 / 3.18 / 31.94 ms | 17.02 / 16.67 / 35.94 ms | 14 / 600 |
| Instant | 2.01 / 2.96 / 35.05 ms | 17.13 / 16.67 / 55.24 ms | 14 / 600 |

Jank is an interval above 16.67 ms unpaced and above 25 ms paced. Unpaced work
stays near 2 ms with one outlier; the paced mean sits about 0.4 ms above the
budget because the last 2 ms are spin-waited and Windows still preempts the
loop occasionally. The 14 paced janks are spread across the run and appear
identically in all four modes, including Instant, so they come from the host
scheduler and not from a material's cost.

Two limits matter: all four modes draw the same geometry here because backdrop
blur is inactive, so mode differences are opacity and reflection, not frame
time; and this is an offscreen framebuffer with `glFinish`, not a window
presentation with vsync or a compositor.

## GPU

GPU draw is real, not inferred: the harness queries `GL_RENDERER`,
`GL_VENDOR` and `GL_VERSION` from the context it renders with (AMD Radeon 840M,
ATI, GL 3.3 Core), and `scripts/measure-gpu.ps1` samples the Windows
`\GPU Engine(*)\Utilization Percentage` counters for the shell's own process
while the pacing harness runs. Across 27 samples over 56 s the shell's summed
engine utilisation averaged 6.35% and peaked at 21.53% (system-wide 8.28% mean,
22.24% max). "Summed engine" is not a share of one GPU; the report says so.

**Backdrop blur remains BLOCKED.** The missing capability is a compositor that
blurs a surface's backdrop for this shell: Windows and the swapchain this build
uses do not offer per-surface backdrop blur, and no COSMIC/Wayland session is
reachable. Requesting blur (`AETHER_COMPOSITOR_BLUR=1`) is therefore honoured as
a request, reported as `supported false active false`, and degraded to the
precomposed fallback. `--glass-status` prints the resolved branch per material:
with the request forced here it shows `blur_px=0` and fallback alphas; declaring
capability as well (a resolution-only check) shows the requested 18/22/24 px and
lower alphas, which proves the resolution branch but not the compositor output. It does not crash, and forcing it produced captures
within 0.006–0.015% of the normal fallback (59 and 158 differing pixels out of
1,024,000), so the fallback floors that keep text legible also hold on the
forced path.

## Desktop surfaces and motion

The Liquid Desktop keeps the same cached-surface rule as the material table:

- Six wallpaper textures (three variants x two appearances) are generated once
  in `materials::backdrop_variant` and swapped by texture id. No wallpaper is
  regenerated while a menu, window or dock animation runs.
- The dock is a single material panel plus vector glyphs. Hover enlargement is a
  per-slot scalar eased toward its target by at most 0.28 per frame and requests
  a repaint only while it is still moving. Nothing blurs per window.
- Window chrome uses the existing glass material; the content body is painted
  on the solid surface, so opening a window does not add a blurred layer over
  application content. Opening multiplies painter opacity by an animation value
  (instant under reduced motion); closing draws a 160 ms shrinking outline.
- Workspace changes fade and shift the window layer by 3% of screen width for a
  few frames. Tiling and snapping change rectangles only, so they cost no new
  surfaces.
- Floating panels (notifications, calendar, app switcher) paint one solid
  surface colour at 94-95% before the thick glass material. This keeps panel text
  readable over desktop labels while retaining the glass border and highlight.
- Every interactive surface above still goes through the shared focus registry,
  so Tab traversal and focus rings include the dock, shortcuts, notification
  controls, calendar cells, window controls and the switcher tiles.

Measured after this pass (same host, 600 frames): unpaced mean 2.08-3.27 ms
with 1-2 late frames per mode; paced mean ~17.2 ms, p95 16.7 ms. Idle RSS was
170.1 MB settled / 165.8 MB at the end of a 60 s window, private 233.8 MB, with
31.3 ms of CPU time over the window. These are host numbers, not guest numbers.

## Not measured here

QEMU/KVM guest RAM and CPU, guest frame pacing, and COSMIC/Wayland presentation
are NOT TESTED. This machine is Windows with no KVM-capable Linux host, WSL,
Docker or QEMU available. To complete those items elsewhere:

1. Install QEMU/KVM on a Linux host with `/dev/kvm` access.
2. Boot the AetherOS image with 4 vCPU, 4 GB RAM, VirtIO disk/net/display.
3. Settle 15 s, then sample guest RSS/PSS, `systemctl` service memory and CPU
   over 60 s with the desktop idle; keep the desktop shell as the only client.
4. Run the same `--bench-frames` sequence inside the guest under its Wayland
   session and record presentation timing with the compositor's frame callbacks.
5. Compare against the 550 MB / 3% targets and the 1 GB / 10% gates, and label
   the result in `MISSION_LOG.md` with the host, image and command used.

## Deliberate limits

- No real-time refraction, blur of moving content, or per-pixel lighting.
- No translucent text: labels always sit on the resolved fill.
- Backdrop is a generated texture, not a live blurred wallpaper; a live wallpaper
  pipeline belongs to the compositor milestone.
- The shell is a native Rust/egui test bed. COSMIC/Wayland integration, where
  compositor blur would actually be requested, remains BLOCKED.
