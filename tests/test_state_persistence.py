"""The selected glass mode and accessibility toggles must survive a restart.

This drives the real binary: one process changes the state through the same
commands the UI uses and writes the config file; a second, fresh process reads
it back. Nothing is mocked.
"""

import os
import subprocess
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(ROOT, "shell", "target", "release",
                   "aether-shell.exe" if os.name == "nt" else "aether-shell")


def run(*args):
    result = subprocess.run([BIN, *args], capture_output=True, text=True, timeout=120)
    if result.returncode != 0:
        raise AssertionError(f"exit {result.returncode}: {result.stderr}")
    return result.stdout


def parse(text):
    values = {}
    for line in text.splitlines():
        if line.startswith("state."):
            key, _, value = line.partition(" ")
            values[key[len("state."):]] = value
    return values


class Persistence(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="aether-state-")
        self.state = os.path.join(self.dir, "shell.toml")

    def test_mode_and_toggles_survive_a_restart(self):
        written = parse(run("--state", self.state, "--write-state", "--glass", "instant",
                            "--reduce-transparency", "--high-contrast"))
        self.assertEqual(written["glass"], "instant")
        self.assertTrue(os.path.exists(self.state), "the shell did not write its state file")

        restarted = parse(run("--state", self.state, "--print-state"))
        self.assertEqual(restarted["glass"], "instant")
        self.assertEqual(restarted["reduce_transparency"], "true")
        self.assertEqual(restarted["high_contrast"], "true")

    def test_cli_override_does_not_rewrite_the_saved_choice(self):
        run("--state", self.state, "--write-state", "--glass", "lightweight")
        shown = parse(run("--state", self.state, "--print-state", "--glass", "enhanced"))
        self.assertEqual(shown["glass"], "enhanced", "CLI must win for this run")
        again = parse(run("--state", self.state, "--print-state"))
        self.assertEqual(again["glass"], "lightweight", "printing must not persist the override")

    def test_desktop_layout_survives_a_restart(self):
        """Dock placement, wallpaper and widgets are desktop state too."""
        written = parse(run("--state", self.state, "--write-state", "--glass", "balanced",
                            "--dock", "left", "--dock-style", "taskbar",
                            "--dock-size", "compact", "--wallpaper", "meadow",
                            "--widgets", "--hide-icons"))
        self.assertEqual(written["dock_position"], "left")
        self.assertEqual(written["wallpaper"], "meadow")
        self.assertEqual(parse(run("--state", self.state, "--print-state"))["show_shortcuts"], "false")

        restarted = parse(run("--state", self.state, "--print-state"))
        self.assertEqual(restarted["dock_position"], "left")
        self.assertEqual(restarted["dock_style"], "taskbar")
        self.assertEqual(restarted["dock_size"], "compact")
        self.assertEqual(restarted["wallpaper"], "meadow")
        self.assertEqual(restarted["clock_widget"], "true")

    def test_blur_request_degrades_without_support(self):
        env = dict(os.environ, AETHER_COMPOSITOR_BLUR="1")
        result = subprocess.run([BIN, "--state", self.state, "--print-state"],
                                capture_output=True, text=True, timeout=120, env=env)
        self.assertEqual(result.returncode, 0)
        self.assertIn("blur.requested true", result.stdout)
        self.assertIn("active false", result.stdout)
        self.assertIn("precomposed fallback", result.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
