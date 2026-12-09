#!/usr/bin/env python3
"""Run the shell's --test-hardware self-test and check the hardware sources.

The self-test drives the real engine against a scripted runner, so it runs on
any host: it never calls lspci, lsusb, smartctl, nmcli, rfkill or a package
manager outside the scripted replies.
"""

import os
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
    "shell/src/hardware.rs",
    "shell/src/hardware/support.rs",
    "shell/src/screens/hardware.rs",
    "docs/AETHER_HARDWARE.md",
]


class HardwareSelfTest(unittest.TestCase):
    def test_binary_exists(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")

    def test_self_test_passes(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")
        run = subprocess.run([BIN, "--test-hardware"], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"hardware self-test: \d+ passed, 0 failed")
        checks = [line for line in run.stdout.splitlines() if line.startswith("PASS  hardware ::")]
        self.assertGreaterEqual(len(checks), 70, "expected the full hardware check set")

    def test_self_test_covers_the_required_scenarios(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")
        run = subprocess.run([BIN, "--test-hardware"], capture_output=True, text=True)
        out = run.stdout
        for needle in (
            "no devices are invented",
            "nvidia tradeoffs are explained",
            "the wifi package comes from the distribution",
            "working adapters stay untouched",
            "install without confirmation is refused",
            "working drivers are not replaced",
            "driver install uses the distribution manager",
            "monitoring is throttled",
            "heat is a hint, not a verdict",
            "battery ageing is not called a failure",
            "one SMART reading does not declare a dead drive",
            "diagnostics that cannot measure say so",
            "no reading is called defective",
            "no destructive command in the whole run",
        ):
            self.assertIn(needle, out)

    def test_document_records_unverified_hardware(self):
        path = os.path.join(ROOT, "docs/AETHER_HARDWARE.md")
        self.assertTrue(os.path.exists(path))
        text = open(path, encoding="utf-8").read()
        self.assertIn("These are fixtures, not physical machines", text)
        self.assertIn("No physical hardware has been", text)
        self.assertIn("80 checks, 0 failures", text)

    def test_sources_present(self):
        for rel in REQUIRED_SOURCES:
            self.assertTrue(os.path.exists(os.path.join(ROOT, rel)), rel)


if __name__ == "__main__":
    unittest.main()
