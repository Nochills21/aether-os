# Benchmark methodology

Numbers in this project are either measured with these scripts or not stated.
There is no third category.

## Environment

| Item | Value |
|---|---|
| Virtualisation | QEMU/KVM (`-machine q35,accel=kvm`) |
| vCPU | 4 |
| RAM | 4096 MiB or 8192 MiB (two separate profiles; never mixed) |
| Disk | VirtIO block, qcow2 |
| Network | VirtIO net, user mode |
| GPU | `virtio-vga-gl`, GTK display with GL |
| Firmware | OVMF (UEFI) when available |
| Runner | `scripts/vm-run.sh`; Batch B10 guest run via `scripts/qa-perf.sh` |

TCG (no KVM) results are not comparable to KVM and must be labelled. `vm-run.sh`
prints which accelerator it got.

## Idle protocol

1. Boot and log in to the desktop session. The AetherOS 0.0.1 core image
   (`--no-cosmic`) starts the Aether shell under `cage` with no login prompt;
   the B10 run logs in on the serial console for commands and leaves the VGA
   session untouched.
2. Touch nothing for the settle period (120 s default).
3. Run `bench/bench-idle.sh`. It samples `/proc/stat` and `/proc/meminfo` across
   a 60 s window and sums PSS from every `/proc/*/smaps_rollup`.

Why PSS rather than RSS: RSS counts a shared library once per process holding it,
which inflates a desktop with many processes that share Qt/GTK/iced libraries.
PSS splits shared pages by the number of sharers. Both are reported so the
difference is visible rather than hidden.

What is reported separately, never folded together:

- `used` (MemTotal - MemAvailable), the number the user experiences
- `cached` and `buffers`, because "it's just cache" is not an answer
- `zram occupied`, the real RAM cost of compressed swap
- summed PSS and summed RSS
- per-service RSS for the top ten
- AI cost, which must be zero when idle (the target design unloads the model
after 5 minutes; this tree has no resident AI process)

## Gates

| Metric | Target | Hard gate |
|---|---|---|
| Idle RAM | <= 550 MB | < 1024 MB |
| Idle CPU (60 s average) | <= 3% | < 10% |
| Window cycles | stable latency, <= 5% PSS growth over 100 cycles | same |

A result between target and gate is reported as PARTIAL, not PASS. A result past
the gate fails the script with a non-zero exit.

## Window cycles

`bench/window-cycles.sh` opens and closes `cosmic-term` 100 times, records each
open latency and the compositor's PSS before and after. It fails on more than 5%
compositor growth or a worst cycle above 3x the early median.

It needs a Wayland session with `cosmic-comp` and `cosmic-term`. The AetherOS
0.0.1 core image does not ship COSMIC and runs the shell as the single `cage`
client, so the script exits in the guest with `cosmic-term not found`. Window
cycles on that image are NOT MEASURED. A run needs a COSMIC session (the full
COSMIC build) or an input harness that opens and closes shell views.

## Running inside the AetherOS guest (Batch B10)

`scripts/qa-perf.sh` builds a small read-only ISO from `bench/` (volume label
`AETHERBENCH`), attaches it as a virtio-blk drive and runs in the guest:

```bash
sudo -n mkdir -p /mnt/bench
sudo -n mount -o ro -L AETHERBENCH /mnt/bench
sudo -n bash /mnt/bench/bench-idle.sh --settle 120 --window 300
```

`window-cycles.sh` is also present on that media and was run once to record its
exit and message. Measured B10 numbers are in
`design/renders/perf/LINUX_BASELINE.md`.

## What these numbers do not cover

- Real hardware, hybrid graphics, or suspend/resume.
- Battery life, which needs a physical machine and a power meter.
- Sustained load, thermals, or long-running sessions.
- AI throughput on a GPU; V1 is CPU-only by design.
