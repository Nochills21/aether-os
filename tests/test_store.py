#!/usr/bin/env python3
"""Run the shell's --test-store self-test and check the store sources exist.

The self-test uses scripted Flatpak and APT runners, so it runs on any host:
it never calls flatpak, apt, dnf or pacman. The real APT probe runs on Linux
through `aether-shell --store-probe`.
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
    "shell/tests/test_store.rs",
    "docs/AETHER_STORE.md",
    "tests/fixtures/apt/apt_cache_policy.txt",
    "tests/fixtures/apt/apt_cache_show.txt",
    "tests/fixtures/apt/apt_cache_search.txt",
]


def read(rel):
    with open(os.path.join(ROOT, rel), encoding="utf-8", errors="replace") as handle:
        return handle.read()


class StoreSelfTest(unittest.TestCase):
    def test_binary_exists(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")

    def test_self_test_passes(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")
        run = subprocess.run([BIN, "--test-store"], capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        match = __import__("re").search(r"store self-test: (\d+) passed, 0 failed", run.stdout)
        self.assertIsNotNone(match, run.stdout[-2000:])
        self.assertGreaterEqual(int(match.group(1)), 100, "APT checks are missing")
        checks = [line for line in run.stdout.splitlines() if line.startswith("PASS  store ::")]
        self.assertTrue(checks, "no store self-test checks printed")
        joined = "\n".join(checks)
        needles = [
            "apt backend detected",
            "apt search result in catalog",
            "apt detail repository origin",
            "apt detail signature state",
            "apt lock failure explained",
            "apt offline failure explained",
            "apt auth failure explained",
            "apt wrong id option refused",
        ]
        # The self-test only exercises the pkexec path when it is not already
        # root. build-iso.sh runs the gate as root on Linux, where the direct
        # privileged path is the one taken and reported instead.
        if hasattr(os, "geteuid") and os.geteuid() == 0:
            needles.append("apt install reaches runner on privileged host")
        else:
            needles.append("apt install asked polkit")
        for needle in needles:
            self.assertIn(needle, joined)

    def test_sources_present(self):
        for rel in REQUIRED_SOURCES:
            self.assertTrue(os.path.exists(os.path.join(ROOT, rel)), rel)

    def test_apt_backend_is_hardened(self):
        source = read("shell/src/store.rs")
        for needle in (
            "fn stream_command_priv",
            "pub fn privilege_mode",
            "pkexec",
            "DEBIAN_FRONTEND",
            "pub fn classify_failure",
            "pub fn valid_package_id",
            "pub fn parse_apt_policy",
            "pub fn parse_apt_show",
            "pub fn parse_apt_search",
            "pub fn apt_probe",
            "apt-cache",
            "apt-get",
        ):
            self.assertIn(needle, source)
        self.assertNotIn('"sh"', source, "store must not start a shell")
        self.assertNotIn("dpkg -i", source, "store must not install downloaded files")

    def test_flatpak_is_optional_in_the_ui(self):
        screen = read("shell/src/screens/store.rs")
        self.assertIn('if store.backend == store::Backend::Flatpak {\n            let chip_rect', screen)
        self.assertIn("store.request_search(&query)", screen)
        self.assertIn("Repository", screen)
        self.assertIn("Signature", screen)


if __name__ == "__main__":
    unittest.main()
