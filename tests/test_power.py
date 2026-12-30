#!/usr/bin/env python3
"""Run the shell's --test-power self-test and check the power sources.

The self-test drives the real engine against a scripted runner, so it runs on
any host: it never suspends, dims, changes a profile or touches systemd,
power-profiles-daemon or brightnessctl outside the scripted replies.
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
    "shell/src/power.rs",
    "shell/src/power/support.rs",
    "shell/src/screens/power.rs",
    "docs/AETHER_POWER.md",
]

REQUIRED_SCENARIOS = [
    "battery source detected",
    "remaining time estimated from measured draw",
    "health is full over design capacity",
    "Maximum Performance needs confirmation",
    "the AC profile is applied",
    "auto switching can be turned off",
    "the display dims below the threshold",
    "brightness is restored on AC",
    "a long gap counts as a resume",
    "a missing daemon is called out",
    "the plan applies once approved",
    "suspend runs once confirmed",
    "a background cap applies once confirmed",
    "no component is called defective",
    "no command runs through a shell",
]

REQUIRED_DOC_SECTIONS = [
    "## 1. Profiles",
    "## 2. Battery",
    "## 3. Hardware control",
    "## 4. Smart optimization",
    "## 5. Battery-preserving design",
    "## 6. Interface",
    "## 7. Testing",
    "## 8. Measured or not",
]


class PowerSelfTest(unittest.TestCase):
    def setUp(self):
        if not os.path.exists(BIN):
            self.skipTest("release binary not built")

    def test_sources_exist(self):
        for path in REQUIRED_SOURCES:
            self.assertTrue(os.path.exists(os.path.join(ROOT, path)), path)

    def test_self_test_passes(self):
        run = subprocess.run([BIN, "--test-power"], capture_output=True, text=True)
        if run.returncode != 0:
            failures = [line for line in run.stdout.splitlines() if line.startswith("FAIL  power ::")]
            summary = [line for line in run.stdout.splitlines() if line.startswith("power self-test:")]
            self.fail("\n".join(failures + summary) or (run.stdout + run.stderr)[-5000:])
        self.assertRegex(run.stdout, r"power self-test: \d+ passed, 0 failed")
        self.assertRegex(run.stdout, r"power self-test: \d+ passed, 0 failed")
        checks = [line for line in run.stdout.splitlines() if line.startswith("PASS  power ::")]
        self.assertGreaterEqual(len(checks), 120, "expected the full power check set")

    def test_self_test_covers_the_required_scenarios(self):
        run = subprocess.run([BIN, "--test-power"], capture_output=True, text=True)
        out = run.stdout
        missing = [needle for needle in REQUIRED_SCENARIOS if needle not in out]
        self.assertEqual(missing, [], f"missing scenarios: {missing}")

    def test_document_is_complete(self):
        with open(os.path.join(ROOT, "docs/AETHER_POWER.md"), encoding="utf-8") as handle:
            text = handle.read()
        for heading in REQUIRED_DOC_SECTIONS:
            self.assertIn(heading, text)
        lowered = text.lower()
        self.assertIn("measured", lowered)
        self.assertIn("estimate", lowered)
        self.assertIn("confirmation", lowered)
        # The honest limitation must stay in the document.
        self.assertIn("windows host", lowered)
        self.assertIn("have not been observed on physical hardware", lowered)


if __name__ == "__main__":
    unittest.main()
