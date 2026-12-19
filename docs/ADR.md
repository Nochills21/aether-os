# Architecture Decision Records

Each record states the decision, the alternatives weighed, the cost we accepted
and the evidence we used. Versions and dates were checked on 5 December 2026.

---

## ADR-0001 — Base distribution: Debian 13 "trixie" (13.8)

**Decision.** Build on Debian 13.8 amd64.

**Why.** We need a maintained kernel, a five-year support window, a buildable
ISO toolchain that is documented upstream, and a package base that does not
force a desktop stack on us.

**Evidence.** Debian 13.0 released 9 August 2025; 13.8 on 21 November 2026.
Full support to 9 August 2028, LTS to 30 June 2030 (debian.org/releases).
Trixie ships Linux 6.12 LTS, glibc 2.41, systemd 257, PipeWire 1.4.2,
WirePlumber 0.5.x, live-build 1:20250505+deb13u1, mkosi 25.3-7.

**Alternatives.**

| Option | Why not chosen |
|---|---|
| Arch | Rolling kernel and no fixed support window; an OS release needs reproducible, testable package state. |
| Fedora 44 | Better atomic story (bootc) and COSMIC packages exist, but the ISO/derivative chain is heavier and less documented than live-build, and we would inherit a nine-month release cadence. Kept as the runner-up. |
| Ubuntu 24.04 LTS | Snap-first packaging and a mandate-free but strongly opinionated stack; extra unneeded services on a 550 MB budget. |
| openSUSE MicroOS | Strong atomic model, but a smaller desktop ecosystem and YaST-shaped assumptions we would fight. |
| Build from scratch (LFS) | No maintenance path for a real product. |

**Cost.** Debian stable lags upstream desktops, and the desktop we want (COSMIC)
is not packaged (see ADR-0005), so we build it ourselves.

---

## ADR-0002 — Kernel: Debian's 6.12 LTS, no custom kernel

**Decision.** Ship `linux-image-amd64` from Debian 6.12 LTS and take Debian's
security updates. No out-of-tree patches, no custom config.

**Why.** A maintained kernel is a requirement, and a derivative that patches its
own kernel inherits the CVE response burden. Debian's kernel carries the LTS
backports plus Debian's own stable fixes.

**Cost.** New hardware support arrives months late. Users needing it can install
a backported kernel; we do not ship one by default. Secure Boot requires
signing (ADR-0010).

---

## ADR-0003 — Update model: APT for packages, systemd-sysupdate A/B for the OS

**Status (18 Dec 2026, Batch B8): PLANNED, not implemented.** The shipped
0.0.1 installer creates one ext4 root partition (optional LUKS2); it does not
create A/B partitions, dm-verity or a second kernel slot, and no A/B rollback
exists yet. Package updates use APT today. Recovery today is AetherOS Rescue
plus restic backups (`docs/INSTALL.md` section 4, `docs/AETHER_RECOVERY.md`).
The text below records the intended design.

**Decision.** Two layers.

1. Packages: APT from Debian and a signed AetherOS repository.
2. The OS image itself: `systemd-sysupdate` with A/B root partitions, a matching
   kernel and an optional dm-verity partition, described by `sysupdate.d`
   transfer files. The inactive slot is written and verified, then activated at
   the next boot; the previous slot stays bootable.

**Why.** `systemd-sysupdate` is in the base system (systemd 257), needs no extra
daemon, and does whole-resource A/B switching with signature verification. It is
the same model ChromeOS and Android use, without adopting an image-based distro
and losing APT.

**Alternatives.** rpm-ostree/OSTree: excellent, but Debian has no first-class
OSTree host support and we would be maintaining a fork of a model that lives in
the RPM world. Btrfs snapshots alone (snapper + grub-btrfs): fast local rollback
but not an atomic *image* swap, and snapshots are explicitly not backups.

**Cost.** Two copies of the OS on disk (plus zstd-compressed update payloads).
The installer must create the second slot up front. Rollback is firmware/boot
menu level, so the boot menu must be readable and tested (M2).

---

## ADR-0004 — Filesystem: btrfs subvolumes inside LUKS2

**Status (18 Dec 2026, Batch B8): PLANNED, not the 0.0.1 installer default.**
The shipped installer formats ext4 root with `/home` inside root, with
unencrypted ESP plus `/boot`; LUKS2 (argon2id) for root is optional, not
required, and no btrfs subvolumes, snapper snapshots or ZRAM swap are created
by the installer. See ADR-0017 and `docs/INSTALL.md`. The text below records
the intended design.

**Decision.** LUKS2 (argon2id) over GPT; btrfs with separate subvolumes for
`@` (root), `@home`, `@var`, `@snapshots`. ZRAM provides swap.

**Why.** snapshots for rollback, compression (`zstd:3`) for a small SSD image,
subvolumes so a rollback never touches `/home`, and LUKS2 as the default rather
than an option. LUKS2 is the current default in cryptsetup and supports argon2id
and detached headers.

**Cost.** btrfs needs periodic maintenance (`balance`, scrub) and snapshots eat
space if retention is sloppy. We ship a retention policy (hourly 10, daily 7,
weekly 4) and a `btrfs scrub` timer. ZRAM swap cannot hold hibernation images,
so hibernation is not offered.

---

## ADR-0005 — Desktop: COSMIC 1.12 built from pinned source

**Decision.** Ship COSMIC (cosmic-comp, cosmic-session, cosmic-panel,
cosmic-launcher, cosmic-notifications, cosmic-settings, cosmic-files,
cosmic-store, cosmic-term, cosmic-system-monitor) at tag `epoch-1.12.0`, built
in the build chroot from source.

**Why.** Release 1 asks for a Wayland desktop with floating windows, snapping,
basic tiling, a panel/dock, launcher, workspaces, notifications, a control
centre, a lock screen, a file manager, settings and a system monitor. COSMIC
provides all of those natively, is Wayland-only, is written in Rust on
Smithay/iced, and is the lightest complete desktop in that feature class.

**The awkward fact.** COSMIC is **not in Debian trixie and not in sid**. We
checked the archive directly: `cosmic-session` and `cosmic-comp` return no
results for trixie or sid, while `plasma-desktop` and `gnome-shell` resolve. So
Debian packages cannot supply it, and we must build it.

**Alternatives.**

| Option | Why not chosen |
|---|---|
| KDE Plasma 6.3 (in trixie) | Most complete portals and apps, but 6.3 is past upstream support (KDE ships ~4-month cycles; 6.6 is the LTS), and Plasma idles far above the 550 MB target. |
| GNOME 48 (in trixie) | No tiling, the heaviest idle footprint of the three, and a shell that resists a distinct design system. |
| COSMIC from Fedora repos | Would mean changing base to Fedora — a bigger change than one build step, and it gives up ADR-0001's support window. |
| niri / Hyprland + waybar + fuzzel | Genuinely light, but it is a compositor plus glued-on parts, not a desktop: no control centre, no notification daemon, no settings app, no lock screen integration. We would be writing the shell, which the brief rightly discourages. |
| Write our own compositor | Explicitly out of scope. |

**Cost.** A Rust build step in the chroot: `cargo` + `just` + `mold`, and
`cosmic-applets` needs roughly 8 GB RAM to link (documented in ArchWiki's COSMIC
page). Build machine must have that. COSMIC's portal backend also has real gaps
(ADR-0008).

**Risk register.** If COSMIC 1.12 fails to build or fails qualification (M3),
the fallback is Plasma 6.3 from trixie with the same design tokens; the token
file and app layer are desktop-agnostic by design, so the swap costs the shell
integration, not the design system.

---

## ADR-0006 — Languages and toolkit: Rust + iced/libcosmic, no Electron

**Decision.** Rust for the shell integration, the AI daemon and any new app;
Python 3 for tooling, benchmarks and tests; POSIX shell for build glue. UI in
iced via libcosmic, with GTK 4 (libadwaita) and Qt 6 supported through generated
themes for third-party apps.

**Why.** Rust's memory safety is the reason a new desktop stack in 2026 is
defensible; libcosmic is already the toolkit of the chosen desktop, so new apps
share widgets, theme and accessibility with the shell. No Electron or Chromium
shells means one web engine (the optional browser) instead of six.

**Cost.** Smaller talent pool than GTK/C; libcosmic's API moves fast, so we pin
the tag. GTK apps still appear (portals, some utilities) and must be themed.

---

## ADR-0007 — Apps: ship COSMIC's, add a thin Aether layer

**Decision.** Release 1 ships COSMIC's Files, Settings, System Monitor, Store,
Terminal and Image Viewer as the system apps, plus `aether-*` packages that add
branding, defaults, the AI panel and integration glue. We do not rewrite a file
manager or a system monitor to satisfy a wording requirement.

**Why.** The brief requires that the file explorer performs real operations and
search, that settings change real services and that the monitor reports real
metrics. COSMIC's apps do all three against real backends (udisks2, GVfs,
NetworkManager, PipeWire, /proc and cgroup v2). Rewriting them would add risk and
memory for no user-visible gain.

**Cost.** We inherit their bugs and their release cadence. Anything they lack
(e.g. a search syntax we want) becomes an upstream patch we carry, which is
recorded in `docs/PATCHES.md` once we carry one.

---

## ADR-0008 — Sandboxing: Flatpak + bubblewrap + portals; AppArmor, not SELinux

**Decision.** Flatpak for third-party apps, bubblewrap underneath, xdg-desktop-
portal with the COSMIC backend plus the GTK backend as fallback, and AppArmor as
the mandatory-access-control layer. AppArmor is Debian's default LSM; SELinux
would mean replacing Debian's policy set.

**Why.** Flatpak is the widest-supported desktop sandbox with a working store
(Flathub) and per-app filesystem permissions. Portals are how a sandboxed app
reaches files, the screen and the clipboard without a blanket mount. AppArmor
profiles cover the system daemons that Flatpak does not; those policies belong to
the Debian base. The only policy this repository adds is
`ai/packaging/apparmor/usr.bin.aether-ai`, which is written but not loaded or
tested here.

**Known gap, stated plainly.** `xdg-desktop-portal-cosmic` implements Access,
FileChooser, ScreenCast, Screenshot and Settings. It does **not** implement
Clipboard or RemoteDesktop (confirmed in the portal's own interface list and in
upstream issue #3830, August 2026). Consequences:

- A Flatpak app that needs clipboard sync through the portal fails. Mitigation:
  route `org.freedesktop.impl.portal.FileChooser` to the GTK backend and let
  sandboxed apps use the compositor's data device where possible; document the
  limitation in the release notes rather than pretending it works.
- Screen control for AI V2 (ADR-0011, M9) cannot use RemoteDesktop. It must use
  a compositor-side API plus explicit user grant, or wait for the portal. This
  is a Release 2 blocker, tracked in MISSION_LOG.

**Cost.** Two portal backends configured, one of them partial.

---

## ADR-0009 — Firewall: nftables, default-deny inbound

**Decision.** A single `aether-firewall.nft` ruleset loaded at boot: policy drop
on input and forward, accept on established/related, accept loopback, allow
DHCP client, mDNS and the discovery ports a desktop actually needs, drop the
rest. No inbound ports open by default, including SSH.

**Why.** nftables is the current netfilter frontend and is in the base system;
ufw/firewalld would add a daemon to translate into the same rules. A desktop
needs almost no inbound traffic, so deny-by-default costs nothing and removes a
whole class of exposure.

**Cost.** Users who want SSH or game hosting must open a port deliberately; the
Settings app provides the toggle and logs it.

---

## ADR-0010 — Secure Boot: Debian shim + MOK, honestly scoped

**Decision.** Ship `shim-signed` (Microsoft-signed) chaining to a
Debian/AetherOS-signed GRUB or systemd-boot, and support MOK enrolment for our
own kernel signing key. Do not claim out-of-the-box Secure Boot on arbitrary
firmware.

**Why.** The firmware trusts the Microsoft UEFI CA. Only a shim signed by that CA
boots with Secure Boot enforcing on a stock machine, and obtaining that signature
is an application to Microsoft that a project at this stage cannot complete.
Debian 13 already supports shim + `systemd-boot-efi-amd64-signed`. For our own
kernel and modules, `mokutil --import` plus a one-time password at the MokManager
screen works and is the documented Debian/Ubuntu path.

**Consequence.** A user who installs AetherOS with Secure Boot on will be asked
to enrol a key at first boot, or to disable enforcement. The installer states
this in plain language. We do not ship a "Secure Boot supported" badge that
implies a Microsoft-signed AetherOS bootloader.

**Cost.** One interactive step at install; DKMS-style third-party modules need
re-signing.

**Status (19 December 2026).** PARTIAL. The live ISO vendor chain
(Microsoft-signed shim -> Debian-signed GRUB and kernel) is verified, and
`scripts/sign-iso.sh` adds an AetherOS MOK signature to the signed copy while
preserving the Debian signatures. `scripts/sign-release.sh` adds a detached
Ed25519 release signature. The unsigned baseline stays unsigned. No
Microsoft-signed AetherOS shim exists; production key custody, MOK enrolment on
physical firmware and installed-system Secure Boot are NOT TESTED. Evidence:
`docs/SECURE_BOOT_SIGNING.md`, `release/secure-boot-2026-12-19/REPORT.md`.

---

## ADR-0011 — AI runtime: llama.cpp, on-demand, memory-capped

**Decision.** Aether AI V1 is specified to run `llama.cpp` (MIT) behind a Rust
daemon (`aether-ai`), socket-activated, with the model unloaded after 5 minutes
idle and a cgroup v2 memory cap. The current tree has a Python CLI, no daemon. Default model: Qwen2.5-1.5B-Instruct Q4_K_M (~1.0 GB on
disk, ~1.2 GB RSS while loaded). 3B is an opt-in download, not shipped.

**Why.** Fully offline is a requirement, so the runtime must be local and
CPU-capable. llama.cpp is MIT, is packaged widely, and runs GGUF quantisations on
CPU with no Python in the hot path. A 1.5B model keeps the AI cost out of the
idle budget: the daemon is not resident until invoked.

**Numbers, so the budget is not fiction.** Qwen2.5-3B Q4_K_M is 2.1 GB and needs
roughly 2.3 GB resident; that cannot coexist with a 550 MB idle target on 4 GB.
A 1.5B Q4 is ~1.0 GB on disk. Either way the AI is *on demand*, so its memory is
reported separately in the benchmark, never folded into idle usage.

**Cost.** Answer quality below a 7B; needs a clear "what this model can't do"
note in the UI. Quantised weights are ~1 GB on the ISO.

---

## ADR-0012 — Voice (Release 2): whisper.cpp + Piper, licence noted

**Decision.** `whisper.cpp` (MIT) for speech-to-text and Piper for
text-to-speech, both local.

**Licence caveat.** Piper's maintained repository (`OHF-Voice/piper1-gpl`) is
**GPL-3.0-or-later**, changed from the archived MIT original. Running it as a
separate process over a pipe keeps AetherOS's own code MIT/Apache, but shipping
the binary means shipping GPL-3.0 code, which is compatible with our
GPL-3.0-or-later apps and must be reflected in the ISO's licence inventory.
Kokoro-82M (Apache-2.0) is the fallback if the copyleft is unacceptable.

**Cost.** ~220 MB resident for whisper base q5_1 plus ~180 MB for a Piper voice
while listening; voice is off by default and never continuous.

---

## ADR-0013 — Browser (Release 2): Zen, optional, Flathub-first

**Decision.** Zen Browser 1.25b (Firefox 161 base, MPL-2.0) is the optional
browser, installed as a Flatpak from Flathub rather than baked into the ISO.
Not installed by default.

**Why.** Verified current state, 29 November 2026: Zen 1.25b tracks Firefox
161.0 with Mozilla security advisories, is MPL-2.0, and ships its own settings
window. Building Zen from source means a full Firefox build (Rust + C++ + clang,
hours, tens of GB) that we cannot maintain for a derivative. Flatpak gives us
sandboxing and upstream updates without owning that build.

**Cost.** Depends on Flathub availability and on the portal gaps in ADR-0008
(download picker works via FileChooser; clipboard integration is limited).
"Zen-Lite" in the brief is therefore scoped as a curated Zen profile (extensions
off, telemetry off, strict tracking protection) plus a first-run policy, not a
fork of Firefox. Building a browser engine from scratch is not something this
project will claim.

---

## ADR-0014 — Theme pipeline: one TOML, generated per toolkit

**Decision.** `design/theme.toml` generates `aether.css` (GTK4), `aether.qss`
(Qt6) and `aether.ron` (iced) at build time, and the runtime regenerates them on
change.

**Why.** Three toolkits, one truth. The linter gates the source, not the outputs,
so a bad palette cannot ship in any of the three.

**Cost.** A small generator to maintain; generators must be re-run when tokens
are added.

**Status (5 December 2026).** The generator exists: `scripts/generate-theme.py`
over `scripts/lib/theme_generator.py`, tested by
`tests/test_theme_generator.py` inside `bash tests/run-all.sh`. It writes one
palette per run (`--mode dark|light`), so a theme switch is a regeneration, not
a live update.

Two parts of the decision are still **NOT IMPLEMENTED**: no build step calls the
generator (the ISO ships whatever is generated by hand), and no process watches
`theme.toml` or signals the shell. No runtime loads `aether.css`, `aether.qss`
or `aether.ron` yet.

---

## ADR-0015 — No telemetry, no ads, no crash uploads by default

**Decision.** No network calls that are not user-initiated. Crash reporting is
local-only (`systemd-coredump` retention) and uploading a report requires an
explicit, per-report action with a preview of what is sent.

**Why.** The brief forbids undisclosed telemetry and uploads without consent.
The cheapest way to guarantee that is to ship no telemetry client at all, so
there is nothing to disclose.

**Cost.** We lose aggregate crash data and must rely on user reports.

---

## ADR-0016 — Native shell in Rust + egui/glow, captures rendered offscreen

**Decision.** The first-party shell is a real native binary in `shell/`
(Rust, eframe/egui 0.29 on the glow backend). It is built and run on this
Windows host to prove the interaction layer before the Debian/COSMIC image
exists. Screenshot evidence is produced by the binary itself: it renders the
same widgets into an offscreen framebuffer and reads the pixels back, at
1280x800, 1920x1080 and 2x, so the evidence does not depend on this laptop's
1280x800 display.

**Why not iced.** iced was the first choice (it matches COSMIC's stack).
Its button and list widgets expose hover and pressed but no focus state, so a
Tab-only 2 px focus ring, keyboard order and Enter/Space activation would need
a parallel widget layer written and maintained by us. egui provides focus,
keyboard navigation, IME, DPI scaling and tooltips as first-class state, which
is exactly the interaction surface this milestone has to verify. The tradeoff
is a second toolkit in the prototype; the token model and screen specs stay
toolkit-agnostic, and ADR-0005 still governs the shipped COSMIC image.

**Why offscreen.** The host screen is 1280x800. A 1920x1080 window or a 2x
capture cannot be taken from the desktop, and scaling a 1280x800 grab would
fake detail. Rendering the real UI into an FBO at the target size proves
layout and rasterisation at those sizes, but it is **not** an operating-system
screenshot: window decorations, cursor, compositor effects and a real HiDPI
monitor are absent. Every image is labelled accordingly.

**Cost.** The shell's window manager is custom (drag, resize, maximize, z
order, focus) because there is no compositor on the host; it is a test bed, not
a replacement for COSMIC's Wayland compositor. Linux behaviour (Wayland,
portals, GPU drivers, frame timing) remains unverified until the ISO boots.
## ADR-0017 — Installer: Calamares 3.3.14 front-end plus text-mode `aether-installer`

**Status:** accepted for Batch B8; graphical Calamares flow configured but NOT
verified interactively in QEMU; the text installer is the verified path.

**Decision.** Ship two installer front-ends on the live image with one layout
and one account policy. The GPT layout is a 1 MiB BIOS boot partition, a
512 MiB FAT32 ESP, a 1 GiB ext4 `/boot` and an ext4 (optionally LUKS2) root
with `/home` inside; the BIOS boot partition lets best-effort BIOS GRUB embed
`core.img` on GPT and is unused by UEFI:

1. Calamares from Debian 13 trixie (`calamares` 3.3.14-1, plus QML modules),
   configured under `/etc/calamares/` with AetherOS branding, welcome, locale,
   keyboard, partition, users, summary, mount, unpackfs, fstab, bootloader,
   packages and shellprocess finish modules. The desktop entry
   `Install AetherOS` starts it through `aether-installer-launcher`.
2. A first-party fixed-argv text installer `/usr/bin/aether-installer` (bash)
   used interactively and for scripted QEMU verification. It reuses the same
   erase-disk layout, user rules, bootloader setup, rescue entry and LUKS2
   option.

**Why Calamares.** Debian 13 trixie ships Calamares 3.3.14-1 and
`calamares-settings-debian` 13.0.13-1 (checked with `apt-cache policy` in the
B7 squashfs chroot on 18 Dec 2026). Calamares gives a maintained graphical
partition page with an erase-disk confirmation and a manual partitioning mode.
We do **not** install `calamares-settings-debian` because its `/etc/calamares`
conffiles would conflict with the AetherOS configuration.

**Why the text installer as well.** Calamares has no non-interactive
answer-file mode (upstream issue; confirmed in the 3.3 series documentation).
Headless QEMU verification therefore needs a scripted path. Writing a small
fixed-argv installer also lets us test the full erase-disk, user, fstab,
initramfs, GRUB, rescue and LUKS2 chain without GUI automation, and it is the
fallback if Calamares cannot start on a machine (missing GPU/QML support).

**LUKS2 rule.** Calamares offers LUKS2 (`luksGeneration: luks2`, Argon2id) on
the partition page. Debian's GRUB can fail to unlock a LUKS2/Argon2id root
that contains `/boot` (GRUB lacks Argon2id support), so the tested encrypted
path is the text installer's `--encrypt`, which keeps an unencrypted `/boot`
partition and unlocks root in initramfs. The Calamares encrypted-install flow
is TARGET-UNVERIFIED and documented with this limit.

**Rejected alternatives.** Debian Installer preseeding (no AetherOS branding or
rescue entry; live-build `--debian-installer` removed); Ubiquity (not in
trixie); a custom GTK/Qt GUI (too large for 0.0.1 and hard to test headless).

**Cost.** Two front-ends to keep aligned; the shellprocess post-script
(`/usr/lib/aether/calamares-post.sh`) and `aether-installer` share the greetd
configuration and rescue GRUB entry, and the Calamares GUI must be checked by
hand on real hardware or with a display until automated.
