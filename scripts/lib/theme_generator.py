#!/usr/bin/env python3
"""Generate the per-toolkit theme files from design/theme.toml.

One palette per run, so a Light/Dark switch is regenerating the three files and
pointing the toolkit at the new directory. Output is deterministic: colour
tokens are sorted, nothing is timestamped.

  aether.css  GTK 4: @define-color entries only, no widget rules
  aether.qss  Qt 6: literal colour values in a small base stylesheet
  aether.ron  iced: a token document (colours, fonts, spacing, radii, motion)

The generated files are not loaded by any runtime code yet; see ADR-0014.
"""

from __future__ import annotations

import tomllib
from pathlib import Path

MODES = ("dark", "light")
OUTPUTS = ("aether.css", "aether.qss", "aether.ron")
REQUIRED_SECTIONS = ("palette", "fonts", "spacing", "radii", "motion")
_HEX_DIGITS = set("0123456789abcdefABCDEF")


class ThemeError(ValueError):
    """The theme file cannot be turned into toolkit files."""


def _is_hex(value: object) -> bool:
    if not isinstance(value, str):
        return False
    text = value.strip()
    return (
        len(text) in (4, 7)
        and text.startswith("#")
        and all(char in _HEX_DIGITS for char in text[1:])
    )


def load_theme(path: str | Path) -> dict:
    """Read and validate a theme file, raising ThemeError with a usable message."""
    theme_path = Path(path)
    try:
        with theme_path.open("rb") as handle:
            doc = tomllib.load(handle)
    except FileNotFoundError as exc:
        raise ThemeError(f"theme not found: {theme_path}") from exc
    except tomllib.TOMLDecodeError as exc:
        raise ThemeError(f"{theme_path} is not valid TOML: {exc}") from exc

    for section in REQUIRED_SECTIONS:
        if not isinstance(doc.get(section), dict):
            raise ThemeError(f"theme has no [{section}] section")
    if not isinstance(doc.get("name"), str):
        raise ThemeError("theme has no name")

    palette = doc["palette"]
    missing = [mode for mode in MODES if not isinstance(palette.get(mode), dict)]
    if missing:
        raise ThemeError(f"palette is missing: {', '.join(missing)}")

    key_sets = {mode: set(palette[mode]) for mode in MODES}
    if key_sets["dark"] != key_sets["light"]:
        raise ThemeError("palette dark and light must define the same token names")
    for mode in MODES:
        for token, value in palette[mode].items():
            if not _is_hex(value):
                raise ThemeError(f"palette.{mode}.{token} is not a hex colour: {value!r}")
    return doc


def _colors(doc: dict, mode: str) -> dict[str, str]:
    return {
        token: value.lower()
        for token, value in sorted(doc["palette"][mode].items())
    }


def _qss_header(doc: dict, mode: str) -> list[str]:
    return [
        "/* aether.qss - generated from design/theme.toml by scripts/generate-theme.py.",
        f" * mode: {mode}. Do not edit; regenerate instead. */",
        "",
    ]


def render_css(doc: dict, mode: str) -> str:
    """GTK 4 token definitions. Widget rules stay in the shell's own CSS."""
    fonts = doc["fonts"]
    lines = [
        "/* aether.css - generated from design/theme.toml by scripts/generate-theme.py.",
        f" * mode: {mode}. Do not edit; regenerate instead.",
        " * Token definitions only: reference these as @surface_0, @text_primary, ...",
        f" * fonts: {fonts['ui']} (UI), {fonts['mono']} (mono). */",
        "",
    ]
    lines.extend(
        f"@define-color {token.replace('-', '_')} {value};"
        for token, value in _colors(doc, mode).items()
    )
    lines.append("")
    return "\n".join(lines)


def render_qss(doc: dict, mode: str) -> str:
    """Qt 6 style sheet: QSS has no variables, so the values are inlined."""
    colors = _colors(doc, mode)
    fonts = doc["fonts"]
    spacing = doc["spacing"]
    radii = doc["radii"]
    pad_y = spacing["scale"][1]
    pad_x = spacing["gutter"]
    scrollbar_width = spacing["scale"][2]

    lines = _qss_header(doc, mode)
    lines.append("/* tokens (for reference; QSS has no custom properties):")
    lines.extend(f" *   {token} = {value}" for token, value in colors.items())
    lines.extend([" */", ""])

    lines.append("QWidget {")
    lines.append(f"    background-color: {colors['surface-0']};")
    lines.append(f"    color: {colors['text-primary']};")
    lines.append(f'    font-family: "{fonts["ui"]}", "{fonts["ui-fallback"]}";')
    lines.append("}")
    lines.append("")
    lines.append("QPushButton {")
    lines.append(f"    background-color: {colors['surface-2']};")
    lines.append(f"    color: {colors['text-primary']};")
    lines.append(f"    border: 1px solid {colors['border-subtle']};")
    lines.append(f"    border-radius: {radii['md']}px;")
    lines.append(f"    padding: {pad_y}px {pad_x}px;")
    lines.append("}")
    lines.append("QPushButton:hover {")
    lines.append(f"    background-color: {colors['surface-3']};")
    lines.append("}")
    lines.append("QPushButton:pressed {")
    lines.append(f"    background-color: {colors['selection']};")
    lines.append("}")
    lines.append("QPushButton:disabled {")
    lines.append(f"    color: {colors['text-disabled']};")
    lines.append("}")
    lines.append("")
    lines.append("QLineEdit, QComboBox, QSpinBox, QPlainTextEdit {")
    lines.append(f"    background-color: {colors['surface-1']};")
    lines.append(f"    color: {colors['text-primary']};")
    lines.append(f"    border: 1px solid {colors['border-strong']};")
    lines.append(f"    border-radius: {radii['sm']}px;")
    lines.append(f"    padding: {pad_y}px {pad_y}px;")
    lines.append("}")
    lines.append("QLineEdit:focus, QComboBox:focus, QSpinBox:focus {")
    lines.append(f"    border: 2px solid {colors['focus-ring']};")
    lines.append("}")
    lines.append("")
    lines.append("QMenu, QToolTip {")
    lines.append(f"    background-color: {colors['surface-4']};")
    lines.append(f"    color: {colors['text-primary']};")
    lines.append(f"    border: 1px solid {colors['border-subtle']};")
    lines.append(f"    border-radius: {radii['lg']}px;")
    lines.append("}")
    lines.append("")
    lines.append("QScrollBar:vertical {")
    lines.append(f"    background: {colors['surface-1']};")
    lines.append(f"    width: {scrollbar_width}px;")
    lines.append("}")
    lines.append("QScrollBar::handle:vertical {")
    lines.append(f"    background: {colors['border-strong']};")
    lines.append(f"    border-radius: {radii['sm']}px;")
    lines.append("    min-height: 24px;")
    lines.append("}")
    lines.append("")
    return "\n".join(lines)


def render_ron(doc: dict, mode: str) -> str:
    """iced token document. Not iced's native Palette struct; a loader maps it."""
    colors = _colors(doc, mode)
    fonts = doc["fonts"]
    spacing = doc["spacing"]
    radii = {k: v for k, v in doc["radii"].items() if not isinstance(v, dict)}
    component = doc["radii"].get("component", {})
    typ = doc.get("type", {})
    motion = doc["motion"]

    lines = [
        "// aether.ron - generated from design/theme.toml by scripts/generate-theme.py.",
        f"// mode: {mode}. Do not edit; regenerate instead.",
        "// A token document: the iced/libcosmic loader maps these names itself.",
        "Theme(",
        f'    name: "{doc["name"]}",',
        f'    version: "{doc.get("version", "0")}",',
        f'    mode: "{mode}",',
        "    colors: {",
    ]
    lines.extend(f'        "{token}": "{value}",' for token, value in colors.items())
    lines.extend([
        "    },",
        "    fonts: (",
        f'        ui: "{fonts["ui"]}",',
        f'        fallback: "{fonts["ui-fallback"]}",',
        f'        mono: "{fonts["mono"]}",',
        "    ),",
        "    spacing: (",
        f'        unit: {spacing["unit"]},',
        f'        gutter: {spacing["gutter"]},',
        f'        window_padding: {spacing["window-padding"]},',
        "    ),",
        "    radii: (",
    ])
    lines.extend(f"        {name}: {value}," for name, value in radii.items())
    lines.extend([
        "    ),",
        "    radii_components: (",
    ])
    lines.extend(f"        {name}: {value}," for name, value in component.items())
    lines.extend([
        "    ),",
        "    type_scale: (",
    ])
    for role, value in typ.items():
        if isinstance(value, int):
            lines.append(f"        {role.replace('-', '_')}: {value},")
    lines.extend([
        "    ),",
        "    motion: (",
        f'        fast_ms: {motion["fast-ms"]},',
        f'        base_ms: {motion["base-ms"]},',
        f'        slow_ms: {motion["slow-ms"]},',
        f'        easing: "{motion["easing"]}",',
        "    ),",
        ")",
        "",
    ])
    return "\n".join(lines)


def generate(theme_path: str | Path, out_dir: str | Path, mode: str = "dark") -> list[Path]:
    """Write the three toolkit files for one mode; return their paths."""
    if mode not in MODES:
        raise ThemeError(f"unknown mode {mode!r}; expected one of {', '.join(MODES)}")
    doc = load_theme(theme_path)
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    rendered = {
        "aether.css": render_css(doc, mode),
        "aether.qss": render_qss(doc, mode),
        "aether.ron": render_ron(doc, mode),
    }
    paths = []
    for name in OUTPUTS:
        path = out / name
        path.write_text(rendered[name], encoding="utf-8", newline="\n")
        paths.append(path)
    return paths
