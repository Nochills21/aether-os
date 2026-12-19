# AetherOS 0.0.1 — live release

> **19 December 2026:** This folder describes the preserved 15 December image.
> The current candidate is the fresh Batch B10 ISO, described in
> `release/b10-2026-12-18/` and `design/renders/perf/LINUX_BASELINE.md`.
> Batch B11 closes the handoff in `release/b11-2026-12-19/FINAL_REPORT.md`;
> no image was built after B10, Release 1 is not qualified and physical
> hardware is NOT TESTED.

This folder is the release. It holds one bootable live ISO and the documents
that describe it.

| File | What it is |
|---|---|
| `aetheros-0.0.1-amd64.iso` | The live ISO. Boots on UEFI and BIOS machines and in VMware Workstation. |
| `aetheros-0.0.1-amd64.iso.sha256` | SHA-256 checksum of the ISO. |
| `BUILD_MANIFEST.md` | What is inside the image and how it was built. |
| `BOOT_TEST_REPORT.md` | What was really booted and seen, with screenshots. |
| `KNOWN_LIMITATIONS.md` | What does not work yet. |
| `BOOT_AND_USB.md` | How to boot in VMware Workstation and how to write a USB stick. |
| `evidence/` | Screenshots taken from the running live system. |

| Item | Value |
|---|---|
| Size | 1,374,388,224 bytes (1.28 GiB) |
| SHA-256 | `fcb04757be7955d069154429e12bb122a20d36ee806d8b5cec5761e7ad4a4ef5` |
| Architecture | x86-64 (amd64) |
| Base | Debian 13 (trixie), kernel 6.12.117+deb13-amd64 |
| Desktop | Aether shell (native, egui) under `cage` |
| Live user | `aether`; the desktop starts with no login prompt and the first-boot wizard sets the password |
| Persistence | none |

Check the download before you use it:

```bash
sha256sum -c aetheros-0.0.1-amd64.iso.sha256
```
