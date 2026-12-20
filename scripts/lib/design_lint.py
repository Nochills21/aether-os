#!/usr/bin/env python3
"""Lint design/theme.toml against the AetherOS design contract.

Every rule here is enforceable and independent of taste:
  * schema/token completeness for both themes
  * WCAG 2.x contrast for declared semantic pairs
  * radii from a closed scale (no arbitrary 7px/10px corners)
  * spacing multiples of 4 px (medium+ steps multiples of 8)
  * motion <= 240 ms, blur <= 8 px, no gradients, no translucency
  * licensed-font allowlist, ascending type scale, no accent in the magenta band (290-330 deg)
  * component radii must reuse a value from the closed scale

Exit codes: 0 = all rules pass, 1 = rule violations, 2 = input error.
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from contrast import AA_LARGE, AA_NON_TEXT, AA_NORMAL, ratio  # noqa: E402

ALLOWED_RADII = {0, 2, 4, 8, 12, 999}
ALLOWED_FONTS = {"IBM Plex Sans", "IBM Plex Mono", "Noto Sans"}
MAX_MOTION_MS = 240
MAX_BLUR_PX = 8
# Violet (250-290 deg) is the owner-approved accent family. The band this
# rule rejects is the magenta-violet default of generated AI interfaces (290-330).
VIOLET_LOW, VIOLET_HIGH = 290, 330
SURFACES = [f"surface-{i}" for i in range(5)]

REQUIRED_COLORS = SURFACES + [
    "text-primary",
    "text-secondary",
    "text-tertiary",
    "text-disabled",
    "on-accent",
    "accent",
    "accent-hover",
    "accent-muted",
    "border-subtle",
    "border-strong",
    "focus-ring",
    "danger",
    "success",
    "warning",
    "info",
    "selection",
]

# (foreground token, background token, threshold, rationale)
CONTRAST_PAIRS: list[tuple[str, str, float, str]] = []

for _s in SURFACES:
    CONTRAST_PAIRS.append(("text-primary", _s, AA_NORMAL, "body text on every surface"))
for _s in SURFACES[:4]:
    CONTRAST_PAIRS.append(("text-secondary", _s, AA_NORMAL, "secondary text"))
for _s in SURFACES[:3]:
    CONTRAST_PAIRS.append(("text-tertiary", _s, AA_NORMAL, "captions and metadata"))
CONTRAST_PAIRS += [
    ("text-disabled", "surface-1", AA_NON_TEXT, "disabled text stays perceivable"),
    ("on-accent", "accent", AA_NORMAL, "label on accent fill"),
    ("on-accent", "accent-hover", AA_NORMAL, "label on accent hover"),
    ("accent", "surface-0", AA_NON_TEXT, "accent as indicator/border"),
    ("focus-ring", "surface-1", AA_NON_TEXT, "focus indicator 3:1"),
    ("focus-ring", "surface-0", AA_NON_TEXT, "focus indicator on base"),
    ("border-strong", "surface-1", AA_NON_TEXT, "control boundary 3:1"),
    ("border-strong", "surface-2", AA_NON_TEXT, "control boundary 3:1"),
    ("danger", "surface-1", AA_NORMAL, "error text"),
    ("success", "surface-1", AA_NORMAL, "success text"),
    ("warning", "surface-1", AA_NORMAL, "warning text"),
    ("info", "surface-1", AA_NORMAL, "info text"),
]


class Report:
    def __init__(self) -> None:
        self.failures: list[str] = []
        self.warnings: list[str] = []
        self.checks = 0

    def require(self, ok: bool, message: str) -> bool:
        self.checks += 1
        if not ok:
            self.failures.append(message)
        return ok

    def warn(self, message: str) -> None:
        self.warnings.append(message)


def hsv_hue(value: str) -> float:
    """Hue in degrees for a #rrggbb colour; 0 for greys."""
    v = value.lstrip("#")
    if len(v) == 3:
        v = "".join(c * 2 for c in v)
    r, g, b = (int(v[i:i + 2], 16) / 255.0 for i in (0, 2, 4))
    high, low = max(r, g, b), min(r, g, b)
    if high == low:
        return 0.0
    delta = high - low
    if high == r:
        hue = ((g - b) / delta) % 6
    elif high == g:
        hue = (b - r) / delta + 2
    else:
        hue = (r - g) / delta + 4
    return (hue * 60.0) % 360.0


def is_hex(value: object) -> bool:
    if not isinstance(value, str):
        return False
    v = value.strip()
    return v.startswith("#") and len(v) in (4, 7) and all(c in "0123456789abcdefABCDEF" for c in v[1:])


def lint(doc: dict) -> Report:
    rep = Report()

    # ---- meta -------------------------------------------------------------
    for key in ("schema", "name", "version"):
        rep.require(key in doc, f"meta: missing '{key}'")
    rep.require(doc.get("schema") == 1, "meta: unsupported schema (expected 1)")

    # ---- fonts ------------------------------------------------------------
    fonts = doc.get("fonts", {})
    if rep.require(bool(fonts), "fonts: section missing"):
        for role, family in fonts.items():
            if role.endswith("-fallback"):
                continue
            rep.require(
                family in ALLOWED_FONTS,
                f"fonts.{role}: '{family}' is not on the licensed allowlist {sorted(ALLOWED_FONTS)}",
            )

    # ---- spacing ----------------------------------------------------------
    spacing = doc.get("spacing", {})
    unit = spacing.get("unit")
    rep.require(unit == 4, f"spacing.unit: must be 4, found {unit!r}")
    for step in spacing.get("scale", []):
        rep.require(step % 4 == 0, f"spacing.scale: {step}px is not a multiple of 4")
        if step >= 16:
            rep.require(step % 8 == 0, f"spacing.scale: {step}px (medium+) is not a multiple of 8")

    # ---- type -------------------------------------------------------------
    typ = doc.get("type", {})
    if rep.require(bool(typ), "type: section missing"):
        scale = typ.get("scale", [])
        rep.require(
            all(isinstance(size, int) for size in scale),
            "type.scale: every step must be an integer pixel size",
        )
        rep.require(
            scale == sorted(scale) and len(set(scale)) == len(scale),
            "type.scale: steps must be strictly ascending with no duplicates",
        )
        if scale:
            rep.require(scale[0] >= 12, f"type.scale: {scale[0]}px is below the 12px floor")
            for role in ("body", "caption", "window-title", "heading", "section", "display"):
                rep.require(
                    typ.get(role) in scale,
                    f"type.{role}: {typ.get(role)!r} is not a step in type.scale {scale}",
                )
        rep.require(
            set(typ.get("weights", [])) <= {400, 500, 600, 700},
            "type.weights: only 400, 500, 600 and 700 are shipped",
        )

    # ---- radii ------------------------------------------------------------
    radii = doc.get("radii", {})
    rep.require(bool(radii), "radii: section missing")
    scalar_radii = {name: value for name, value in radii.items() if not isinstance(value, dict)}
    for name, value in scalar_radii.items():
        rep.require(
            value in ALLOWED_RADII,
            f"radii.{name}: {value}px is not on the closed scale {sorted(ALLOWED_RADII)}",
        )
    component = radii.get("component", {})
    if rep.require(isinstance(component, dict) and bool(component), "radii.component: mapping missing"):
        for name, value in component.items():
            rep.require(
                value in scalar_radii.values(),
                f"radii.component.{name}: {value}px does not reuse a step from {sorted(scalar_radii.values())}",
            )

    # ---- motion -----------------------------------------------------------
    motion = doc.get("motion", {})
    for name, value in motion.items():
        if name.endswith("-ms") or isinstance(value, int):
            if isinstance(value, int):
                rep.require(
                    value <= MAX_MOTION_MS,
                    f"motion.{name}: {value}ms exceeds the {MAX_MOTION_MS}ms limit",
                )

    # ---- effects ----------------------------------------------------------
    effects = doc.get("effects", {})
    blur = effects.get("max-blur-px")
    rep.require(
        isinstance(blur, int) and blur <= MAX_BLUR_PX,
        f"effects.max-blur-px: must be an int <= {MAX_BLUR_PX}, found {blur!r}",
    )
    rep.require(
        effects.get("translucency") == "none",
        "effects.translucency: must be 'none'; the design does not use glass",
    )
    shadow = effects.get("shadow-max-px")
    rep.require(
        isinstance(shadow, int) and shadow <= 2,
        f"effects.shadow-max-px: must be an int <= 2, found {shadow!r}",
    )

    # ---- palettes ---------------------------------------------------------
    palettes = doc.get("palette", {})
    if not rep.require(set(palettes) >= {"dark", "light"}, "palette: need both 'dark' and 'light'"):
        return rep

    key_sets = {theme: set(vals) for theme, vals in palettes.items()}
    rep.require(
        key_sets.get("dark") == key_sets.get("light"),
        "palette: dark and light must define the same token names "
        f"(dark-only {sorted(key_sets.get('dark', set()) - key_sets.get('light', set()))}, "
        f"light-only {sorted(key_sets.get('light', set()) - key_sets.get('dark', set()))})",
    )

    for theme, values in palettes.items():
        for token in REQUIRED_COLORS:
            rep.require(token in values, f"palette.{theme}: missing token '{token}'")
        for token, value in values.items():
            rep.require(is_hex(value), f"palette.{theme}.{token}: '{value}' is not a hex colour")
            if "gradient" in token:
                rep.failures.append(f"palette.{theme}.{token}: gradients are not permitted")
        rep.require(
            values.get("accent") != values.get("accent-hover"),
            f"palette.{theme}: accent-hover must differ from accent",
        )
        if is_hex(values.get("accent")):
            hue = hsv_hue(values["accent"])
            rep.require(
                not (VIOLET_LOW <= hue <= VIOLET_HIGH),
                f"palette.{theme}.accent: hue {hue:.0f} deg falls in the magenta band "
                f"({VIOLET_LOW}-{VIOLET_HIGH}); that is the default AI accent this identity rejects",
            )
        if values.get("accent-muted") == values.get("accent"):
            rep.warn(f"palette.{theme}: accent-muted equals accent; muted fills will look flat")

    # ---- contrast ---------------------------------------------------------
    print(f"{'theme':<6} {'foreground':<16} {'background':<12} {'ratio':>7}  {'min':>4}  result  rule")
    print("-" * 96)
    for theme, values in palettes.items():
        for fg, bg, threshold, why in CONTRAST_PAIRS:
            if fg not in values or bg not in values:
                continue
            try:
                r = ratio(values[fg], values[bg])
            except ValueError as exc:
                rep.failures.append(f"palette.{theme}: {exc}")
                continue
            ok = r >= threshold
            rep.checks += 1
            if not ok:
                rep.failures.append(
                    f"contrast.{theme}: {fg} on {bg} = {r:.2f}:1, needs >= {threshold} ({why})"
                )
            print(
                f"{theme:<6} {fg:<16} {bg:<12} {r:>6.2f}:1  {threshold:>4}  "
                f"{'PASS' if ok else 'FAIL'}    {why}"
            )

    return rep


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print("usage: design_lint.py <theme.toml>", file=sys.stderr)
        return 2
    path = Path(argv[1])
    if not path.is_file():
        print(f"error: no such file: {path}", file=sys.stderr)
        return 2
    try:
        with path.open("rb") as fh:
            doc = tomllib.load(fh)
    except tomllib.TOMLDecodeError as exc:
        print(f"error: {path} is not valid TOML: {exc}", file=sys.stderr)
        return 2

    rep = lint(doc)
    print()
    for warning in rep.warnings:
        print(f"WARN  {warning}")
    for failure in rep.failures:
        print(f"FAIL  {failure}")
    print()
    if rep.failures:
        print(f"lint-design: FAIL ({len(rep.failures)} of {rep.checks} checks failed)")
        return 1
    print(f"lint-design: PASS ({rep.checks} checks, {len(rep.warnings)} warnings)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
