#!/usr/bin/env python3
"""Run the shell's --test-recovery self-test and check the recovery sources.

The self-test drives the real engine against a scripted runner, so it runs on
any host: it never calls snapper, btrfs, apt, dnf, pacman, restic or systemctl.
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
    "shell/src/recovery.rs",
    "shell/src/recovery/support.rs",
    "shell/src/screens/recovery.rs",
    "docs/AETHER_RECOVERY.md",
]


class RecoverySelfTest(unittest.TestCase):
    def test_binary_exists(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")

    def test_self_test_passes(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")
        run = subprocess.run([BIN, "--test-recovery"], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"recovery self-test: \d+ passed, 0 failed")
        checks = [line for line in run.stdout.splitlines() if line.startswith("PASS  recovery ::")]
        self.assertTrue(checks, "no recovery self-test checks printed")

    def test_self_test_covers_the_required_scenarios(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")
        run = subprocess.run([BIN, "--test-recovery"], capture_output=True, text=True)
        out = run.stdout
        for needle in (
            "failed update",
            "restore finished",
            "corrupt backup verification fails",
            "interrupted backup is cancelled",
            "missing drive reported",
            "documents were included",
            "recovery restart accepted",
            "no destructive command in the whole run",
        ):
            self.assertIn(needle, out)

    def test_sources_present(self):
        for rel in REQUIRED_SOURCES:
            self.assertTrue(os.path.exists(os.path.join(ROOT, rel)), rel)


if __name__ == "__main__":
    unittest.main()
