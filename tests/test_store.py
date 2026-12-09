#!/usr/bin/env python3
"""Run the shell's --test-store self-test and check the store sources exist.

The self-test uses a scripted Flatpak runner, so it runs on any host: it
never calls flatpak, apt, dnf or pacman.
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
    "shell/src/store.rs",
    "shell/src/store/support.rs",
    "shell/src/screens/store.rs",
]


class StoreSelfTest(unittest.TestCase):
    def test_binary_exists(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")

    def test_self_test_passes(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")
        run = subprocess.run([BIN, "--test-store"], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertRegex(run.stdout, r"store self-test: \d+ passed, 0 failed")
        checks = [line for line in run.stdout.splitlines() if line.startswith("PASS  store ::")]
        self.assertTrue(checks, "no store self-test checks printed")

    def test_sources_present(self):
        for rel in REQUIRED_SOURCES:
            self.assertTrue(os.path.exists(os.path.join(ROOT, rel)), rel)


if __name__ == "__main__":
    unittest.main()
