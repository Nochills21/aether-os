# Host inspection (M0)

Captured 5 December 2026 from the actual machine, not assumed. Commands and their
observable output are recorded so the result can be re-checked.

## Environment

| Fact | Value | How |
|---|---|---|
| Host OS | Windows 11, build 10.0.26300.9974 | `cmd //c ver` |
| Shell | MINGW64 / MSYS 3.6.10 (Git Bash) | `uname -a` |
| Workspace | `C:\Users\zaidt\.config\freebuff-desktop\local-projects\a0767f72-…` | `pwd` |
| Workspace contents | empty except `.freebuff/`; no git repository | `ls -la`, `git status` |
| CPU | AMD Ryzen AI 7 445 w/ Radeon 840M, 6 cores / 12 threads | `Get-CimInstance Win32_Processor` |
| Virtualisation | `VirtualizationFirmwareEnabled = True`, `HypervisorPresent = True` | PowerShell |
| RAM | 25,395,843,072 bytes (23.6 GiB) | `Get-CimInstance Win32_ComputerSystem` |
| Free disk (C:) | 606 GB of 931 GB | `df -h` |

## Toolchain

Present: `git`, `bash`, `python` 3.12.10 (with `tomllib`), `node`, `npm`, `bun`,
`curl`, `sha256sum`, `sed`, `awk`, `tar`, `gzip`, `unzip`.

Missing: `wsl` (not installed — `wsl.exe -l -v` exits 50 with "not installed"),
`docker`, `qemu-system-x86_64`, `qemu-img`, `mkisofs`, `xorriso`, `debootstrap`,
`pacstrap`, `mksquashfs`, `rustc`/`cargo`, `gcc`, `make`, `meson`, `ninja`,
`flatpak`, `shellcheck`, `jq`, `wget`.

## What this means

The target is a Linux ISO. Building one requires a Linux userland with
debootstrap/live-build, a filesystem toolchain (mksquashfs, xorriso) and a
bootloader setup; none of that exists on Windows, and MSYS2 is a POSIX-ish layer
on the Windows kernel, not Linux — it cannot run `debootstrap` or produce an
ext4/btrfs image.

So the honest split is:

| Work | Feasible here | Evidence |
|---|---|---|
| Architecture, ADRs, threat model, AI spec | yes | files exist in this repo |
| Design tokens and the lint gate | yes, and verified | `scripts/lint-design.sh` runs, `tests/test_contrast.py` 7/7 |
| Build harness authoring (live-build config, scripts) | yes, syntax-checked only | `bash -n` over `scripts/` and `build/` |
| Building the ISO | **no** | needs Debian 13 + live-build |
| Booting the result in QEMU | **no** | no QEMU, no KVM on Windows for this path |
| Compiling COSMIC (Rust) | **no** | no rustc/cargo; linking needs ~8 GB RAM in a Linux chroot |
| Running the performance benchmarks | **no** | no guest to measure |
| Verifying Secure Boot, LUKS2, portals | **no** | needs firmware, a disk, a running session |

Hardware capacity is not the limit: 12 threads, 24 GB RAM and 600 GB free would
run the QEMU benchmarks at the documented 4 vCPU / 4 GB configuration. The limit
is the operating system and the missing virtualisation/boot tooling.

## Unblocking path

Two options, both needing the user's decision because they change this machine:

**A. WSL2 with Debian (recommended).** Requires administrator rights and a
reboot:

```powershell
wsl --install -d Debian
```

Then inside Debian (bookworm by default; add the trixie sources or use a trixie
rootfs):

```bash
sudo apt update
sudo apt install -y live-build debootstrap squashfs-tools xorriso \
    isolinux syslinux-common dosfstools mtools qemu-system-x86 qemu-utils \
    cryptsetup-bin btrfs-progs shellcheck python3
git clone <this tree> ~/aetheros && cd ~/aetheros
sudo scripts/build-iso.sh          # chroot build; needs root by design
```

WSL2 is a real Linux kernel with KVM unavailable by default, so QEMU would run
in TCG (slow but functional). Benchmarks of CPU idle still work; anything
timing-sensitive should be labelled as TCG, not KVM.

**B. A physical or cloud Debian 13 machine.** Best fidelity for KVM benchmarks
and Secure Boot. Requires an SSH target the agent can reach.

Until one of these exists, every build and benchmark item stays BLOCKED, which is
what `MISSION_LOG.md` records. No numbers in this repo are presented as measured
except the design-linter and unit-test results, which ran on this host.

## Re-check, 8 December 2026

`wsl.exe -l -v` still exits with "The Windows Subsystem for Linux is not
installed". `qemu-system-x86_64`, `qemu-img`, `docker`, `podman`, `debootstrap`,
`lb`, `xorriso`, `mksquashfs`, `flatpak` and `gcc` are still absent from PATH.
The Rust toolchain is now available through the project toolchain path
(`/c/Users/zaidt/.cargo/bin` plus the mingw64 bin directory), which is why the
native shell and its 759 shell tests build and run; that does not provide a
Linux userland, kernel or boot tooling. The original "missing rustc/cargo" row
above records the 5 December state and is left as history.
