# shellcheck shell=sh
# AetherOS display device check. Sourced by /usr/bin/aether-session and
# /usr/bin/aether-doctor; POSIX sh, no bashisms.
#
# Why this exists
# ---------------
# cage is built on wlroots, and wlroots shows a picture only through a DRM/KMS
# device (/dev/dri/cardN with connectors). It has no fbdev backend. The
# renderer variables (WLR_RENDERER=pixman, LIBGL_ALWAYS_SOFTWARE, ...) choose
# how a frame is drawn, not where it is shown: pixman still needs a KMS device
# to scan the frame out. With no KMS device every renderer fails the same way:
#   Found 0 GPUs, cannot create backend / Failed to open any DRM device
#
# The Debian 6.12 kernel in this image has no firmware-framebuffer DRM driver
# (CONFIG_DRM_SIMPLEDRM and CONFIG_SYSFB_SIMPLEFB are off). The firmware
# framebuffer is handled by efifb/vesafb, which give /dev/fb0 only. So the
# only KMS device a machine can have here is the one its GPU driver creates:
# amdgpu, i915, xe, nouveau, radeon, or virtio-gpu/bochs/vmwgfx in a VM.
# When that driver is absent, blocked or fails, the desktop cannot start, and
# the useful thing to do is to say exactly which of those happened.

# Print the KMS-capable DRM cards (card nodes that have at least one connector).
aether_kms_cards() {
    for _c in /sys/class/drm/card[0-9]*; do
        _n=${_c##*/}
        case "$_n" in *-*) continue ;; esac
        [ -e "/dev/dri/$_n" ] || continue
        for _conn in "$_c"/"$_n"-*; do
            if [ -e "$_conn" ]; then
                printf '%s\n' "$_n"
                break
            fi
        done
    done
}

aether_cmdline_has() {
    for _w in $(cat /proc/cmdline 2>/dev/null); do
        [ "$_w" = "$1" ] && return 0
    done
    return 1
}

# Wait for udev to finish the coldplug, then up to $1 seconds for a KMS device.
# A large driver (amdgpu) read from a slow USB stick, plus its firmware, can
# take several seconds after greetd starts. Returns 0 when a KMS device exists.
aether_wait_for_kms() {
    _limit=${1:-30}
    udevadm settle --timeout="$_limit" >/dev/null 2>&1 || true
    _i=0
    while [ "$_i" -lt "$_limit" ]; do
        [ -n "$(aether_kms_cards)" ] && return 0
        # nomodeset stops every GPU driver in this kernel; nothing will appear.
        aether_cmdline_has nomodeset && break
        sleep 1
        _i=$((_i + 1))
    done
    [ -n "$(aether_kms_cards)" ]
}

_aether_modprobe() {
    for _m in /usr/sbin/modprobe /sbin/modprobe modprobe; do
        if command -v "$_m" >/dev/null 2>&1; then
            "$_m" "$@"
            return $?
        fi
    done
    return 127
}

# Explain why there is (or is not) a KMS device. Prints a report, one fact per
# line, and sets AETHER_DISPLAY_REASON to a one-line cause. Call it without a
# subshell (a redirect is fine) so the variable survives.
aether_display_report() {
    AETHER_DISPLAY_REASON=""
    _cmdline=$(cat /proc/cmdline 2>/dev/null)
    _blocked=""
    for _w in $_cmdline; do
        case "$_w" in
            modprobe.blacklist=*) _blocked="$_blocked $(printf '%s' "${_w#modprobe.blacklist=}" | tr ',' ' ')" ;;
            *.modeset=0) _blocked="$_blocked ${_w%%.modeset=0}" ;;
        esac
    done
    echo "display: kernel $(uname -r)"
    echo "display: command line: $_cmdline"
    echo "display: kms devices: $(aether_kms_cards | tr '\n' ' ')"
    echo "display: /dev/dri: $(ls /dev/dri 2>/dev/null | tr '\n' ' ')"
    for _fb in /sys/class/graphics/fb[0-9]*; do
        [ -r "$_fb/name" ] || continue
        echo "display: framebuffer ${_fb##*/}: $(cat "$_fb/name" 2>/dev/null) (fbdev only; wlroots cannot use it)"
    done

    _count=0
    _mods_all=""
    for _dev in /sys/bus/pci/devices/*; do
        _class=$(cat "$_dev/class" 2>/dev/null) || continue
        case "$_class" in 0x03*) ;; *) continue ;; esac
        _count=$((_count + 1))
        _slot=${_dev##*/}
        _ven=$(cat "$_dev/vendor" 2>/dev/null); _ven=${_ven#0x}
        _did=$(cat "$_dev/device" 2>/dev/null); _did=${_did#0x}
        _id="$_ven:$_did"
        _drv=none
        [ -e "$_dev/driver" ] && _drv=$(basename "$(readlink -f "$_dev/driver")")
        _mods=$(_aether_modprobe -R "$(cat "$_dev/modalias" 2>/dev/null)" 2>/dev/null | sort -u | tr '\n' ' ')
        _mods=${_mods% }
        _mods_all="$_mods_all $_mods"
        _cards=""
        for _c in "$_dev"/drm/card[0-9]*; do
            [ -e "$_c" ] || continue
            case "${_c##*/}" in *-*) continue ;; esac
            _cards="${_cards:+$_cards }${_c##*/}"
        done
        _boot_vga=$(cat "$_dev/boot_vga" 2>/dev/null || echo "?")
        echo "display: pci $_slot class $_class id $_id boot_vga=$_boot_vga driver=$_drv kernel-modules=[${_mods:-none}] drm=[${_cards:-none}]"

        _why=""
        if [ "$_drv" != none ]; then
            if [ -z "$_cards" ]; then
                _why="driver $_drv is bound to $_id ($_slot) but created no DRM device"
            else
                _kms=0
                for _c in $_cards; do
                    for _conn in "/sys/class/drm/$_c/$_c"-*; do [ -e "$_conn" ] && _kms=1; done
                done
                [ "$_kms" -eq 1 ] || _why="driver $_drv created $_cards for $_id ($_slot) but it has no display connectors (render-only)"
            fi
        elif aether_cmdline_has nomodeset; then
            _why="the kernel was started with nomodeset (fail-safe boot entry), which stops the $_id GPU driver (${_mods:-none}) from loading"
        elif [ -z "$_mods" ]; then
            _why="kernel $(uname -r) has no driver for display controller $_id ($_slot)"
        else
            for _m in $_mods; do
                _mu=$(printf '%s' "$_m" | tr '-' '_')
                for _b in $_blocked; do
                    if [ "$_b" = "$_m" ] || [ "$_b" = "$_mu" ]; then
                        _why="driver $_m for $_id is blocked on the kernel command line"
                    fi
                done
                [ -n "$_why" ] && break
                if _aether_modprobe -c 2>/dev/null | grep -qE "^blacklist ($_m|$_mu)\$"; then
                    _why="driver $_m for $_id is blacklisted in /etc/modprobe.d"
                    break
                fi
                if [ -d "/sys/module/$_mu" ]; then
                    _why="driver $_m is loaded but failed to initialise $_id ($_slot); see the kernel lines below"
                    break
                fi
            done
            [ -n "$_why" ] || _why="driver ${_mods} for $_id ($_slot) was never loaded"
        fi
        if [ -n "$_why" ]; then
            echo "display: problem: $_why"
            [ -n "$AETHER_DISPLAY_REASON" ] || AETHER_DISPLAY_REASON="$_why"
        fi
    done
    if [ "$_count" -eq 0 ]; then
        AETHER_DISPLAY_REASON="no display controller (PCI class 03) was found"
        echo "display: problem: $AETHER_DISPLAY_REASON"
    fi

    # Kernel lines for the drivers this machine needs, plus DRM and firmware.
    # Case-sensitive on purpose: driver messages start with the lower-case
    # module name ("amdgpu 0000:c4:00.0: ..."), firmware vendor strings do not.
    _pat='\[drm|drm:|Direct firmware load|firmware: failed|fb0: |efifb|vesafb|simplefb|nomodeset'
    for _m in $_mods_all; do _pat="$_pat| ${_m}[ :]|^${_m}[ :]"; done
    if command -v journalctl >/dev/null 2>&1; then
        journalctl -k -b -o short-monotonic --no-pager 2>/dev/null \
            | grep -E "$_pat" | tail -n 25 | sed 's/^/display: kernel: /'
    fi

    if [ -z "$AETHER_DISPLAY_REASON" ] && [ -z "$(aether_kms_cards)" ]; then
        AETHER_DISPLAY_REASON="no KMS display device exists (see the display: lines in the log)"
    fi
    return 0
}

# The seat side: the compositor opens /dev/dri/cardN through logind (libseat),
# which hands the device over only to the active session on that seat.
aether_seat_report() {
    echo "seat: XDG_SESSION_ID=${XDG_SESSION_ID:-unset} XDG_SEAT=${XDG_SEAT:-unset} XDG_VTNR=${XDG_VTNR:-unset} XDG_SESSION_TYPE=${XDG_SESSION_TYPE:-unset}"
    if [ -n "${XDG_SESSION_ID:-}" ]; then
        loginctl show-session "$XDG_SESSION_ID" -p Seat -p Active -p State -p Type -p Class -p VTNr -p TTY -p Remote 2>&1 \
            | sed 's/^/seat: /'
    else
        echo "seat: this process has no logind session; the compositor cannot take the DRM device"
    fi
    ls -l /dev/dri 2>&1 | sed 's/^/seat: /'
}
