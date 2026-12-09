#!/usr/bin/env python3
"""Unit tests for the WCAG contrast maths.

Reference values come from published WCAG calculations (see the anti-slop
contrast table). If these drift, every accessibility claim in the project is
suspect, so they are pinned exactly.
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "scripts" / "lib"))

from contrast import AA_LARGE, AA_NORMAL, ratio, rel_luminance, verdict  # noqa: E402


class TestContrast(unittest.TestCase):
    def test_extremes(self) -> None:
        self.assertAlmostEqual(ratio("#000000", "#FFFFFF"), 21.0, places=2)
        self.assertAlmostEqual(ratio("#FFFFFF", "#FFFFFF"), 1.0, places=2)

    def test_known_reference_pairs(self) -> None:
        cases = [
            ("#FFFFFF", "#333333", 12.63),
            ("#FFFFFF", "#666666", 5.74),
            ("#777777", "#FFFFFF", 4.48),
            ("#FFFFFF", "#888888", 3.54),
            ("#FFFFFF", "#999999", 2.85),
            ("#555555", "#000000", 2.82),
        ]
        for fg, bg, expected in cases:
            with self.subTest(fg=fg, bg=bg):
                self.assertAlmostEqual(ratio(fg, bg), expected, places=1)

    def test_near_threshold_still_fails(self) -> None:
        # 4.4983:1 rounds to 4.50 for display and must still fail 4.5:1.
        r = ratio("#777777", "#070707")
        self.assertAlmostEqual(r, 4.50, places=2)
        self.assertEqual(verdict(r, AA_NORMAL), "FAIL")
        self.assertEqual(verdict(r, AA_LARGE), "PASS")

    def test_order_invariance(self) -> None:
        self.assertAlmostEqual(ratio("#8A4F26", "#F1EAE0"), ratio("#F1EAE0", "#8A4F26"), places=6)

    def test_short_hex(self) -> None:
        self.assertAlmostEqual(ratio("#fff", "#000"), 21.0, places=2)

    def test_luminance_bounds(self) -> None:
        self.assertAlmostEqual(rel_luminance("#000000"), 0.0, places=6)
        self.assertAlmostEqual(rel_luminance("#FFFFFF"), 1.0, places=6)

    def test_invalid_input(self) -> None:
        for bad in ("", "#12", "#GGGGGG", "red"):
            with self.subTest(bad=bad):
                with self.assertRaises(ValueError):
                    ratio(bad, "#000000")


if __name__ == "__main__":
    unittest.main(verbosity=2)
