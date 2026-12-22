# Redesign test plan — 22 December 2026

Project: `prj_c55ab207a010b559579b` (Convio Redesign, Stage 4 Test thoroughly).
Scope: the 22 December 2026 desktop redesign on `mission/aether-os-2026-12`
(`docs/REDESIGN_SYSTEM_2026-12-22.md`).

## How this native app is tested

AetherOS is a native Rust/egui desktop, not a web page. Browser-only tools
named by the generic Convio testing brief (Playwright on Chromium/Firefox/
WebKit, axe-core, Lighthouse/Core Web Vitals, linkinator, sloplint, hosted
preview browser service) are set aside as not applicable. Their purpose is
covered by the project's real native checks:

| Web check | Native equivalent here |
|---|---|
| End-to-end journeys | `aether-shell --test-interactions` drives the real compiled shell through synthetic pointer/keyboard events on an offscreen egui context (Linux and Windows use the same harness). |
| Unit/integration | `cargo test --tests` — lib + bin + integration suites. |
| Visual comparison | `aether-shell --capture-all` renders the real widgets through the real paint path into PNGs at exact sizes/scales, compared against `release/redesign-2026-12-22/audit/` before frames and the owner reference spec. |
| Accessibility | Token contrast lint (`scripts/lint-design.sh`), focus/role/action accessibility tree assertions (`a11y_tree`, `missions` interaction scenarios), keyboard-only interactions, 44 px comfort hit sizes where controls allow. |
| Responsive | 1024×768, 1280×800, 1366×768, 1600×900 and 1920×1080 layouts; 100%, 125%, 150%, 200% pixel densities; 360–768 px phone layout does not apply to a desktop shell (minimum supported logical canvas is 1280×800). |
| Performance | Cached textures only (640×400 wallpaper built once), flat-fill glass, no per-frame blur/texture work, 24-point sparklines, static hit targets; host gate stays under the existing shell timing budget. Target-compositor CPU/RAM is not measured in this pass (see report). |
| Links/content | No web links or CMS; visible copy is checked by tests and reviewed in captures. |

## User journeys and checks

All journeys run at 1280×800, 1920×1080 and 1280×800@1.5 for shortcuts, dock,
Alt+Tab, snapping and desktop menus; click-driven redesign journeys run at
1280×800. Correct means the real window/state opens and closes as specified,
with no clipped or overlapping text.

| # | Journey | Happy path | Edge cases | Evidence |
|---|---|---|---|---|
| J1 | Open desktop, read time/widgets | Clock, calendar, monitor cards render live data; today is highlighted; sparklines use history | 1024×768 narrow cards; 1280×720; 150%/200% density | Capture matrix; `redesign` widget tests; text-overlap scenes at 1280×720, 1920×1080, 1440×900@2 |
| J2 | Use the top bar | Brand opens account menu; Wi-Fi opens Network; volume opens Display & Audio; battery opens Power; date/time toggles Calendar | No battery shows muted icon with tooltip; Escape closes menu/calendar; repeated brand click closes | `redesign@1280x800` 7 checks; `shortcuts` Escape checks; captures |
| J3 | Use the bottom-right pill | Moon toggles night light; bell opens notifications (badge when unread); chevron opens Control Center | Escape closes notifications/Control Center; pill sits above taskbar and left of right dock | `redesign@1280x800` 6 checks; `quick_cluster_rect` unit tests; captures |
| J4 | Launch an app from the launcher | Dock Apps tile opens launcher; category filters; clicking tile opens app and closes launcher; Power row opens power menu | Empty search message; keyboard arrows/Enter; Esc/outside click; long labels ellipsized; 4×3 grid clear of dock | `redesign@1280x800` 6 checks; launcher unit tests; `launcher_empty`/`launcher-*-1600x900` captures; text-overlap |
| J5 | Use the dock | Click pinned app; right-click cycles position; style switches to taskbar and compact; running dot; hover preview explains missing picture and restores minimized app; workspace tile cycles desktop | Floating 14 px margins on all edges; compact 50 px, expanded 62 px; taskbar spans width | `dock` scenarios ×3 sizes; `redesign@1280x800` workspace check; dock captures |
| J6 | Move windows | Open Files/Settings/Monitor; Alt+Tab; tiling; snapping; close | Windows re-fit after scale/output change; 44 px title bar clear of content; no overlap at 1024×768 | `shortcuts`, `alt_tab`, `snapping` ×3 sizes; Files/Settings captures at 1/1.25/1.5; `fit_all_windows` tests |
| J7 | Scale safely | 1920×1080@161 dpi → 125%; 1920×1200@161 dpi → 150% (1280×800 logical); 1366×768 high density → 100%; 2560×1440 → 175%; 2560×1600@2 → 1280×800; 4K caps at 200% | Unknown density/mode → 100%; logical floor 1280×800 respected | `cargo test --lib auto_scale` (8 tests); layout tests; captures at 1.25/1.5/2 |
| J8 | Accessibility and keyboard | Tab moves named focus; every dock item is a named control with `open:` action; overlays close with Escape; reduced motion respected | Focus rings visible; contrast AA; larger-target pad | `a11y_tree`, `missions`, `shortcuts`, `welcome_input`; `bash scripts/lint-design.sh` |
| J9 | Existing apps and maintenance flows | Files, Settings pages, Tasky, Trash, Weather, Hub, audio, displays, updates, browser lazy load, SDK/extensions/console flows keep working | Failure cases already covered by each scenario (empty search, blocked guest checks, no fake data) | `cargo test --tests`; interaction scenarios; doc/token checks |

## Commands to re-run

```bash
cd shell
cargo test --tests --quiet                       # full shell suite (lib + bin + integration)
cargo test --lib auto_scale                      # scaling policy
cargo test --lib layout_fit                      # redesign geometry bounds
cargo test --bin aether-shell app_icon_          # unique emblem coverage
cd ..
bash scripts/lint-design.sh                      # tokens, contrast, radii, scale
python tests/test_shell_tokens.py
python tests/test_design_renders.py
python tests/check_counts.py                     # full suite + interactions + docs counts
shell/target/release/aether-shell.exe --test-interactions
node .unlazy/verify.mjs design
node .unlazy/verify.mjs captures
```

## Out of scope / not applicable

- Real browsers, phone widths (360 px), touch devices, links, SEO, Lighthouse
  and Core Web Vitals: native desktop app with no web frontend.
- Target-compositor live performance (idle CPU/RAM on Linux with a real
  compositor) was not measured in this pass; the previous performance baseline
  stands and the redesign adds no per-frame texture or loop work.
