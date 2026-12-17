# AetherOS — "no desktop, cage exits with status 1" on Acer and Asus laptops

Report date: 13–14 December 2026
Image: AetherOS 0.0.1 live ISO
Machines: Acer laptop and Asus Zenbook 14 (AMD integrated GPU), both boot to
`multi-user.target` with a shell reachable as `aether`

This page is the analysis of that report against the session code, the change
made in the next image, and the commands that give the answer on the machine
itself.

## 1. What starts the desktop

```
systemd (graphical.target)
  └─ greetd.service            — enabled in the image, owns VT1 (/etc/greetd/config.toml)
       └─ /usr/bin/aether-session  — runs as user aether, no greeter, no password
            └─ cosmic-session   — if installed (this image: not installed)
               or cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml
```

The service is **`greetd`**, not a display manager. That explains one item in
the report:

`journalctl -b -u display-manager` prints **`-- no entries --`** on every
AetherOS image. `display-manager.service` is an alias that gdm, lightdm and sddm
install. greetd does not install it, so the query looks at a unit that does not
exist. The unit to read is `greetd`:

```bash
sudo journalctl -b -u greetd --no-pager
```

The other item in the report, "Display Boot-Time Emergency Messages In Full
Screen", is a boot-splash description from the base system. It does not start
the desktop.

## 2. Why the failure loops

`/etc/greetd/config.toml` sets the same command in both sections:

```toml
[default_session]
command = "/usr/bin/aether-session"
user = "aether"

[initial_session]
command = "/usr/bin/aether-session"
user = "aether"
```

`initial_session` runs once at boot. When it exits, greetd runs
`default_session`. That is the restart loop from the report: the session fails,
greetd starts it again about 15 s later, and every start takes VT1 back. So
Ctrl+Alt+F2 opens a console and loses it again.

`systemd.unit=multi-user.target` stops greetd, which is why the shell worked
there.

## 3. What "cage exited with status 1" can mean

`aether-session` is not a single cage call. Each attempt starts from a clean
environment, because a variable left over from the previous attempt changes what
the next one tests. The order in the current image is:

| Attempt | Renderer | Purpose |
|---|---|---|
| 0 | `LIBGL_ALWAYS_SOFTWARE=1 MESA_LOADER_DRIVER_OVERRIDE=llvmpipe` | virtual GPU only (VMware 0x15ad, virtio 0x1af4, QEMU 0x1234): they cannot import client buffers |
| 1 | `WLR_RENDERER=gles2` | hardware OpenGL: amdgpu, i915/xe, nouveau |
| 2 | `WLR_RENDERER=gles2 WLR_DRM_NO_MODIFIERS=1` | the driver advertises a dmabuf modifier the compositor cannot import |
| 3 | `WLR_RENDERER=gles2 WLR_DRM_NO_ATOMIC=1` | older amdgpu/i915/radeon rejects the atomic commit |
| 4 | `WLR_RENDERER=vulkan` | RADV (AMD) or ANV (Intel) instead of Mesa OpenGL |
| 5 | llvmpipe | hardware compositor, CPU rasterizer |
| 6 | `WLR_RENDERER=pixman` | no OpenGL at all |
| 7 | `WLR_DRM_DEVICES=/dev/dri/cardN` per card | hybrid graphics |
| 8 | `WLR_LIBINPUT_NO_DEVICES=1` | no input device on this seat |

Every attempt also sets `WLR_NO_HARDWARE_CURSORS=1`. Hardware cursor planes are
a common cause of an invisible or torn pointer on AMD and NVIDIA, and a software
cursor costs one composited layer.

Each line in `/run/aether-session.log` starts with `attempt: ...`. The final
`cage exited with status 1` after every attempt means one of two faults:

1. **The compositor cannot start.** cage prints the reason itself, for example
   `Failed to open any DRM device`, `Found 0 GPUs, cannot create backend`,
   `Unable to open seat`, or a missing firmware line from the kernel. This is a
   graphics driver, kernel mode setting or seat problem.
2. **The compositor starts and the shell exits with 1.** cage returns the exit
   status of its client. `/usr/bin/aether-shell` draws with OpenGL (glow), so a
   missing GL stack, a theme file that does not parse, or a panic in the shell
   ends the session with status 1.

These need different repairs, so the image separates them. See section 5.

## 3a. The build defect that produced a broken shell

Every image built before 14 December 2026 shipped an `aether-shell` that was
496 bytes shorter than the one cargo produced, with the missing bytes taken out
of the middle of the file. The file still passed `file` as an ELF, so the old
checks passed, and the loader then segfaulted on the first bad section. cage
reports the death of its client as its own exit status, so the screen showed
`status 1` (or 139 in the session log) and the desktop never appeared.

Cause: `scripts/build-iso.sh` ran its CR-stripping pass over

```bash
find ... -o -path '*/usr/bin/aether-*'
```

That pattern matched `/usr/bin/aether-shell` as well as the two shell scripts.
`sed -i` treats the binary as text and deletes every CR that sits before a
newline byte, then rewrites the file. 496 such bytes were removed, and the
first difference from the real binary is at byte 1,338,048.

Fix in this build:

- the pass now matches only `*.sh`, `config` and `*.hook.chroot`;
- `aether-session` and `aether-doctor` are cleaned by name;
- the shell is compared by sha256 with the cargo output after that cleanup,
after the copy into the live work tree, and inside the finished ISO.

## 4. The log path in the report

`/var/log` is not where the session writes. The session log is
`/run/aether-session.log`. `/run` is memory: it is empty after a reboot. A
failure therefore leaves nothing behind once the machine is restarted into
`multi-user.target`. The image now copies the graphics facts and a doctor report
into that log while the failure is fresh.

## 5. Change in the next image

| Change | File | Effect |
|---|---|---|
| On total failure the session prints the reason on VT2 and switches the console there (`chvt 2`) | `aether-session` | A usable console appears at once, with no Ctrl+Alt+F2 race |
| The session no longer exits when it gives up: it sleeps | `aether-session` | greetd cannot restart it in a loop, so VT1 stays calm |
| Before giving up it runs `aether-doctor` | `aether-session` | The evidence is collected on the failing machine |
| Graphics driver, DRM nodes, groups and kernel graphics lines are written to the log at every start | `aether-session` | The log says which GPU and driver were in use |
| `RUST_BACKTRACE=1` | `aether-session` | A shell panic keeps its backtrace |
| Eight renderer attempts, each from a clean environment | `aether-session` | A GPU that fails one renderer still reaches a desktop |
| `amdgpu.dcdebugmask=0x10` and `i915.enable_psr=0` on the kernel command line | `build/live/auto/config` | Panel self-refresh is off. On many AMD and Intel laptops PSR leaves a black screen after the compositor starts |
| New `/usr/bin/aether-doctor` | image | One report: devices, driver, firmware, seat, kernel messages, a renderer matrix, and cage with and without the shell |

`aether-doctor` runs the compositor alone under every renderer first. The first
line with `status=0` names the renderer this GPU can drive. It then ends with
the two decisive tests:

```bash
cage -s -- /bin/true                                      # compositor alone
cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml
```

Status 0 for the first and not for the second means the compositor is fine and
the shell is the fault. A failure on the first means the graphics stack, the
seat or the firmware is the fault.

## 6. Commands for the image that failed

Run these on the laptop, from the shell at `multi-user.target`. They give the
cause without a rebuild.

```bash
# 1. Is greetd the unit, and what did it print?
sudo journalctl -b -u greetd --no-pager | tail -40

# 2. Which GPU and driver did the kernel bind?
ls -l /dev/dri
for d in /sys/class/drm/card*/device; do
    echo "$d driver=$(basename "$(readlink -f "$d/driver")") vendor=$(cat "$d/vendor")"
done

# 3. Kernel graphics and firmware messages
sudo journalctl -k -b --no-pager | grep -iE 'drm|i915|amdgpu|nouveau|radeon|firmware|failed' | tail -40

# 4. Decisive: compositor alone, then compositor with the shell
sudo -u aether env XDG_RUNTIME_DIR=/run/user/1000 timeout 20 cage -s -- /bin/true; echo "status=$?"
sudo -u aether env XDG_RUNTIME_DIR=/run/user/1000 timeout 25 cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml; echo "status=$?"
```

If step 4 prints `Failed to open any DRM device` or `Found 0 GPUs`, the fault is
the graphics driver or the seat, not the shell. If cage starts, the screen goes
black, and the command returns 1, the fault is in `aether-shell` and the report
from step 4 is the input needed for the fix.

On an AMD laptop, `amdgpu` must be the driver in step 2. If step 2 shows
`simpledrm` or `efifb`, the kernel did not load `amdgpu`, and no renderer can
help: check step 3 for `amdgpu: firmware load failed`.

## 7. Not proven

- The cause on these two laptops: no output from either machine was available,
  so no cause is claimed here.
- The new session behaviour (renderer matrix, VT2 switch, no restart loop,
  doctor) is checked by reading the scripts, by `scripts/check-boot-assets.sh`
  (92 gates) and by `scripts/check-iso.sh` on the built ISO. It has not been run
  on the Asus or the Acer.
