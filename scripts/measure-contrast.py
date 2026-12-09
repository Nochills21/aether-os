#!/usr/bin/env python3
"""Measure the shell's contrast from the running binary, not from the token file.

Two sources, printed side by side:
  1. the resolved colours the widgets paint with (`aether-shell --dump-theme`,
     which parses design/theme.toml through the same Theme object the UI uses);
  2. actual pixels read back from the committed captures (`aether-shell
     --sample`), used for the focus ring against the surface behind it.

Also compares the tooltip-delay pair and the two night-light frames, so the
delay and the reduced-motion suppression are checked against pixels.

Usage: python scripts/measure-contrast.py [--write design/renders/live/CONTRAST.md]
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "shell" / "target" / "release" / "aether-shell.exe"
LIVE = ROOT / "design" / "renders" / "live"


def luminance(hex_color: str) -> float:
    value = hex_color.lstrip("#")
    channels = [int(value[i : i + 2], 16) / 255.0 for i in (0, 2, 4)]
    linear = [c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4 for c in channels]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def ratio(a: str, b: str) -> float:
    la, lb = luminance(a), luminance(b)
    lighter, darker = max(la, lb), min(la, lb)
    return (lighter + 0.05) / (darker + 0.05)


def run(*args: str) -> str:
    result = subprocess.run([str(EXE), *args], capture_output=True, text=True, cwd=ROOT)
    if result.returncode != 0:
        raise SystemExit(result.stderr.strip() or f"command failed: {' '.join(args)}")
    return result.stdout


def resolved(mode: str) -> dict:
    output = run("--mode", mode, "--dump-theme")
    colors = dict(re.findall(r"^color\.(\S+) (#[0-9A-F]{6})$", output, re.MULTILINE))
    numbers = dict(re.findall(r"^([\w.]+) ([\d.]+)$", output, re.MULTILINE))
    colors.update({f"@{k}": v for k, v in numbers.items()})
    return colors


def sample(png: Path, points: list[tuple[int, int]]) -> list[str]:
    coords = ",".join(f"{x},{y}" for x, y in points)
    output = run("--sample", str(png), coords)
    return re.findall(r"^#([0-9A-F]{6})", output, re.MULTILINE)


def diff(a: Path, b: Path) -> str:
    return run("--diff", str(a), str(b)).strip()


def main() -> int:
    lines: list[str] = []
    failures = 0

    def emit(text: str = "") -> None:
        print(text)
        lines.append(text)

    emit("Rendered contrast, measured from the compiled shell")
    emit("")
    pairs = [
        ("body text on surface 0", "text-primary", "surface-0", 4.5),
        ("secondary text on surface 0", "text-secondary", "surface-0", 4.5),
        ("muted text on surface 1", "text-tertiary", "surface-1", 4.5),
        ("accent label on surface 0", "accent", "surface-0", 4.5),
        ("on-accent text on accent", "on-accent", "accent", 4.5),
        ("focus ring on surface 1", "focus-ring", "surface-1", 3.0),
    ]
    for mode in ("dark", "light"):
        colors = resolved(mode)
        emit(f"{mode}:")
        for label, fg, bg, threshold in pairs:
            measured = ratio(colors[fg], colors[bg])
            verdict = "PASS" if measured >= threshold else "FAIL"
            if verdict == "FAIL":
                failures += 1
            emit(f"  {label:<30} {colors[fg]} on {colors[bg]}  {measured:5.2f}:1  ({threshold}:1) {verdict}")
        emit("")

    # Pixels actually written by the renderer for the 2 px focus ring.
    dark_ring = sample(LIVE / "focus-dock-1280x800.png", [(535, 752), (520, 752)])
    light_ring = sample(LIVE / "focus-dock-light-1280x800.png", [(535, 752), (520, 752)])
    emit("Focus ring, sampled from the captures (ring pixel vs adjacent surface):")
    for name, values, surface in (
        ("dark", dark_ring, "surface 0"),
        ("light", light_ring, "surface 0"),
    ):
        ring, behind = values[0], values[1]
        measured = ratio(ring, behind)
        verdict = "PASS" if measured >= 3.0 else "FAIL"
        if verdict == "FAIL":
            failures += 1
        emit(f"  {name:<6} #{ring} on #{behind} ({surface})  {measured:5.2f}:1  (3:1) {verdict}")
    emit("")

    emit("Tooltip delay, same pointer, same frames, different elapsed time:")
    emit("  " + diff(LIVE / "tooltip-before-300ms-1280x800.png", LIVE / "tooltip-after-900ms-1280x800.png"))
    emit("")
    emit("Reduced motion, same toggle and frame count (night-light overlay):")
    emit("  " + diff(LIVE / "motion-normal-fade-1280x800.png", LIVE / "motion-reduced-instant-1280x800.png"))
    emit("")

    if "--write" in sys.argv:
        target = Path(sys.argv[sys.argv.index("--write") + 1])
        target.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"wrote {target}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
