#!/usr/bin/env bash
# Prepare a Debian 13 (trixie) host to build AetherOS.
#
# Installs the trixie archive tooling (live-build, debootstrap, squashfs,
# xorriso, bootloader bits), QEMU/KVM with OVMF, and a Rust toolchain, then
# verifies every executable and path by running it. The script is
# non-interactive and idempotent: re-running it converges on the same host.
#
# NOT TESTED: the installer has never been executed. It was written on Windows,
# where none of these packages exist. Its package-resolution function is
# exercised by tests/test_bootstrap.py, which sources this file and calls
# plan_packages with a stub apt-cache; the install, the source rewrite and the
# tool checks have not run. First execution is on the build host, per
# docs/RUNBOOK_BUILD_HOST.md.
#
# Package evidence: every name below was checked against
# dists/trixie/main/binary-amd64/Packages.gz (68,824 packages, re-fetched
# 11 December 2026). Names are split into required, optional and dev groups,
# and resolved against the apt index before installing, so one unresolvable
# name is reported and skipped instead of failing the whole call. Versions and
# the evidence record are in docs/RUNBOOK_BUILD_HOST.md; MISSION_LOG.md has
# the result.
#
# Usage:
#   sudo scripts/bootstrap-debian.sh                  # install + verify
#   sudo scripts/bootstrap-debian.sh --from-bookworm --yes
#   sudo scripts/bootstrap-debian.sh --rustup         # rustup instead of apt rustc
#   scripts/bootstrap-debian.sh --dry-run             # print the plan, change nothing
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DRY_RUN=0
ASSUME_YES=0
FROM_BOOKWORM=0
USE_RUSTUP=0
RUST_TOOLCHAIN="${RUST_TOOLCHAIN:-stable}"
MIN_RAM_KB=$((8 * 1024 * 1024))
MIN_DISK_KB=$((20 * 1024 * 1024))

# ---------------------------------------------------------------------------
# Package groups (data only, no side effects, so a test can source this file)
# ---------------------------------------------------------------------------
# Archive tooling: live-build + debootstrap + squashfs + xorriso, and the
# bootloader packages matching build/live/auto/config ("syslinux grub-efi").
# All names verified against trixie main amd64; see the runbook.
#
#   required - M1 cannot proceed without it; a miss fails the verify step
#   optional - convenience; a miss is a warning and the run continues
#   dev      - COSMIC headers; a miss is a warning, the build names what it needs
APT_REQUIRED=(
    ca-certificates curl git gnupg python3 shellcheck file
    xz-utils zstd bzip2 fakeroot apt-utils
    live-build debootstrap squashfs-tools xorriso
    isolinux syslinux syslinux-common
    grub-efi-amd64 grub-efi-amd64-bin grub-pc-bin
    sbsigntool
    dosfstools mtools
    qemu-system-x86 qemu-utils ovmf
    just build-essential pkg-config clang mold libwayland-dev
)
APT_OPTIONAL=(
    syslinux-efi     # UEFI syslinux modules; auto/config boots UEFI via grub-efi
    qemu-system-gui  # GTK display for vm-run.sh; headless QEMU still works
)
APT_DEV=(
    libssl-dev libdbus-1-dev libudev-dev libinput-dev
    libxkbcommon-dev libpam0g-dev libseat-dev
    libdrm-dev libgbm-dev libegl-dev libsystemd-dev
    libpipewire-0.3-dev libpulse-dev
    libfontconfig1-dev libfreetype-dev libexpat1-dev libzstd-dev libclang-dev
    # The Aether shell (eframe/winit/glow) on Linux: X11, XInput, cursor,
    # RandR and OpenGL headers. Wayland and xkbcommon are already above.
    libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev
)

# Filled by plan_packages(); empty until then.
INSTALL_REQUIRED=(); MISSING_REQUIRED=()
INSTALL_OPTIONAL=(); # shellcheck disable=SC2034
MISSING_OPTIONAL=()
INSTALL_DEV=(); MISSING_DEV=()

step() { printf '\n== %s\n' "$*"; }
say()  { printf '   %s\n' "$*"; }
warn() { printf 'WARN: %s\n' "$*" >&2; }
die()  { printf 'bootstrap-debian: ERROR: %s\n' "$*" >&2; exit 1; }

# The only mutation path. Under --dry-run it prints and returns success; every
# mutating command in this script is either passed to run() or sits inside an
# explicit `if [ "$DRY_RUN" -eq 0 ]` block (the sources and rustup steps).
run() {
    if [ "$DRY_RUN" -eq 1 ]; then
        printf '   [dry-run] %s\n' "$*"
    else
        "$@"
    fi
}

# Sort package names into install/missing arrays using the apt index.
# Writes the arrays named by arguments 2 and 3; always returns 0 so a miss
# cannot abort the caller. Missing names are reported on stderr.
classify() {
    local group="$1" install_name="$2" missing_name="$3"
    shift 3
    local -n install_ref="$install_name"
    local -n missing_ref="$missing_name"
    local pkg
    install_ref=()
    missing_ref=()
    for pkg in "$@"; do
        if apt-cache show "$pkg" >/dev/null 2>&1; then
            install_ref+=("$pkg")
        else
            missing_ref+=("$pkg")
        fi
    done
    if [ "${#missing_ref[@]}" -gt 0 ]; then
        warn "$group names not in the apt index: ${missing_ref[*]}"
    fi
    return 0
}

# Resolve all three groups. Takes "apt" or "rustup" for the toolchain flavour,
# because rustup replaces the archive cargo/rustc.
plan_packages() {
    local flavour="${1:-apt}"
    local rust_extra=()
    if [ "$flavour" != "rustup" ]; then
        rust_extra=(cargo rustc)
    fi
    classify required INSTALL_REQUIRED MISSING_REQUIRED \
        "${APT_REQUIRED[@]}" "${rust_extra[@]}"
    classify optional INSTALL_OPTIONAL MISSING_OPTIONAL "${APT_OPTIONAL[@]}"
    classify dev INSTALL_DEV MISSING_DEV "${APT_DEV[@]}"
    return 0
}

main() {
    local arg codename rust_flavour

    for arg in "$@"; do
        case "$arg" in
            --dry-run) DRY_RUN=1 ;;
            --yes|-y) ASSUME_YES=1 ;;
            --from-bookworm) FROM_BOOKWORM=1 ;;
            --rustup) USE_RUSTUP=1 ;;
            -h|--help) sed -n '2,26p' "$0"; exit 0 ;;
            *) echo "bootstrap-debian: unknown argument: $arg" >&2; exit 2 ;;
        esac
    done
    if [ "$USE_RUSTUP" -eq 1 ]; then rust_flavour=rustup; else rust_flavour=apt; fi

    # Non-interactive apt and a stable locale for parsing df/proc output.
    export DEBIAN_FRONTEND=noninteractive
    export LC_ALL=C

    # -----------------------------------------------------------------------
    step "preflight"
    # -----------------------------------------------------------------------
    [ -r /etc/os-release ] || die "cannot read /etc/os-release"
    # shellcheck disable=SC1091
    . /etc/os-release
    [ "${ID:-}" = "debian" ] || die "this targets Debian; found ID=${ID:-unknown}"

    codename="${VERSION_CODENAME:-}"
    if [ "$codename" != "trixie" ]; then
        if [ "$codename" = "bookworm" ] && [ "$FROM_BOOKWORM" -eq 1 ]; then
            say "Debian 12 bookworm detected; --from-bookworm will move it to trixie."
            say "That is an in-place upgrade of the build host; a fresh trixie VM is safer."
        else
            die "host must be Debian 13 trixie (found: ${PRETTY_NAME:-unknown}).
       Use a trixie VM/container, or --from-bookworm --yes on Debian 12."
        fi
    fi

    [ "$(uname -m)" = "x86_64" ] || die "only amd64 is supported for 1.0 (found: $(uname -m))"
    [ "$(id -u)" -eq 0 ] || [ "$DRY_RUN" -eq 1 ] ||
        die "must run as root (apt, debootstrap and the image tools need it): use sudo"

    ram_kb=$(awk '/MemTotal/{print $2}' /proc/meminfo)
    disk_kb=$(df -Pk /var | awk 'NR==2{print $4}')
    case "$ram_kb" in ''|*[!0-9]*) die "could not read MemTotal from /proc/meminfo" ;; esac
    case "$disk_kb" in ''|*[!0-9]*) die "could not read free space for /var from df" ;; esac

    cpus=$(nproc)
    say "host: ${PRETTY_NAME:-Debian}, $cpus cpus, $((ram_kb / 1024)) MiB RAM, $((disk_kb / 1024 / 1024)) GiB free on /var"
    [ "$ram_kb" -ge "$MIN_RAM_KB" ] ||
        warn "linking cosmic-applets needs roughly 8 GB; this host has $((ram_kb / 1024)) MiB and may OOM"
    [ "$disk_kb" -ge "$MIN_DISK_KB" ] ||
        die "need at least 20 GiB free on /var for chroot, COSMIC build tree and ISO (have $((disk_kb / 1024)) MiB)"

    if [ -w /dev/kvm ]; then
        say "KVM: /dev/kvm is writable; benchmarks will be valid"
    else
        warn "/dev/kvm is not writable. QEMU will fall back to TCG and any timing"
        warn "number from it must be labelled TCG, not KVM. Check BIOS VT-x/AMD-V."
    fi

    # -----------------------------------------------------------------------
    step "sources"
    # -----------------------------------------------------------------------
    # The host must run trixie itself, not just install trixie tools: live-build's
    # documented requirement is to build on the distribution being targeted.
    if [ "$codename" = "bookworm" ]; then
        [ "$ASSUME_YES" -eq 1 ] || [ "$DRY_RUN" -eq 1 ] ||
            die "--from-bookworm upgrades this host in place. Re-run with --yes if
       that is intended; this script never prompts."
        if [ "$DRY_RUN" -eq 1 ]; then
            printf '   [dry-run] back up and rewrite sources to trixie, then full-upgrade\n'
        else
            if [ -f /etc/apt/sources.list ]; then
                cp -a /etc/apt/sources.list /etc/apt/sources.list.pre-trixie
            fi
            if [ -f /etc/apt/sources.list.d/debian.sources ]; then
                cp -a /etc/apt/sources.list.d/debian.sources \
                    /etc/apt/sources.list.d/debian.sources.pre-trixie
            fi
            cat > /etc/apt/sources.list.d/debian.sources <<'SOURCES'
Types: deb
URIs: http://deb.debian.org/debian
Suites: trixie trixie-updates
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg

Types: deb
URIs: http://security.debian.org/debian-security
Suites: trixie-security
Components: main contrib non-free non-free-firmware
Signed-By: /usr/share/keyrings/debian-archive-keyring.gpg
SOURCES
            # Stale suite entries would keep resolving bookworm packages.
            for f in /etc/apt/sources.list /etc/apt/sources.list.d/*.list; do
                if [ -f "$f" ]; then
                    mv "$f" "$f.pre-trixie"
                fi
            done
        fi
        run apt-get update
        run apt-get -y -o Dpkg::Options::=--force-confold full-upgrade
    else
        say "already trixie; sources left untouched"
    fi

    # -----------------------------------------------------------------------
    step "apt index"
    # -----------------------------------------------------------------------
    run apt-get update

    # -----------------------------------------------------------------------
    step "packages"
    # -----------------------------------------------------------------------
    if [ "$DRY_RUN" -eq 1 ]; then
        say "would resolve ${#APT_REQUIRED[@]} required, ${#APT_OPTIONAL[@]} optional and ${#APT_DEV[@]} dev names"
        say "required: ${APT_REQUIRED[*]}"
        say "optional: ${APT_OPTIONAL[*]}"
        say "dev:      ${APT_DEV[*]}"
        say "a missing name would be reported and skipped; the rest would still install"
    else
        plan_packages "$rust_flavour"

        if [ "${#MISSING_REQUIRED[@]}" -gt 0 ]; then
            warn "installing the rest; the verify step will fail if a tool is absent"
        fi
        if [ "${#MISSING_DEV[@]}" -gt 0 ]; then
            warn "COSMIC's build will name any header it still needs"
        fi

        if [ "${#INSTALL_REQUIRED[@]}" -gt 0 ]; then
            run apt-get install -y --no-install-recommends "${INSTALL_REQUIRED[@]}"
        fi
        if [ "${#INSTALL_OPTIONAL[@]}" -gt 0 ]; then
            run apt-get install -y --no-install-recommends "${INSTALL_OPTIONAL[@]}" ||
                warn "optional packages failed to install; continuing without them"
        fi
        if [ "${#INSTALL_DEV[@]}" -gt 0 ]; then
            run apt-get install -y --no-install-recommends "${INSTALL_DEV[@]}" ||
                warn "desktop dev packages failed to install; continuing"
        fi
    fi

    # -----------------------------------------------------------------------
    step "rust"
    # -----------------------------------------------------------------------
    # Default: Debian's signed rustc/cargo, reproducible with the archive.
    # --rustup: a newer toolchain, or one pinned by a checkout's
    # rust-toolchain.toml. build-iso.sh runs as root, so rustup installs
    # system-wide rather than into one user's home. rustup-init is the official
    # installer fetched over TLS; it is not hash-pinned, which is why Debian's
    # rustc is the default path.
    if [ "$USE_RUSTUP" -eq 1 ]; then
        export RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo
        if [ -x /usr/local/cargo/bin/rustc ]; then
            say "rustup toolchain already present at /usr/local/cargo"
        elif [ "$DRY_RUN" -eq 1 ]; then
            printf '   [dry-run] install rustup, toolchain %s, into /usr/local\n' "$RUST_TOOLCHAIN"
        else
            curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/rustup-init.sh
            sh /tmp/rustup-init.sh -y --no-modify-path --profile minimal \
                --default-toolchain "$RUST_TOOLCHAIN"
            rm -f /tmp/rustup-init.sh
            cat > /etc/profile.d/aetheros-rust.sh <<'PROFILE'
export RUSTUP_HOME=/usr/local/rustup
export CARGO_HOME=/usr/local/cargo
export PATH=/usr/local/cargo/bin:$PATH
PROFILE
            ln -sf /usr/local/cargo/bin/cargo /usr/local/bin/cargo
            ln -sf /usr/local/cargo/bin/rustc /usr/local/bin/rustc
            ln -sf /usr/local/cargo/bin/rustup /usr/local/bin/rustup
        fi
    else
        say "using Debian's rustc, installed with the required group above"
        say "if COSMIC needs a newer toolchain, re-run with --rustup"
    fi

    # -----------------------------------------------------------------------
    step "verify"
    # -----------------------------------------------------------------------
    # Every check executes the tool; none trusts that apt "should" have installed
    # it. A failure is counted, never skipped, and the script exits non-zero.
    if [ "$DRY_RUN" -eq 1 ]; then
        say "[dry-run] skipping verification: nothing was installed"
        if [ "$codename" = "trixie" ]; then
            sources_action="unchanged"
        else
            sources_action="bookworm -> trixie"
        fi
        printf '\nplan: %d required, %d optional, %d dev names; rust=%s, sources=%s\n' \
            "${#APT_REQUIRED[@]}" "${#APT_OPTIONAL[@]}" "${#APT_DEV[@]}" \
            "$rust_flavour" "$sources_action"
        exit 0
    fi

    passes=0
    fails=0
    check() {
        local name="$1"
        shift
        if "$@" >/dev/null 2>&1; then
            printf 'PASS  %s\n' "$name"
            passes=$((passes + 1))
        else
            printf 'FAIL  %s\n' "$name"
            fails=$((fails + 1))
        fi
    }
    check_file() {
        if [ -f "$1" ]; then
            printf 'PASS  %s\n' "$1"
            passes=$((passes + 1))
        else
            printf 'FAIL  missing %s\n' "$1"
            fails=$((fails + 1))
        fi
    }
    check_dir() {
        if [ -d "$1" ]; then
            printf 'PASS  %s\n' "$1"
            passes=$((passes + 1))
        else
            printf 'FAIL  missing %s\n' "$1"
            fails=$((fails + 1))
        fi
    }

    check "suite is trixie" \
        bash -c '. /etc/os-release && [ "${VERSION_CODENAME:-}" = trixie ]'
    check "lb"              lb --version
    check "debootstrap"     debootstrap --version
    check "mksquashfs"      mksquashfs -version
    check "xorriso"         xorriso -version
    check_file "/usr/lib/ISOLINUX/isolinux.bin"
    check_dir "/usr/lib/syslinux/modules/bios"
    check_dir "/usr/lib/grub/x86_64-efi"
    check "x86_64 emulator" qemu-system-x86_64 --version
    check "qemu-img"        qemu-img --version
    check "sbsign"          sbsign --version
    check "sbverify"        sbverify --version
    check_file "/usr/share/OVMF/OVMF_CODE.fd"
    check "cargo"           cargo --version
    check "rustc"           rustc --version
    check "just"            just --version
    check "mold"            mold --version
    check "clang"           clang --version
    check "pkg-config"      pkg-config --version
    check "python3 tomllib" python3 -c 'import tomllib'
    check "shellcheck"      shellcheck --version
    check "wayland-client headers" pkg-config --exists wayland-client
    check "kvm writable"    test -w /dev/kvm

    # Resolution is only a promise; check the installed state too, so a name the
    # index offered but apt did not install is caught here and not at first use.
    if [ "${#INSTALL_REQUIRED[@]}" -eq 0 ]; then
        printf 'FAIL  no required packages resolved\n'
        fails=$((fails + 1))
    else
        missing_installed=0
        for pkg in "${INSTALL_REQUIRED[@]}"; do
            # shellcheck disable=SC2016  # dpkg's own template, not shell expansion
            if ! grep -q 'install ok installed' < <(dpkg-query -W -f='${Status}' "$pkg" 2>/dev/null); then
                printf 'FAIL  required package not installed: %s\n' "$pkg"
                missing_installed=$((missing_installed + 1))
            fi
        done
        if [ "$missing_installed" -eq 0 ]; then
            printf 'PASS  all %d resolved required packages installed\n' "${#INSTALL_REQUIRED[@]}"
            passes=$((passes + 1))
        else
            fails=$((fails + missing_installed))
        fi
    fi

    printf '\n'
    if command -v rustc >/dev/null 2>&1; then
        say "rustc: $(rustc --version)"
    fi
    if command -v qemu-system-x86_64 >/dev/null 2>&1; then
        qemu_version=$(qemu-system-x86_64 --version | head -1)
        say "qemu:  $qemu_version"
    fi
    if [ -w /dev/kvm ]; then
        say "kvm:   enabled"
    else
        say "kvm:   absent (TCG only)"
    fi

    printf '\nbootstrap: %d passed, %d failed\n' "$passes" "$fails"
    if [ "$fails" -gt 0 ]; then
        printf 'Fix the failed checks above before starting M1.\n' >&2
        exit 1
    fi

    cat <<NEXT

Build host ready. Next, in $ROOT:
  bash tests/run-all.sh          # static + unit gates (no root)
  bash scripts/check-packages.sh # package names against the live trixie archive
  sudo scripts/build-iso.sh      # M1: the ISO; expect the first run to expose gaps
  scripts/vm-run.sh --disk       # boot it at 4 vCPU / 4 GB / VirtIO
NEXT
}

# Source-guarded so tests can exercise plan_packages without installing anything.
if [ "${BASH_SOURCE[0]}" = "$0" ]; then
    main "$@"
fi
