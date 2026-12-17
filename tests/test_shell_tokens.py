"""The running shell and design/theme.toml cannot drift apart silently.

Three checks:
1. widget code contains no colour literal; every colour comes from the token file
2. the shell's own `--audit` prints AA-passing pairs for the palette it painted
3. the committed live captures have the pixel sizes their names claim
"""

import os
import re
import struct
import subprocess
import tomllib
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "shell", "src")
BIN = os.path.join(ROOT, "shell", "target", "release",
                   "aether-shell.exe" if os.name == "nt" else "aether-shell")
LIVE = os.path.join(ROOT, "design", "renders", "live")

HEX = re.compile(r"#[0-9A-Fa-f]{6}\b")
# materials.rs resolves token colours and applies the alpha recorded in
# design/materials.toml; it never invents an RGB literal of its own. branding.rs
# resolves the administrator's branding colour strings and owns the preset
# accents; those are organization data, not design tokens.
ALLOWED = {"tokens.rs", "materials.rs", "branding.rs"}


def rust_files():
    for base, _dirs, files in os.walk(SRC):
        for name in files:
            if name.endswith(".rs"):
                yield os.path.join(base, name)


class NoColourLiterals(unittest.TestCase):
    def test_widget_code_has_no_hex_colours(self):
        offenders = []
        for path in rust_files():
            if os.path.basename(path) in ALLOWED:
                continue
            text = open(path, encoding="utf-8").read()
            for number, line in enumerate(text.splitlines(), 1):
                if HEX.search(line):
                    offenders.append(f"{os.path.relpath(path, ROOT)}:{number}: {line.strip()}")
        self.assertEqual(offenders, [], "colour literals outside design/theme.toml:\n" + "\n".join(offenders))

    def test_widget_code_does_not_build_colours_from_bytes(self):
        offenders = []
        for path in rust_files():
            if os.path.basename(path) in ALLOWED:
                continue
            text = open(path, encoding="utf-8").read()
            for number, line in enumerate(text.splitlines(), 1):
                if "Color32::from_rgb" in line or "Color32::from_rgba" in line:
                    offenders.append(f"{os.path.relpath(path, ROOT)}:{number}: {line.strip()}")
        self.assertEqual(offenders, [])


class Audit(unittest.TestCase):
    def test_audit_meets_aa_in_both_modes(self):
        if not os.path.exists(BIN):
            self.skipTest("shell binary not built")
        for mode in ("dark", "light"):
            out = subprocess.run(
                [BIN, "--audit", "--mode", mode, "--tokens", os.path.join(ROOT, "design", "theme.toml")],
                capture_output=True,
                text=True,
                timeout=30,
            )
            self.assertEqual(out.returncode, 0, out.stderr)
            text = out.stdout
            self.assertIn("tokens:", text)
            for line in text.splitlines():
                if line.startswith("text-primary on surface-"):
                    ratio = float(line.rsplit(":", 2)[1])
                    self.assertGreaterEqual(ratio, 4.5, f"{mode}: {line}")
                if line.startswith("focus-ring on surface-"):
                    ratio = float(line.rsplit(":", 2)[1])
                    self.assertGreaterEqual(ratio, 3.0, f"{mode}: {line}")


class RuntimeTheme(unittest.TestCase):
    """The Theme object the widgets paint with must equal design/theme.toml."""

    def test_dumped_runtime_theme_matches_the_token_file(self):
        if not os.path.exists(BIN):
            self.skipTest("shell binary not built")
        with open(os.path.join(ROOT, "design", "theme.toml"), "rb") as handle:
            document = tomllib.load(handle)
        for mode in ("dark", "light"):
            out = subprocess.run(
                [BIN, "--mode", mode, "--dump-theme", "--tokens", os.path.join(ROOT, "design", "theme.toml")],
                capture_output=True,
                text=True,
                timeout=30,
            )
            self.assertEqual(out.returncode, 0, out.stderr)
            resolved = dict(re.findall(r"^color\.(\S+) (#[0-9A-F]{6})$", out.stdout, re.MULTILINE))
            palette = document["palette"][mode]
            self.assertEqual(set(resolved), set(palette), f"{mode}: runtime palette has different keys")
            for key, value in palette.items():
                self.assertEqual(resolved[key].upper(), value.upper(), f"{mode}: {key} drifted")
            radii = dict(re.findall(r"^radius\.(\S+) (\d+)$", out.stdout, re.MULTILINE))
            self.assertEqual(int(radii["window"]), document["radii"]["component"]["window"])
            self.assertEqual(int(radii["card"]), document["radii"]["component"]["card"])
            numbers = dict(re.findall(r"^(?:type|motion|interaction)\.(\S+) ([\d.]+)$", out.stdout, re.MULTILINE))
            self.assertEqual(float(numbers["base_ms"]), document["motion"]["base-ms"])
            self.assertEqual(float(numbers["tooltip_delay_ms"]), document["interaction"]["tooltip-delay-ms"])


def png_size(path):
    with open(path, "rb") as handle:
        head = handle.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a png")
    width, height = struct.unpack(">II", head[16:24])
    return width, height


class Captures(unittest.TestCase):
    def test_every_window_has_both_sizes_and_a_hidpi_capture(self):
        if not os.path.isdir(LIVE):
            self.skipTest("no live captures committed yet")
        names = set(os.listdir(LIVE))
        screens = ["desktop", "launcher", "control-center", "files", "settings", "monitor", "assistant", "menus", "store", "recovery", "hardware", "power", "connect"]
        for screen in screens:
            for size in ("1280x800", "1920x1080"):
                self.assertIn(f"{screen}-{size}.png", names, f"missing {screen} at {size}")
        self.assertIn("desktop-hidpi-2x-2560x1600.png", names)
        self.assertFalse([n for n in names if n.endswith(".svg")], "SVG proofs are not live captures")

    def test_interaction_and_state_captures_exist(self):
        if not os.path.isdir(LIVE):
            self.skipTest("no live captures committed yet")
        names = set(os.listdir(LIVE))
        required = [
            "tooltip-before-300ms-1280x800.png",
            "tooltip-after-900ms-1280x800.png",
            "focus-dock-1280x800.png",
            "focus-dock-light-1280x800.png",
            "focus-files-sidebar-1280x800.png",
            "focus-files-row-1280x800.png",
            "focus-dialog-cancel-1280x800.png",
            "focus-dialog-confirm-1280x800.png",
            "files-scrollbar-1280x800.png",
            "files-ellipsis-1280x800.png",
            "files-empty-1280x800.png",
            "files-loading-1280x800.png",
            "files-error-1280x800.png",
            "launcher-empty-1280x800.png",
            "monitor-loading-1280x800.png",
            "assistant-error-1280x800.png",
            "settings-reload-error-1280x800.png",
            "motion-normal-fade-1280x800.png",
            "motion-reduced-instant-1280x800.png",
            "menu-edge-flip-1280x800.png",
            "dialog-edge-flip-1280x800.png",
            "theme-switch-dark-1280x800.png",
            "theme-switch-light-1280x800.png",
            "CONTRAST.md",
        ]
        missing = [name for name in required if name not in names]
        self.assertEqual(missing, [], f"missing captures: {missing}")

    def test_live_captures_exist_with_expected_sizes(self):
        if not os.path.isdir(LIVE):
            self.skipTest("no live captures committed yet")
        names = [n for n in os.listdir(LIVE) if n.endswith(".png")]
        self.assertGreaterEqual(len(names), 10, "expected the full capture set")
        for name in names:
            width, height = png_size(os.path.join(LIVE, name))
            sizes = re.findall(r"(\d+)x(\d+)", name)
            if sizes:
                want = tuple(int(v) for v in sizes[-1])
                self.assertEqual((width, height), want, f"{name}: header says {width}x{height}")
            if "hidpi-2x" in name:
                self.assertEqual((width, height), (2560, 1600))


if __name__ == "__main__":
    unittest.main(verbosity=2)
