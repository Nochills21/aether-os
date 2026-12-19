#!/usr/bin/env python3
"""WCAG 2.x relative-luminance and contrast-ratio maths.

Used by scripts/lib/design_lint.py and tests/test_contrast.py, and usable
directly as a contrast checker:

    python scripts/lib/contrast.py "#FFFFFF" "#777777"
    # normal text: FAIL (4.48 < 4.5)
    # large text:  PASS (4.48 >= 3.0)

Formulas follow WCAG 2.1/2.2: ratio = (L1 + 0.05) / (L2 + 0.05) with
L = 0.2126R + 0.7152G + 0.0722B over linearised channels. Ratios are
compared unrounded so 4.498 still fails 4.5.
"""

from __future__ import annotations

import sys

AA_NORMAL = 4.5
AA_LARGE = 3.0
AA_NON_TEXT = 3.0


def hex_to_rgb(value: str) -> tuple[float, float, float]:
    """Parse '#rgb' or '#rrggbb' into three floats in 0..1."""
    v = value.strip().lstrip("#")
    if len(v) == 3:
        v = "".join(ch * 2 for ch in v)
    if len(v) != 6:
        raise ValueError(f"not a 3- or 6-digit hex colour: {value!r}")
    try:
        return tuple(int(v[i : i + 2], 16) / 255.0 for i in (0, 2, 4))  # type: ignore[return-value]
    except ValueError as exc:
        raise ValueError(f"not a hex colour: {value!r}") from exc


def _linearise(channel: float) -> float:
    return channel / 12.92 if channel <= 0.03928 else ((channel + 0.055) / 1.055) ** 2.4


def rel_luminance(color: str) -> float:
    r, g, b = (_linearise(c) for c in hex_to_rgb(color))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def ratio(fg: str, bg: str) -> float:
    """Contrast ratio between two colours, always >= 1.0."""
    a = rel_luminance(fg)
    b = rel_luminance(bg)
    hi, lo = (a, b) if a >= b else (b, a)
    return (hi + 0.05) / (lo + 0.05)


def verdict(value: float, threshold: float) -> str:
    return "PASS" if value >= threshold else "FAIL"


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__.strip().splitlines()[-6], file=sys.stderr)
        print("usage: contrast.py <foreground> <background>", file=sys.stderr)
        return 2
    fg, bg = argv[1], argv[2]
    try:
        r = ratio(fg, bg)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    normal = verdict(r, AA_NORMAL)
    large = verdict(r, AA_LARGE)
    print(f"{fg} on {bg}: {r:.2f}:1")
    print(f"  normal text (>= {AA_NORMAL}): {normal}")
    print(f"  large text  (>= {AA_LARGE}): {large}")
    print(f"  non-text    (>= {AA_NON_TEXT}): {verdict(r, AA_NON_TEXT)}")
    return 0 if normal == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
