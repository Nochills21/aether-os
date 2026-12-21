# AetherOS unified implementation roadmap and requirements tracker

This is the single plan of record for turning the 23 product specifications in
this repository into one operating system. It maps every requested capability to
a release, a milestone, its dependencies, the modules that carry it, the test
that demonstrates it, and its actual state.

The tracker is evidence-based: a row may only say **PASS** when a command in this
repository was run here and its result is recorded. Everything else is marked
**LIMITED**, **BLOCKED** or **NOT STARTED**. `scripts/check-roadmap.py` verifies
that every specification, module and test this document cites still exists.

Last reconciled: 18 December 2026, against the working tree on branch
`mission/aether-os-2026-12` after Batch B8. Batch B2 recorded the Linux build
and QEMU tests; Batch B3 added the root `Aether_OS_Master_Build_Blueprint.md`,
its test and a documentation truth pass; Batch B4 added
`docs/LINUX_INTEGRATION.md`, the integration map, real health readers, the
Focus schedule and `tests/test_linux_integration.py`; Batch B5 wired the Store
to real APT; Batch B6 added the AetherOS Rescue script, systemd unit, boot
entries, `tests/test_rescue.py` and a QEMU rescue boot; Batch B7 added the
native `aether-connect` crate (`services/aether-connect`), its unit and
loopback tests, build/ISO/CI wiring and the Connect threat-model section;
Batch B8 added the text installer `aether-installer`, the Calamares 3.3.14
configuration, live persistence, optional LUKS2 root encryption, the installed
GRUB rescue entry, `docs/INSTALL.md`, `tests/test_install.py` and the QEMU
install/persistence/LUKS2 driver `scripts/qa-install.sh` /
`scripts/qa_install_driver.py`.

The Secure Boot signing follow-up (19 December 2026) added the signing plan
[docs/SECURE_BOOT_SIGNING.md](docs/SECURE_BOOT_SIGNING.md), key generation,
additive ISO signing, Ed25519 release signing, chain verification and a QEMU
OVMF Secure Boot driver. The unsigned baseline stays unsigned; the signed copy
passed the checks and QEMU OVMF Secure Boot; physical Secure Boot, MOK
enrolment and installed-system Secure Boot remain NOT TESTED. Evidence:
[release/secure-boot-2026-12-19/REPORT.md](release/secure-boot-2026-12-19/REPORT.md).

## Status vocabulary

| Code | Meaning |
| --- | --- |
| **PASS** | Implemented and demonstrated by a command run on this host; the exact command is in the evidence register. |
| **LIMITED** | Implemented and tested against scripted or Windows backends, but the target Linux behaviour, physical hardware or real service has not been exercised. |
| **BLOCKED** | Cannot be completed without something this host lacks (a running Linux test environment, a second device, a signing host or installer media). |
| **NOT STARTED** | Specified, deliberately deferred. |

The baseline host limitation is recorded in `docs/HOST_INSPECTION.md`: Windows
11, no WSL, no Docker, no QEMU, no ISO toolchain, no Linux desktop session.
Batch B2 ran on an active WSL Debian 13.5 trixie host with QEMU 10.0.13/KVM:
a clean-clone build and a post-fix rebuild produced live ISOs whose logs are in
`release/b2-2026-12-17/`. The final ISO (`8b9d117b…`) booted to the Aether
desktop under `cage` with UEFI and BIOS, completed the Welcome wizard, passed
the lock-screen wrong-password/new-password test, and exercised the `nomodeset`
failure path to a usable VT2 with one session start. That is a virtual-machine
result, not a physical-hardware result. The operating-system layer is
**PARTIAL** only where that evidence covers it; physical boot, installer, LUKS2,
Secure Boot, COSMIC session, Linux AI daemon, AppArmor, shutdown/reboot and
hardware devices remain unverified. The native shell, engines, AI control plane
and management console are **PASS/LIMITED** on Windows.

## The 23 specifications

The repository holds 20 subsystem specifications, plus the design, browser and
threat specifications, which together are the 23 product specifications this
roadmap executes. Four further documents are engineering constraints, not
product specs, and are listed separately.

| ID | Specification | Product area | Primary modules | Release |
| --- | --- | --- | --- | --- |
| S01 | `docs/AETHER_AI_SPEC.md` | Aether AI product and tools | `ai/aether_ai`, `shell/src/skills.rs`, `shell/src/screens/assistant.rs` | R1 |
| S02 | `docs/AETHER_AI_ARCHITECTURE.md` | AI process, socket, daemon | `ai/aether_ai/{runtime,inference,local_server}.py`, `ai/packaging` | R1 |
| S03 | `docs/AETHER_AI_MODELS.md` | Model manifest and pinning | `ai/aether_ai/{model,index}.py` | R1 |
| S04 | `docs/AETHER_AI_PERFORMANCE.md` | Memory and latency budget | `ai/scripts/measure-control-plane.py` | R1 |
| S05 | `docs/AETHER_AI_PRIVACY.md` | Local history, memory, exclusions | `ai/aether_ai/{memory,store,policy}.py` | R1 |
| S06 | `docs/AETHER_AI_SECURITY.md` | Capability Broker, grants, audit | `ai/aether_ai/{broker,policy,audit,netguard}.py`, `shell/src/skills.rs` | R1 |
| S07 | `docs/AETHER_AI_SKILLS.md` | Skills, workflows, automation | `shell/src/skills`, `ai/aether_ai/{agent,planner}.py` | R2 |
| S08 | `docs/AETHER_AI_TESTS.md` | AI test evidence | `ai/tests` | R1 |
| S09 | `docs/AETHER_CONNECT.md` | Device linking and transfer | `shell/src/connect`, `shell/src/screens/connect.rs`, `services/aether-connect` | R2 |
| S10 | `docs/AETHER_DEV.md` | Developer ecosystem | `shell/src/dev`, `shell/src/screens/dev.rs` | R2 |
| S11 | `docs/AETHER_DISPLAY_AUDIO.md` | Displays and audio | `shell/src/display_audio`, `shell/src/screens/display_audio.rs` | R1 |
| S12 | `docs/AETHER_GAMING.md` | Gaming runtime | `shell/src/gaming`, `shell/src/screens/gaming.rs` | R2 |
| S13 | `docs/AETHER_HARDWARE.md` | Hardware dashboard | `shell/src/hardware`, `shell/src/screens/hardware.rs` | R1 |
| S14 | `docs/AETHER_NETWORK.md` | Network center | `shell/src/network`, `shell/src/screens/network.rs` | R1 |
| S15 | `docs/AETHER_ORGANIZATION.md` | Organization Mode console | `shell/src/organization`, `shell/src/screens/organization.rs` | R1 |
| S16 | `docs/AETHER_ORGANIZATION_BUILDER.md` | Image builder and deployment | `shell/src/builder`, `shell/src/screens/builder.rs` | R1 |
| S17 | `docs/AETHER_POWER.md` | Power and battery | `shell/src/power`, `shell/src/screens/power.rs` | R1 |
| S18 | `docs/AETHER_RECOVERY.md` | Updates, snapshots, recovery | `shell/src/recovery`, `shell/src/screens/recovery.rs` | R1 |
| S19 | `docs/AETHER_SECURITY.md` | Shell security surface | `shell/src/security.rs`, `shell/src/security_support.rs` | R1 |
| S20 | `docs/AETHER_STORE.md` | Application store | `shell/src/store`, `shell/src/screens/store.rs` | R1 |
| S21 | `docs/ZEN_LITE.md` | Zen-Lite browser | `shell/src/browser`, `shell/src/screens/browser.rs` | R2 |
| S22 | `docs/DESIGN_DIRECTION.md` | Aether Flow identity, 14 screen specs | `design/theme.toml`, `design/tokens-spec.md`, `shell/src/{tokens,fonts,widgets,materials}.rs` | R1 |
| S23 | `docs/THREAT_MODEL.md` | Assets, adversaries, mitigations | `ARCHITECTURE.md`, `docs/ADR.md`, module policies | R1 |

Engineering constraints (not counted in the 23): `ARCHITECTURE.md` (boot chain,
disk layout, services, Release 1 map), `docs/ADR.md` (17 accepted decisions),
`docs/HOST_INSPECTION.md` (host capability evidence),
`docs/RUNBOOK_BUILD_HOST.md` (how M1 becomes possible).

## Two releases

The two-release strategy is preserved. Release 1 is a personal, installable
AetherOS Core with the management edition; Release 2 adds the advanced and
optional ecosystem. Anything a Release 2 spec already ships here is marked as an
early implementation, not as Release 1 scope.

| Release | Milestones | Exit criterion |
| --- | --- | --- |
| **R1 — AetherOS Core** | M0–M7 | A reproducible ISO boots, installs, reaches the desktop, runs Aether AI locally, and passes the Release 1 acceptance suite on the reference hardware. |
| **R2 — AetherOS Advanced** | M8–M12 | Voice, screen control, user skills, optional browser/gaming/dev/connect ecosystems, remote management transport, and organization image production are complete and qualified. |

### Milestones

| Milestone | Scope | Hard dependencies | State |
| --- | --- | --- | --- |
| M0 — Foundations | Host inspection, ADRs, design tokens, Aether Flow materials, theme pipeline, lint gate, native shell harness | — | **PASS** (208 lint checks; 760 shell tests; design proofs generated) |
| M1 — Bootable base | Debian 13 + live-build, btrfs-in-LUKS2, Secure Boot chain, greetd | A Debian build host (see runbook) | **PARTIAL** — B2 17 Dec 2026 QEMU/KVM: clean-clone ISO `3718379b…` and post-fix ISO `8b9d117b…` built (`--no-cosmic`), final ISO boots to desktop under UEFI and BIOS, session/wizard/lock screen and `nomodeset` failure path exercised; B8 18 Dec 2026 QEMU/KVM on the repacked ISO `c6376d7f…`: text installer GPT/ESP/ext4 and LUKS2 layouts, installed disk boots to greetd/agreety desktop under OVMF (best-effort BIOS too), live persistence, rescue entry and live desktop; Secure Boot signing follow-up (19 Dec 2026): vendor chain verified, AetherOS MOK + Ed25519 release signatures added to a signed copy, QEMU OVMF Secure Boot passed on unsigned baseline and signed copy; btrfs layout, COSMIC, physical Secure Boot/MOK enrolment and physical boot not done |
| M2 — Security and recovery layer | AppArmor/bubblewrap/portals, sysupdate A/B, snapper, recovery hooks | M1 | **BLOCKED** |
| M3 — Desktop | COSMIC session plus the native Aether screen layer (panel, dock, launcher, lock, workspaces, notifications, Control Center) | M1, M0 | Native layer **PASS**; Aether shell under cage **PASS in QEMU** (17 Dec 2026 B2: UEFI/BIOS desktop + wizard, lock screen); COSMIC session **BLOCKED** (not built) |
| M4 — Core applications | Files, Settings, Monitor, Store, Recovery, Hardware, Power, Network, Display & Audio, Assistant | M3 | **PASS/LIMITED** — engines and UI verified here; real Linux service calls untested |
| M5 — Aether AI V1 | Control plane, on-device inference, Broker, tools, privacy dashboard, reminders | M4, S01–S06 | **PASS on Windows; Linux daemon BLOCKED** |
| M6 — Management edition | Organization Mode console and Organization Builder, shared catalogs, policy trust, deployment model | M4, M5 | Console and builder **PASS/LIMITED**; policy signatures verify with a pinned Ed25519 key; transport, signing and ISO production **BLOCKED** |
| M7 — Release 1 qualification | ISO build, install matrix, performance measurements, security review, signed artifact | M1–M6 | **BLOCKED** — B10 (19 Dec 2026) built a fresh ISO `c9ce2080…`, passed all five `scripts/qa-install.sh` stages on it and measured 4 GB and 8 GB QEMU/KVM profiles plus installed-disk login (QEMU only); B9 completed the security review (`SECURITY-REVIEW.md`, no open critical/high); B11 (19 Dec 2026) delivered the handoff report `release/b11-2026-12-19/FINAL_REPORT.md`, `TEST-PLAN.md` and `TEST-REPORT.md`, with final host gate 30 passed / 0 failed / 0 skipped, docs checks and a fresh QEMU/KVM UEFI live desktop smoke (no image change). Secure Boot signing follow-up (19 Dec 2026) produced a signed copy and passed QEMU OVMF Secure Boot (unsigned baseline preserved); physical matrix, physical Secure Boot/MOK enrolment, installed-system Secure Boot, window cycles, GUI launch and frame pacing remain open |
| M8 — Advanced AI | Voice, screen control, multi-step planning from a real model, user skills | M5 | **NOT STARTED** (planning partially implemented) |
| M9 — Optional ecosystems | Zen-Lite, Gaming, Dev, Connect hardening | M3, M4 | Native implementations **PASS/LIMITED**; B7 adds the `aether-connect` service with loopback pair/transfer tests, a repacked-ISO check and a QEMU guest probe; a fresh full live-build and a real second device remain **NOT TESTED**/**BLOCKED** |
| M10 — Managed fleet | Remote assistance, hosted/self-hosted transport, IdP sign-in, update delivery | M6, M7 | **NOT STARTED** (interfaces modelled) |
| M11 — Advanced update and image pipeline | Build host, signing host, reproducible ISO, PXE deployment service | M7, M10 | **BLOCKED** |
| M12 — Release 2 qualification | Full matrix, privacy audit, performance re-run | M8–M11 | **NOT STARTED** |

## Architecture reconciliation

These decisions resolve dependencies and conflicts between the 23 specs. They
supersede any older wording in a single spec; the specs themselves are preserved
unchanged.

1. **Base OS versus native shell.** ADR-0005/0006 choose Debian + COSMIC; ADR-0016
   makes the Rust/egui native shell the reference implementation and capture
   surface. The native shell is therefore a real application layer that draws the
   Aether experience and owns the engines; it is not a replacement for the
   compositor. A COSMIC session must embed or launch it before M3 can be called
   complete on Linux.
2. **One Aether AI, one Broker.** `ai/aether_ai/broker.py` owns capability checks;
   `shell/src/skills.rs` carries the same contract for shell-side skills, and
   Organization maps its restrictions onto those capabilities. No module may add
   a second permission system. The shell panel is an interface to the same AI,
   not a separate assistant.
3. **One management architecture.** Organization Mode owns identity, policy,
   devices and catalogs; the Image Builder links to the console's saved state and
   keeps only the projection it last read, refreshing it before every build. The
   projection remains for demo and offline image work, but policy and application
   identity come from the console, and an unreadable console fails closed. See gap
   G6 for the deployment-time residual.
4. **Policy trust is explicit.** A policy changes a device only with a signature
   marked verified by the management client. The console never verifies
   cryptography itself and says so; the signing host will, in R2.
5. **Offline means fail-closed.** A stale cache keeps security rules and defers
   other changes; an expired or revoked cache blocks managed access. No module
   may silently relax security when the server is unreachable.
6. **Personal data is out of scope for administrators.** Organization visibility
   stops at compliance, catalog apps, security events and audited actions.
   Personal files, passwords, private browsing and AI memory/conversations are
   excluded, including in BYOD workspaces and image specifications.
7. **Optional features stay optional.** Browser, Gaming, Dev, Connect, Spaces and
   the advanced Skills library are separate applications outside the minimal
   install. Core must boot and manage without them.
8. **One design system.** `design/theme.toml` is the only source of colour, type,
   spacing, radii and motion; `design/materials.toml` owns glass, borders and
   fallback. Every custom application is drawn from them, and the lint gate is
   part of the build, not advice.
9. **No simulation presented as function.** Where a service, transport, signer
   or ISO does not exist here, the UI and docs say so, the engine refuses the
   action, and the row below is **BLOCKED** or **LIMITED** rather than **PASS**.

## Requirements tracker

Rows are grouped by specification. "Depends" names the milestone or row that must
exist first. Acceptance evidence names the command or file that demonstrates the
row; for **LIMITED** rows it is the test that was actually run, and the untested
part is stated in the gap register.

### S01–S08 — Aether AI

| ID | Requirement | Milestone | Depends | Modules | Acceptance evidence | Status |
| --- | --- | --- | --- | --- | --- | --- |
| AI-01 | Local chat over on-device inference, streaming, cancellation | M5 | M0 | `ai/aether_ai/{inference,runtime,cli}.py` | `ai/tests/test_cli_chat.py`, real loopback run recorded in `ai/README.md` | **PASS** (Windows) / Linux socket **LIMITED** |
| AI-02 | Constrained single tool call, registry validation, grounded answer | M5 | AI-01, AI-03 | `ai/aether_ai/agent.py`, `grammar.py` | `ai/tests/test_cli_act.py`; `aether act` against the pinned model | **PASS** |
| AI-03 | Capability Broker: grants, protected paths, symlink escape, mount boundary | M5 | — | `ai/aether_ai/{broker,policy}.py` | `ai/tests/test_broker.py`, `test_exclusions.py` | **PASS** |
| AI-04 | Permitted file search, BM25 index, revocation-aware | M5 | AI-03 | `ai/aether_ai/index.py` | `ai/tests/test_index_model_audit.py` | **PASS** |
| AI-05 | Document Q&A with citations | M5 | AI-04 | `ai/aether_ai/{agent,cli}.py` | `ai/tests/test_cli_act.py` (cited chunk) | **PASS** |
| AI-06 | System information tool via platform adapters | M5 | AI-03 | `ai/aether_ai/tools.py` | `ai/tests/test_agent_unit.py`, `/proc` and `GlobalMemoryStatusEx` paths | **PASS** (Windows), Linux `/proc` **LIMITED** |
| AI-07 | Application launching with grant and dry-run default | M5 | AI-03 | `ai/aether_ai/tools.py` | `ai/tests/test_agent_unit.py` | **PASS** |
| AI-08 | Persistent reminders and time zones, due delivery | M5 | — | `ai/aether_ai/scheduler.py` | `ai/tests/test_agent_unit.py`; `aether tick` | **PASS**; unattended timer unit **LIMITED** |
| AI-09 | Append-only activity log with key/value redaction | M5 | — | `ai/aether_ai/audit.py` | `ai/tests/test_agent_unit.py` | **PASS** |
| AI-10 | Local history and inspectable, deletable memory | M5 | — | `ai/aether_ai/{store,memory}.py` | `ai/tests/test_cli_chat.py` | **PASS**; document extraction **LIMITED** |
| AI-11 | Privacy dashboard and exclusions for paths, apps, processes, windows, regions, domains | M5 | AI-03 | `ai/aether_ai/{policy,cli}.py` | `ai/tests/test_exclusions.py`; `aether privacy` | **PASS** |
| AI-12 | Control-plane memory under 50 MB, measured | M5 | AI-01 | `ai/scripts/measure-control-plane.py` | run: 26.7 MB working set, **PASS** | **PASS** |
| AI-13 | No shell/exec/file-write/network tools in the package | M5 | AI-03 | `ai/aether_ai/tools.py` | registry assertion in `ai/tests/test_agent_unit.py` | **PASS** |
| AI-14 | Multi-step tasks with approvals and duplicate protection | M8 | AI-02 | `ai/aether_ai/planner.py`, `ai/tests/test_agent_unit.py` | planner tests | **LIMITED** — planning from a real model not run |
| AI-15 | Screen control through the desktop portal | M8 | M3 | — | — | **BLOCKED** (COSMIC portal has no RemoteDesktop interface) |
| AI-16 | Offline voice input and output | M8 | M5 | — | — | **NOT STARTED** |
| AI-17 | User-defined skills and recurring workflows | M8 | AI-14, `shell/src/skills` | `shell/src/skills/automation.rs` | `shell/tests/test_skills.rs` (6), `--test-skills` | **LIMITED** |
| AI-18 | Shell panel presents answers, actions and permission requests distinctly; never fabricates a reply | M4 | AI-01 | `shell/src/screens/assistant.rs`, `shell/src/skills.rs` | `test_automation.rs`, captures `assistant-*.png` | **LIMITED** — panel is wired to the shared capability model, not yet to a live daemon |
| AI-19 | Organization restrictions enforced through the Broker | M6 | AI-03, S15 | `shell/src/organization.rs` (`capability_allowed`) | `test_organization.rs` AI capability tests | **PASS** |

### S09–S14 — Device and service centers

| ID | Requirement | Milestone | Depends | Modules | Acceptance evidence | Status |
| --- | --- | --- | --- | --- | --- | --- |
| CN-01 | Local-link discovery and code-matched pairing | M9 | M4 | `shell/src/connect.rs` | `--test-connect` (130 checks per MISSION_LOG) | **LIMITED** (no second device) |
| CN-02 | Eight per-device capabilities with restriction rules | M9 | CN-01 | `shell/src/connect.rs` | `--test-connect` | **PASS** (engine) |
| CN-03 | Streamed transfers with digest, pause/resume/cancel | M9 | CN-01 | `shell/src/connect.rs` | `--test-connect` | **LIMITED** (scripted transport) |
| CN-04 | Revocation and approval-gated AI plans | M9 | CN-02, AI-02 | `shell/src/connect.rs` | `--test-connect` | **PASS** (engine) |
| DV-01 | Project, toolchain, environment and terminal views | M9 | M4 | `shell/src/dev`, `screens/dev.rs` | `shell/tests/test_dev.rs` (16) | **PASS** |
| DV-02 | Real command runner with captured output | M9 | DV-01 | `shell/src/dev.rs` | `test_dev.rs` (scripted runner) | **LIMITED** (host is Windows) |
| DV-03 | AI diagnosis from a build error, approval-gated fixes | M9 | DV-02, AI-02 | `shell/src/dev.rs` | `test_dev.rs` | **LIMITED** |
| DA-01 | Display modes, scale, rotation, primary selection | M4 | M3 | `shell/src/display_audio.rs` | `shell/tests/test_display_audio.rs` (15) | **PASS** (engine) / **LIMITED** (real outputs) |
| DA-02 | Audio sinks, sources, volume, profiles | M4 | M3 | `shell/src/display_audio.rs` | `test_display_audio.rs` (15) | **PASS** (engine) |
| DA-03 | Missing service is reported, never guessed | M4 | DA-01 | `shell/src/display_audio.rs` | `test_display_audio.rs` | **PASS** |
| GM-01 | Game library, compatibility and launch plans | M9 | M4 | `shell/src/gaming.rs` | `shell/tests/test_gaming.rs` (15) | **PASS** (engine) |
| GM-02 | Proton/Wine toolchain detection and install plans | M9 | GM-01 | `shell/src/gaming.rs` | `test_gaming.rs` | **LIMITED** (no Linux toolchain here) |
| GM-03 | Performance overlay and frame metrics | M9 | GM-01 | `shell/src/gaming.rs` | `test_gaming.rs` | **LIMITED** (no GPU capture) |
| HW-01 | CPU, memory, storage, GPU, sensor dashboard from real sources | M4 | M3 | `shell/src/hardware.rs` | `--test-hardware` (80 checks) | **LIMITED** (Windows values; Linux sysfs unread) |
| HW-02 | Driver rules and diagnostics | M4 | HW-01 | `shell/src/hardware.rs` | `--test-hardware` | **PASS** (engine) |
| HW-03 | No invented readings; missing values shown as missing | M4 | HW-01 | `shell/src/hardware.rs` | `--test-hardware` | **PASS** |
| NW-01 | Wi-Fi scan, connect, saved networks, secrets never logged | M4 | M3 | `shell/src/network.rs` | `shell/tests/test_network.rs` (12) | **PASS** (engine) / **LIMITED** (no radio here) |
| NW-02 | VPN, proxy, DNS and kill-switch policy | M4 | NW-01 | `shell/src/network.rs` | `test_network.rs` | **LIMITED** |
| NW-03 | AI network diagnosis with broker gate | M4 | NW-01, AI-03 | `shell/src/network.rs` | `test_network.rs` | **PASS** (gate) / **LIMITED** (model) |

### S15–S16 — Organization Mode and Image Builder

| ID | Requirement | Milestone | Depends | Modules | Acceptance evidence | Status |
| --- | --- | --- | --- | --- | --- | --- |
| OR-01 | Personal, School and Enterprise modes with branded identity | M6 | M4 | `shell/src/organization.rs`, `screens/organization.rs` | `test_organization.rs` (24) | **PASS** |
| OR-02 | 17 permissions across 8 least-privilege roles | M6 | OR-01 | `shell/src/organization.rs` | `test_organization.rs::roles_are_least_privilege` | **PASS** |
| OR-03 | Temporary, shared and expired accounts | M6 | OR-01 | `shell/src/organization.rs` | `test_organization.rs`, `--test-organization` (111 checks) | **PASS** |
| OR-04 | Groups, classrooms, departments, sites | M6 | OR-01 | `shell/src/organization.rs` | `test_organization.rs` | **PASS** |
| OR-05 | Device inventory, compliance, ownership and BYOD workspace | M6 | OR-01 | `shell/src/organization.rs` | `test_organization.rs` | **PASS** (engine) / **LIMITED** (real telemetry) |
| OR-06 | Signed policy envelopes, revisions, expiry and revocation | M6 | OR-05 | `shell/src/organization.rs`, `shell/src/management.rs` | `test_organization.rs::policy_signatures_are_verified_with_ed25519`, `--test-organization` | **PASS** (Ed25519 with a pinned key; trust rules) / **BLOCKED** (server transport, key distribution, remote signing host) |
| OR-07 | Offline cache that fails closed | M6 | OR-06 | `shell/src/organization.rs` | `test_organization.rs::offline_cache_never_drops_security` | **PASS** |
| OR-08 | Enrollment codes: short-lived, single-use, mode-bound | M6 | OR-01 | `shell/src/organization.rs` | `test_organization.rs` | **PASS** |
| OR-09 | Lock, locate, revoke, remove data and wipe, with audit | M6 | OR-05 | `shell/src/organization.rs` | `test_organization.rs` | **PASS** (authorization and state) / **LIMITED** (no device transport) |
| OR-10 | Exam mode, authorized and visible | M6 | OR-01 | `shell/src/organization.rs` | `test_organization.rs` | **PASS** (engine) / **LIMITED** (device enforcement) |
| OR-11 | Application catalog, deployment records and update rings | M6 | OR-01 | `shell/src/organization.rs` | `test_organization.rs` | **PASS** (records) / **LIMITED** (no install) |
| OR-12 | Identity provider configuration validated, never claimed tested | M6 | OR-01 | `shell/src/organization.rs` | `test_organization.rs`, `--test-organization` | **LIMITED** (no sign-in) |
| OR-13 | Scope: never expose personal files, passwords, browsing or AI memory | M6 | OR-05 | `shell/src/organization.rs` | `test_organization.rs` BYOD tests; console bounds card | **PASS** (contract and UI) / **LIMITED** (OS enforcement) |
| IB-01 | Three editions and deployment profiles | M6 | OR-01 | `shell/src/builder.rs` | `test_builder.rs` (24) | **PASS** |
| IB-02 | Full image specification: branding, login, layout, apps, policies, security, network, enrollment, hardware, channel | M6 | IB-01 | `shell/src/builder.rs` | `test_builder.rs` | **PASS** |
| IB-03 | Reproducible artifact identity from a canonical digest | M6 | IB-02 | `shell/src/builder.rs` | `test_builder.rs::digest_is_reproducible_and_sensitive` | **PASS** |
| IB-04 | Refuse embedded passwords, keys, recovery secrets and tokens | M6 | IB-02 | `shell/src/builder.rs` | `test_builder.rs::credentials_are_refused_without_echoing_them` | **PASS** |
| IB-05 | Ten verification categories; bootability and installation never claimed | M6 | IB-02 | `shell/src/builder.rs` | `test_builder.rs::engine_checks_leave_boot_and_install_to_the_build_host` | **PASS** |
| IB-06 | Release gate blocks anything unverified or unsigned | M6 | IB-05 | `shell/src/builder.rs` | `test_builder.rs` gate tests | **PASS** |
| IB-07 | Record build-host results and verified signatures, labelled as recorded | M6 | IB-06 | `shell/src/builder.rs` | `test_builder.rs`; `--test-builder` (118 checks) | **PASS** |
| IB-08 | Update channels: stable, testing, organization; approval, staged rollout, rollback, version history | M6 | IB-06 | `shell/src/builder.rs` | `test_builder.rs` channel tests | **PASS** |
| IB-09 | Deployment jobs: USB/network/PXE, unattended, staged, progress, errors, retry | M6 | IB-06 | `shell/src/builder.rs` | `test_builder.rs` deployment tests | **LIMITED** (no transport) |
| IB-10 | Generate a bootable ISO | M11 | M1, IB-03 | — | — | **BLOCKED** |
| IB-11 | Cryptographic signing and verification | M11 | IB-10 | — | — | **BLOCKED** (no signing host) |
| IB-12 | Consume the organization's live catalogs and branding | M6 | OR-01, IB-02 | `shell/src/builder.rs`, `shell/src/organization.rs` | `test_builder.rs::builder_imports_the_organization_catalog` | **PASS** |
| IB-14 | One console catalog source: link to the saved console state, refresh it, and refuse generation when it is unreadable | M6 | IB-12 | `shell/src/builder.rs` | `test_builder.rs::builder_reads_the_console_catalog_and_refreshes_before_building` | **PASS** |
| IB-13 | Deploy to selected device groups with real installation progress | M11 | IB-09, OR-09 | — | — | **BLOCKED** |

### S17–S23 — Platform, store, browser, design and threat model

| ID | Requirement | Milestone | Depends | Modules | Acceptance evidence | Status |
| --- | --- | --- | --- | --- | --- | --- |
| PW-01 | Four power profiles through the owning daemon; confirmation for maximum | M4 | M3 | `shell/src/power.rs` | `--test-power` (143 checks) | **PASS** (engine) / **LIMITED** (no battery, no Linux) |
| PW-02 | AC/battery auto switching and measured battery health | M4 | PW-01 | `shell/src/power.rs` | `--test-power` | **LIMITED** (no battery on host) |
| PW-03 | Low-battery dim and restore, suspend with approval, CPU cap | M4 | PW-01 | `shell/src/power.rs` | `--test-power` | **LIMITED** |
| RC-01 | Snapshots, restore, reinstall and update views | M4 | M2 | `shell/src/recovery.rs` | `--test-recovery` (117 checks); AetherOS Rescue (`tests/test_rescue.py`) | **PASS** (engine and B6 rescue boot in QEMU) / **LIMITED** (snapper/sysupdate and repair branches not run) |
| RC-02 | A/B OS update and rollback | M2 | M1 | `build/`, `scripts/` | — | **BLOCKED** |
| RC-03 | Recovery media creation with verification | M4 | M1 | `shell/src/recovery.rs` | `--test-recovery` | **LIMITED** (recovery media not tested on Linux) |
| SE-01 | Shell security surface: firewall, encryption, secure boot status, sessions | M2 | M1 | `shell/src/security.rs`, `security_support.rs` | `shell/tests/test_security.rs` (6) | **LIMITED** |
| SE-02 | Sandbox model (Flatpak/bubblewrap/portals), least privilege | M2 | M1 | `docs/ADR.md` ADR-0008 | design review only | **BLOCKED** (runtime absent) |
| SE-03 | No telemetry, ads or crash uploads by default | M0 | — | whole tree | absence check across modules | **PASS** |
| ST-01 | Catalog, search, details, install/remove with real package manager | M4 | M3 | `shell/src/store.rs` | `--test-store`; `test_design_renders.py` | **PASS** (engine) / **LIMITED** (no Linux package manager) |
| ST-02 | Sandbox/trust state shown, not guessed | M4 | ST-01 | `shell/src/store.rs` | `--test-store` | **PASS** |
| ST-03 | Organization catalog and deployment integration | M6 | ST-01, OR-11 | `shell/src/store.rs`, `organization.rs` | `test_organization.rs` app deployment | **LIMITED** (recorded, not installed) |
| ZL-01 | Native Zen-Lite window: tabs, history, downloads, privacy states | M9 | M4 | `shell/src/browser.rs`, `screens/browser.rs` | `shell/tests/test_browser.rs` (18) | **PASS** (surface/engine) |
| ZL-02 | Render web content through a real engine | M9 | ZL-01 | `shell/src/browser` | `test_browser.rs` "no engine" state | **BLOCKED** (no engine bundled) |
| DS-01 | One token source for colour, type, spacing, radii, motion | M0 | — | `design/theme.toml`, `shell/src/tokens.rs` | `bash scripts/lint-design.sh` — 195 checks PASS | **PASS** |
| DS-02 | Aether Flow materials with blur and graceful fallback | M0 | DS-01 | `design/materials.toml`, `shell/src/materials.rs` | lint gate; captures per glass mode | **PASS** |
| DS-03 | Every custom application drawn from the system | M4 | DS-01 | `shell/src/screens/*` | 248 offscreen captures; visual inspection | **PASS** |
| DS-04 | Accessible contrast, focus rings, keyboard navigation, reduced motion | M0 | DS-01 | `shell/src/{accessibility,widgets,interaction}.rs` | lint contrast checks; `tests/test_interactions.py` | **PASS** (engine) / **LIMITED** (no screen-reader test) |
| DS-05 | Animations paced and optional | M0 | DS-01 | `shell/src/pacing.rs` | `design/rendering-architecture.md` evidence | **LIMITED** (no frame-time measurement on target) |
| TM-01 | Threat model covers boot, updates, desktop, media, AI, secrets | M0 | — | `docs/THREAT_MODEL.md` | document review | **PASS** (document) |
| TM-02 | Every claimed mitigation has a test or is marked unverified | M0 | — | `docs/THREAT_MODEL.md` | cross-check in the document | **LIMITED** — OS-layer mitigations cannot be exercised here |
| TM-03 | Honest release claims | M7 | all | `MISSION_LOG.md`, this tracker | this document | **PASS** (policy) |

## Gap register

Ordered by dependency, not by size. Each gap names the first actionable step.

| ID | Gap | Impact | First step | Owner milestone |
| --- | --- | --- | --- | --- |
| G1 | **Partially closed:** B2 ran on WSL Debian 13.5 trixie with QEMU 10.0.13/KVM; 17 Dec 2026 ISO `8b9d117b…` boots to the desktop under UEFI and BIOS, wizard/lock screen and `nomodeset` → VT2 failure path verified in QEMU; B8/B10 added installer, persistence, LUKS2, installed boot and desktop; B11 repeated a fresh live desktop smoke and final gate; Secure Boot signing follow-up (19 Dec 2026) verified the vendor chain, added AetherOS MOK and release signatures on a signed copy and passed QEMU OVMF Secure Boot. Still missing: COSMIC, physical Secure Boot/MOK enrolment, installed-system Secure Boot, shutdown/reboot UX edge cases and physical hardware tests | Release 1 cannot qualify | Add Secure Boot and physical hardware tests using the runbook; no B2/B8/B10/B11 QEMU item remains open | M1 |
| G2 | Aether shell runs under cage in QEMU (17 Dec 2026, UEFI/BIOS, wizard and lock-screen input); the COSMIC session is not built and panel/dock are still drawn inside the shell window | COSMIC desktop integration unproven | Build COSMIC on the Linux host, add session autostart entry, test on hardware | M3 |
| G3 | AI daemon, AF_UNIX socket, AppArmor profile and timer unit are packaged but not installed or run on Linux | AI is only verified on Windows | Install `ai/packaging` on the build host; add a Linux loopback test | M5 |
| G4 | **Verifier boundary delivered locally:** the console verifies Ed25519 policy envelopes against a pinned key before recording trust. Still missing: a management transport, key distribution, IdP sign-in and remote assistance | Management actions remain local records; envelopes arrive with local console state rather than from a server | Implement the HTTPS client with pinned TLS, key provisioning and a local stub; then IdP sign-in | M10 |
| G5 | Bootable live ISO exists (B10 fresh `c9ce2080…`, booted and installed in QEMU/KVM; B11 live smoke passed); unsigned baseline preserved; signed copy with local AetherOS MOK and Ed25519 release signatures passed QEMU OVMF Secure Boot (19 Dec 2026); no production signing host/HSM or deployment service | Builder stops at a verified specification | Implement artifact production and signing in an isolated service; PXE/USB from that service | M11 |
| G6 | **Closed for the local product:** the Builder now links to the console's saved catalog, re-reads it, and fails closed when it cannot; a deployment service must still confirm catalog and policy agreement at install time | Without that re-check, a device could install from a stale cached image | Deployment-time verification against the signed policy set (needs the M11 transport) | M11 |
| G7 | No second machine, phone, display or battery | B7 added a loopback Connect service with pair/transfer/resume/revoke tests and a single-guest QEMU probe; multi-monitor, power, hardware and real-device Connect values are unverified on hardware | Run the device matrix on real hardware | M7 |
| G8 | Zen-Lite has no web engine; voice, screen control and model-driven planning absent | Release 2 features incomplete | Choose and sandbox an engine; bundle whisper/Piper; gate screen control on a portal | M8/M9 |
| G9 | Packaging and system update channels are authored; the live ISO exists with the B8 installer and a signed copy carries a detached Ed25519 release signature, but there is no signed installable package set or production signing service | No signed installable package set | Produce installable images and packages on the build host and verify signatures | M11 |
| G10 | Policy enforcement at the OS layer (not just the engine) is unverified | Organization guarantees are engine-level | Map each policy key to a systemd/portal/AppArmor mechanism and test on device | M2/M6 |
| G11 | **Closed 8 December 2026:** the top-level `MISSION_LOG.md` summary now carries the current milestone states and counts; the old text remains below as history | Readers no longer see stale 104-capture status as current | Keep the summary current at each milestone | M0 |

## Evidence register

Baseline run on this Windows host, recorded 8 December 2026; counts and gate
results refreshed 17 December 2026 after B1.

| Command | Result |
| --- | --- |
| `cargo build --release` (in `shell/`) | exit 0 |
| `cargo test --tests` (in `shell/`) | **760 passed, 0 failed** across 25 binaries, including 25 organization, 26 builder and 8 store parser tests |
| `aether-shell --test-organization` | 111 checks, 0 failures |
| `aether-shell --test-builder` | 118 checks, 0 failures |
| `bash ai/scripts/run-tests.sh` | **143 tests: 2 symlink tests skip when symlinks are unavailable; 5 real-runtime tests skip when the fetched runtime is absent** (Windows 11, fetched runtime, no symlink privilege: 141 pass + 2 skipped; Linux clean tree: 138 pass + 5 skipped); control plane 26.7 MB (`PASS` under the 50 MB target) |
| `bash scripts/lint-design.sh` | 208 checks, 0 warnings, **PASS** |
| `bash tests/run-all.sh` | **30 passed, 0 failed, 0 skipped** after B9 (B8 recorded 29, B6 recorded 28, B4 recorded 27 passed with 1 skipped; B1/B2 recorded 25 before the blueprint test; B3 recorded 26; ShellCheck 0.12.0 installed and passing; no section skipped on this run; documented-count check green) |
| `python tests/test_rescue.py` | 13 tests pass (B6): rescue script, systemd unit, greetd drop-in, bootloader hook simulation, boot-asset/ISO checks, Recovery window link and docs |
| `bash scripts/check-boot-assets.sh` | 129 passed, 0 failed (B6): adds rescue script, unit, drop-in, hook, boot entries and bounded doctor log export |
| `cargo test --manifest-path services/aether-connect/Cargo.toml` | **25 unit + 2 loopback tests pass** (B9) on the Windows host and WSL Debian 13.5 with rustc 1.85.1 (`snow = "=0.10.0"` pinned for that toolchain): local-link filter, code derivation, path traversal, digest compare, protocol lines, 0600 state files, cancel/resume; B9 adds beacon source filter, pairing expiry and `.part` symlink refusal; two-process loopback pair, connect, capability, send/fetch digest, cancel/resume and revoke |
| `python tests/test_connect.py` | 10 tests pass (B7 adds 5 service tests: crate sources, build/check/CI wiring, docs and threat model, crate tests, release binary `--version`) |
| `bash scripts/check-boot-assets.sh` | 149 passed, 0 failed (B7): adds connect crate files, build installation, executable and `--version` checks |
| `aether-connect --version` / `devices` on WSL Debian 13.5 | `aether-connect 1.0` and exit 0 (empty listing, no error) with the release binary built by rustc 1.85.1 |
| `bash scripts/check-iso.sh /srv/aether-b7/aetheros-b7.iso` on WSL | 35 PASS, 0 failed on a repacked B6 image carrying the WSL-built binary; includes `aether-connect` present/executable and `--version`/`devices` running from the squashfs |
| QEMU/KVM boot of the repacked B7 ISO | Guest reached the login prompt and, as user aether, `/usr/bin/aether-connect` existed, `--version` printed `aether-connect 1.0` (exit 0) and `devices` exited 0 with no devices; the Connect window was not clicked and no firewall port was opened |
| `aether-shell --test-recovery` | 117 passed, 0 failed (B6): adds rescue tool detection (`/usr/bin/aether-rescue`) and Recovery screen link |
| QEMU/KVM AetherOS Rescue boot (repacked B2 ISO) | Passed (B6): `aether-rescue.service` active on tty1, `greetd` inactive, no desktop session, `--summary` ran, `--collect` exported 12 files; normal boot still started the tty2 session. Repair branches not run (TARGET-UNVERIFIED) |
| `python tests/test_blueprint.py` | 6 tests pass (B3): blueprint headings, cited paths, status labels, ecosystem items, NOT TESTED hardware rows and evidence links on positive claims |
| `aether-shell --test-store` | 121 passed, 0 failed (B5): scripted Flatpak plus APT search, detail, policy signatures, fixed argv, `pkexec`, lock/offline/auth/missing failures and wrong-id refusal |
| `cargo test --test test_store` | 8 tests pass (B5): APT policy/show/search parsers against real Debian trixie fixtures in `tests/fixtures/apt/` |
| `aether-shell --store-probe` on WSL Debian 13.5 | 0 failed (B5): real `apt-cache` search and detail (version, `trixie (deb.debian.org)`, signed repository, size, maintainer), wrong-id refusal, real install of `hello` and removal |
| `aether-shell --test-health` | 36 passed, 0 failed (B4): `/proc`, `/sys`, `df`, `systemctl`, `journalctl`, `systemd-analyze` and `smartctl` fixtures; sampling gated on the surface being open |
| `aether-shell --test-integration` | 21 passed, 0 failed (B4): 26-tool capability probe, fixed-argv actions, `pkexec` path, no shell string, no secret |
| `python tests/test_linux_integration.py` | 7 tests pass (B4): self-tests, fixtures, integration map, Control Centre/Settings reasons and probe script |
| `scripts/qa-linux-integration.sh` on WSL Debian 13.5 | 0 failed (B4): real `cpu_percent=4.4`, `memory_percent=6.9`, `loadavg=8.08,6.35,3.39`, `gpu=card0 driver=faux_driver`, `battery=BAT1 percent=67 status=Discharging`, `network=eth0 state=up`; `wpctl`/`nmcli` absent and reported; `boot_total_ms`/`smart` unavailable on WSL |
| `ls design/renders/live` | **249** files: 248 compiled captures plus `CONTRAST.md`; 22 of them Image Builder |
| `bash scripts/check-iso.sh` on the fresh B10 ISO | 47 PASS, 0 failed on ISO `c9ce2080…` (1,413,529,600 bytes, 1093 packages, kernel `6.12.117+deb13-amd64`); build log in `release/b10-2026-12-18/build/build.log` |
| `bash tests/run-all.sh` in the WSL build gate of B10 | 30 passed, 0 failed, 1 skipped (AI real-runtime runtime not fetched); build log in `release/b10-2026-12-18/build/build.log` |
| `bash scripts/qa-install.sh dist/aetheros-0.0.1-amd64.iso` on the fresh B10 ISO (QEMU/KVM) | All five stages pass (uefi, persistence, encrypted, bios best effort, live); results: `release/b10-2026-12-18/regression/qa-results.txt` |
| `bash scripts/qa-perf.sh` 4 GB and 8 GB profiles (QEMU/KVM, 4 vCPU, virtio-vga) | Boot to desktop 46.00 s / 46.51 s; idle RAM 577 MB / 603 MB (PARTIAL: target 550 MB, gate 1024 MB); idle CPU 1.81 % / 1.93 % (PASS over 300 s); disk 82 KiB read, 0 written; command launch shell 10–16 ms, connect 8–18 ms; window-cycles exits 2 (`cosmic-term not found`); raw files under design/renders/perf/b10-4gb/ and design/renders/perf/b10-8gb/ and design/renders/perf/LINUX_BASELINE.md |
| B11 final host gate `bash tests/run-all.sh` (Windows host) | 30 passed, 0 failed, 0 skipped; raw log `release/b11-2026-12-19/final/gate.log` |
| B11 final docs checks | roadmap PASS (23 specifications, 131 paths), blueprint 6 tests OK, counts PASS (46 claims over 16 files), tracked assets OK, excluded-name check OK, release artifacts PASS; raw `release/b11-2026-12-19/final/docs-checks.txt` |
| B11 final QEMU/KVM UEFI live desktop smoke (`scripts/qa-install.sh --only live`) | exit 0, `qa-install: OK`; live desktop screendump PASS 1280x800, 94 colours, dark 0.78; check-iso 47 PASS; raw `release/b11-2026-12-19/final/qa-live.log`, `release/b11-2026-12-19/final/qa-live-results.txt`, `release/b11-2026-12-19/final/qa-live-desktop.png`, `release/b11-2026-12-19/final/check-iso.log` |
| Secure Boot signing (19 December 2026) | unsigned baseline chain 8/0; signed copy chain 12/0, check-iso 47 PASS, Ed25519 release signature PASS; QEMU/KVM OVMF Secure Boot live desktop PASS on both (1280x800, 94 colours); test_secure_boot 5 tests OK; physical Secure Boot, MOK enrolment and installed-system boot NOT TESTED; evidence [release/secure-boot-2026-12-19/REPORT.md](release/secure-boot-2026-12-19/REPORT.md) |
| `scripts/check-roadmap.py` | every path and specification cited here exists |

Run after the 15 December 2026 build: ISO build, ISO structure check and a
QEMU/KVM boot to the Aether desktop under cage. Evidence:
[release notes](docs/RELEASE_v0.0.1.md),
[release/aetheros-0.0.1/BOOT_TEST_REPORT.md](release/aetheros-0.0.1/BOOT_TEST_REPORT.md)
and [BOOT_READINESS.md](BOOT_READINESS.md).

Batch B2, recorded 17 December 2026 on WSL Debian 13.5 trixie with QEMU 10.0.13
and KVM (`scripts/qa-b2.py`):

| Command / check | Result |
| --- | --- |
| host bootstrap | `bootstrap: 22 passed, 0 failed`; 12 CPUs, 7764 MiB RAM, `/dev/kvm` writable |
| clean-clone `scripts/build-iso.sh --no-cosmic` | exit 0; `run-all: 25 passed, 0 failed, 1 skipped`; `boot-assets: 96 passed, 0 failed`; `lint-design: PASS (195 checks, 0 warnings)`; `check-iso: all checks passed`; ISO `3718379b…` (1,374,388,224 bytes) |
| post-fix incremental rebuild | exit 0; same gate results; `check-iso: all checks passed`; ISO `8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c` (1,375,731,712 bytes); shell SHA-256 `4b3c3c72…` matched |
| `qa-b2.py uefi` / `bios` | pass; desktop and Welcome wizard at 1280x800 under OVMF and SeaBIOS |
| `qa-b2.py session` | pass; wizard account password set, wrong password rejected with PAM failure, new password unlocked, `systemctl --failed`: 0 loaded units |
| `qa-b2.py failure` (`nomodeset`) | pass; session and 224-line doctor log written, `active=tty2`, `fg=2`, `systemctl --failed`: 0 loaded units, starts=1 before and after 8 s, `tty` → `/dev/tty2` on VT2 |

Evidence: [release/b2-2026-12-17/B2_REPORT.md](release/b2-2026-12-17/B2_REPORT.md).
The QEMU results are not physical-hardware results; no physical machine was
tested.

Batch B3, recorded 18 December 2026 on the Windows host: the evidence-based
master blueprint `Aether_OS_Master_Build_Blueprint.md` exists at the root and
passes `python tests/test_blueprint.py` (6 tests); `bash tests/run-all.sh`
reports 26 passed, 0 failed, 1 skipped; documented counts and the roadmap check
stay green. The blueprint keeps installer, persistence, LUKS2, rescue, Connect
service, COSMIC, A/B updates and physical hardware as planned, blocked or NOT
TESTED. Not run, and therefore not claimed: installation, persistence, LUKS2,
Secure Boot, COSMIC session, Linux AI daemon, AppArmor, package installation,
physical hardware, multi-monitor, signing and deployment transport.

Batch B4, recorded 18 December 2026 on the Windows host and the WSL Debian
13.5 host: `docs/LINUX_INTEGRATION.md` maps every feature to its service,
fixed command and fallback; `shell/src/integration.rs` probes 26 tools and runs
fixed-argv actions; Control Centre and Settings → System show all 15 areas and
disable controls whose tool is missing; `shell/src/health.rs` adds real readers
for load, GPU driver, temperatures, battery, network state, failed units,
recent errors, boot time and SMART, gated on the surface being open;
`shell/src/focus.rs` adds shortcuts, the `important_only` filter and an
off-by-default schedule that writes one local user timer. `cargo test --tests`
reports 600 passed, 0 failed across 23 binaries; `--test-health` 36 passed;
`--test-integration` 21 passed; `tests/test_linux_integration.py` 7 tests OK;
`bash tests/run-all.sh` reports 28 passed, 0 failed, 0 skipped. The WSL Linux
probe passed with 0 failed. Not run, and therefore not claimed: the QEMU guest
probe of a rebuilt ISO, and any physical Wi-Fi, Bluetooth, audio, temperature,
battery or external-display hardware.

Batch B6, recorded 18 December 2026 on the Windows host, the WSL Debian 13.5
host and QEMU/KVM: `build/live/config/includes.chroot/usr/bin/aether-rescue`
adds a strict POSIX rescue menu (summary, bounded log export, read-only
`fsck -n`, confirmed unmounted repair, confirmed bootloader repair, package
repair, snapshot hook, network check, confirmed rsync backup, reboot and power
off); `aether-rescue.service` runs it on tty1 with `aether.rescue=1` and the
greetd drop-in skips the desktop; `0300-aether-rescue.hook.binary` adds "AetherOS
Rescue (no desktop)" entries with `aether.rescue=1 live-config.noautologin` to
GRUB and syslinux; the Recovery window links to `sudo aether-rescue`.
`tests/test_rescue.py` 13 tests OK; `check-boot-assets.sh` 129 passed;
`--test-recovery` 117 passed; `bash tests/run-all.sh` reports 28 passed, 0
failed, 0 skipped. The repacked B2 ISO passed `scripts/check-iso.sh` and booted
in QEMU/KVM to the rescue unit with no desktop session, ran `--summary` and
exported 12 log files; normal boot still started the session. Not run, and
therefore not claimed: any destructive repair branch, a fresh full live-build,
and physical hardware.

Batch B5, recorded 18 December 2026 on the Windows host and the WSL Debian
13.5 host: `shell/src/store.rs` runs APT through fixed argv lists with
`pkexec` for a normal user, validates package ids and search terms, parses
`apt-cache search/policy/show` and `apt-get` byte progress, and explains lock,
offline, refused-authentication, missing-package and interrupted-dpkg errors.
Settings show repository origin, signature state, installed size and
Maintainer from apt metadata; Flatpak stays optional and its sandbox filter is
hidden without a Flatpak backend. `aether-shell --test-store` reports 121
passed, 0 failed; `cargo test --test test_store` 8 passed; `cargo test --tests`
663 passed, 0 failed across 24 binaries; `python tests/test_store.py` 5 tests
OK; `aether-shell --store-probe` on WSL Debian 13.5 reports 0 failed after a real
`hello` install and removal. Not run, and therefore not claimed: the QEMU guest
probe of a rebuilt ISO, and any physical hardware.

Batch B7, recorded 18 December 2026 on the Windows host and the WSL Debian
13.5 host (rustc 1.85.1): `services/aether-connect` builds the native
`aether-connect` binary with local-link discovery (UDP beacon plus an
`avahi-browse` parser), Noise IK pairing through `snow`
(`Noise_IK_25519_ChaChaPoly_BLAKE2s`, pinned to 0.10.0 for rustc 1.85), a
six-digit code derived on both sides from the handshake hash, private key and
capability files (mode 0600), streamed send/fetch with progress, resume, cancel
and SHA-256 verification, path-traversal refusal and revoke on both sides.
`cargo test --manifest-path services/aether-connect/Cargo.toml` reports 25 unit
tests and 2 loopback integration tests passing on both hosts (B9 adds three
hardening tests);
`aether-connect --version` and `devices` run on WSL; `scripts/build-iso.sh`,
`scripts/check-iso.sh`, `scripts/check-boot-assets.sh` and
`.github/workflows/gate.yml` include the crate and binary. A repacked B6 image
carrying the WSL-built binary passed `scripts/check-iso.sh` (35 passed, 0
failed) and booted in QEMU/KVM: as user aether, `--version` printed
`aether-connect 1.0` and `devices` exited 0 with no devices; the guest Connect
window was not clicked. Not run, and therefore not claimed: a fresh full
live-build, a real phone or second computer (NOT TESTED), Bluetooth, a real
avahi daemon or an opened firewall port. The B9 security review is recorded in
`SECURITY-REVIEW.md`.

Batch B8, recorded 18 December 2026 on the Windows host and the WSL Debian
13.5 host with QEMU 10.0.13/KVM: the text installer
`build/live/config/includes.chroot/usr/bin/aether-installer` installs to GPT
(1 MiB `bios_grub`, 512 MiB ESP, 1 GiB `/boot`, rest ext4 or LUKS2+ext4 `/`),
creates the user, locks root, removes the live user and `NOPASSWD` rules,
points greetd at `agreety` on VT1, removes the live-only packages, and installs
GRUB for UEFI and best-effort BIOS with an `AetherOS Rescue (no desktop)`
entry. Calamares 3.3.14 configuration lives under
`build/live/config/includes.chroot/etc/calamares/`; desktop and Welcome show
`Install AetherOS`; `0400-aether-persistence.hook.binary` adds the persistent
boot entries. `tests/test_install.py` 11 tests OK, installer self-test 15
passed, `scripts/check-boot-assets.sh` 197 passed. The repacked ISO
`c6376d7f57f04cb447de84643adbc0a3af394700fff585fcb3c20b74ac5aba36`
(1,495,924,736 bytes; not a fresh full live-build) passed `scripts/check-iso.sh`
(47 passed, 0 failed) and the `scripts/qa-install.sh` QEMU/KVM stages: UEFI
install, installed disk boots under OVMF to greetd/agreety and the cage +
aether-shell desktop, cold reboot keeps a user file, `apt-get update`
succeeds; best-effort BIOS install boots under SeaBIOS to a login; live
persistence keeps a saved file, NetworkManager profile and shell setting across
reboot; LUKS2 install boots with the passphrase and maps
`/dev/mapper/aether-root`; the live ISO reaches the desktop under OVMF. Not
run, and therefore not claimed: a fresh full live-build, the Calamares
graphical flow and its LUKS flow, Secure Boot, and any physical install or
physical hardware.

Batch B9, recorded 18 December 2026 on the Windows host and the WSL Debian
13.5 host: the security review is in `SECURITY-REVIEW.md` and `tests/test_no_kiln_klim.py`
is wired into `tests/run-all.sh`. Fixed: Connect UDP beacon source-address
filtering, pairing-entry expiry (120 s) and cap (32) with a 250 ms delay per
wrong code, `O_NOFOLLOW` on `.part` files, the over-broad `aether-*` hostname
rule, runtime-assembled redaction fixtures, the nftables hook comment and the
extended threat model. `.gitleaks.toml` allowlists two documented false
positives (a historical test-fixture token and kernel boot-log key ids).
`gitleaks` history (48 commits) and tracked-tree scans are clean;
`osv-scanner` reports 11 advisories across 10 packages (2 High-CVSS
build-time-only `quick-xml`, 1 medium `snow`, 1 low `curve25519-dalek`, 6
unmaintained notices), each classified with owner and mitigation in
`SECURITY-REVIEW.md`; no open critical or high finding. Connect crate tests:
25 unit + 2 loopback pass on WSL Debian 13.5 with rustc 1.85.1;
`aether-shell --test-security` exits 0; `bash tests/run-all.sh` reports 30
passed, 0 failed, 0 skipped. Not run, and therefore not claimed: a fresh full
live-build carrying the B9 changes (the ISO evidence is the repacked B8
image), a QEMU guest re-probe of the Connect hardening, AppArmor enforcement
and the firewall printing toggle.

Batch B10, recorded 19 December 2026 on the Windows host and the WSL Debian
13.5 host with QEMU 10.0.13/KVM: a fresh full live-build from the B9 tree
(`scripts/build-iso.sh --no-cosmic --clean`) produced ISO `c9ce2080…`
(1,413,529,600 bytes, SHA-256
`c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`, 1093
packages, kernel `6.12.117+deb13-amd64`); `scripts/check-iso.sh` passed 47
checks and the WSL gate reported 30 passed, 0 failed, 1 skipped (AI
real-runtime not fetched). `scripts/qa-install.sh` passed all five stages on
that ISO: UEFI install and installed-disk boot under OVMF with greetd/agreety
login and desktop screendump, cold-reboot persistence, live persistence,
LUKS2 passphrase unlock, best-effort BIOS install/boot and live OVMF desktop.
The performance baseline (design/renders/perf/LINUX_BASELINE.md, raw files
under design/renders/perf/b10-4gb/ and b10-8gb/) measured 4 vCPU, KVM,
virtio-vga, direct kernel boot: boot to serial login 29.49 s / 30.16 s and to
painted desktop 46.00 s / 46.51 s (4 GB / 8 GB); `systemd-analyze` total
25.156 s / 25.513 s; 5-minute idle window used 577 MB / 603 MB (PARTIAL:
under the 1024 MB hard gate, above the 550 MB target), sum PSS 337 / 332 MB,
average CPU 1.81 % / 1.93 % (PASS), 82 KiB read and 0 KiB written on block
devices; command launch 10–16 ms (`aether-shell --dump-theme`) and 8–18 ms
(`aether-connect --version`). Under QEMU `virtio-vga` the first session
attempt (`virtual-gpu-llvmpipe`) segfaults in `libgallium-25.0.7-2+deb13u1.so`
and `aether-session` falls back to `hardware-gles2` (`kms_swrast`), which
paints the desktop; the fallback is verified in both profiles. A root-host
gate defect was fixed in tests/test_store.py (on root Linux `--test-store`
takes the direct privileged path, not polkit). Release artefacts (report,
manifest, SHA-256, known limitations, hardware NOT TESTED statement,
install/recovery guide, reproducibility record) are in
`release/b10-2026-12-18/`. Not measured, and therefore not claimed: window
cycles (`bench/window-cycles.sh` exits 2 with `cosmic-term not found`, because
the image has no COSMIC), GUI window launch latency, frame pacing/GPU
acceleration, physical hardware/performance, Secure Boot/signing and
bit-for-bit reproducibility (one build only, not compared).

Batch B11, recorded 19 December 2026: handoff and final report only — no image
or source code changed after B10, so the candidate remains ISO `c9ce2080…`
(1,413,529,600 bytes, 1093 packages, unsigned, not bit-for-bit reproducible).
`TEST-PLAN.md`, `TEST-REPORT.md` and
`release/b11-2026-12-19/FINAL_REPORT.md` record what changed from B0 to B11,
what is VERIFIED/PARTIAL/PLANNED/NOT TESTED, commands to build/install/test
and the remaining blockers. The final Windows host gate passed 30 passed,
0 failed, 0 skipped (`release/b11-2026-12-19/final/gate.log`). Final docs
checks passed (`release/b11-2026-12-19/final/docs-checks.txt`): roadmap
23 specifications / 131 paths, counts 46 claims / 16 files, blueprint 6 tests,
tracked assets, excluded names and release artifacts. A fresh QEMU/KVM UEFI
live desktop smoke (`scripts/qa-install.sh --only live`) on the candidate ISO
exited 0 (`qa-install: OK`): check-iso 47 PASS and live desktop screendump
PASS at 1280x800, 94 colours, dark 0.78 (`release/b11-2026-12-19/final/`).
The Convio thorough-testing browser/Playwright/Lighthouse/axe/responsive/
preview items are recorded as not applicable (Linux desktop image, no web
pages or web preview); desktop accessibility evidence stays with the host
design lint, contrast checks and interaction suite. Physical hardware and
physical performance remain NOT TESTED; Release 1 is not qualified.

Secure Boot signing follow-up, recorded 19 December 2026: the unsigned
baseline ISO `c9ce2080…` is unchanged. The signed copy
`dist/aetheros-0.0.1-amd64-signed.iso` (SHA-256 `7ffe0f30…`, 1,428,029,440
bytes) keeps the Microsoft-signed shim plus Debian-signed GRUB/kernel and
adds an AetherOS MOK signature (RSA-3072) on GRUB, `/boot/grub/efi.img` and
both live kernel names, plus a detached Ed25519 release signature. The chain
check passed 12/0 on the signed copy and 8/0 on the unsigned baseline;
`scripts/check-iso.sh` passed 47 checks; the release signature verified; and
QEMU/KVM OVMF Secure Boot reached the live desktop on both images (1280x800,
94 colours). The local keys live outside the repository at
`/srv/aether-sb-2026-12-19/keys` and are not production custody. Physical
Secure Boot, MOK enrolment, installed-system Secure Boot and physical hardware
remain NOT TESTED; Release 1 is not qualified. Evidence:
[release/secure-boot-2026-12-19/REPORT.md](release/secure-boot-2026-12-19/REPORT.md)
and [docs/SECURE_BOOT_SIGNING.md](docs/SECURE_BOOT_SIGNING.md).

## Dependency-ordered work queue

Memory figures for a row are recorded outside this list, so a change has a
before and an after: `bash scripts/measure-memory.sh <row> before`, then the
same command with `after`. The record, with the process tree, is
`design/renders/perf/MEMORY.md`.

Batch B2 closed the Linux build-host and QEMU checks on 17 December 2026,
Batch B8 closed the QEMU installer, persistence, LUKS2 and rescue-entry checks
on a repacked ISO, Batch B10 closed the fresh full live-build and repeated
the B8 QEMU checks on it (plus 4 GB/8 GB performance profiles), and Batch B11
closed the final handoff and verification record on 19 December 2026; the
Secure Boot signing follow-up (19 December 2026) verified the signed copy in
QEMU/KVM only; G1 still needs physical Secure Boot/MOK enrolment and physical
hardware tests. The remaining inventory
names the missing environment or hardware for each item.

1. **G1** — add Secure Boot and physical boot/install tests using the runbook; the fresh full live-build and the repeated B8 QEMU checks on it were done in B10; no B2, B8 or B10 QEMU check remains open (Secure Boot and physical hardware are still open).
2. **G2** — launch the native shell from a real COSMIC session on that host.
3. **G3** — install and test the AI daemon, socket and AppArmor profile on Linux.
4. **G10** — map every organization policy key to an OS mechanism and test it.
5. **G7** — run the hardware/device matrix, including a second machine and a phone.
6. **G4 residual** — management transport with pinned TLS, key distribution and IdP sign-in (the Ed25519 verifier boundary is implemented and tested locally).
7. **G5** — build and signing hosts, then a reproducible ISO and a deployment service.
8. **G8** — Release 2 ecosystems: browser engine, voice, screen control, real planning.
9. **G6 residual** — verify catalog and policy agreement in the deployment service before install (blocked on M11).

## Blocked-item inventory

Baseline re-check on 8 December 2026 found no WSL distribution, QEMU, Docker,
Podman, debootstrap, live-build, xorriso, mksquashfs, Flatpak, gcc or Linux
cargo on the Windows host, and no TLS client, management server, signing
service or device agent in the tree. Updated 17 December 2026 after Batch B2:
WSL Debian 13.5 trixie is active, QEMU 10.0.13/KVM and the build toolchain are
present, clean-clone ISO `3718379b…` and post-fix ISO `8b9d117b…` were built,
the final ISO passed UEFI/BIOS boot, wizard/lock-screen and `nomodeset` failure
path checks in QEMU, and the G4 verifier boundary is implemented and tested.
Updated 18 December 2026 after Batch B8: the repacked ISO `c6376d7f…` passed
the QEMU install, installed-boot, live persistence, LUKS2 and live-desktop
stages (see `MISSION_LOG.md` Batch B8). Updated 19 December 2026 after Batch
B10: the fresh ISO `c9ce2080…` (1,413,529,600 bytes, 1093 packages) was built
from the B9 tree, passed `check-iso.sh` (47 checks) and all five
`scripts/qa-install.sh` stages in QEMU/KVM, and both QEMU performance
profiles plus installed-disk login were measured (QEMU only). Updated 19
December 2026 after Batch B11: final host gate (30 passed, 0 failed, 0
skipped), docs checks and a fresh QEMU/KVM UEFI live desktop smoke on the
candidate ISO passed; handoff report `release/b11-2026-12-19/FINAL_REPORT.md`,
`TEST-PLAN.md` and `TEST-REPORT.md` delivered; no image or source code changed
after B10. Still absent: physical hardware results and performance, Secure
Boot, signed artifact, window cycles, GUI launch latency, frame pacing,
signing host or service, management transport and device agent. Release 1
remains unqualified.

| Item | Current state | What is missing | Concrete unblock |
| --- | --- | --- | --- |
| G1 | WSL Debian 13.5 trixie active; 17 Dec 2026 B2 ISO `8b9d117b…` verified in QEMU/KVM (UEFI/BIOS, wizard/lock, `nomodeset`); 18 Dec 2026 B8 repacked ISO `c6376d7f…` passed QEMU/KVM installed boot, persistence, LUKS2 and desktop; 19 Dec 2026 B10 fresh ISO `c9ce2080…` built from the B9 tree and passed check-iso (47), all five `scripts/qa-install.sh` stages, and the QEMU performance profiles (4 GB/8 GB) on this host; 19 Dec 2026 B11 final QEMU live desktop smoke and final host gate passed | Secure Boot and physical boot/install and performance tests | Follow `docs/RUNBOOK_BUILD_HOST.md`; run physical hardware tests and Secure Boot work; no B2, B8, B10 or B11 QEMU item remains open |
| G2 | Aether shell runs under cage in QEMU; COSMIC is not built and panel/dock are inside the shell window | A COSMIC session on Linux and a session autostart entry | Build COSMIC after G1; add the shell autostart unit; test on a real display |
| G3 | AI packaging and AppArmor profile authored | Linux host, installed systemd units, AF_UNIX socket, AppArmor enforcement | Install `ai/packaging` on the G1 host and run the daemon/socket tests there |
| G10 | policy keys enforced in the engine only | systemd/portal/AppArmor enforcement points and a managed device to observe | Map each policy key to an OS mechanism, implement the agent, test on a device |
| G7 | Connect service tested between two loopback processes (B7), power/hardware against scripted data | Second machine, phone, battery, second display, GPU sensors | Run the hardware matrix on physical devices |
| G4 residual | Ed25519 verification implemented; envelopes arrive in local console state | HTTPS management service with pinned TLS, key provisioning/rotation, IdP tenant, remote-assistance transport | Implement/point at a server and IdP; provision the pinned key; test sign-in and policy download |
| G5 | builder produces a verified specification only; 19 Dec 2026 B10 built fresh ISO `c9ce2080…` from the B9 tree with the text and Calamares installers; it is unsigned and not bit-for-bit reproducible | Signing host/service, reproducible build check, PXE/USB deployment service | Produce and sign an artifact on isolated hosts; repeat the build to measure reproducibility; expose it through a deployment service |
| G8 | browser shell, planner, skills surface implemented | Sandboxed web engine, offline whisper/Piper models, COSMIC RemoteDesktop portal, model-driven planning | Choose and bundle an engine and voice models; gate screen control on the portal |
| G6 residual | builder refreshes from the console and fails closed | Deployment service that re-checks catalog/policy agreement at install | Implement the check in the G5 deployment service and test against a stale image |
| G9 | deb/Flatpak/update channel scripts authored; the live ISO exists with the B8 installer, but no package build or signing | Linux packaging toolchain (`flatpak`, `dpkg-deb`) and a signing key | Build installable packages on the G1 host and verify signatures |
| G11 | **Closed 8 December 2026:** top-level summary now states the current counts and status | — | Keep the summary updated with each milestone; this tracker remains the source of truth |
| M0 | **PASS**; evidence below | Nothing for this host | — |
| M6 | console, builder, catalog link and policy verification PASS/LIMITED | G4 transport, G5 signing/ISO, deployment service | Follow G4/G5 unblocks; no local simulation is acceptable |
| OR-01–OR-04, OR-07, OR-08 | **PASS** | — | — |
| OR-05, OR-09, OR-10, OR-11, OR-13 | Engine/authorization/records PASS; real telemetry, remote actions, exam enforcement, installs and OS policy enforcement LIMITED | Managed-device agent and transport; OS-layer hooks (G4/G10) | Implement the agent against the management service, then test on enrolled hardware |
| OR-06 | Trust rules PASS; Ed25519 verification PASS; transport/key distribution BLOCKED | Management server, key lifecycle, signing host | Deliver the G4 transport and key provisioning; then verify a server-signed envelope end to end |
| OR-12 | Configuration validation only | OIDC/SAML/LDAP provider and a sign-in callback | Stand up the IdP tenant; implement the redirect/callback session flow; test sign-in and sign-out |
| IB-09, IB-13 | Deployment records PASS; real progress/install BLOCKED | Installation transport, target devices, deployment service | Build the G5 deployment service and test on hardware |
| IB-10, IB-11 | IB-10: a bootable installable live ISO exists (18 Dec 2026 B8 repacked `c6376d7f…`) via scripts; Builder ISO generation is specification only. IB-11: signing not started | Signing host and Builder ISO-generation work | G1/G5 |

## Maintaining this document

- A feature may move to **PASS** only with a command in the evidence register.
- New requirements are added as rows before implementation, with their spec ID.
- `python scripts/check-roadmap.py` must pass in the repository gate; it fails
  when a cited specification, module, test or document disappears.
- `MISSION_LOG.md` keeps the chronological record; this file keeps the current
  state. When they disagree, the newest log entry wins until this file is
  reconciled.
- No requirement is deleted for convenience. Completed rows stay, and blocked
  rows stay blocked with their reason.
