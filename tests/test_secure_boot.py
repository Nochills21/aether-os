#!/usr/bin/env python3
"""Static and key-level checks for Secure Boot signing.

The QEMU Secure Boot boot, ISO signing and signature checks run on the Linux
WSL/KVM host and are recorded in release/secure-boot-2026-12-19/. These tests
cover the repository gate: scripts and docs are present, key generation works
(0600 private keys, code-signing certificate), and an Ed25519 release
signature signs, verifies and rejects tampering.
"""

import os
import shutil
import subprocess
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASH = shutil.which("bash") or "bash"
OPENSSL = shutil.which("openssl")


def posix(path):
    return path.replace("\\", "/")


def read(rel):
    with open(os.path.join(ROOT, rel), encoding="utf-8") as handle:
        return handle.read()


def run(args, **kwargs):
    return subprocess.run(
        args, cwd=ROOT, capture_output=True, text=True, timeout=180, **kwargs
    )


class SecureBootFiles(unittest.TestCase):
    def test_signing_scripts_are_present_and_wired(self):
        for rel in (
            "scripts/secure-boot-keygen.sh",
            "scripts/sign-release.sh",
            "scripts/check-secure-boot.sh",
            "scripts/sign-iso.sh",
            "scripts/qa-secure-boot.sh",
            "scripts/qa_secure_boot_driver.py",
            "tests/test_secure_boot.py",
        ):
            self.assertTrue(os.path.isfile(os.path.join(ROOT, rel)), rel)
        sign_iso = read("scripts/sign-iso.sh")
        for needle in (
            "sbsign",
            "sbverify",
            "Debian Secure Boot CA",
            "AetherOS Secure Boot MOK",
            "-boot_image any keep",
            "/boot/grub/efi.img",
            "sha256sum.txt",
            "NOT TESTED",
        ):
            self.assertIn(needle, sign_iso)
        checker = read("scripts/check-secure-boot.sh")
        for needle in (
            "Microsoft Corporation UEFI CA 2011|Microsoft UEFI CA 2023",
            "Debian Secure Boot CA",
            "--require-aetheros",
            "AetherOS Secure Boot MOK",
        ):
            self.assertIn(needle, checker)
        driver = read("scripts/qa_secure_boot_driver.py")
        self.assertIn("OVMF_CODE_4M.secboot.fd", driver)
        self.assertIn("OVMF_VARS_4M.ms.fd", driver)
        self.assertIn("NOT TESTED", driver)

    def test_build_and_bootstrap_offer_optional_signing(self):
        build = read("scripts/build-iso.sh")
        self.assertIn("--sign)", build)
        self.assertIn("UNSIGNED baseline", build)
        self.assertIn("sign-iso.sh", build)
        self.assertIn("--release-key", build)
        bootstrap = read("scripts/bootstrap-debian.sh")
        self.assertIn("sbsigntool", bootstrap)
        self.assertIn("sbverify --version", bootstrap)
        gate = read("tests/run-all.sh")
        self.assertIn("tests/test_secure_boot.py", gate)

    def test_plan_keeps_unsigned_and_physical_limits_visible(self):
        doc = read("docs/SECURE_BOOT_SIGNING.md")
        for needle in (
            "NOT TESTED",
            "unsigned",
            "physical",
            "MOK",
            "Microsoft",
            "Debian",
            "aetheros-mok",
            "aetheros-release",
        ):
            self.assertIn(needle, doc)
        self.assertNotIn("out-of-the-box Secure Boot works", doc.lower())


class KeyAndSignatureTools(unittest.TestCase):
    def setUp(self):
        if not OPENSSL or not shutil.which(BASH):
            self.skipTest("bash and openssl are required")
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.keys = os.path.join(self.tmp.name, "keys")
        self.data = os.path.join(self.tmp.name, "image.bin")
        with open(self.data, "wb") as handle:
            handle.write(b"AetherOS release image test bytes\n" * 1000)
        self.sig = self.data + ".sig"

    def test_keygen_writes_protected_keys_and_code_signing_cert(self):
        proc = run([BASH, "scripts/secure-boot-keygen.sh", "--out", posix(self.keys)])
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        for name in (
            "aetheros-mok.key",
            "aetheros-mok.crt",
            "aetheros-mok.der",
            "aetheros-release.key",
            "aetheros-release.pub",
        ):
            path = os.path.join(self.keys, name)
            self.assertTrue(os.path.isfile(path), name)
            self.assertGreater(os.path.getsize(path), 0, name)
        if os.name != "nt":
            self.assertEqual(os.stat(os.path.join(self.keys, "aetheros-mok.key")).st_mode & 0o777, 0o600)
            self.assertEqual(os.stat(os.path.join(self.keys, "aetheros-release.key")).st_mode & 0o777, 0o600)
        cert = subprocess.run(
            [OPENSSL, "x509", "-in", os.path.join(self.keys, "aetheros-mok.crt"),
             "-noout", "-text"],
            capture_output=True, text=True, timeout=60,
        )
        self.assertEqual(cert.returncode, 0, cert.stderr)
        self.assertIn("AetherOS Secure Boot MOK", cert.stdout)
        self.assertIn("Code Signing", cert.stdout)
        # A second run must not silently overwrite existing keys.
        again = run([BASH, "scripts/secure-boot-keygen.sh", "--out", posix(self.keys)])
        self.assertNotEqual(again.returncode, 0, "keygen overwrote existing keys")

    def test_release_signature_verifies_and_rejects_tamper(self):
        proc = run([BASH, "scripts/secure-boot-keygen.sh", "--out", posix(self.keys)])
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        key = os.path.join(self.keys, "aetheros-release.key")
        pub = os.path.join(self.keys, "aetheros-release.pub")
        signed = run(
            [BASH, "scripts/sign-release.sh", "sign", posix(self.data),
             "--key", posix(key), "--sig", posix(self.sig)]
        )
        self.assertEqual(signed.returncode, 0, signed.stdout + signed.stderr)
        self.assertTrue(os.path.isfile(self.sig))
        verified = run(
            [BASH, "scripts/sign-release.sh", "verify", posix(self.data),
             "--pub", posix(pub), "--sig", posix(self.sig)]
        )
        self.assertEqual(verified.returncode, 0, verified.stdout + verified.stderr)
        self.assertIn("PASS", verified.stdout)
        with open(self.data, "ab") as handle:
            handle.write(b"tampered")
        tampered = run(
            [BASH, "scripts/sign-release.sh", "verify", posix(self.data),
             "--pub", posix(pub), "--sig", posix(self.sig)]
        )
        self.assertNotEqual(tampered.returncode, 0)
        self.assertIn("FAIL", tampered.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
