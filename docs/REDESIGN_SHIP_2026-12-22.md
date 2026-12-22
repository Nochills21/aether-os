# Redesign ship and handover — 22 December 2026

Project: `prj_c55ab207a010b559579b` (Convio Redesign, Stage 5 Ship).
Branch/worktree: `mission/aether-os-2026-12` in `.worktree-aether`.
Deliverable: the 22 December desktop redesign matching the owner's
`aether-reference-spec.md`, keeping every existing feature reachable.

## Release status

- **Not deployed to a host.** AetherOS is a native Rust/egui desktop shell
  built and shipped inside the repository/ISO, not a hosted web app. The owner
  asked for the work on this branch with working files untracked; no hosting
  account, domain, publish or production deploy was requested or performed.
  Convio's web deploy steps (Wrangler/Vercel/Netlify, domain/HTTPS, browser
  service smoke test) are therefore **not applicable** and were set aside.
- **Not committed or pushed.** All changes are uncommitted in `.worktree-aether`
  on `mission/aether-os-2026-12`; `GATES.md`, `.unlazy/` and other working
  files stay untracked/excluded from git.
- **Local build is ready.** `shell/target/release/aether-shell.exe` builds
  cleanly; 17 real offscreen renders are in
  `release/redesign-2026-12-22/after/` (15 gate files + 2 extra 1600×900
  reference review frames).

## Launch checklist (adapted to a native desktop app)

| Item | Status | Note / evidence |
|---|---|---|
| Production build passes with understood warnings | **Done** | `cargo build --release --quiet` exits 0. Warnings are pre-existing unused/dead-code warnings in untouched modules; no new error, no new dependency. |
| Env vars and secrets set on host; production keys differ; nothing secret in bundle | **N/A** | No hosted environment, server, database or client web bundle. No secret, key or env file was added or changed. |
| Database migrations and backup / point-in-time restore | **N/A** | No database in the shell; local state file format is unchanged. |
| Domain, HTTPS, www/apex redirect, HSTS | **N/A** | No web surface, not deployed. |
| Preview/staging `noindex` or protected | **N/A** | No preview deployment. |
| Unique page titles, meta description, canonical, `lang` | **N/A** | Native desktop app; window titles remain existing app names (`Files - …`, etc.). |
| Open Graph / Twitter tags + 1200×630 image | **N/A** | No web pages. |
| `robots.txt`, `sitemap.xml`, structured data | **N/A** | No web pages. |
| Favicon/app icons and useful 404 page | **N/A** | No website. Desktop/app icons are owned vector glyphs in `shell/src/icons.rs`; app icon coverage tests pass. |
| Commerce: live payments, webhooks, tax, refunds, returns pages | **N/A** | No store checkout or payments in this shell redesign. |
| Email: SPF, DKIM, DMARC, deliverability | **N/A** | No email sending added. |
| Privacy policy, terms, cookie consent, contact/imprint | **N/A** | No web surface or cookies added; existing app privacy/consent docs unchanged. |
| Error tracking and uptime alerts | **N/A** | No hosted service; local observability/health views unchanged. |
| Analytics respects consent | **N/A** | No analytics added. |
| README: run, deploy, secrets, rollback, accounts | **Done** | `README.md` has a new "Desktop redesign (22 December 2026)" section covering run, verification, deploy status, secrets, rollback and accounts. |
| Test and security reports linked, open items stated | **Done** | `docs/REDESIGN_TEST_PLAN_2026-12-22.md`, `docs/REDESIGN_TEST_REPORT_2026-12-22.md`, this file, `docs/REDESIGN_SYSTEM_2026-12-22.md`; test plan and report are linked from README. |
| User knows next steps: first week watch items and v2 ideas | **Done** | See "Handover notes" below. |

## Security review of the diff

Scope: UI, icons, geometry, capture jobs, tests and docs only. No new crate,
feature flag, network call, subprocess, file-system path, authentication change
or unsafe block was introduced.

- **Changed runtime code:** `shell/src/app.rs` (top bar, quick pill, desktop
  mark/caption/shortcuts, dock layout/tiles, window title bar, scroll style),
  `compositor.rs` (`auto_scale` density thresholds + logical-canvas floor),
  `desktop_settings.rs` (re-fit windows after scale/output change),
  `materials.rs` (cached wallpaper generator and shadow helper),
  `screens/launcher.rs` (580×470 panel, sidebar, 4×3 grid; outside-click target
  registered before panel controls), `screens/desktop_widgets.rs` (three
  reference cards + monitor disk history), `screens/monitor.rs` (disk history),
  `screens/control.rs`, `screens/accounts.rs` (anchors under 44 px bar),
  `widgets.rs` (icon re-exports), new `redesign.rs` and `icons.rs` (pure
  geometry/drawing and unit tests).
- **Authority and input:** no privilege boundary changed. Launcher tile and
  category clicks still go through the existing `Entry` / `DesktopCmd`
  commands; dock still uses existing `Cmd::Toggle`, `Cmd::WorkspaceNext`; top
  bar still uses `Cmd::Open(Network | DisplayAudio | Power)`,
  `Cmd::ToggleCalendar`, `Cmd::AccountToggleMenu`; quick pill still uses
  `Cmd::ToggleNightLight`, `Cmd::ToggleNotifications`, `Cmd::OpenControl`.
- **Accessibility action change:** dock workspace tile action changed from
  `workspace.next` to `open:workspace` to satisfy the existing dock item
  convention (named control with `open:` action). Name and tooltip remain
  "Next desktop".
- **Capture jobs:** `capture.rs` adds explicit offscreen jobs writing only to
  the directory passed via `--capture-all`; no host network or user data is
  read for the new frames. Launcher capture no longer opens Files behind the
  panel.
- **Performance / resource risk:** cached 640×400 wallpaper built once; flat
  fills for glass/tiles; 24-point sparklines; no runtime blur, no loops added;
  no new background thread. App tiles draw at most 10 rounded fills; launcher
  paints three visible rows. Bounded and suitable for low CPU/RAM targets.
- **Debug residue:** no debug prints, `dbg!` or new TODO/FIXME in the changed
  files. The existing TODO in `app.rs` file-operations code is untouched.
- **Secrets / sensitive data:** none added; screenshots show only sample/design
  paths, local time and no account credentials or tokens.

## Rollback

All work is uncommitted, so rollback is local and immediate:

1. Discard tracked edits on the branch:
   `git restore shell/src README.md docs/IMPLEMENTATION_ROADMAP.md docs/AETHER_DEV.md docs/AETHER_GAMING.md docs/AETHER_DISPLAY_AUDIO.md docs/HOST_INSPECTION.md`
2. Remove new untracked deliverables if a full rollback is wanted:
   `shell/src/redesign.rs`, `shell/src/icons.rs`,
   `docs/REDESIGN_*_2026-12-22.md`, `release/redesign-2026-12-22/`.
3. Or reset the branch to the pre-redesign base commit `ef3c941` (only if no
   other work on the branch must be kept).

No production data, account, session or system setting was changed, so there
is no data rollback step. Rebuilding `cargo build --release` after restore
returns the previous shell binary.

## Handover notes

**What is ready**

- Desktop, top bar (44 px), quick pill (132×44), launcher (580×470, 140 px
  sidebar, 4×3 grid), three right cards (clock, calendar, system monitor with
  three sparklines), left icons (Home, Trash, Apps), centered glowing A with
  no ring, floating pill dock (launcher tile, divider, workspace tile), caption.
- Owned 24-grid glyph set and squircle jewel tiles with unique emblems;
  third-party `.desktop` icons still load when present.
- Density + logical-canvas scaling (1280×800 floor, 150% only when it fits);
  open windows re-fit on scale/output change.
- Every earlier feature remains reachable: brand opens account/session menu;
  Wi-Fi/volume/battery/date-time open their existing windows; notifications,
  night light and Control Center are in the quick pill; palette is Ctrl+K;
  workspaces are on Ctrl+1–4, shortcuts and the dock workspace tile; lock stays
  on its shortcut, user menu and Control Center power tile; launcher search
  still covers shell apps, installed apps and Settings sections.

**Verification snapshot (see test report for full evidence)**

- Shell suite: 786 passed, 0 failed, 1 ignored across 25 binaries.
- Synthetic-input journeys: 537 passed, 0 failed (519 existing + 18 new
  redesign controls).
- Scaling: 8 tests; layout geometry: passed; icon coverage: 2 passed.
- Lint: 208 checks, 0 warnings; token and design-render Python checks OK;
  documented counts PASS (46 claims over 16 files).
- Captures gate: 15 expected files with exact pixel dimensions; 2 extra
  1600×900 review frames. Visual review at 1024×768, 1366×768, 1600×900,
  1280×800@1/1.25/1.5/2 and 1920×1080@1/1.25; 11 defects found and fixed.

**Still open before release**

1. Commit and push on `mission/aether-os-2026-12` when the owner approves
   (not done here; working files remain untracked).
2. Boot this branch on the Linux target (QEMU/KVM smoke + physical hardware)
   and re-measure idle CPU/RAM with the real compositor; only host offscreen
   captures and synthetic input were run in this pass.
3. Confirm light-mode appearance visually on target if light mode matters for
   release; dark mode is the owner reference and is what the capture matrix
   reviews.
4. Older Batch 7 launch-open items (fresh ISO rebuild, Secure Boot/MOK
   enrolment on physical hardware, installed-system PAM flow) are unchanged
   by this redesign and remain as recorded in `docs/LAUNCH_CHECKLIST.md`.

**First-week watch items**

- Launcher click targets and dock hover previews on real touchpads.
- Calendar/clock readability over brighter wallpapers in light mode.
- Window title-bar spacing and Control Center anchoring after a live
  scale/mode change.
- Idle memory/CPU on the 4 GB profile after the cached wallpaper rebuild.

**Planned next (v2 candidates)**

- Optional per-user launcher category ordering and recents in the new grid.
- Save/restore window geometry across dock/scale changes more richly.
- Argon2id migration for local profile passwords (carried security residual).

## Committed work and ISO rebuild — 22 December 2026

Commits on `mission/aether-os-2026-12` (pushed to `origin`):

- `e3ed85e` — owner-reference desktop redesign, icons, materials, scaling,
  capture jobs, interaction checks, documents and reviewed screenshots.
- `4ca0259` — shared glass-chrome pass for every app shell and toolbar,
  Builder layout fix, extra capture jobs and the chrome audit document.
- This document update is the final docs-only commit after the ISO build; it
  does not change image inputs.

**ISO rebuilt from this branch.** Clean clone of the branch at `4ca0259` in
`/srv/aether-2026-12-22/src` on WSL Debian 13.5 trixie with rustc 1.89.0 and
cargo 1.89.0, using the same command as Batch 7:

```bash
RUSTUP_TOOLCHAIN=1.89.0 WORK_DIR=/srv/aether-2026-12-22/work \
  LIVE_WORK=/srv/aether-2026-12-22/live \
  bash scripts/build-iso.sh --no-cosmic --clean
```

| Item | Result |
|---|---|
| Build exit code | **0** |
| ISO path | `dist/aetheros-0.0.1-amd64.iso` (WSL: `/srv/aether-2026-12-22/src/dist/aetheros-0.0.1-amd64.iso`) |
| ISO byte size | **1,804,861,440 bytes** |
| ISO SHA-256 | `d4f5eee056fd4bad589a77618785aa3966a82f6ffa8c2393f235c18aca171356` |
| Sidecar | `dist/aetheros-0.0.1-amd64.iso.sha256`; `sha256sum -c` reports `OK` |
| `check-iso.sh` exit code | **0** — 60 PASS, 0 FAIL, `check-iso: all checks passed` |
| Clean-clone test gate | 31 passed, 0 failed, 1 skipped (5 AI real-runtime checks skipped) |
| Documented counts check | PASS (unchanged claims, 16 files) |
| Boot asset checks | 236 passed, 0 failed |
| Design lint | PASS, 0 warnings |
| Shell SHA-256 in image | `d3a959bc656bd22122fe9cb570c7619c83800625193994d963c9b151bc1581a1` |
| Connect SHA-256 in image | `6c55d0e5a847fd2361d9475550ba35475c0d2b21401cd3ad7878409ffb860027` (unchanged) |
| Signing | Unsigned baseline (`--no-cosmic`, no sign step); no COSMIC layer |

Raw `build.log` and `check-iso.log` sit beside the ISO in the gitignored
`dist/` folder and are not committed. The ISO and logs are build artifacts and
stay out of git.

**Not verified for this ISO:** no QEMU/KVM, UEFI/BIOS or physical boot was run;
the live desktop, first-boot lifecycle, installed-system wizard/PAM, Calamares
GUI/LUKS, Secure Boot/MOK signing, real COSMIC session and physical hardware
remain open. Idle CPU/RAM on the Linux target was not re-measured. The build
fetched 1085 MB from Debian mirrors in 28 min 52 s (slow mirror); that is build
network time, not runtime performance.
