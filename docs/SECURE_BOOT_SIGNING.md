# Secure Boot signing and release signatures

Date: 19 December 2026. Branch: `mission/aether-os-2026-12` (local only).

This page plans and records Secure Boot signing for the AetherOS release
image. It separates three things:

1. the **vendor boot chain** already in the image (Microsoft-signed shim,
   Debian-signed GRUB and kernel);
2. the **AetherOS MOK signature** that `scripts/sign-iso.sh` adds to the
   live boot chain without removing the vendor signatures;
3. the **AetherOS release signature** (detached Ed25519 `.sig`) on the ISO
   bytes.

**No physical machine, physical UEFI firmware, Secure Boot setup screen or
MOK enrolment screen was tested. Physical Secure Boot is NOT TESTED.**

## 1. Trust model and plan

The firmware on a stock x86-64 machine trusts the Microsoft UEFI CA. AetherOS
does not have a Microsoft-signed shim of its own (ADR-0010). The live image
therefore uses Debian's chain:

| Step | File in the ISO | Signer observed with `sbverify` |
|---|---|---|
| UEFI firmware -> shim | `/EFI/boot/bootx64.efi` (also inside `/boot/grub/efi.img`) | Microsoft Corporation UEFI CA 2011 and Microsoft UEFI CA 2023 |
| shim -> GRUB | `/EFI/boot/grubx64.efi` (also inside `/boot/grub/efi.img`) | Debian Secure Boot CA |
| GRUB -> kernel | `/live/vmlinuz` and `/live/vmlinuz-6.12.117+deb13-amd64` | Debian Secure Boot CA |

This vendor chain is present on the existing candidate ISO. It is **not** an
AetherOS bootloader signature, and it is **not** proof for physical hardware.

AetherOS signing is additive:

- `scripts/sign-iso.sh` runs `sbsign` with the AetherOS MOK key on GRUB and
  the live kernel copies. `sbsign` keeps the Debian signature and appends the
  AetherOS signature. The signed ISO therefore still boots through the stock
  Debian/Microsoft chain, and firmware with the AetherOS MOK certificate
  enrolled can also verify the AetherOS signature.
- The script updates `/boot/grub/efi.img` and `/sha256sum.txt` so the ISO's
  own integrity check matches the new bytes.
- `scripts/sign-release.sh` creates a detached Ed25519 signature over the
  whole signed ISO. This is the release authenticity check and uses a
  separate release key.

The original candidate ISO stays unchanged as the **unsigned baseline**
(`dist/aetheros-0.0.1-amd64.iso`, no AetherOS MOK or release signature). The
signed copy is a new file (`dist/aetheros-0.0.1-amd64-signed.iso`). Without
`--sign`, `scripts/build-iso.sh` prints an explicit UNSIGNED message.

### What is still not solved

- There is no Microsoft-signed AetherOS shim. AetherOS still depends on
  Debian's shim signature for stock firmware.
- No custom AetherOS kernel or module is built yet. The MOK key is ready for
  that use, but enrolling it at the MokManager screen was not tested.
- The installed system's GRUB is written by `grub-install` at install time;
  its Secure Boot behaviour was not tested. Only the live ISO chain is
  covered here.
- Physical firmware, physical Secure Boot enable/disable, and real MOK
  enrolment are **NOT TESTED**.
- Bit-for-bit reproducibility was not measured; signing changes ISO bytes.

## 2. Keys

Private keys are never committed. `.gitignore` excludes `*.key`, `*.p12`
and `*.pfx`. The evidence run used a local key set under
`/srv/aether-sb-2026-12-19/keys` (not in the repository); the public
certificate and public key are copied into `release/secure-boot-2026-12-19/`
for verification.

```bash
# On the signing host (Debian 13 trixie or WSL). Choose a protected directory.
scripts/secure-boot-keygen.sh --out /srv/aether-signing/keys
```

Files created with mode 0600 for private keys:

| File | Purpose |
|---|---|
| `aetheros-mok.key` / `aetheros-mok.crt` / `aetheros-mok.der` | RSA-3072 X.509 code-signing certificate (CN `AetherOS Secure Boot MOK 2026`) for EFI signing and `mokutil --import` |
| `aetheros-release.key` / `aetheros-release.pub` | Ed25519 key pair for detached release ISO signatures |

The script refuses to overwrite existing keys without `--force` and refuses
to write keys inside the repository. For a production release, keep the
private keys on an isolated signing host or offline hardware token; this
repository can enforce file handling but cannot provide key custody.

## 3. Commands

```bash
# 1. Generate keys once on the signing host.
scripts/secure-boot-keygen.sh --out /srv/aether-signing/keys

# 2. Sign an existing ISO. Keep the unsigned baseline.
scripts/sign-iso.sh \
  --iso dist/aetheros-0.0.1-amd64.iso \
  --keys /srv/aether-signing/keys \
  --out dist/aetheros-0.0.1-amd64-signed.iso \
  --release-key /srv/aether-signing/keys/aetheros-release.key \
  --release-pub /srv/aether-signing/keys/aetheros-release.pub

# Or ask the build to sign after a fresh build (requires sbsigntool on the host).
AETHER_SIGNING_DIR=/srv/aether-signing/keys \
  scripts/build-iso.sh --no-cosmic --sign

# 3. Verify signatures without booting.
scripts/check-secure-boot.sh dist/aetheros-0.0.1-amd64.iso
scripts/check-secure-boot.sh dist/aetheros-0.0.1-amd64-signed.iso \
  --mok-cert /srv/aether-signing/keys/aetheros-mok.crt --require-aetheros
scripts/sign-release.sh verify dist/aetheros-0.0.1-amd64-signed.iso \
  --pub /srv/aether-signing/keys/aetheros-release.pub

# 4. QEMU/KVM Secure Boot desktop check (virtual firmware only).
scripts/qa-secure-boot.sh dist/aetheros-0.0.1-amd64-signed.iso /srv/aether-secure-boot/qa
```

`scripts/check-secure-boot.sh` exits 0 only when the shim has a Microsoft
UEFI CA signature, GRUB and the kernel have a Debian Secure Boot CA signature,
the El Torito EFI image matches `/EFI/boot`, and (with `--require-aetheros`)
the AetherOS MOK signature verifies against `--mok-cert`.

For MOK enrolment on a machine, copy `aetheros-mok.der` and run:

```bash
sudo mokutil --import aetheros-mok.der
```

The machine asks for a one-time password and shows the MokManager screen at
the next boot. That screen was not exercised here.

## 4. Verification status

- `scripts/check-secure-boot.sh` on the unsigned baseline: 8 checks PASS
  (vendor signatures only; no AetherOS MOK signature).
- `scripts/sign-iso.sh` on the candidate: 12 Secure Boot checks PASS, then
  `scripts/check-iso.sh` all 47 checks PASS, and the detached Ed25519 release
  signature verifies.
- QEMU/KVM OVMF Secure Boot (`OVMF_CODE_4M.secboot.fd` +
  `OVMF_VARS_4M.ms.fd`) live desktop check: PASS on the signed ISO
  (1280x800, 94 colours) and on the unsigned baseline. Raw output is in
  `release/secure-boot-2026-12-19/`.
- Physical Secure Boot, MOK enrolment and installed-system Secure Boot:
  **NOT TESTED**.
