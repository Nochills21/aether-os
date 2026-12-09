#!/usr/bin/env python3
"""The committed layout proofs must match a fresh render from theme.toml.

This is visual regression at the composition level: change a spacing step, a
radius or a colour and the affected proofs differ, so the diff is reviewed
instead of discovered later in a screenshot. It does not prove the shipping
shell renders anything; it proves the tokens still produce the intended layout.
"""

from __future__ import annotations

import copy
import importlib.util
import sys
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RENDERER = ROOT / "scripts" / "render-screens.py"
THEME = ROOT / "design" / "theme.toml"
RENDERS = ROOT / "design" / "renders"

spec = importlib.util.spec_from_file_location("render_screens", RENDERER)
assert spec and spec.loader
renderer = importlib.util.module_from_spec(spec)
# Dataclasses resolve annotations through sys.modules during exec.
sys.modules[spec.name] = renderer
spec.loader.exec_module(renderer)


class DesignRendersTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.tokens = tomllib.loads(THEME.read_text(encoding="utf-8"))

    def test_every_screen_and_size_is_committed_and_current(self) -> None:
        for screen in renderer.SCREENS:
            for width, height in renderer.SIZES:
                with self.subTest(screen=screen, size=f"{width}x{height}"):
                    fresh = renderer.render(screen, width, height, self.tokens, "dark")
                    path = RENDERS / f"{screen}-{width}x{height}.svg"
                    self.assertTrue(path.is_file(), f"missing proof: {path.name}")
                    self.assertEqual(
                        path.read_text(encoding="utf-8"), fresh,
                        f"{path.name} is stale; run python scripts/render-screens.py",
                    )

    def test_proofs_are_labelled_and_offline(self) -> None:
        for path in sorted(RENDERS.glob("*.svg")):
            text = path.read_text(encoding="utf-8")
            self.assertIn("layout proof, not a screenshot", text, path.name)
            self.assertNotIn('href="http', text, f"{path.name} references the network")
            self.assertNotIn("<script", text, f"{path.name} embeds script")

    def test_layout_stays_inside_the_canvas(self) -> None:
        # render() raises on an out-of-bounds box; also assert nothing is empty.
        for screen in renderer.SCREENS:
            svg = renderer.render(screen, 1280, 800, self.tokens, "dark")
            self.assertGreater(svg.count("<rect"), 3, f"{screen} looks empty")

    def test_a_token_change_changes_the_proof(self) -> None:
        before = renderer.render("desktop", 1280, 800, self.tokens, "dark")
        changed = copy.deepcopy(self.tokens)
        changed["palette"]["dark"]["accent"] = "#FF0000"
        after = renderer.render("desktop", 1280, 800, changed, "dark")
        self.assertNotEqual(before, after, "the proof does not read the accent token")

    def test_both_modes_render(self) -> None:
        for mode in ("dark", "light"):
            svg = renderer.render("settings", 1280, 800, self.tokens, mode)
            self.assertIn(self.tokens["palette"][mode]["surface-0"], svg)


if __name__ == "__main__":
    unittest.main(verbosity=2)
