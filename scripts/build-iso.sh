#!/usr/bin/env bash
set -euo pipefail

ROOT="."
BUILD="${BUILD_DIR:-$ROOT/build}"
WORK="${WORK_DIR:-/srv/aetheros-build}"
LIVE="$BUILD/live"
COSMIC_TAG="epoch-1.12.0"
PORTAL_TAG="1.12.0"
COSMIC_STAGE="$WORK/cosmic-stage"
ISO_NAME="aetheros-0.0.1-amd64.iso"

SKIP_COSMIC=0
CLEAN=0
NO_COSMIC=0
SIGN=0
for arg in "$@"; do
    case "$arg" in
        --skip-cosmic) SKIP_COSMIC=1 ;;
        --no-cosmic) NO_COSMIC=1 ;;
        --clean) CLEAN=1 ;;
        --sign) SIGN=1 ;;
        *) echo "unknown argument: $arg" >&2; exit 2 ;;
    esac
done

step() { printf '\n== %s\n' "$*"; }
die() { printf 'build-iso: ERROR: %s\n' "$*" >&2; exit 1; }

check_shell_binary() {
    bin="$1"
    where="$2"
    [ -f "$bin" ] || die "$where: no binary at $bin"
    [ -x "$bin" ] || die "$where: $bin is not executable"
    size=$(stat -c %s "$bin")
    [ "$size" -gt 20000000 ] || die "$where: $bin is only $size bytes, so it is truncated"
    grep -q 'ELF 64-bit LSB' < <(file -b "$bin") || die "$where: $bin is not a complete ELF ($(file -b "$bin"))"
    "$bin" --dump-theme >/dev/null 2>&1 || die "$where: $bin does not run (--dump-theme failed)"
}

# Byte-for-byte identity with the binary cargo produced. A binary that still
# parses as ELF can have bytes missing from the middle, and the loader then
# segfaults on the first bad section (status 139). The 14 December image failed
# exactly this way, so every copy is compared by hash, not only by type.
check_shell_same() {
    bin="$1"
    where="$2"
    [ -f "$bin" ] || die "$where: no binary at $bin"
    got=$(sha256sum "$bin" | cut -d' ' -f1)
    [ "$got" = "$SHELL_SHA" ] ||
        die "$where: hash $got does not match the built shell $SHELL_SHA"
}

step "preflight"
[ "$(id -u)" -eq 0 ] || die "must run as root (debootstrap and chroot need it)"
for cmd in lb debootstrap mksquashfs xorriso cargo just mold clang pkg-config file sha256sum curl dpkg-deb; do
    command -v "$cmd" >/dev/null 2>&1 || die "missing required tool: $cmd"
done
if [ -r /etc/os-release ]; then
    . /etc/os-release
    [ "${VERSION_CODENAME:-}" = "trixie" ] || die "host must be Debian 13 trixie (found: ${PRETTY_NAME:-unknown})"
else
    die "cannot read /etc/os-release"
fi
[ "$(uname -m)" = "x86_64" ] || die "only amd64 is supported for 1.0"

MEM_MIB=$(awk '/^MemTotal:/{print int($2/1024)}' /proc/meminfo)
echo "host: ${PRETTY_NAME:-unknown}, $(nproc) cpus, $MEM_MIB MiB RAM"
[ "$MEM_MIB" -lt 8000 ] && echo "WARN: linking cosmic-applets needs roughly 8 GB; builds may OOM"

step "design + static gates"
bash "$ROOT/scripts/check-boot-assets.sh"
bash "$ROOT/scripts/lint-design.sh"

step "Aether shell"
SHELL_DIR="$ROOT/shell"
SHELL_BIN="$SHELL_DIR/target/release/aether-shell"
LOCKED=()
[ -f "$SHELL_DIR/Cargo.lock" ] && LOCKED=(--locked)
(
    cd "$SHELL_DIR"
    cargo build --release "${LOCKED[@]}"
)
[ -x "$SHELL_BIN" ] || die "shell build produced no executable at $SHELL_BIN"
grep -q 'ELF 64-bit LSB.*x86-64' < <(file -b "$SHELL_BIN") ||
    die "$SHELL_BIN is not an amd64 Linux executable: $(file -b "$SHELL_BIN")"
check_shell_binary "$SHELL_BIN" "shell build"
SHELL_SHA=$(sha256sum "$SHELL_BIN" | cut -d' ' -f1)
echo "shell sha256: $SHELL_SHA"

INSTALLED_SHELL="$LIVE/config/includes.chroot/usr/bin/aether-shell"
install -Dm755 "$SHELL_BIN" "$INSTALLED_SHELL"
check_shell_binary "$INSTALLED_SHELL" "shell in includes.chroot"
check_shell_same "$INSTALLED_SHELL" "shell in includes.chroot"

step "Aether Connect service"
CONNECT_DIR="$ROOT/services/aether-connect"
CONNECT_BIN="$CONNECT_DIR/target/release/aether-connect"
(
    cd "$CONNECT_DIR"
    cargo build --release --locked
)
[ -x "$CONNECT_BIN" ] || die "connect build produced no executable at $CONNECT_BIN"
grep -q 'ELF 64-bit LSB.*x86-64' < <(file -b "$CONNECT_BIN") ||
    die "$CONNECT_BIN is not an amd64 Linux executable: $(file -b "$CONNECT_BIN")"
"$CONNECT_BIN" --version >/dev/null 2>&1 || die "$CONNECT_BIN does not run (--version failed)"
CONNECT_SHA=$(sha256sum "$CONNECT_BIN" | cut -d' ' -f1)
echo "aether-connect sha256: $CONNECT_SHA"
INSTALLED_CONNECT="$LIVE/config/includes.chroot/usr/bin/aether-connect"
install -Dm755 "$CONNECT_BIN" "$INSTALLED_CONNECT"
[ "$(sha256sum "$INSTALLED_CONNECT" | cut -d' ' -f1)" = "$CONNECT_SHA" ] ||
    die "aether-connect in includes.chroot does not match the built binary"

step "full test gate"
bash "$ROOT/tests/run-all.sh"

step "COSMIC (only when built)"
if [ "$NO_COSMIC" -eq 1 ]; then
    echo "--no-cosmic: building the core image without COSMIC."
    echo "  The session wrapper /usr/bin/aether-session runs the Aether shell"
    echo "  under cage. This is the documented first-boot fallback."
elif [ "$SKIP_COSMIC" -eq 1 ]; then
    [ -d "$COSMIC_STAGE/usr" ] || die "no staged COSMIC exists at $COSMIC_STAGE"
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
    just build-release
    DESTDIR="$COSMIC_STAGE" just install
    popd >/dev/null
fi

PORTAL_SRC="$WORK/xdg-desktop-portal-cosmic"
if [ "$NO_COSMIC" -eq 1 ]; then
    echo "--no-cosmic: skipping xdg-desktop-portal-cosmic"
elif [ ! -d "$PORTAL_SRC/.git" ]; then
    git clone --depth 1 --branch "$PORTAL_TAG" \
        https://github.com/pop-os/xdg-desktop-portal-cosmic.git "$PORTAL_SRC" ||
        die "cannot clone xdg-desktop-portal-cosmic at tag $PORTAL_TAG"
fi
if [ "$NO_COSMIC" -eq 0 ]; then
    pushd "$PORTAL_SRC" >/dev/null
    git checkout --detach "$PORTAL_TAG" ||
        die "portal checkout is not at pinned tag $PORTAL_TAG"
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
    install -d -m 0755 "$LIVE/config/includes.chroot/usr"
    [ -d "$COSMIC_STAGE/usr" ] || die "COSMIC stage has no usr/ tree: $COSMIC_STAGE"
    cp -a "$COSMIC_STAGE/usr/." "$LIVE/config/includes.chroot/usr/"
fi

step "AetherOS design + AI assets into the image"
install -Dm644 "$ROOT/design/theme.toml" \
    "$LIVE/config/includes.chroot/etc/aether/theme.toml"
install -Dm644 "$ROOT/design/materials.toml" \
    "$LIVE/config/includes.chroot/etc/aether/materials.toml"
install -Dm644 "$ROOT/design/tokens-spec.md" \
    "$LIVE/config/includes.chroot/usr/share/doc/aetheros/tokens-spec.md"

MODEL_DIR="$LIVE/config/includes.chroot/var/lib/aether-ai/models"
install -d -m 0755 "$MODEL_DIR"
if [ ! -f "$MODEL_DIR/qwen2.5-1.5b-instruct-q4_k_m.gguf" ]; then
    echo "WARN: model not staged. Place the GGUF at:"
    echo "      $MODEL_DIR/qwen2.5-1.5b-instruct-q4_k_m.gguf"
    echo "      and record its sha256 in models.toml before shipping."
fi

step "image contents check"
for rel in \
    usr/bin/aether-shell \
    etc/aether/theme.toml \
    etc/aether/materials.toml \
    etc/xdg/autostart/aether-shell.desktop \
    usr/bin/aether-connect \
    usr/bin/aether-rescue \
    usr/bin/aether-installer \
    usr/bin/aether-installer-launcher \
    usr/lib/aether/calamares-post.sh \
    usr/lib/aether/display-check.sh \
    usr/lib/aether/shell-loop \
    usr/lib/aether/greeter \
    etc/xdg/labwc/rc.xml \
    etc/xdg/labwc/autostart \
    etc/xdg/labwc/environment \
    usr/share/themes/Aether/labwc/themerc \
    etc/calamares/settings.conf \
    usr/share/applications/aether-installer.desktop \
    usr/share/applications/aether-shell.desktop; do
    [ -e "$LIVE/config/includes.chroot/$rel" ] ||
        die "image is missing $rel"
done
echo "shell, connect service, theme and session entry are in the image"

step "Neritium music player (pinned release)"
NERITIUM_VERSION="1.2.29"
NERITIUM_FILE="Neritium-${NERITIUM_VERSION}.deb"
NERITIUM_URL="https://github.com/Neritium/neritium-releases/releases/download/v${NERITIUM_VERSION}/${NERITIUM_FILE}"
NERITIUM_SHA256="5743d0599a81e01d5bc5c99342281654da5a09dd7ec22463401eb0c4c01dc0a0"
NERITIUM_CACHE="${NERITIUM_CACHE:-$WORK/downloads/${NERITIUM_FILE}}"
NERITIUM_DEB="$LIVE/config/packages.chroot/${NERITIUM_FILE}"
mkdir -p "$(dirname "$NERITIUM_CACHE")" "$LIVE/config/packages.chroot"
if [ ! -f "$NERITIUM_CACHE" ]; then
    download_tmp="${NERITIUM_CACHE}.part"
    rm -f "$download_tmp"
    curl --fail --location --retry 3 --connect-timeout 20 --max-time 240 \
        "$NERITIUM_URL" --output "$download_tmp" ||
        die "could not download Neritium ${NERITIUM_VERSION}"
    printf '%s  %s\n' "$NERITIUM_SHA256" "$download_tmp" | sha256sum --check --status ||
        die "Neritium ${NERITIUM_VERSION} download failed SHA-256 verification"
    mv "$download_tmp" "$NERITIUM_CACHE"
fi
printf '%s  %s\n' "$NERITIUM_SHA256" "$NERITIUM_CACHE" | sha256sum --check --status ||
    die "cached Neritium package has the wrong SHA-256"
NERITIUM_PACKAGE="$(dpkg-deb --field "$NERITIUM_CACHE" Package)"
NERITIUM_DEB_VERSION="$(dpkg-deb --field "$NERITIUM_CACHE" Version)"
NERITIUM_ARCH="$(dpkg-deb --field "$NERITIUM_CACHE" Architecture)"
case "$NERITIUM_DEB_VERSION" in
    "${NERITIUM_VERSION}"|"${NERITIUM_VERSION}-"*|"${NERITIUM_VERSION}~"*) ;;
    *) die "Neritium package version mismatch: expected ${NERITIUM_VERSION}, found ${NERITIUM_DEB_VERSION}" ;;
esac
case "$NERITIUM_ARCH" in
    amd64|all) ;;
    *) die "Neritium package architecture is ${NERITIUM_ARCH}, expected amd64 or all" ;;
esac
NERITIUM_DESKTOP_REL="$(dpkg-deb --contents "$NERITIUM_CACHE" | awk '$NF ~ /^\.\/usr\/share\/applications\/[^/]+\.desktop$/ { sub(/^\.\//, "/", $NF); print $NF; exit }')"
[ -n "$NERITIUM_DESKTOP_REL" ] || die "Neritium package has no /usr/share/applications desktop entry"
install -m 0644 "$NERITIUM_CACHE" "$NERITIUM_DEB"
NERITIUM_SHA_ACTUAL="$(sha256sum "$NERITIUM_DEB" | cut -d' ' -f1)"
install -D -m 0644 /dev/null "$LIVE/config/includes.chroot/usr/share/aetheros/neritium-package.info"
{
    printf 'Package=%s\n' "$NERITIUM_PACKAGE"
    printf 'Version=%s\n' "$NERITIUM_DEB_VERSION"
    printf 'Architecture=%s\n' "$NERITIUM_ARCH"
    printf 'Desktop=%s\n' "$NERITIUM_DESKTOP_REL"
    printf 'SHA256=%s\n' "$NERITIUM_SHA_ACTUAL"
} > "$LIVE/config/includes.chroot/usr/share/aetheros/neritium-package.info"
echo "Neritium ${NERITIUM_DEB_VERSION} staged as a checksum-verified local package (${NERITIUM_PACKAGE})."

step "live-build"
LIVE_WORK="${LIVE_WORK:-/srv/aetheros-live}"
case "$LIVE_WORK" in
    /mnt/*|/c/*) die "LIVE_WORK must be on a native Linux filesystem, got $LIVE_WORK" ;;
esac

if [ "$CLEAN" -eq 1 ]; then
    rm -rf "$LIVE_WORK"
fi
mkdir -p "$LIVE_WORK"

# Copy only the files the live-build needs, installed from their known-good
# source, so the Aether shell is never half-copied into the work tree. The
# 14 December build shipped a 490-byte-short shell because the work tree was
# made from a full "cp -a" of the live tree through a write that was in flight.
for item in config auto; do
    [ -e "$LIVE/$item" ] || die "the live tree has no $item: $LIVE/$item"
    rm -rf -- "${LIVE_WORK:?}/$item"
    cp -a "$LIVE/$item" "$LIVE_WORK/$item"
done
# Optional extras: copy them when they exist. An unconditional cp of a file
# that is not in the tree stopped the whole build at this line (14 December).
for item in filesystem.packages packages.chroot includes.chroot build; do
    [ -e "$LIVE/$item" ] || continue
    rm -rf -- "${LIVE_WORK:?}/$item"
    cp -a "$LIVE/$item" "$LIVE_WORK/$item"
done
# live-build skips a stage while its marker exists in .build. The live tree is
# copied fresh on every run, so clear the chroot and binary markers: package
# lists, includes, hooks and the ISO must use the current files, not a stale
# chroot from an earlier build.
rm -f "$LIVE_WORK"/.build/chroot_* "$LIVE_WORK"/.build/binary_* 2>/dev/null || true

# Install the release shell last so it is the most recent write and cannot be
# half-read by the copy above. The post-build mount check is the final proof.
install -Dm755 "$INSTALLED_SHELL" "$LIVE_WORK/config/includes.chroot/usr/bin/aether-shell"
check_shell_binary "$LIVE_WORK/config/includes.chroot/usr/bin/aether-shell" "shell in live work tree"
check_shell_same "$LIVE_WORK/config/includes.chroot/usr/bin/aether-shell" "shell in live work tree"
# The connect service is a Linux binary built above; install it last and check
# its hash like the shell.
install -Dm755 "$INSTALLED_CONNECT" "$LIVE_WORK/config/includes.chroot/usr/bin/aether-connect"
[ "$(sha256sum "$LIVE_WORK/config/includes.chroot/usr/bin/aether-connect" | cut -d' ' -f1)" = "$CONNECT_SHA" ] ||
    die "aether-connect in live work tree does not match the built binary"

chmod +x "$LIVE_WORK/config/hooks/live/"*.hook.chroot 2>/dev/null || true
chmod +x "$LIVE_WORK/config/hooks/live/"*.hook.binary 2>/dev/null || true
chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-session" 2>/dev/null || true
chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-doctor" 2>/dev/null || true
chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-connect" 2>/dev/null || true
chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-rescue" 2>/dev/null || true
chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-installer" 2>/dev/null || true
chmod +x "$LIVE_WORK/config/includes.chroot/usr/bin/aether-installer-launcher" 2>/dev/null || true
chmod +x "$LIVE_WORK/config/includes.chroot/usr/lib/aether/calamares-post.sh" 2>/dev/null || true
chmod +x "$LIVE_WORK/config/includes.chroot/usr/lib/aether/greeter" 2>/dev/null || true

# Strip CR from the text files only. The old pattern also matched
# */usr/bin/aether-* and so ran sed -i over the 23 MB aether-shell binary: sed
# reads it as text, deletes every CR that sits before a newline byte, and
# rewrites the file 496 bytes shorter. The result still looked like an ELF but
# segfaulted on load, which is the "cage exited with status 139" failure.
find "$LIVE_WORK" -type f \( -name '*.sh' -o -name 'config' -o -name '*.hook.chroot' -o -name '*.hook.binary' \) \
    -exec sed -i 's/\r$//' {} +
for f in "$LIVE_WORK/config/includes.chroot/usr/bin/aether-session" \
         "$LIVE_WORK/config/includes.chroot/usr/bin/aether-doctor" \
         "$LIVE_WORK/config/includes.chroot/usr/bin/aether-rescue" \
         "$LIVE_WORK/config/includes.chroot/usr/bin/aether-installer" \
         "$LIVE_WORK/config/includes.chroot/usr/bin/aether-installer-launcher"; do
    [ -f "$f" ] && sed -i 's/\r$//' "$f"
done
check_shell_same "$LIVE_WORK/config/includes.chroot/usr/bin/aether-shell" \
    "shell after the line-ending cleanup"

pushd "$LIVE_WORK" >/dev/null
if [ "$CLEAN" -eq 1 ]; then
    lb clean --all
fi
sh ./auto/config
lb bootstrap
lb chroot
lb binary
popd >/dev/null

step "artefacts"
iso="$(find "$LIVE" "$LIVE_WORK" -maxdepth 1 -name '*.iso' -printf '%T@ %p\n' 2>/dev/null | sort -n | tail -1 | cut -d' ' -f2-)"
[ -n "$iso" ] || die "no ISO produced"

mkdir -p "$ROOT/dist"
# Never overwrite a previous ISO silently: keep it and its checksum in a dated
# backup folder inside dist/ before the new image takes the standard name.
if [ -f "$ROOT/dist/$ISO_NAME" ]; then
    BACKUP_DIR="$ROOT/dist/previous-build-$(date -u +%Y%m%dT%H%M%SZ)"
    mkdir -p "$BACKUP_DIR"
    mv "$ROOT/dist/$ISO_NAME" "$BACKUP_DIR/$ISO_NAME"
    if [ -f "$ROOT/dist/$ISO_NAME.sha256" ]; then
        mv "$ROOT/dist/$ISO_NAME.sha256" "$BACKUP_DIR/$ISO_NAME.sha256"
    fi
    echo "previous ISO moved to $BACKUP_DIR/$ISO_NAME"
fi
cp -v "$iso" "$ROOT/dist/$ISO_NAME"
( cd "$ROOT/dist" && sha256sum "$ISO_NAME" > "$ISO_NAME.sha256" )

bash "$ROOT/scripts/check-iso.sh" "$ROOT/dist/$ISO_NAME"

ISO_MNT="$(mktemp -d)"
SQ_MNT="$(mktemp -d)"
trap 'umount "$SQ_MNT" 2>/dev/null; umount "$ISO_MNT" 2>/dev/null; rmdir "$SQ_MNT" "$ISO_MNT" 2>/dev/null' EXIT
mount -o loop,ro "$ROOT/dist/$ISO_NAME" "$ISO_MNT" || die "cannot mount $ISO_NAME"
mount -o loop,ro "$ISO_MNT/live/filesystem.squashfs" "$SQ_MNT" || die "cannot mount the squashfs"
check_shell_binary "$SQ_MNT/usr/bin/aether-shell" "shell inside $ISO_NAME"
check_shell_same "$SQ_MNT/usr/bin/aether-shell" "shell inside $ISO_NAME"
[ "$(sha256sum "$SQ_MNT/usr/bin/aether-session" | cut -d' ' -f1)" = \
  "$(sha256sum "$LIVE_WORK/config/includes.chroot/usr/bin/aether-session" | cut -d' ' -f1)" ] ||
    die "the session wrapper inside $ISO_NAME is not the one that was built"
[ "$(sha256sum "$SQ_MNT/usr/bin/aether-doctor" | cut -d' ' -f1)" = \
  "$(sha256sum "$LIVE_WORK/config/includes.chroot/usr/bin/aether-doctor" | cut -d' ' -f1)" ] ||
    die "the doctor inside $ISO_NAME is not the one that was built"
[ -x "$SQ_MNT/usr/bin/aether-doctor" ] || die "the doctor is missing or not executable inside $ISO_NAME"
[ -r "$SQ_MNT/usr/lib/aether/display-check.sh" ] || die "the display check is missing inside $ISO_NAME"
# The kernel must know AMD GC 11.5.3 (Radeon 840M, Ryzen AI 7 445): the trixie
# 6.12 kernel does not, and the desktop then has no display device at all.
amdgpu_ko=$(find "$SQ_MNT/usr/lib/modules" -name 'amdgpu.ko*' | head -n 1)
[ -n "$amdgpu_ko" ] || die "amdgpu is missing inside $ISO_NAME"
case "$amdgpu_ko" in
    *.xz) xz -dc "$amdgpu_ko" ;;
    *.zst) zstd -dcq "$amdgpu_ko" ;;
    *) cat "$amdgpu_ko" ;;
esac | grep -a 'amdgpu/gc_11_5_3_' >/dev/null ||
    die "the kernel inside $ISO_NAME has no AMD GC 11.5.3 support ($amdgpu_ko)"
ls "$SQ_MNT"/usr/lib/firmware/amdgpu/gc_11_5_3_me.bin* >/dev/null 2>&1 ||
    die "AMD GC 11.5.3 firmware is missing inside $ISO_NAME"
ls "$SQ_MNT"/usr/lib/firmware/amdgpu/dcn_3_6_dmcub.bin* >/dev/null 2>&1 ||
    die "AMD DCN 3.6 display firmware is missing inside $ISO_NAME"
# Mesa before 26 compiles radeonsi shaders with LLVM 19, which rejects gfx1153
# (Radeon 840M): no OpenGL, no shell, a black screen. Mesa 26 uses ACO.
mesa_ver=$(dpkg-query --admindir="$SQ_MNT/var/lib/dpkg" -W -f='${Version}' mesa-libgallium 2>/dev/null || true)
case "$mesa_ver" in
    2[6-9].*|[3-9][0-9].*) ;;
    *) die "Mesa '$mesa_ver' inside $ISO_NAME is older than 26: radeonsi cannot drive the Radeon 840M (gfx1153)" ;;
esac
# The radeonsi in the image must know gfx1153 and compile with ACO by default
# (its AMD_DEBUG option list has "usellvm" only when ACO is the default), and
# RADV must know gfx1153 too.
gallium=$(ls "$SQ_MNT"/usr/lib/x86_64-linux-gnu/libgallium-*.so 2>/dev/null | head -n 1)
[ -n "$gallium" ] || die "libgallium is missing inside $ISO_NAME"
grep -ac 'gfx1153' "$gallium" >/dev/null || die "radeonsi inside $ISO_NAME does not know gfx1153"
grep -ac 'usellvm' "$gallium" >/dev/null || die "radeonsi inside $ISO_NAME does not use ACO by default"
grep -ac 'gfx1153' "$SQ_MNT/usr/lib/x86_64-linux-gnu/libvulkan_radeon.so" >/dev/null ||
    die "RADV inside $ISO_NAME does not know gfx1153"
# NetworkManager has no Wi-Fi without wpa_supplicant.
[ -x "$SQ_MNT/usr/sbin/wpa_supplicant" ] || die "wpa_supplicant is missing inside $ISO_NAME"
[ -x "$SQ_MNT/usr/bin/aether-rescue" ] || die "aether-rescue is missing or not executable inside $ISO_NAME"
[ "$(sha256sum "$SQ_MNT/usr/bin/aether-rescue" | cut -d' ' -f1)" = \
  "$(sha256sum "$LIVE_WORK/config/includes.chroot/usr/bin/aether-rescue" | cut -d' ' -f1)" ] ||
    die "aether-rescue inside $ISO_NAME is not the one that was built"
[ -x "$SQ_MNT/usr/bin/aether-installer" ] || die "aether-installer is missing or not executable inside $ISO_NAME"
[ "$(sha256sum "$SQ_MNT/usr/bin/aether-installer" | cut -d' ' -f1)" = \
  "$(sha256sum "$LIVE_WORK/config/includes.chroot/usr/bin/aether-installer" | cut -d' ' -f1)" ] ||
    die "aether-installer inside $ISO_NAME is not the one that was built"
"$SQ_MNT/usr/bin/aether-installer" --self-test >/dev/null ||
    die "aether-installer inside $ISO_NAME fails its self-test"
[ -x "$SQ_MNT/usr/bin/aether-installer-launcher" ] || die "aether-installer-launcher is missing or not executable inside $ISO_NAME"
[ -x "$SQ_MNT/usr/bin/calamares" ] || die "calamares is missing or not executable inside $ISO_NAME"
[ -f "$SQ_MNT/etc/calamares/settings.conf" ] || die "Calamares settings are missing inside $ISO_NAME"
[ -f "$SQ_MNT/etc/calamares/branding/aetheros/branding.desc" ] || die "Calamares AetherOS branding is missing inside $ISO_NAME"
[ -x "$SQ_MNT/usr/bin/aether-connect" ] || die "aether-connect is missing or not executable inside $ISO_NAME"
[ "$(sha256sum "$SQ_MNT/usr/bin/aether-connect" | cut -d' ' -f1)" = \
  "$(sha256sum "$LIVE_WORK/config/includes.chroot/usr/bin/aether-connect" | cut -d' ' -f1)" ] ||
    die "aether-connect inside $ISO_NAME is not the one that was built"
"$SQ_MNT/usr/bin/aether-connect" --version >/dev/null 2>&1 ||
    die "aether-connect inside $ISO_NAME does not run"
echo "shell inside the ISO is a complete, runnable binary"
umount "$SQ_MNT"
umount "$ISO_MNT"
rmdir "$SQ_MNT" "$ISO_MNT"
trap - EXIT

step "release signing"
if [ "$SIGN" -eq 1 ]; then
    SIGNING_DIR="${AETHER_SIGNING_DIR:-}"
    [ -n "$SIGNING_DIR" ] || die "--sign needs AETHER_SIGNING_DIR (run scripts/secure-boot-keygen.sh --out DIR)"
    SIGNED_ISO="$ROOT/dist/aetheros-0.0.1-amd64-signed.iso"
    bash "$ROOT/scripts/sign-iso.sh" \
        --iso "$ROOT/dist/$ISO_NAME" --keys "$SIGNING_DIR" --out "$SIGNED_ISO" \
        --release-key "$SIGNING_DIR/aetheros-release.key" \
        --release-pub "$SIGNING_DIR/aetheros-release.pub"
    echo "signed ISO: $SIGNED_ISO"
else
    echo "release: UNSIGNED baseline; no AetherOS MOK or release signature."
    echo "         Run scripts/sign-iso.sh or rebuild with --sign and AETHER_SIGNING_DIR=DIR."
fi

echo
echo "ISO:      $ROOT/dist/$ISO_NAME"
echo "checksum: $(cat "$ROOT/dist/$ISO_NAME.sha256")"
echo "next:     scripts/vm-run.sh   (boot it, then bench/bench-idle.sh)"
