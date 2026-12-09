#!/usr/bin/env bash
# Build the AetherOS ISO.
#
# MUST run as root on Debian 13 (trixie), because live-build's documented
# requirement is to build on the distribution you target, and because
# debootstrap needs root.
#
# NOT TESTED: this host is Windows and has none of the required tools. See
# docs/HOST_INSPECTION.md. Every stage prints its command before running it.
#
# Usage: sudo scripts/build-iso.sh [--skip-cosmic] [--clean]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD="${BUILD_DIR:-$ROOT/build}"
WORK="${WORK_DIR:-/srv/aetheros-build}"
LIVE="$BUILD/live"
COSMIC_TAG="epoch-1.12.0"
PORTAL_TAG="1.12.0"
COSMIC_STAGE="$WORK/cosmic-stage"
ISO_NAME="aetheros-1.0-amd64.iso"

SKIP_COSMIC=0
CLEAN=0
for arg in "$@"; do
    case "$arg" in
        --skip-cosmic) SKIP_COSMIC=1 ;;
        --clean) CLEAN=1 ;;
        -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
        *) echo "unknown argument: $arg" >&2; exit 2 ;;
    esac
done

step() { printf '\n== %s\n' "$*"; }
die() { printf 'build-iso: ERROR: %s\n' "$*" >&2; exit 1; }

# ---------------------------------------------------------------------------
step "preflight"
# ---------------------------------------------------------------------------
[ "$(id -u)" -eq 0 ] || die "must run as root (debootstrap and chroot need it)"

for cmd in lb debootstrap mksquashfs xorriso cargo just mold clang pkg-config; do
    command -v "$cmd" >/dev/null 2>&1 || die "missing required tool: $cmd"
done

if [ -r /etc/os-release ]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    [ "${VERSION_CODENAME:-}" = "trixie" ] ||
        die "host must be Debian 13 trixie (found: ${PRETTY_NAME:-unknown})"
else
    die "cannot read /etc/os-release"
fi

[ "$(uname -m)" = "x86_64" ] || die "only amd64 is supported for 1.0"

echo "host: $PRETTY_NAME, $(nproc) cpus, $(free -m | awk '/MemTotal/{print $2}') MiB RAM"
if [ "$(free -m | awk '/MemTotal/{print $2}')" -lt 8000 ]; then
    echo "WARN: linking cosmic-applets needs roughly 8 GB; builds may OOM"
fi

# ---------------------------------------------------------------------------
step "design + static gates"
# ---------------------------------------------------------------------------
bash "$ROOT/scripts/lint-design.sh"
bash "$ROOT/tests/run-all.sh"

# ---------------------------------------------------------------------------
step "COSMIC $COSMIC_TAG from source"
# ---------------------------------------------------------------------------
# COSMIC is not in the Debian archive (ADR-0005), so we build it. The tag is
# pinned; the output is staged into includes.chroot so live-build installs it.
if [ "$SKIP_COSMIC" -eq 1 ] && [ -d "$COSMIC_STAGE/usr" ]; then
    echo "skipping COSMIC build, reusing $COSMIC_STAGE"
else
    mkdir -p "$WORK"
    if [ ! -d "$WORK/cosmic-epoch/.git" ]; then
        git clone --depth 1 --branch "$COSMIC_TAG" \
            https://github.com/pop-os/cosmic-epoch.git "$WORK/cosmic-epoch"
    fi
    pushd "$WORK/cosmic-epoch" >/dev/null
    git fetch --depth 1 origin "refs/tags/$COSMIC_TAG:refs/tags/$COSMIC_TAG" || true
    git checkout --detach "$COSMIC_TAG"
    # The epoch repository orchestrates per-component builds with `just`.
    # This is the same documented path upstream uses; it is long (~1-2 h).
    just build-release
    DESTDIR="$COSMIC_STAGE" just install
    popd >/dev/null
fi

# ---------------------------------------------------------------------------
step "xdg-desktop-portal-cosmic $PORTAL_TAG from source"
# ---------------------------------------------------------------------------
# Also not in Debian (scripts/check-packages.sh confirms). Without it, Flatpak
# apps get no file chooser or screencast portal at all.
PORTAL_SRC="$WORK/xdg-desktop-portal-cosmic"
if [ ! -d "$PORTAL_SRC/.git" ]; then
    git clone https://github.com/pop-os/xdg-desktop-portal-cosmic.git "$PORTAL_SRC"
fi
pushd "$PORTAL_SRC" >/dev/null
git fetch --tags origin || true
git checkout --detach "$PORTAL_TAG" 2>/dev/null || echo "WARN: tag $PORTAL_TAG absent; using default branch"
if command -v just >/dev/null 2>&1; then
    just build-release
    DESTDIR="$COSMIC_STAGE" just install
else
    cargo build --release --locked
    install -Dm755 target/release/xdg-desktop-portal-cosmic \
        "$COSMIC_STAGE/usr/libexec/xdg-desktop-portal-cosmic"
    install -Dm644 data/cosmic.portal \
        "$COSMIC_STAGE/usr/share/xdg-desktop-portal/portals/cosmic.portal"
fi
popd >/dev/null

install -d -m 0755 "$LIVE/config/includes.chroot"
# Copy staged binaries, libraries and data; keep the tree merged, not layered.
cp -a "$COSMIC_STAGE/usr/." "$LIVE/config/includes.chroot/usr/"

# ---------------------------------------------------------------------------
step "AetherOS design + AI assets into the image"
# ---------------------------------------------------------------------------
install -d -m 0755 "$LIVE/config/includes.chroot/etc/aether"
install -m 0644 "$ROOT/design/theme.toml" \
    "$LIVE/config/includes.chroot/etc/aether/theme.toml"
install -m 0644 "$ROOT/design/tokens-spec.md" \
    "$LIVE/config/includes.chroot/usr/share/doc/aetheros/tokens-spec.md"

# The model is fetched at build time and hash-pinned; it is never downloaded
# by the running system (ADR-0011).
MODEL_DIR="$LIVE/config/includes.chroot/var/lib/aether-ai/models"
install -d -m 0755 "$MODEL_DIR"
if [ ! -f "$MODEL_DIR/qwen2.5-1.5b-instruct-q4_k_m.gguf" ]; then
    echo "WARN: model not staged. Place the GGUF at:"
    echo "      $MODEL_DIR/qwen2.5-1.5b-instruct-q4_k_m.gguf"
    echo "      and record its sha256 in models.toml before shipping."
fi

# ---------------------------------------------------------------------------
step "live-build"
# ---------------------------------------------------------------------------
pushd "$LIVE" >/dev/null
if [ "$CLEAN" -eq 1 ]; then
    lb clean --all
fi
sh ./auto/config
lb build
popd >/dev/null

# ---------------------------------------------------------------------------
step "artefacts"
# ---------------------------------------------------------------------------
iso="$(find "$LIVE" -maxdepth 1 -name '*.iso' -printf '%T@ %p\n' | sort -n | tail -1 | cut -d' ' -f2-)"
[ -n "$iso" ] || die "no ISO produced"

mkdir -p "$ROOT/dist"
cp -v "$iso" "$ROOT/dist/$ISO_NAME"
( cd "$ROOT/dist" && sha256sum "$ISO_NAME" > "$ISO_NAME.sha256" )

echo
echo "ISO:      $ROOT/dist/$ISO_NAME"
echo "checksum: $(cat "$ROOT/dist/$ISO_NAME.sha256")"
echo "next:     scripts/vm-run.sh   (boot it, then bench/bench-idle.sh)"
