# Zen-Lite

**Current shipping status (23 December 2026): Zen-Lite is not yet a complete
browser.** It is an Aether-owned browser-management UI and profile/policy
prototype. The current ISO package list installs Firefox ESR; the shell detects
and launches an external Gecko browser process. It does not bundle a Zen-derived
engine, embed Gecko, or synchronize its Aether tab model with the engine's real
tabs, navigation, downloads or lifecycle. Aether's bookmarks, history and
downloads are separate local records, not Gecko's live browser stores.

The native window is available as `--screen browser`, or **Aether Browser** in the
launcher. Zen-Lite remains the planned name for the future lightweight engine
build. `--test-browser` tests the Aether-side state and policy logic; it does
not prove that a real website loads or that Gecko's engine state is integrated.
The sections below describe the intended Zen-derived product and its design
constraints, not a claim that the complete product ships today.

---

## 1. Upstream decision

Inspected 2026-12-08 from the upstream source, documentation and packaging.

| Item | Finding |
| --- | --- |
| Project | [`zen-browser/desktop`](https://github.com/zen-browser/desktop), "Welcome to a calmer internet" |
| Licence | MPL-2.0 (`LICENSE` in the repository root) |
| Base | Firefox / Gecko. `surfer.json` pins `product: firefox`, `version: 161.0.1`, Zen `1.25.1b` |
| Layout | `src/zen/` (Zen features: workspaces, compact mode, glance, tabs, common), `src/browser/` patches, `prefs/*.yaml`, `engine/` (patched Firefox tree after `npm run init`), `surfer.json` brand config |
| Build | `npm run init` then `npm run build`; `npm run build:ui` rebuilds only the JavaScript UI after the first full build |
| Requirements | ~30 GB free disk, Git, Python 3, Node.js 21+, sccache, Rust and Cargo; MozillaBuild plus 7-Zip and a C++ toolchain on Windows |
| Branding | Logo and icon set are CC BY-NC-SA 4.0, separate from the MPL-2.0 code |
| Packaging | AUR `zen-browser` builds from the upstream release snapshot; Flathub `app.zen_browser.zen` |

**Upstream decision: Zen is the intended engine base, but it is not yet
built or bundled in the current AetherOS image.** Zen is a maintained, MPL-2.0
Gecko fork with vertical tabs and compact mode already solved, and
`surfer.json` has a first-class `brands` and `generateBranding` path for a
downstream build. The current package list instead installs Firefox ESR as an
external fallback. A real Zen-Lite release still requires a pinned Zen source
revision, a reproducible engine build, a packaged runtime, and integration
between Aether's UI/session model and the engine's actual browser state.
Three limits shape the intended downstream build:

1. **The name and icons are not ours.** The code is MPL-2.0 and may be modified
   and redistributed, but Zen's marks and CC BY-NC-SA artwork are not shipped.
   The derived build is called *Zen-Lite* and carries Aether Flow's mark.
2. **MPL-2.0 is file-level copyleft.** Modified Zen/Firefox source files stay
   under MPL-2.0 and their source must be made available; Aether's own files
   are unaffected.
3. **A Gecko build is not lightweight to produce.** It is the image's build,
   not this window's. Aether never downloads or replaces the engine at runtime,
   and it never claims a fallback engine it does not have.

No fallback Gecko alternative was needed. If Zen's upstream ever stops
tracking Firefox, the same Aether layer works against Firefox ESR without
changes, because everything it writes is a standard Gecko preference or
profile file.

### What is Aether's, and what is Gecko's

| Concern | Owner |
| --- | --- |
| Page rendering, JavaScript, TLS, certificate checks | Gecko |
| Content sandbox, process isolation, site isolation | Gecko (read-only in Aether) |
| Video decode, WebRender compositing | Gecko, tuned by Aether preferences |
| Extensions, including uBlock Origin | Gecko / addons.mozilla.org |
| Tabs, session, sleeping policy, crash restore | Aether |
| Bookmarks, history, downloads view | Aether profile store |
| HTTPS-only, tracking protection, cookie isolation, permission defaults | Aether writes Gecko preferences |
| AI grants, local payload preview and automation policy | Aether, local only |

---

## 2. Interface

One window, six places, 1160 × 700 by default.

- **Rail.** Browse, Library, Performance, Privacy, Aether AI, Engine. Icon-only
  with a hover label; the private state is shown at the foot.
- **Browse.**
  - Optional vertical tab sidebar (default) or a traditional top tab strip;
    the strip has a layout toggle back to the sidebar.
  - Each row carries a state dot (private, sleeping, audio), the host, the state
    and a close control. In the sidebar, right-click opens the tab context menu:
    sleep/wake, pin/unpin, bookmark, close.
  - Compact address bar: security glyph, one field, bookmark star, privacy
    shield and a Library shortcut. A bare host becomes `https://`; two words
    become a DuckDuckGo search; `localhost` and loopback stay `http://`.
  - Start page: engine state, bookmark tiles and recent visits.
  - A loaded tab shows its address, security state, idle time, memory and any
    frame evidence the page reported — with an explicit statement that the page
    body, cookies, logins and form values are not read by Aether.
- **Library.** Bookmarks, history and downloads with one filter field. History
  and bookmarks can be removed one at a time or cleared; downloads show size,
  state and a plain-language risk label for archives, executables, scripts and
  disk images.
- **Performance, Privacy and Aether AI.** Groups of switches and steppers with
  a one-line reason for each, never a bare toggle.
- **Engine.** Detected binary, version, profile, sandbox level, uBlock Origin,
  session, GPU and VAAPI, followed by the upstream decision and what was and was
  not verified on this host.
- **Approval card.** Writing preferences, clearing the HTTP cache, opening the
  profile or downloads folder, and handing an address to Gecko all show the
  exact action first. Navigation typed into the address bar is the user's own
  action and is not gated; system and file actions are.

Theme: every colour, radius, font and spacing value comes from
`design/theme.toml` through `Theme`. Nothing in the browser screen is a literal
colour.

---

## 3. Performance

All of these are real Gecko preferences, written in a delimited block in the
profile's `user.js`:

| Behaviour | Preference | Default here |
| --- | --- | --- |
| Unload tabs under memory pressure | `browser.tabs.unloadOnLowMemory` | `true` (Gecko defaults it off on Linux) |
| Idle threshold for the tab unloader | `browser.tabs.min_inactive_duration_before_unload` | 30 min (1 800 000 ms), 5–240 min |
| Low-memory response | `browser.lowMemoryResponseMask` | `3` (unload + memory-pressure notice) |
| Content processes | `dom.ipc.processCount` | 4, 1–8 |
| Background timer clamp | `dom.min_background_timeout_value` | 1000 ms (4 ms when off) |
| Hardware video decode | `media.hardware-video-decoding.enabled`, `media.ffmpeg.vaapi.enabled` | on |
| GPU compositing | `gfx.webrender.all` | on |
| Disk cache | `browser.cache.disk.capacity` (KB) | 512 MB, 128 MB–4 GB |

Aether's own unloader runs on the window tick and is deliberately conservative:

- the active tab, pinned tabs and audible tabs are never touched; under
  pressure only tabs that still hold memory are unloaded;
- a sleeping tab keeps its title, URL and position — only its memory is given
  back; nothing is ever closed;
- under memory pressure (`browser memory ≥ memory limit`) the unloader takes up
  to three longest-idle tabs first, matching the engine's own low-memory
  response;
- every tab action is reversible, and waking a tab is one click.

None of this trades compatibility for a number. There is no timer acceleration,
no disabled feature and no site forced into a degraded path. Frame times are
shown only when a page reported them (`worst_frame_ms`); there is no benchmark
in this window, and no synthetic FPS.

### Startup state

The saved session is the largest optional state in the shell: tabs, history and
bookmarks are one JSON file, up to `MAX_HISTORY` on the record path but any
length on disk. Turning the module off used to free nothing, because the binary
is one file and every engine was built at startup anyway.

The session now loads only when the Browser module is on:

- at boot, `load_extras` reads `session.json` only if `app.browser` is on;
- turning the module on in the Hub reads it at that moment;
- the first frame that needs the window reads it, as a fallback;
- with the module off, `Browser::deferred` holds no tabs, no history and no
  bookmarks, and `save()` refuses to write, so an empty browser cannot erase a
  real session.

`--memory-demo` now prints which case it is in, so a memory figure can be read
with it: `browser session: 12 tab(s), 6000 history entry(ies), 400 bookmark(s)
read from ...` or `browser session: not read (the Browser module is off)`.

#### Measured on this host (Windows, release build, six runs each)

Session: 1,003,093 bytes, 12 tabs, 6,000 history entries, 400 bookmarks.
MiB of working set, this process only, median of six runs:

| Point | Module on | Module off | Difference |
| --- | --- | --- | --- |
| Cold start | 176.9 | 174.8 | +2.1 MiB |
| Idle after closing the windows | 194.3 | 192.1 | +2.2 MiB |

Idle runs did not overlap: on 194.1–194.6, off 191.8–192.4. One further off run
reported 156.8 MiB; the platform trimmed the process's working set between runs,
so that single reading is not in the median. With no saved session the
difference is not measurable (191.0 against 190.5 in the earlier four-run
comparison), which is the right result: the cost is the state, not the feature.
The figure is about 2.2 MiB resident for 6,000 history entries and 400 bookmarks
in; none of it when the module is off. Private bytes stayed nearly flat, so
this is not a claim about private memory.

The toggle path is tested, not assumed. The interaction suite starts the shell
with `off|app.browser` in `modules.txt` and a seeded session, then:

- after the window is up, the browser has read the file 0 times and holds no
  history, and a `save()` leaves the file byte-for-byte unchanged;
- a real pointer click on the Hub row `mod-app.browser` turns the module on and
  the session is read exactly once: 5 tabs, 120 history entries and 3 bookmarks
  become visible, and `state_reads()` stays at 1;
- enabling the module again while it is already loaded does not read again;
- a second click turns it off, the loaded state stays consistent, and a save
  writes the real session rather than an empty one.

The suite fails if the save guard is removed: the same run then reports 4 failed
assertions, including "an off module never overwrites the saved session".

Limits: one host, one release build, `--memory-demo` working set only. The
number scales with the session file, and this file is larger than the 400-entry
cap the record path enforces. Do not read 2.2 MiB as the cost of the Browser
feature, only as the cost of this saved state.

### Measurement

`sample_memory()` reads `sysinfo` and sums only Gecko's processes — the browser
binary, web-content, isolated-web-content, socket and GPU processes — separately
from `aether-shell`. The Performance page shows browser MB, desktop MB, sleeping
tabs and process count. The sample runs every ten seconds and only while the
window is open.

Limits: on this Windows host there are no Gecko processes to measure, so the
displayed demo sample is fixture data and the live path reports
`not measured` rather than zero. CPU is summed per process and is not a
normalised percentage of the machine.

---

## 4. Security and privacy

| Control | Preference | Note |
| --- | --- | --- |
| HTTPS-only | `dom.security.https_only_mode` | upgrades or refuses plain HTTP; Gecko keeps the per-site exception flow |
| Tracking protection | `browser.contentblocking.category`, `privacy.trackingprotection.*` | Off / Standard / Strict; Strict also blocks fingerprinters and cryptominers |
| Total cookie protection | `network.cookie.cookieBehavior` = `5` | one jar per site; `4` (reject known trackers) when isolation is off |
| Safe Browsing | `browser.safebrowsing.malware.enabled`, `.phishing.enabled` | a **network** lookup against Google's list, stated as such in the UI |
| Download warnings | `browser.download.always_ask_before_handling_new_types` | plus Aether's own risk label per file type |
| Private by default | `browser.privatebrowsing.autostart` | optional |
| Clear on exit | `privacy.sanitize.sanitizeOnShutdown`, `privacy.clearOnShutdown.*` | cookies, cache and sessions only |
| Permissions | `permissions.default.camera`, `.microphone`, `.desktop-notification`, `.geo` | Allow (1), Ask (0), Block (2). Clipboard has no default preference in Gecko, so Aether offers no switch for it |
| Sandbox | read from `security.sandbox.content.level` | **reported, never changed**. Gecko's sandbox is not weakened by Aether |
| uBlock Origin | detected in the profile's `extensions/` | MV2 extension on Gecko; Aether never disables it, its lists or sideloads extensions |

What Aether does **not** do:

- it never reads or stores cookies, saved logins, session tokens, autofill data
  or form values;
- it never injects scripts into pages, changes certificates or bypasses a
  certificate error;
- it does not claim a download is safe or scan one — it labels the file type and
  keeps executables from being opened for you;
- it does not weaken the sandbox, disable Safe Browsing silently, or present a
  closed padlock as proof of a valid certificate.

---

## 5. Aether AI

- **No inference runs in this window.** There is no model call and no network
  request. Browser internet access does not authorise a cloud model, and none is
  configured.
- **Payload preview, not a summary.** `Preview payload` shows the exact text a
  local assistant run would receive: the tab title and URL, for a site and a
  toggle that both allow it. `ai_context` cannot return page content, cookies or
  form values, and the note says plainly that nothing has been sent.
- **Private tabs are refused** before a payload is built, and for automation.
- **Per-site grants** (`AiPolicy::sites`) carry summaries and automation
  separately; revoking is one click and immediate.
- **Automation is policy only in this build.** The grant and its audit trail are
  stored, but Aether performs no navigation, scrolling, clicking or typing in a
  page. A future automation path would have to take every action through an
  approval and still may not type a password or read a token.
- **Audit.** Every payload request, allowed or refused, is recorded with origin,
  action and time, and the last three decisions are shown on the page.
- `page_context` is a stored grant for Aether's separate assistant surface; this
  window reads no page context and explains only its own settings.

If no local model runtime is found (`aether-model`, `llama-server` or `ollama`),
the page reports that instead of pretending a summary is available.

---

## 6. Files and commands

| Path | Role |
| --- | --- |
| `shell/src/browser.rs` | engine: tabs, sleeping, session, prefs, permissions, AI policy, measurements, approval |
| `shell/src/browser/support.rs` | scripted runner, demo state, 112-check self-test |
| `shell/src/screens/browser.rs` | the six-place window |
| `shell/tests/test_browser.rs` | 18 integration tests |
| `shell/src/app.rs` | `WindowId::Browser`, window geometry, lazy poll/tick/draw |
| `design/renders/live/browser-*.png` | 21 captures at 1280×800 and 1920×1080 |

```
cargo run -- --screen browser        # open the window
cargo run -- --test-browser          # 112-check self-test, exit code 0/1
cargo test --test test_browser       # integration tests
```

State lives in `$XDG_CONFIG_HOME/aether/zen-lite/session.json` (override:
`AETHER_ZEN_LITE_CONFIG`). Preferences are merged into
`<profile>/user.js` between `// BEGIN Aether Zen-Lite` and
`// END Aether Zen-Lite`; every line outside the block is preserved, and the
block is rewritten rather than appended on each apply. The profile is discovered
under `~/.zen`, `~/.mozilla/firefox` and the Zen Flatpak paths.

---

## 7. Testing

Covered by the self-test and the integration tests:

- address parsing (bare host, path, scheme, localhost, `about:`, search, empty),
  percent-encoding, host and display-URL handling;
- security classification for HTTPS, HTTP, loopback and internal pages;
- download risk for `.deb`, AppImage, `.sh`, archives, disk images and ordinary
  files;
- preference generation (all keys and values), clamping, permission mapping;
- `user.js` merge: preserves the user's lines and comments, is idempotent,
  preserves trailing content, and parses `pref`/`user_pref`;
- tab sleeping: active, pinned, audible and already-sleeping tabs are spared;
  nothing is closed; a second pass is a no-op; manual sleep and wake;
- memory-pressure relief takes idle tabs only, and only above the limit;
- AI: ungranted and private tabs are refused, the payload is title and URL only
  and labelled as unsent, audit entries record refusals, revocation is immediate,
  and automation stays a stored grant with no page action;
- launch plans are exact argv with no shell, and a missing binary is reported;
- session round trip, unclean-shutdown detection, crash restore count;
- closing the last tab never leaves an empty window;
- history and bookmark filtering/removal;
- writing preferences touches only the managed block; clearing the cache removes
  only `cache2` and leaves cookies and other profile files.

**Not tested here, and not claimed:** loading real websites, video playback,
DRM, a real content sandbox, extension behaviour, actual tab unloading inside
Gecko, and Gecko crash recovery. There is no Linux Gecko build on this Windows
host, so those remain unverified; the captures use fixture state and say so in
the Engine page.

Visual checks: 21 captures rendered through the compiled binary at 1280×800 and
1920×1080 — Browse (sidebar and top tabs), start page, private tab, Library
(bookmarks and downloads), Performance, Privacy, Aether AI, Engine, approval,
and a machine with no engine. The screenshots are outputs of the same paint path
as the live window.

---

## 8. Known limits

- No engine is embedded in the Aether shell: pages are Gecko's window. The Aether
  window is the chrome, the session and the policy surface.
- `user.js` is read by Gecko at startup, so a change takes effect at the next
  browser start; the UI says so instead of implying an instant restart.
- Bookmarks, history and downloads in this window are Aether's own store, not
  Gecko's `places.sqlite`. There is no claim to merge them, and no silent import.
- Frame times are per page and only when reported; there is no input-latency
  measurement.
- No model inference and no page automation are implemented in this window; the
  AI page stores grants and shows the exact payload instead.
- The Aether session store is not encrypted and holds no secrets: URLs and
  titles only.
- Gecko's own default for `browser.tabs.unloadOnLowMemory` is `false` on Linux;
  Aether turns it on, and the unload still follows Gecko's media/WebRTC checks.
