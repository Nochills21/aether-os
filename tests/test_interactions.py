"""Drive the Liquid Desktop with synthetic input and assert what changed.

The shell's `--test-interactions` mode feeds egui raw pointer and key events into
the same ShellCore::draw path as the live window. This wrapper is what the full
suite runs: it fails on any assertion, on a missing resolution/scale, or when a
required interaction never appears in the report.
"""

import os
import re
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

REQUIRED = [
    "Ctrl+1 selects workspace 1",
    "Ctrl+4 selects workspace 4",
    "Ctrl+Alt+T enables tiling",
    "Ctrl+Alt+T gives tiled windows distinct columns",
    "Ctrl+Alt+T toggles tiling off",
    "Ctrl+Alt+L locks the desktop",
    "Ctrl+Alt+Up raises volume",
    "Ctrl+Alt+Right raises brightness",
    "Ctrl+Alt+Left lowers brightness back",
    "Escape closes Control Center",
    "Escape closes the notification panel",
    "Escape closes the calendar",
    "Enter does not unlock without a password",
    "Alt+Tab opens the application switcher",
    "releasing Alt commits and closes the switcher",
    "Alt+Tab focuses the other window",
    "drag to the left edge snaps to the left half",
    "drag to the right edge snaps to the right half",
    "drag to the top edge maximizes",
    "dock rotates to the requested edge",
    "dock geometry is a floating left column",
    "dock geometry sits below the panel at the top",
    "dock geometry is a floating right column",
    "dock geometry is a floating bottom bar",
    "dock context action switches to taskbar",
    "taskbar geometry spans the full screen width",
    "dock context action switches to compact",
    "compact taskbar is 50 px thick",
    "dock context action returns to floating",
    "desktop action advances the wallpaper",
    "desktop action hides the shortcut grid",
    "desktop action enables the clock widget",
    "desktop action locks the desktop",
    "desktop action opens Files",
    "desktop action opens Settings",
    # Missions 24-34, driven through the same input path.
    "Ctrl+K opens the command palette",
    "typing filters the palette",
    "arrow keys move the selection",
    "Tab narrows the result kind",
    "Escape closes the palette",
    "Enter opens the selected result",
    "Ctrl+Alt+Enter opens Aether Terminal",
    "the typed command reaches the process",
    "the process output comes back",
    "the exit code is reported",
    "cd changes the session folder",
    "each tab keeps its own history",
    "the session keeps both tabs after switching away",
    "dropping a window on a collection adds it",
    "the dropped window is saved to disk",
    "pressing F8 binds notifications to it",
    "a conflicting chord is refused",
    "the guard keeps F8 from firing while typing",
    "F8 works once no text field has focus",
    "a long command starts",
    "Ctrl+C stops the long command",
]


class Interactions(unittest.TestCase):
    def test_synthetic_input_drives_each_desktop_interaction(self):
        self.assertTrue(os.path.exists(BIN), f"build the shell first: {BIN} missing")
        result = subprocess.run([BIN, "--test-interactions"], capture_output=True, text=True, timeout=1800)
        output = result.stdout + result.stderr
        self.assertEqual(result.returncode, 0, output[-4000:])

        totals = re.findall(r"interaction: total (\d+) passed, (\d+) failed", output)
        self.assertTrue(totals, "no interaction summary in output")
        passed, failed = (int(value) for value in totals[-1])
        self.assertEqual(failed, 0, output[-4000:])
        self.assertGreaterEqual(passed, 150, "the interaction harness ran fewer assertions than expected")

        for label in ("1280x800@1x", "1920x1080@1x", "1280x800@1.5x"):
            rows = re.findall(rf"RESULT {re.escape(label)}: (\d+) passed, (\d+) failed", output)
            self.assertTrue(rows, f"missing run at {label}")
            label_passed, label_failed = (int(value) for value in rows[-1])
            self.assertEqual(label_failed, 0, f"{label} reported failures")
            self.assertGreaterEqual(label_passed, 50, f"{label} ran too few assertions")

        for needle in REQUIRED:
            self.assertIn(needle, output, f"interaction missing from the run: {needle}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
