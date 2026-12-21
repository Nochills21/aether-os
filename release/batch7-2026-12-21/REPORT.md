# Batch 7 build report — 21 December 2026

Image: `dist/aetheros-0.0.1-amd64.iso`
Size: 1,804,861,440 bytes
SHA-256: `06e2ccdc56066ceae310d3cb16875d15ae5e79353e43fd77e99868d6903c2810`
Source commit: `c4f1400` (clean clone, WSL Debian 13.5)
Toolchain: rustc 1.89.0, cargo 1.89.0 (>= 1.87 requirement)
Build command: `WORK_DIR=/srv/aether-2026-12-21/work LIVE_WORK=/srv/aether-2026-12-21/live bash scripts/build-iso.sh --no-cosmic --clean`
Build exit status: 0
Check-iso exit status: 0 (60 PASS lines; `check-iso: all checks passed`)

Gate inside build: `run-all: 31 passed, 0 failed, 1 skipped`
Count checker: `counts: PASS (46 claims over 16 files)`
Shell SHA-256: `38d101175bf103cd0716d65bbec1d59ca1d15932610643230ea3880d9258b98d`
Connect SHA-256: `6c55d0e5a847fd2361d9475550ba35475c0d2b21401cd3ad7878409ffb860027`

Files: `build.log` (full build log), `check-iso.log`, `iso-info.txt`,
`aetheros-0.0.1-amd64.iso.sha256`.

Not verified on this image: QEMU/KVM boot, live first-boot lifecycle,
installed wizard/PAM, Calamares/LUKS/BIOS install, Secure Boot signing, COSMIC
(`--no-cosmic`), physical hardware, Aether Connect two-device pairing,
reproducibility. Performance records are Windows host only and in
`release/perf-2026-12-21/` and `design/renders/perf/PASS_2026-12-21.md`.
