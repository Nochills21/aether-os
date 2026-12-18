#!/usr/bin/env python3
"""Run the shell's --test-connect self-test and check the Connect sources.

The self-test drives the real engine against a scripted `aether-connect`
service: no phone is paired, no packet leaves the machine, and no received file
is executed.
"""

import os
import shutil
import subprocess
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(
    ROOT,
    "shell",
    "target",
    "release",
    "aether-shell.exe" if os.name == "nt" else "aether-shell",
)

REQUIRED_SOURCES = [
    "shell/src/connect.rs",
    "shell/src/connect/engine.rs",
    "shell/src/connect/support.rs",
    "shell/src/screens/connect.rs",
    "docs/AETHER_CONNECT.md",
    "services/aether-connect/Cargo.toml",
    "services/aether-connect/Cargo.lock",
    "services/aether-connect/src/lib.rs",
    "services/aether-connect/src/main.rs",
    "services/aether-connect/src/link.rs",
    "services/aether-connect/src/naming.rs",
    "services/aether-connect/src/state.rs",
    "services/aether-connect/src/transport.rs",
    "services/aether-connect/src/discovery.rs",
    "services/aether-connect/src/transfer.rs",
    "services/aether-connect/src/server.rs",
    "services/aether-connect/tests/loopback.rs",
]

REQUIRED_SCENARIOS = [
    "an off-link device is dropped",
    "the iOS restriction is explained",
    "the right code pairs",
    "consent is required",
    "the other device is unaffected",
    "the digest matches",
    "a missing digest is not called verified",
    "a digest mismatch is detected",
    "a running transfer can be cancelled",
    "a running transfer can be paused",
    "a paused transfer can resume",
    "the resumed transfer completes",
    "a public QR address is refused",
    "the plan runs once approved",
    "a wrong code is refused",
    "no command runs through a shell",
    "received files are never executed",
]

REQUIRED_DOC_SECTIONS = [
    "## 1. Discovery",
    "## 2. File sharing",
    "## 3. Cross-device features",
    "## 4. Privacy and security",
    "## 5. Architecture",
    "## 6. Interface",
    "## 7. Aether AI",
    "## 8. Testing",
    "## 9. Service implementation",
    "### What could not be tested here",
]


class ConnectSelfTest(unittest.TestCase):
    def setUp(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")

    def test_sources_exist(self):
        for path in REQUIRED_SOURCES:
            self.assertTrue(os.path.exists(os.path.join(ROOT, path)), path)

    def test_self_test_passes(self):
        run = subprocess.run([BIN, "--test-connect"], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"connect self-test: \d+ passed, 0 failed")
        checks = [line for line in run.stdout.splitlines() if line.startswith("PASS  connect ::")]
        self.assertGreaterEqual(len(checks), 125, "expected the full connect check set")

    def test_self_test_covers_the_required_scenarios(self):
        run = subprocess.run([BIN, "--test-connect"], capture_output=True, text=True)
        out = run.stdout
        missing = [needle for needle in REQUIRED_SCENARIOS if needle not in out]
        self.assertEqual(missing, [], f"missing scenarios: {missing}")

    def test_document_is_complete_and_honest(self):
        text = open(os.path.join(ROOT, "docs/AETHER_CONNECT.md"), encoding="utf-8").read()
        missing = [section for section in REQUIRED_DOC_SECTIONS if section not in text]
        self.assertEqual(missing, [], f"missing sections: {missing}")
        self.assertIn("does not claim full iOS integration", text)
        self.assertIn("no physical phone", text)
        self.assertIn("never", text.lower())

    def test_dashboard_sections_are_rendered(self):
        source = open(os.path.join(ROOT, "shell/src/screens/connect.rs"), encoding="utf-8").read()
        for section in ("Overview", "Devices", "Transfers", "Security"):
            self.assertIn(f"Section::{section}", source)
        self.assertIn("ConnectCapability", source)
        self.assertIn("ConnectRevoke", source)


def find_cargo():
    found = shutil.which("cargo")
    if found:
        return found
    for name in ("cargo.exe", "cargo"):
        candidate = os.path.join(os.path.expanduser("~"), ".cargo", "bin", name)
        if os.path.exists(candidate):
            return candidate
    return None


class ConnectService(unittest.TestCase):
    """Batch B7: the native `aether-connect` crate and its packaging."""

    def test_crate_sources_exist(self):
        for path in REQUIRED_SOURCES:
            if path.startswith("services/"):
                self.assertTrue(os.path.exists(os.path.join(ROOT, path)), path)

    def test_crate_is_wired_into_build_checks_and_ci(self):
        build = open(os.path.join(ROOT, "scripts/build-iso.sh"), encoding="utf-8").read()
        self.assertIn("services/aether-connect", build)
        self.assertIn("usr/bin/aether-connect", build)
        self.assertIn("aether-connect inside $ISO_NAME does not run", build)
        iso = open(os.path.join(ROOT, "scripts/check-iso.sh"), encoding="utf-8").read()
        self.assertIn("aether-connect", iso)
        assets = open(os.path.join(ROOT, "scripts/check-boot-assets.sh"), encoding="utf-8").read()
        self.assertIn("connect: crate file", assets)
        gate = open(os.path.join(ROOT, ".github/workflows/gate.yml"), encoding="utf-8").read()
        self.assertIn("Test aether-connect", gate)
        self.assertIn("Build aether-connect (release)", gate)
        ignore = open(os.path.join(ROOT, ".gitignore"), encoding="utf-8").read()
        self.assertIn("services/aether-connect/target/", ignore)
        self.assertIn("build/live/config/includes.chroot/usr/bin/aether-connect", ignore)

    def test_document_describes_the_real_service(self):
        text = open(os.path.join(ROOT, "docs/AETHER_CONNECT.md"), encoding="utf-8").read()
        for needle in (
            "services/aether-connect",
            "Noise_IK_25519_ChaChaPoly_BLAKE2s",
            "snow",
            "AETHER_CONNECT_DISCOVERY_MS",
            "~/.config/aether/connect",
            "~/.local/share/aether/connect/outbox",
            "0600",
            "aether-connect listen",
            "loopback",
            "NOT TESTED",
        ):
            self.assertIn(needle, text)
        threat = open(os.path.join(ROOT, "docs/THREAT_MODEL.md"), encoding="utf-8").read()
        self.assertIn("### Aether Connect service", threat)

    def test_crate_tests_pass(self):
        cargo = find_cargo()
        if not cargo:
            self.skipTest("cargo not installed")
        run = subprocess.run(
            [cargo, "test", "--quiet", "--manifest-path", os.path.join(ROOT, "services/aether-connect/Cargo.toml")],
            capture_output=True,
            text=True,
            timeout=900,
        )
        self.assertEqual(run.returncode, 0, run.stdout[-4000:] + run.stderr[-4000:])
        self.assertIn("test result: ok.", run.stdout + run.stderr)

    def test_release_binary_runs_if_built(self):
        exe = os.path.join(
            ROOT,
            "services/aether-connect/target/release",
            "aether-connect.exe" if os.name == "nt" else "aether-connect",
        )
        if not os.path.exists(exe):
            self.skipTest("aether-connect release binary not built")
        run = subprocess.run([exe, "--version"], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("aether-connect 1.0", run.stdout)


if __name__ == "__main__":
    unittest.main(verbosity=2)
