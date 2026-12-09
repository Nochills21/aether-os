"""Terminal styling from the AetherOS design tokens.

Reads `design/theme.toml` (the same file the desktop lint gate uses) and maps a
few semantic roles to 24-bit ANSI colours. If the file is missing, or NO_COLOR is
set, everything renders plain: a terminal is a text surface first.
"""

from __future__ import annotations

import os
import tomllib
from pathlib import Path


class Palette:
    def __init__(self, tokens: dict[str, str] | None = None, enabled: bool = False) -> None:
        self.tokens = tokens or {}
        self.enabled = enabled

    def _rgb(self, hex_value: str) -> str:
        v = hex_value.lstrip("#")
        r, g, b = int(v[0:2], 16), int(v[2:4], 16), int(v[4:6], 16)
        return f"\x1b[38;2;{r};{g};{b}m"

    def paint(self, role: str, text: str) -> str:
        if not self.enabled or role not in self.tokens:
            return text
        return f"{self._rgb(self.tokens[role])}{text}\x1b[0m"

    # semantic helpers -------------------------------------------------
    def accent(self, text: str) -> str:
        return self.paint("accent", text)

    def muted(self, text: str) -> str:
        return self.paint("text-tertiary", text)

    def primary(self, text: str) -> str:
        return self.paint("text-primary", text)

    def danger(self, text: str) -> str:
        return self.paint("danger", text)

    def success(self, text: str) -> str:
        return self.paint("success", text)


def load_palette(theme_path: Path | None = None, dark: bool = True) -> Palette:
    if os.environ.get("NO_COLOR"):
        return Palette(enabled=False)
    if os.environ.get("AETHER_AI_NO_COLOR"):
        return Palette(enabled=False)
    path = theme_path or Path(__file__).resolve().parents[2] / "design" / "theme.toml"
    if not path.is_file():
        return Palette(enabled=False)
    try:
        with path.open("rb") as fh:
            doc = tomllib.load(fh)
        tokens = doc.get("palette", {}).get("dark" if dark else "light", {})
    except (OSError, tomllib.TOMLDecodeError):
        return Palette(enabled=False)
    return Palette({k: v for k, v in tokens.items() if isinstance(v, str)}, enabled=bool(tokens))
