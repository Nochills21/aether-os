#!/usr/bin/env python3
"""Tests for the theme generator.

The generator is the one part of the theme pipeline that runs on any machine:
it reads design/theme.toml and writes aether.css, aether.qss and aether.ron.
These tests pin the contract the docs promise: every palette token appears in
every output, the outputs are deterministic, and a broken theme is rejected
instead of producing a partial file set.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts" / "lib"))

from theme_generator import (  # noqa: E402
    MODES,
    OUTPUTS,
    ThemeError,
    generate,
    load_theme,
)

THEME = ROOT / "design" / "theme.toml"
CLI = ROOT / "scripts" / "generate-theme.py"


class ThemeGeneratorTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.doc = load_theme(THEME)

    def out(self, name: str = "out") -> Path:
        # Nested on purpose: the generator must create the parent directories.
        return Path(self.tmp.name) / name / "nested"

    def read(self, name: str) -> str:
        return (self.out() / name).read_text(encoding="utf-8")

    def test_writes_all_three_files(self) -> None:
        paths = generate(THEME, self.out(), "dark")
        self.assertEqual([p.name for p in paths], list(OUTPUTS))
        for path in paths:
            self.assertTrue(path.is_file(), path)
            self.assertGreater(path.stat().st_size, 0, path)

    def test_css_defines_every_token_for_the_mode(self) -> None:
        generate(THEME, self.out(), "dark")
        css = self.read("aether.css")
        for token, value in self.doc["palette"]["dark"].items():
            name = token.replace("-", "_")
            self.assertIn(f"@define-color {name} {value.lower()};", css)
        self.assertNotIn(
            f"@define-color accent {self.doc['palette']['light']['accent'].lower()};",
            css,
        )

    def test_qss_inlines_the_palette(self) -> None:
        generate(THEME, self.out(), "light")
        qss = self.read("aether.qss")
        self.assertNotIn("@define-color", qss)
        for value in self.doc["palette"]["light"].values():
            self.assertIn(value.lower(), qss)
        radii = self.doc["radii"]
        self.assertIn(f"border-radius: {radii['md']}px;", qss)
        self.assertIn(f"border-radius: {radii['sm']}px;", qss)

    def test_ron_carries_the_document(self) -> None:
        generate(THEME, self.out(), "dark")
        ron = self.read("aether.ron")
        self.assertTrue(ron.startswith("// aether.ron"))
        self.assertIn('mode: "dark",', ron)
        self.assertIn(
            f'"surface-0": "{self.doc["palette"]["dark"]["surface-0"].lower()}",', ron
        )
        self.assertIn(f'ui: "{self.doc["fonts"]["ui"]}",', ron)
        for name, value in self.doc["radii"].items():
            if isinstance(value, dict):
                continue
            self.assertIn(f"{name}: {value},", ron)
        self.assertIn(f"body: {self.doc['type']['body']},", ron)
        self.assertIn(f"window: {self.doc['radii']['component']['window']},", ron)

    def test_output_is_deterministic(self) -> None:
        first = generate(THEME, self.out("one"), "light")
        second = generate(THEME, self.out("two"), "light")
        for a, b in zip(first, second):
            self.assertEqual(a.read_bytes(), b.read_bytes(), a.name)

    def test_modes_differ(self) -> None:
        generate(THEME, self.out("dark"), "dark")
        generate(THEME, self.out("light"), "light")
        dark_css = (self.out("dark") / "aether.css").read_text(encoding="utf-8")
        light_css = (self.out("light") / "aether.css").read_text(encoding="utf-8")
        self.assertIn(self.doc["palette"]["dark"]["surface-0"].lower(), dark_css)
        self.assertIn(self.doc["palette"]["light"]["surface-0"].lower(), light_css)
        self.assertNotEqual(dark_css, light_css)

    def test_rejects_unknown_mode(self) -> None:
        with self.assertRaises(ThemeError):
            generate(THEME, self.out(), "sepia")

    def test_rejects_broken_theme(self) -> None:
        broken = Path(self.tmp.name) / "broken.toml"
        broken.write_text('name = "Broken"\n', encoding="utf-8")
        with self.assertRaises(ThemeError):
            load_theme(broken)
        with self.assertRaises(ThemeError):
            load_theme(Path(self.tmp.name) / "absent.toml")

    def test_cli_writes_and_reports(self) -> None:
        dest = Path(self.tmp.name) / "cli"
        proc = subprocess.run(
            [sys.executable, str(CLI), "--theme", str(THEME),
             "--out", str(dest), "--mode", "light"],
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertIn("aether.css", proc.stdout)
        for name in OUTPUTS:
            self.assertTrue((dest / name).is_file(), name)

    def test_every_mode_is_covered(self) -> None:
        self.assertEqual(set(MODES), {"dark", "light"})
        for mode in MODES:
            generate(THEME, self.out(mode), mode)


if __name__ == "__main__":
    unittest.main(verbosity=2)
