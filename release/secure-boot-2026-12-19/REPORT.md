# Secure Boot signing and release signature — report

Date: 19 December 2026. Branch: `mission/aether-os-2026-12` (local only).
Plan and commands: `docs/SECURE_BOOT_SIGNING.md`.

This report records Secure Boot signing for the AetherOS release image. The
original candidate ISO remains the **unsigned baseline**. The signed ISO is a
new copy, not a replacement.

**Physical hardware, physical UEFI firmware, the MokManager enrolment screen
and installed-system Secure Boot are NOT TESTED.** All Secure Boot boot
results below are QEMU/KVM with virtual OVMF firmware only.

## Result summary

| Check | Result | Raw evidence |
|---|---|---|
| Unsigned baseline vendor chain (`scripts/check-secure-boot.sh`) | **PASS** — 8 passed, 0 failed; no AetherOS MOK signature | `chain-unsigned.txt` |
| Signed copy chain (`scripts/check-secure-boot.sh --mok-cert ... --require-aetheros`) | **PASS** — 12 passed, 0 failed; Debian signatures preserved and AetherOS MOK signature present on GRUB, `efi.img` and both kernel names | `chain-signed.txt` |
| Signed copy ISO structure (`scripts/check-iso.sh`) | **PASS** — 47 checks, all passed | `sign-iso.txt` |
| Detached Ed25519 release signature (`scripts/sign-release.sh verify`) | **PASS** | `release-verify.txt` |
| QEMU/KVM OVMF Secure Boot live desktop — unsigned baseline | **PASS** — screendump 1280x800, 94 colours, dark=0.78 | `qa-unsigned-results.txt`, `qa-unsigned-firmware.txt`, `qa-unsigned-desktop.png` |
| QEMU/KVM OVMF Secure Boot live desktop — signed copy | **PASS** — screendump 1280x800, 94 colours, dark=0.77 | `qa-signed-results.txt`, `qa-signed-firmware.txt`, `qa-signed-desktop.png` |
| Windows host gate (`bash tests/run-all.sh`) | **PASS** — 31 passed, 0 failed, 1 skipped (2 AI symlink tests skipped on Windows) | `gate.txt` |
| Docs checks (roadmap, blueprint, counts, tracked assets, excluded names, release artifacts, Secure Boot test) | **PASS** — all rc=0 | `docs-checks.txt` |
| Physical Secure Boot, MOK enrolment, installed-system Secure Boot | **NOT TESTED** | — |
| Production signing key custody | **NOT TESTED** — local test keys only, outside the repository | — |

## Images and signatures

| Item | Value |
|---|---|
| Unsigned baseline | `dist/aetheros-0.0.1-amd64.iso`, 1,413,529,600 bytes, SHA-256 `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f` (unchanged) |
| Signed copy | `dist/aetheros-0.0.1-amd64-signed.iso`, 1,428,029,440 bytes, SHA-256 `7ffe0f30f958b71b34b033f88c77b1064f48c63bcfd0e80acc56299ba05a4e05` |
| Signed copy sidecar | `aetheros-0.0.1-amd64-signed.iso.sha256` (copied here) |
| Release signature | `aetheros-0.0.1-amd64-signed.iso.sig` (64-byte Ed25519 signature, copied here) |
| AetherOS MOK certificate | `aetheros-mok.crt` / `aetheros-mok.der`, CN `AetherOS Secure Boot MOK 2026`, RSA-3072 codeSigning, SHA-256 fingerprint `F3:11:9F:CA:BA:26:DD:C5:3F:2A:4D:59:F5:62:5D:A5:A4:05:29:C7:AC:7A:EF:1A:E2:EA:32:F1:7D:8A:22:B5` |
| Release public key | `aetheros-release.pub` (Ed25519) |

The signed ISO is not committed to git. The public certificate, public key,
signature and SHA-256 sidecar are included here so the result can be checked.
Private keys stay on the local signing host under `/srv/aether-sb-2026-12-19/keys`
(mode 0600) and are not in the repository. They are evidence/demo keys, not
production keys.

## Trust chain observed

- **Shim** `/EFI/boot/bootx64.efi` (and the copy in `/boot/grub/efi.img`):
  Microsoft Corporation UEFI CA 2011 and Microsoft UEFI CA 2023 signatures.
- **GRUB** `/EFI/boot/grubx64.efi` (and inside `/boot/grub/efi.img`):
  Debian Secure Boot CA signature (signer `Debian Secure Boot Signer 2022 - grub2`)
  plus an additive AetherOS MOK signature (signer `AetherOS Secure Boot MOK 2026`).
- **Kernel** `/live/vmlinuz` and `/live/vmlinuz-6.12.117+deb13-amd64`:
  Debian Secure Boot CA signature (signer `Debian Secure Boot Signer 2022 - linux`)
  plus an additive AetherOS MOK signature.
- **Release ISO**: detached Ed25519 signature over the whole signed ISO file.

`sbsign` added a second signature and kept the existing Debian signature, so
stock firmware can still follow the Microsoft -> Debian -> GRUB -> kernel path.
AetherOS does not have a Microsoft-signed shim of its own.

## QEMU/KVM Secure Boot environment

- OVMF code: `/usr/share/OVMF/OVMF_CODE_4M.secboot.fd`, SHA-256
  `1a46295574430cfb7f825ee3e4dc64b052acbef08e310377ed7c64cb757a9dc1`.
- OVMF variables: `/usr/share/OVMF/OVMF_VARS_4M.ms.fd`, SHA-256
  `0d12f9839018a68f4b13c9819cbf607b8b62d566f9c9dd7966550d93335f06b2`.
- The variable store carries Microsoft UEFI CA and Debian Secure Boot keys
  (confirmed before boot by `scripts/qa-secure-boot.sh`).
- Both images reached a painted live desktop. This is virtual firmware evidence,
  not physical hardware evidence.

## Limits kept visible

- The unsigned baseline `dist/aetheros-0.0.1-amd64.iso` stays unsigned.
- Physical Secure Boot firmware, physical hardware, MOK enrolment via
  `mokutil`/MokManager and installed-system Secure Boot are **NOT TESTED**.
- There is no Microsoft-signed AetherOS shim; stock trust depends on Debian's
  signed shim and GRUB/kernel chain.
- Local test keys do not provide production custody; production needs an
  isolated signing host or offline hardware token.
- Signing changes ISO bytes; bit-for-bit reproducibility was not measured.

## Reproduce

See `docs/SECURE_BOOT_SIGNING.md` for the full commands. Short form:

```bash
export AETHER_SIGNING_DIR=/srv/aether-sb-2026-12-19/keys
scripts/check-secure-boot.sh dist/aetheros-0.0.1-amd64.iso
scripts/check-secure-boot.sh dist/aetheros-0.0.1-amd64-signed.iso \
  --mok-cert "$AETHER_SIGNING_DIR/aetheros-mok.crt" --require-aetheros
scripts/sign-release.sh verify dist/aetheros-0.0.1-amd64-signed.iso \
  --pub "$AETHER_SIGNING_DIR/aetheros-release.pub"
scripts/qa-secure-boot.sh dist/aetheros-0.0.1-amd64-signed.iso /srv/aether-sb-qa
```
