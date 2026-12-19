# Runbook: preparing a Debian 13 build host

Purpose: turn one Debian 13 machine into the environment `scripts/build-iso.sh`
expects, so M1 can start. One script does the install; this page says how to get
a host, what the script changes, and what has actually been checked.

The script was executed on the WSL2 Debian 13.5 (trixie) host during Batch B2 on
17 December 2026: `bootstrap: 22 passed, 0 failed`, 35 resolved required
packages installed, `/dev/kvm` writable. The first version of this page was
written on Windows, where none of these packages exist; the table below now
records the real host run and the remaining static/archive checks. Evidence:
`release/b2-2026-12-17/host/bootstrap.log` and
`release/b2-2026-12-17/B2_REPORT.md`.

## Verification state

| Claim | Status | Evidence |
|---|---|---|
| Every apt package name is in trixie for amd64 | **PASS** | 61/61 names found in `dists/trixie/main/binary-amd64/Packages.gz` (68,824 packages, re-checked 11 December 2026; five X11/OpenGL headers added for the Aether shell; `sbsigntool` added for Secure Boot signing on 19 December 2026) |
| The script parses | **PASS** | `bash -n scripts/bootstrap-debian.sh` |
| The repository gate passes with it | **PASS** | `bash tests/run-all.sh` → 31 passed, 0 failed, 1 skipped after Secure Boot signing (2 AI symlink tests skipped on Windows); B9 recorded 30, B8 recorded 29, B6 recorded 28, B4 recorded 27 passed with 1 skipped, B3 recorded 26, B1/B2 recorded 25 |
| `--dry-run` mutates nothing | **PASS** (inspection) | every mutating command is wrapped in `run()` or sits in an `if [ "$DRY_RUN" -eq 0 ]` branch |
| A failed tool check exits non-zero | **PASS** (inspection) | `check()` counts failures; the script exits 1 when the count is non-zero. The same helper text was run in isolation and exited 1 on a false check |
| One unresolvable name does not abort the install | **PASS** (automated, real code path) | `tests/test_bootstrap.py` sources `scripts/bootstrap-debian.sh` and calls its `plan_packages()` with a stub `apt-cache` first on `PATH`: `just` is reported missing, the other required names still reach the install set, `syslinux-efi` and `libssl-dev` warn and skip, and the call returns 0. 2 tests, OK |
| Real `apt-cache` resolution on this host | **PASS** on WSL Debian 13.5 trixie (17 Dec 2026) | The bootstrap resolved and installed the required packages (`bootstrap: 22 passed, 0 failed`, 35 resolved required packages); on the Windows authoring host `apt-cache` is absent, and the names were verified against the archive `Packages.gz`, as recorded above. Evidence: `release/b2-2026-12-17/host/bootstrap.log` |
| shellcheck clean | **PASS** (Windows host) | ShellCheck 0.12.0 is installed in the local toolchain first on PATH for `tests/run-all.sh`; the gate prints `PASS  shellcheck: no warnings at severity warning` |
| The install itself | **PASS** on WSL Debian 13.5 trixie (17 Dec 2026) | `scripts/bootstrap-debian.sh` ran as root: `bootstrap: 22 passed, 0 failed`, 35 resolved required packages installed; log in `release/b2-2026-12-17/host/bootstrap.log` |
| Build host and QEMU boot (`--no-cosmic`) | **PASS in QEMU only** | B2 built clean-clone ISO `3718379b…` and post-fix ISO `8b9d117b…`; final ISO passed UEFI and BIOS boot, wizard, lock screen and `nomodeset` failure path in QEMU/KVM. No physical hardware was tested. Evidence: `release/b2-2026-12-17/B2_REPORT.md` |
| COSMIC builds with Debian's rustc 1.85.1 | **NOT TESTED** | requires the checkout and a full build |

No package name needed a correction: all 61 resolve in trixie main amd64. The
five X11/OpenGL development headers added on 11 December 2026 were checked
against the same index; `sbsigntool` was added for Secure Boot signing on
19 December 2026. The script also checks `sbsign` and `sbverify`. One
behaviour did change, from the earlier draft of the script: `just` was treated
as a soft install and is now a hard requirement, because the archive confirms it
as `just 1.40.0-1+b1` (amd64). The interactive confirmation prompt for
`--from-bookworm` was removed; the flag now requires `--yes`, so the script never
reads from stdin.

Selected versions from the index, recorded because they are what M1 will use:

| Package | Version | Arch |
|---|---|---|
| live-build | 1:20250505+deb13u1 | all |
| debootstrap | 1.0.141 | all |
| squashfs-tools | 1:4.6.1-1 | amd64 |
| xorriso | 1.5.6-1.2+b1 | amd64 |
| isolinux / syslinux | 3:6.04~git20190206.bf6db5b4+dfsg1-3.1 | all / amd64 |
| syslinux-efi | 3:6.04~git20190206.bf6db5b4+dfsg1-3.1 | all |
| grub-efi-amd64-bin | 2.12-9+deb13u4 | amd64 |
| qemu-system-x86 | 1:10.0.13+ds-0+deb13u1 | amd64 |
| ovmf | 2025.02-8+deb13u1 | all |
| just | 1.40.0-1+b1 | amd64 |
| cargo / rustc | 1.85.1+dfsg1-1+deb13u1 | amd64 |
| mold | 2.37.1+dfsg-1 | amd64 |
| libseat-dev | 0.9.1-1 | amd64 |
| libegl-dev | 1.7.0-1+b2 | amd64 |
| libclang-dev | 1:19.0-63 | amd64 |

To repeat the check:

```bash
curl -fsSL https://deb.debian.org/debian/dists/trixie/main/binary-amd64/Packages.gz |
    gzip -dc | awk '/^Package: /{print $2}' | sort -u
```

The index is fetched live over HTTPS, not shipped with the repository. Every
name was confirmed that way; none are unconfirmed, and none come from a suite
other than trixie.

## 1. Get a trixie host

Any of these works. Use a disposable VM or container, not a machine you care
about: the script installs packages as root.

| Option | Notes |
|---|---|
| Debian 13 netinst VM | Best fidelity. Give it 4+ vCPU, 12 GB RAM, 60 GB disk. |
| Debian 13 cloud image | `debian-13-genericcloud-amd64.qcow2`, same sizing. |
| Container on a Linux host | `docker run --privileged -it debian:trixie`; live-build needs `--privileged`. No KVM inside, so benchmarks will be TCG. |
| WSL2 | `wsl --install -d Debian` gives bookworm. Either import a trixie rootfs, or upgrade with `--from-bookworm --yes`. |

Check the release before anything else:

```bash
. /etc/os-release && echo "$PRETTY_NAME"   # must say Debian GNU/Linux 13 (trixie)
```

## 2. Run the bootstrap

From the repository root, as root:

```bash
sudo scripts/bootstrap-debian.sh
```

Variants:

```bash
scripts/bootstrap-debian.sh --dry-run             # print the plan, change nothing
sudo scripts/bootstrap-debian.sh --rustup         # rustup toolchain instead of apt rustc
sudo scripts/bootstrap-debian.sh --from-bookworm --yes
```

What it does, in order:

1. **Preflight.** Refuses anything that is not Debian amd64. Warns below 8 GB RAM
   (linking cosmic-applets) and stops below 20 GiB free on `/var`. Reports
   whether `/dev/kvm` is writable, because a TCG-only host cannot produce valid
   benchmark numbers.
2. **Sources.** Leaves trixie alone. With `--from-bookworm --yes` it backs up the
   existing source files, writes deb822 trixie and trixie-security entries, then
   runs `apt-get full-upgrade` with conffile prompts keeping the old files. That
   is a real in-place upgrade, with the usual risk; a fresh trixie image is
   preferable.
3. **Packages.** The 61 names checked above, in three groups. 34 required:
   live-build, debootstrap, squashfs-tools, xorriso, the syslinux and grub-efi
   packages named in `build/live/auto/config`, `sbsigntool` for Secure Boot
   signing, dosfstools, mtools, QEMU with OVMF, `just`, the compilers
   `build-iso.sh` preflights, and `libwayland-dev`.
   2 optional: `syslinux-efi` and `qemu-system-gui`. 23 dev: the `-dev`
   headers a COSMIC build needs first, plus the X11, XInput, cursor, RandR and
   OpenGL headers the Aether shell needs on Linux. `cargo` and `rustc` join
   the required group unless `--rustup` is used.

   Every name is resolved with `apt-cache show` after the index update. A name
   the index does not offer is printed once and left out of the install call, so
   one miss no longer aborts the group. A missing required name still fails the
   run, but at the verify step, after everything else is installed and with the
   name in the message. A missing optional or dev name is a warning and the run
   continues.

   Resolution is checked again after the install: the verify step runs
   `dpkg-query` over every resolved required name, so a package the index
   offered but apt did not install is reported there rather than at first use.
4. **Rust.** Debian's signed `cargo` and `rustc` by default. `--rustup` installs
   rustup system-wide under `/usr/local` (because the ISO build runs as root),
   with `RUST_TOOLCHAIN` (default `stable`) and a checkout's
   `rust-toolchain.toml` taking precedence. rustup-init is the official
   installer fetched over TLS and is not hash-pinned, which is one reason
   Debian's rustc is the default.
5. **Verify.** Runs every tool and reports PASS/FAIL: `lb`, `debootstrap`,
   `mksquashfs`, `xorriso`, the isolinux binary, the syslinux and grub module
   directories, `qemu-system-x86_64`, `qemu-img`, the OVMF firmware file,
   `cargo`, `rustc`, `just`, `mold`, `clang`, `pkg-config`, Python `tomllib`,
   `shellcheck`, Wayland headers, and `/dev/kvm`. Exits non-zero if any check
   fails.

It does not build anything, does not touch the repository, and does not add the
user to the `kvm` group. If `/dev/kvm` is not writable, run
`sudo usermod -aG kvm "$USER"` and start a new login session.

Re-running is safe: apt is idempotent, an existing rustup install is detected
before the installer runs, and a trixie host keeps its sources untouched.

## 3. The resolution test

`tests/test_bootstrap.py` is part of `bash tests/run-all.sh`. It writes a stub
`apt-cache` that reports `just` (required), `syslinux-efi` (optional) and
`libssl-dev` (dev) as absent, sources the real script, and calls
`plan_packages()` with that stub first on `PATH`. It asserts that the misses
are named, that the other required names still reach the install arrays, and
that the call exits 0. Running it directly:

```bash
python tests/test_bootstrap.py     # 2 tests, OK
```

The stub replaces `apt-cache` so the failure path stays deterministic; on the
Windows authoring host the real index could not be queried, while the WSL
Debian 13.5 trixie host does have apt and ran the real bootstrap install in B2.
That attempt and its result are in `MISSION_LOG.md`. The install itself never
runs in the test.

## 4. Start M1

```bash
bash tests/run-all.sh            # design, unit and syntax gates; no root
bash scripts/check-packages.sh   # every package name against the live archive
sudo scripts/build-iso.sh        # COSMIC from source, then lb build
scripts/vm-run.sh --disk         # 4 vCPU, 4 GB, VirtIO, UEFI if OVMF present
```

`build-iso.sh` runs both gates again before it builds, so a red gate stops the
ISO there rather than an hour later.

Batch B2 ran `LIVE_WORK=/srv/aetheros-b2-20261217/live bash
scripts/build-iso.sh --no-cosmic` on the WSL host. The clean-clone build and
the post-fix rebuild, gate results and ISO hash are in
`release/b2-2026-12-17/B2_REPORT.md`. The bootstrap does not build the image.

**Never ship the fwupdmgr stub.** `shell/src/bin/fwupdmgr-stub.rs` is a test
double for the firmware test. It is gated behind the `test-tools` cargo feature
and is not part of a plain `cargo build --release`, which is what
`scripts/build-shell.sh` runs. Run `bash scripts/check-release-artifacts.sh`
before packaging: it removes any stale stub, rebuilds the release set, fails if
`target/release` holds a `*fwupdmgr*` file, and confirms cargo refuses to build
the stub without the feature. The other repository's `build-iso.sh` stage that
installs `target/release/xdg-desktop-portal-cosmic` must not be extended to copy
the whole folder.

## 5. Expected first-run problems

These are known and are work, not surprises:

- **Missing `-dev` header.** COSMIC's `just build-release` names the header it
  wants; install the matching `lib*-dev` package and re-run. The bootstrap
  installs the common set, not every optional one.
- **Rust too old.** trixie ships rustc 1.85.1. If the build fails on an edition
  or feature, re-run the bootstrap with `--rustup`; a vendored
  `rust-toolchain.toml` then pins the version COSMIC expects.
- **Disk.** A COSMIC debug build plus a chroot plus an ISO can exceed 20 GiB.
  `df -h /var` after the first attempt, before blaming the build.
- **A package name no longer resolves.** The pre-check prints `required names
  not in the apt index: ...`, installs everything else, and verification fails
  on the affected tool. Find the current name in the archive and update the
  list.
- **TCG instead of KVM.** Everything still boots, but idle CPU and window-cycle
  results are not comparable to the gates. Label them TCG.

Record what actually happened in `MISSION_LOG.md` with the host, the commands
and the PASS/FAIL/BLOCKED result. If the bootstrap fails, keep the failing
check's output; a runbook that says "it worked" without the transcript is not
evidence.
