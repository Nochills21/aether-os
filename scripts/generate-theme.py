#!/usr/bin/env python3
"""Write aether.css, aether.qss and aether.ron from design/theme.toml.

Usage:
  scripts/generate-theme.py --mode dark  --out build/theme
  scripts/generate-theme.py --mode light --out build/theme-light

Exit codes: 0 = files written, 2 = bad theme, bad mode or unreadable input.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "lib"))

from theme_generator import MODES, ThemeError, generate  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Generate toolkit theme files from design/theme.toml."
    )
    parser.add_argument("--theme", type=Path, default=ROOT / "design" / "theme.toml")
    parser.add_argument("--out", type=Path, default=ROOT / "build" / "theme")
    parser.add_argument("--mode", choices=MODES, default="dark")
    args = parser.parse_args(argv)

    try:
        paths = generate(args.theme, args.out, args.mode)
    except ThemeError as exc:
        print(f"generate-theme: {exc}", file=sys.stderr)
        return 2
    for path in paths:
        print(path)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
