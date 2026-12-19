# AetherOS 0.0.1 — Batch B10 release qualification (19 December 2026)

This folder holds the Batch B10 release artefacts for the fresh ISO built from
the B9 tree:

- ISO `dist/aetheros-0.0.1-amd64.iso`, 1,413,529,600 bytes, SHA-256
  `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`
  (not committed; `.gitignore` excludes ISO images). The sidecar is
  `aetheros-0.0.1-amd64.iso.sha256` and `SHA256SUMS` matches it.
- **No physical hardware was tested; every physical row is NOT TESTED.** The
  image is unsigned and not bit-for-bit reproducible.
- Start with `B10_REPORT.md`; the measured baseline is
  `design/renders/perf/LINUX_BASELINE.md`.

| File or folder | What it is |
|---|---|
| `B10_REPORT.md` | Summary of image, performance profiles, login timing, five-stage regression, gates and open items |
| `BUILD_MANIFEST.md` | What is inside the ISO and how it was built |
| `REPRODUCIBILITY.md` | Commit, Debian base, package list, kernel, firmware, build command |
| `HARDWARE_SUPPORT.md` | Hardware support status (physical rows NOT TESTED) |
| `KNOWN_LIMITATIONS.md` | Known limitations and unverified areas |
| `INSTALL_AND_RECOVERY_GUIDE.md` | Write USB, boot, install and recover instructions |
| `aetheros-0.0.1-amd64.iso.sha256`, `SHA256SUMS` | SHA-256 of the ISO |
| `build/` | Build log, exit code, host/tool versions, host re-check and ISO verification raw output |
| `perf/` | Performance run log, login results and raw 4 GB/8 GB outputs |
| `regression/` | Five-stage installer regression results, log, check-iso log and screenshots |
| `host/` | Windows host gate log, exit code and docs-checks raw output |

The preserved 15 December image stays in `release/aetheros-0.0.1/`.
