#!/usr/bin/env python3
"""Deterministic layout proofs for the AetherOS shell.

This is not the shipping UI. The shell is COSMIC/iced, and this repository has
no Linux host to build it. What this script does is lay out each screen from the
same tokens the toolkit would read, at three window sizes, and write SVG. It
exists so alignment, proportions and hierarchy can be inspected as data rather
than argued about in prose, and so a token change that breaks a layout is
visible in the diff.

Every file carries a footer saying it is a layout proof, not a screenshot.

Usage:
    python scripts/render-screens.py [--out design/renders] [--mode dark]
"""

from __future__ import annotations

import argparse
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
THEME = ROOT / "design" / "theme.toml"

SIZES = ((1280, 800), (1920, 1080), (2560, 1600))
SCREENS = (
    "desktop", "panel-dock", "launcher", "control-center", "notifications",
    "lockscreen", "files", "settings", "monitor", "assistant", "menus",
    "installer", "first-boot", "app-window", "store", "recovery", "hardware",
    "power",
    "connect",
)


def esc(text: str) -> str:
    return (text.replace("&", "&amp;").replace("<", "&lt;")
            .replace(">", "&gt;").replace('"', "&quot;"))


@dataclass
class Layout:
    w: int
    h: int
    tokens: dict
    mode: str
    nodes: list[str] = field(default_factory=list)
    boxes: list[tuple[float, float, float, float, str]] = field(default_factory=list)
    footer: str = ""

    # -- tokens ---------------------------------------------------------
    @property
    def p(self) -> dict:
        return self.tokens["palette"][self.mode]

    def sp(self, step: int) -> float:
        return float(self.tokens["spacing"]["scale"][step])

    def r(self, name: str) -> float:
        return float(self.tokens["radii"][name])

    def size(self, role: str) -> float:
        return float(self.tokens["type"][role])

    def ink(self, tone: str = "text-primary") -> str:
        return self.p[tone]

    # -- primitives -----------------------------------------------------
    def rect(self, x: float, y: float, w: float, h: float, fill: str = "surface-1",
             stroke: str | None = None, radius: str | float = "sm",
             stroke_width: float = 1.0, opacity: float = 1.0) -> None:
        r = radius if isinstance(radius, (int, float)) else self.r(radius)
        self.boxes.append((x, y, w, h, fill))
        self.nodes.append(
            f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" '
            f'rx="{float(r):.1f}" fill="{self.p[fill]}" '
            + (f'stroke="{self.p[stroke]}" stroke-width="{stroke_width:.1f}" ' if stroke else "")
            + (f'opacity="{opacity:.2f}" ' if opacity != 1.0 else "")
            + "/>"
        )

    def rule(self, x1: float, y1: float, x2: float, y2: float,
             tone: str = "border-subtle", width: float = 1.0) -> None:
        self.nodes.append(
            f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" '
            f'stroke="{self.p[tone]}" stroke-width="{width:.1f}"/>'
        )

    def label(self, x: float, y: float, text: str, role: str = "body",
              tone: str = "text-primary", weight: int = 400,
              anchor: str = "start", max_w: float | None = None,
              mono: bool = False, opacity: float = 1.0) -> str:
        size = self.size(role)
        if max_w is not None:
            text = self.fit(text, max_w, size)
        family = ("IBM Plex Mono, Cascadia Mono, monospace" if mono
                  else "IBM Plex Sans, Segoe UI, sans-serif")
        self.nodes.append(
            f'<text x="{x:.1f}" y="{y:.1f}" font-family="{family}" '
            f'font-size="{size:.0f}" font-weight="{weight}" '
            f'fill="{self.p[tone]}" text-anchor="{anchor}" '
            + (f'opacity="{opacity:.2f}" ' if opacity != 1.0 else "")
            + f'xml:space="preserve">{esc(text)}</text>'
        )
        return text

    def fit(self, text: str, width: float, size: float) -> str:
        per = size * 0.53
        limit = max(1, int(width / per))
        if len(text) <= limit:
            return text
        return text[: max(1, limit - 1)].rstrip() + "\u2026"

    def glyph(self, x: float, y: float, s: float = 16.0,
              tone: str = "text-secondary") -> None:
        """A neutral document glyph: a rectangle with two ruled lines."""
        self.rect(x, y, s * 0.78, s, "surface-2", stroke="border-strong", radius="xs")
        self.rule(x + s * 0.16, y + s * 0.32, x + s * 0.62, y + s * 0.32, tone, 1.2)
        self.rule(x + s * 0.16, y + s * 0.55, x + s * 0.52, y + s * 0.55, tone, 1.2)

    def dot(self, cx: float, cy: float, r: float, tone: str) -> None:
        self.nodes.append(
            f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{r:.1f}" fill="{self.p[tone]}"/>'
        )

    def button(self, x: float, y: float, w: float, h: float, text: str,
               primary: bool = False, tone: str | None = None) -> None:
        fill = "accent" if primary else "surface-2"
        ink = "on-accent" if primary else (tone or "text-primary")
        stroke = None if primary else "border-strong"
        self.rect(x, y, w, h, fill, stroke=stroke, radius="sm")
        self.label(x + w / 2, y + h / 2 + self.size("meta") * 0.35, text,
                   "meta", ink, 500, "middle", max_w=w - 12)

    # -- document -------------------------------------------------------
    def svg(self, title: str) -> str:
        head = [
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{self.h}" '
            f'viewBox="0 0 {self.w} {self.h}">',
            f'<rect width="{self.w}" height="{self.h}" fill="{self.p["surface-0"]}"/>',
        ]
        foot = (
            f'<text x="{self.w - 16}" y="{self.h - 10}" font-family="IBM Plex Mono, monospace" '
            f'font-size="10" fill="{self.p["text-tertiary"]}" text-anchor="end" '
            f'opacity="0.85">{esc(title)} \u00b7 {self.w}x{self.h} \u00b7 layout proof, not a screenshot</text>'
        )
        return "\n".join(head + self.nodes + [foot, "</svg>", ""])


# -- shared chrome -------------------------------------------------------
def panel(lay: Layout) -> float:
    """Top panel height: 36 at 1280, 40 on larger canvases."""
    h = 36.0 if lay.w < 1800 else 40.0
    lay.rect(0, 0, lay.w, h, "surface-1")
    lay.rule(0, h, lay.w, h)
    lay.label(16, h / 2 + 4, "Activities", "meta", "text-secondary", 500)
    for i, name in enumerate(("aether", "files", "terminal")):
        lay.label(120 + i * 92, h / 2 + 4, name, "meta",
                  "text-primary" if i == 0 else "text-secondary", 400, max_w=86)
    lay.label(lay.w - 16, h / 2 + 4, "Sat 5 Dec   14:32", "meta", "text-secondary",
              400, "end")
    return h


def dock(lay: Layout, y: float, items: int = 7) -> None:
    icon = 44.0
    gap = 10.0
    width = items * icon + (items - 1) * gap + 24
    x = (lay.w - width) / 2
    lay.rect(x, y, width, icon + 16, "surface-2", stroke="border-subtle", radius="md")
    for i in range(items):
        ix = x + 12 + i * (icon + gap)
        lay.rect(ix, y + 8, icon, icon, "surface-3" if i else "surface-4",
                 stroke="border-subtle", radius="sm")
        glyph_y = y + 8 + icon / 2
        cx = ix + icon / 2
        if i == 0:
            lay.rect(cx - 10, glyph_y - 8, 20, 15, "surface-1", stroke="text-secondary", radius="xs")
            lay.rule(cx - 10, glyph_y - 4, cx - 3, glyph_y - 4, "text-secondary", 2.0)
        elif i == 1:
            lay.label(cx, glyph_y + 5, ">_", "body", "text-primary", 500, "middle", mono=True)
        elif i == 2:
            for j in range(3):
                ly = glyph_y - 8 + j * 8
                lay.rule(cx - 10, ly, cx + 10, ly, "text-secondary", 1.5)
                lay.dot(cx - 5 + j * 6, ly, 1.8, "text-primary")
        elif i == 3:
            lay.nodes.append(
                f'<polyline points="{cx-11:.1f},{glyph_y+5:.1f} {cx-5:.1f},{glyph_y-3:.1f} '
                f'{cx+1:.1f},{glyph_y+3:.1f} {cx+11:.1f},{glyph_y-8:.1f}" fill="none" '
                f'stroke="{lay.p["text-secondary"]}" stroke-width="1.6"/>')
        elif i == 4:
            lay.glyph(cx - 7, glyph_y - 9, 15, "text-secondary")
        elif i == 5:
            lay.rect(cx - 11, glyph_y - 8, 22, 16, "surface-1",
                     stroke="text-secondary", radius="xs")
            lay.nodes.append(
                f'<polyline points="{cx-8:.1f},{glyph_y+4:.1f} {cx-3:.1f},{glyph_y-1:.1f} '
                f'{cx+2:.1f},{glyph_y+2:.1f} {cx+8:.1f},{glyph_y-4:.1f}" fill="none" '
                f'stroke="{lay.p["text-secondary"]}" stroke-width="1.4"/>')
        else:
            lay.nodes.append(
                f'<rect x="{cx-7:.1f}" y="{glyph_y-7:.1f}" width="14" height="14" '
                f'transform="rotate(45 {cx:.1f} {glyph_y:.1f})" fill="none" '
                f'stroke="{lay.p["accent"]}" stroke-width="1.6"/>')
        if i == 0:
            lay.rule(ix + 2, y + icon + 12, ix + icon - 2, y + icon + 12, "accent", 2.0)


def sidebar(lay: Layout, x: float, y: float, w: float, h: float,
            title: str, rows: list[str], active: int = 1) -> None:
    lay.rect(x, y, w, h, "surface-1")
    lay.rule(x + w, y, x + w, y + h)
    lay.label(x + 16, y + 28, title, "window-title", "text-primary", 600)
    for i, row in enumerate(rows):
        ry = y + 52 + i * 34
        if i == active:
            lay.rect(x + 8, ry - 18, w - 16, 30, "surface-3", radius="sm")
            lay.rect(x + 8, ry - 18, 2.5, 30, "accent", radius="xs")
        lay.label(x + 24, ry + 3, row, "body",
                  "text-primary" if i == active else "text-secondary", 400,
                  max_w=w - 48)


# -- screens -----------------------------------------------------------------
def desktop(lay: Layout) -> None:
    panel(lay)
    horizon = lay.h * 0.62
    lay.rule(0, horizon, lay.w, horizon, "surface-2", 2.0)
    lay.label(48, lay.h - 120, "AETHEROS", "section", "text-tertiary", 600)
    lay.label(48, lay.h - 92, "Quiet precision", "meta", "text-tertiary", 400)
    for i, (name, meta) in enumerate((("Field notes", "3 items"), ("Reference", "12 items"))):
        x = lay.w - 260
        y = 96 + i * 84
        lay.glyph(x, y, 20)
        lay.label(x + 32, y + 9, name, "body", "text-primary", 500, max_w=180)
        lay.label(x + 32, y + 27, meta, "caption", "text-tertiary")
    dock(lay, lay.h - 92)


def panel_dock(lay: Layout) -> None:
    h = panel(lay)
    lay.label(20, h + 56, "Panel and dock, measured", "heading", "text-primary", 600)
    lay.label(20, h + 80, "Workspaces left, window title centre, status right. "
              "The dock floats; it is not a second bar.", "body", "text-secondary",
              max_w=lay.w - 40)
    y = h + 112
    lay.rect(20, y, lay.w - 40, 44, "surface-2", stroke="border-subtle", radius="sm")
    for i in range(4):
        lay.label(32 + i * 30, y + 27, str(i + 1), "meta",
                  "text-primary" if i == 0 else "text-secondary", 500)
    lay.label(lay.w / 2, y + 27, "Files - Projects", "meta", "text-primary", 500, "middle")
    for i, label in enumerate(("wifi", "vol", "bat", "14:32")):
        lay.label(lay.w - 32 - (3 - i) * 52, y + 27, label, "caption", "text-secondary",
                  400, "end")
    dock(lay, y + 96)
    lay.label(20, y + 220, "Dock: 44 px targets, 10 px gaps, one accent underline "
              "for the running app. Hover lifts the tonal surface, never the shadow.",
              "meta", "text-tertiary", max_w=lay.w - 40)


def launcher(lay: Layout) -> None:
    panel(lay)
    x, y = 24, 72
    w = min(lay.w - 48, 720)
    h = lay.h - 160
    lay.rect(x, y, w, h, "surface-2", stroke="border-subtle", radius="md")
    lay.rect(x + 16, y + 16, w - 32, 40, "surface-1", stroke="border-strong", radius="sm")
    lay.label(x + 30, y + 42, "Search apps, files and settings", "body",
              "text-tertiary", max_w=w - 80)
    lay.label(x + w - 30, y + 42, "Ctrl K", "caption", "text-tertiary", 400, "end")
    cols = 5 if lay.w >= 1800 else 4
    tile = 92.0
    for i, name in enumerate(("Files", "Terminal", "Settings", "Monitor", "Notes",
                              "Photos", "Archive", "Calculator")):
        gx = x + 20 + (i % cols) * (tile + 12)
        gy = y + 76 + (i // cols) * (tile + 26)
        lay.rect(gx, gy, tile, tile, "surface-3", stroke="border-subtle", radius="sm")
        lay.rect(gx + 26, gy + 26, 40, 40, "surface-2", stroke="border-strong", radius="xs")
        lay.label(gx + tile / 2, gy + tile + 16, name, "caption", "text-secondary",
                  400, "middle", max_w=tile)
    lay.label(x + 20, y + h - 20, "Pinned", "caption", "text-tertiary", 500)
    # Recent files, a separate column on wide screens.
    if lay.w >= 1800:
        rx = x + w + 24
        rw = lay.w - rx - 24
        lay.rect(rx, y, rw, h, "surface-1", stroke="border-subtle", radius="md")
        lay.label(rx + 20, y + 32, "Recent", "window-title", "text-primary", 600)
        for i, (name, when) in enumerate((("kestrel-runbook.md", "09:12"),
                                          ("budget-2027.ods", "Yesterday"),
                                          ("site-plan.svg", "2 Dec"))):
            ry = y + 64 + i * 48
            lay.glyph(rx + 20, ry, 18)
            lay.label(rx + 48, ry + 8, name, "body", "text-primary", 400, max_w=rw - 140)
            lay.label(rx + rw - 20, ry + 8, when, "caption", "text-tertiary", 400, "end")
        lay.rule(rx + 20, y + h - 96, rx + rw - 20, y + h - 96)
        lay.label(rx + 20, y + h - 64, "12 apps installed", "caption", "text-tertiary")


def control_center(lay: Layout) -> None:
    panel(lay)
    w = 380.0
    x, y = lay.w - w - 16, 52
    lay.rect(x, y, w, 520, "surface-3", stroke="border-subtle", radius="md")
    lay.label(x + 20, y + 32, "Control Center", "window-title", "text-primary", 600)
    rows = (("Wi-Fi", "Studio 5G", "on"), ("Bluetooth", "Off", "off"),
            ("Night light", "Sunset to sunrise", "on"))
    for i, (name, value, state) in enumerate(rows):
        ry = y + 56 + i * 56
        lay.label(x + 20, ry + 20, name, "body", "text-primary", 500)
        lay.label(x + 20, ry + 40, value, "caption", "text-tertiary", max_w=w - 120)
        tx = x + w - 70
        lay.rect(tx, ry + 14, 36, 20, "accent" if state == "on" else "surface-1",
                 stroke=None if state == "on" else "border-strong", radius="full")
        lay.dot(tx + (24 if state == "on" else 12), ry + 24, 7,
                "on-accent" if state == "on" else "text-tertiary")
    for i, (name, pct) in enumerate((("Volume", 0.62), ("Brightness", 0.48))):
        ry = y + 240 + i * 56
        lay.label(x + 20, ry + 4, name, "body", "text-primary", 500)
        lay.rect(x + 20, ry + 16, w - 40, 4, "surface-1", radius="xs")
        lay.rect(x + 20, ry + 16, (w - 40) * pct, 4, "accent", radius="xs")
    lay.rule(x + 20, y + 366, x + w - 20, y + 366)
    lay.label(x + 20, y + 396, "Power mode", "body", "text-primary", 500)
    lay.label(x + 20, y + 416, "Balanced - fans stay quiet", "caption", "text-tertiary")
    lay.button(x + w - 116, y + 382, 96, 30, "Balanced")
    lay.button(x + 20, y + 448, w - 40, 36, "Lock screen")


def notifications(lay: Layout) -> None:
    panel(lay)
    w = 380.0
    x, y = lay.w - w - 16, 52
    lay.rect(x, y, w, 560, "surface-3", stroke="border-subtle", radius="md")
    lay.label(x + 20, y + 32, "Today", "window-title", "text-primary", 600)
    lay.label(x + w - 20, y + 32, "Clear all", "meta", "text-secondary", 400, "end")
    items = (("Files", "Copy finished", "3.2 GB to Archive", "2 min"),
             ("Aether", "Reminder", "Call Sam - 17:00", "18 min"),
             ("System", "Update ready", "Restart when convenient", "1 h"))
    for i, (app, title, body, when) in enumerate(items):
        iy = y + 56 + i * 104
        lay.rect(x + 12, iy, w - 24, 92, "surface-2", stroke="border-subtle", radius="sm")
        lay.label(x + 28, iy + 24, app.upper(), "caption", "text-tertiary", 600)
        lay.label(x + w - 28, iy + 24, when, "caption", "text-tertiary", 400, "end")
        lay.label(x + 28, iy + 48, title, "body", "text-primary", 500, max_w=w - 64)
        lay.label(x + 28, iy + 68, body, "caption", "text-secondary", max_w=w - 64)
    lay.label(x + 20, y + 500, "Do not disturb", "body", "text-primary", 500)
    lay.label(x + 20, y + 520, "Until 08:00 tomorrow", "caption", "text-tertiary")
    lay.rect(x + w - 66, y + 492, 36, 20, "surface-1", stroke="border-strong", radius="full")
    lay.dot(x + w - 54, y + 502, 7, "text-tertiary")


def lockscreen(lay: Layout) -> None:
    lay.label(lay.w / 2, lay.h * 0.30, "14:32", "display", "text-primary", 600, "middle")
    lay.label(lay.w / 2, lay.h * 0.30 + 34, "Saturday, 5 December", "body",
              "text-secondary", 400, "middle")
    w = 360.0
    x, y = (lay.w - w) / 2, lay.h * 0.52
    lay.rect(x, y, w, 152, "surface-2", stroke="border-subtle", radius="md")
    lay.dot(x + 44, y + 48, 18, "surface-4")
    lay.label(x + 76, y + 44, "Zaid", "body", "text-primary", 500)
    lay.label(x + 76, y + 64, "Password required", "caption", "text-tertiary")
    lay.rect(x + 20, y + 88, w - 40, 36, "surface-1", stroke="border-strong", radius="sm")
    lay.label(x + 32, y + 111, "Enter password", "body", "text-tertiary")
    lay.label(x + w - 20, y + 142, "Unlock", "caption", "accent", 600, "end")
    lay.label(x - 20, y + 142, "Switch user", "caption", "text-tertiary", 400, "end")
    lay.rect(0, lay.h - 56, lay.w, 56, "surface-1")
    lay.rule(0, lay.h - 56, lay.w, lay.h - 56)
    lay.label(24, lay.h - 32, "Battery 64%", "caption", "text-tertiary")
    lay.label(lay.w - 24, lay.h - 32, "Wi-Fi connected", "caption",
              "text-tertiary", 400, "end")


def files(lay: Layout) -> None:
    top = panel(lay)
    sb = 240.0
    sidebar(lay, 0, top, sb, lay.h - top, "Files",
            ["Recent", "Home", "Documents", "Downloads", "Archive", "Trash"], active=2)
    x = sb
    lay.label(x + 24, top + 40, "Documents", "heading", "text-primary", 600)
    lay.label(x + 24, top + 62, "Home / Documents", "caption", "text-tertiary")
    lay.rect(x + lay.w - sb - 320, top + 18, 280, 32, "surface-2",
             stroke="border-strong", radius="sm")
    lay.label(x + lay.w - sb - 306, top + 39, "Search Documents", "caption",
              "text-tertiary")
    cols = (("Name", 0.46), ("Size", 0.16), ("Modified", 0.22), ("Kind", 0.16))
    header_y = top + 96
    cx = x + 24
    width = lay.w - sb - 48
    for name, frac in cols:
        lay.label(cx, header_y, name, "caption", "text-tertiary", 600)
        cx += width * frac
    lay.rule(x + 24, header_y + 10, x + 24 + width, header_y + 10)
    rows = (("kestrel-runbook.md", "12 KB", "09:12 today", "Markdown"),
            ("deploy-notes.md", "8 KB", "Yesterday", "Markdown"),
            ("budget-2027.ods", "1.2 MB", "2 Dec", "Spreadsheet"),
            ("site-plan.svg", "340 KB", "2 Dec", "Image"),
            ("contract-draft.pdf", "820 KB", "28 Nov", "PDF"))
    for i, row in enumerate(rows):
        ry = header_y + 40 + i * 44
        if i == 1:
            lay.rect(x + 16, ry - 26, width + 8, 38, "surface-2", radius="sm")
        lay.glyph(x + 24, ry - 18, 16)
        cx = x + 52
        for value, (_, frac) in zip(row, cols):
            lay.label(cx, ry, value, "body" if value == row[0] else "meta",
                      "text-primary" if value == row[0] else "text-secondary",
                      400 if value == row[0] else 400, max_w=width * frac - 12)
            cx += width * frac
    lay.rule(x + 24, lay.h - 44, x + 24 + width, lay.h - 44)
    lay.label(x + 24, lay.h - 22, "5 items - 2.4 GB", "caption", "text-tertiary")
    lay.label(x + 24 + width, lay.h - 22, "12.4 GB free", "caption",
              "text-tertiary", 400, "end")


def store(lay: Layout) -> None:
    top = panel(lay)
    sb = 240.0
    sidebar(lay, 0, top, sb, lay.h - top, "Aether Store",
            ["Home", "Browse", "Categories", "Installed", "Updates",
             "Remotes", "Settings"], active=0)
    x = sb + 32
    width = lay.w - sb - 64
    lay.label(x, top + 48, "Aether Store", "heading", "text-primary", 600)
    lay.label(x, top + 70, "Browse, install and update native apps.", "body",
              "text-secondary", max_w=width - 40)
    y = top + 96
    lay.rect(x, y, width, 34, "surface-2", stroke="border-strong", radius="sm")
    lay.label(x + 14, y + 12, "Search", "body", "text-secondary")
    lay.label(x + width - 140, y + 12, "Ctrl K", "caption", "text-tertiary",
              400, "end")
    y += 44
    chips = ("All", "Games", "Productivity", "Media", "System")
    chip_w = (width - 40) / len(chips)
    for i, chip in enumerate(chips):
        cx = x + (i + 0.5) * chip_w
        active = i == 0
        lay.rect(cx - chip_w / 2, y, chip_w - 8, 26,
                 "surface-3" if active else "surface-1",
                 stroke="accent" if active else "border-subtle", radius="sm")
        lay.label(cx, y + 13, chip, "meta",
                  "text-primary" if active else "text-secondary", 500,
                  "middle", max_w=chip_w - 12)
    y += 44
    cols = 2 if lay.w >= 1800 else 1
    cw = (width - 24) / cols
    row_h = 96.0
    card_h = 88.0
    names = (("Firefox", "128.0", "flathub"), ("LibreOffice", "24.2", "flathub"),
             ("GIMP", "2.99", "flathub"), ("Rhino", "7.6", "flathub"),
             ("Krita", "5.6", "flathub"), ("OBS", "30.2", "flathub"))
    for i, (name, ver, origin) in enumerate(names):
        cx = x + (i % cols) * (cw + 24)
        cy = y + (i // cols) * row_h
        lay.rect(cx, cy, cw, card_h, "surface-1", stroke="border-subtle", radius="md")
        lay.glyph(cx + 16, cy + 16, 18)
        lay.label(cx + 48, cy + 18, name, "body", "text-primary", 500,
                  max_w=cw - 72)
        lay.label(cx + 48, cy + 40, f"{ver} · {origin}", "caption",
                  "text-tertiary", max_w=cw - 72)
        lay.button(cx + cw - 60, cy + 72, 56, 26, "Install", primary=True)
    last_row = (len(names) - 1) // cols
    summary_y = y + last_row * row_h + card_h + 24
    py = lay.h - 48 - 22
    if summary_y > py - 26:
        summary_y = py - 26
    lay.label(x, summary_y, "6 packages · 5 installed · 1 update",
              "caption", "text-tertiary", max_w=width - 40)
    lay.rect(x, py, width, 22, "surface-2", stroke="border-subtle", radius="sm")
    lay.label(x + 14, py + 7, "Sandbox: network allowed; cameras: none; files: home",
              "caption", "text-tertiary", max_w=width - 140)


def settings(lay: Layout) -> None:
    top = panel(lay)
    sb = 260.0
    sidebar(lay, 0, top, sb, lay.h - top, "Settings",
            ["System", "Appearance", "Network", "Sound", "Power", "Privacy",
             "Aether AI", "About"], active=1)
    x = sb + 32
    width = lay.w - sb - 64
    lay.label(x, top + 48, "Appearance", "heading", "text-primary", 600)
    lay.label(x, top + 70, "Changes apply to open windows immediately.", "meta",
              "text-secondary")
    y = top + 100
    lay.label(x, y, "Theme", "body", "text-primary", 500)
    for i, (name, active) in enumerate((("Light", False), ("Dark", True),
                                        ("Follow time of day", False))):
        bx = x + 160 + i * 132
        lay.rect(bx, y - 18, 120, 32, "surface-3" if active else "surface-1",
                 stroke="accent" if active else "border-strong", radius="sm")
        lay.label(bx + 60, y + 3, name, "meta",
                  "text-primary" if active else "text-secondary", 500, "middle", 112)
    y += 56
    lay.rule(x, y - 20, x + width, y - 20)
    lay.label(x, y, "Accent", "body", "text-primary", 500)
    for i, tone in enumerate(("accent", "success", "warning", "info")):
        lay.dot(x + 172 + i * 28, y - 5, 8, tone)
    y += 44
    lay.rule(x, y - 20, x + width, y - 20)
    lay.label(x, y, "Text size", "body", "text-primary", 500)
    lay.rect(x + 160, y - 12, 220, 4, "surface-1", radius="xs")
    lay.rect(x + 160, y - 12, 150, 4, "accent", radius="xs")
    lay.dot(x + 310, y - 10, 8, "accent")
    lay.label(x + 396, y - 5, "15 px", "meta", "text-secondary")
    y += 48
    lay.rule(x, y - 20, x + width, y - 20)
    lay.label(x, y, "Reduce motion", "body", "text-primary", 500)
    lay.label(x, y + 20, "Cross-fades opacity; never slides or scales.", "caption",
              "text-tertiary")
    lay.rect(x + width - 48, y - 16, 36, 20, "surface-1", stroke="border-strong",
             radius="full")
    lay.dot(x + width - 36, y - 6, 7, "text-tertiary")


def monitor(lay: Layout) -> None:
    top = panel(lay)
    lay.label(24, top + 40, "System Monitor", "heading", "text-primary", 600)
    for i, tab in enumerate(("Overview", "Processes", "Storage", "Network")):
        tx = 200 + i * 108
        if i == 0:
            lay.rule(tx - 14, top + 52, tx + 76, top + 52, "accent", 2)
        lay.label(tx, top + 45, tab, "meta",
                  "text-primary" if i == 0 else "text-secondary", 500)
    y = top + 82
    stats = (("Memory", "6.2 / 15.7 GB", 0.39), ("CPU", "8%", 0.08),
             ("Disk", "184 / 512 GB", 0.36))
    gap = 16.0
    cw = (lay.w - 48 - gap * 2) / 3
    for i, (name, value, frac) in enumerate(stats):
        cx = 24 + i * (cw + gap)
        lay.rect(cx, y, cw, 96, "surface-1", stroke="border-subtle", radius="sm")
        lay.label(cx + 16, y + 26, name, "caption", "text-tertiary", 500)
        lay.label(cx + 16, y + 54, value, "heading", "text-primary", 600)
        lay.rect(cx + 16, y + 72, cw - 32, 3, "surface-3", radius="xs")
        lay.rect(cx + 16, y + 72, (cw - 32) * frac, 3, "accent", radius="xs")
    y += 120
    lay.label(24, y, "Processes", "window-title", "text-primary", 600)
    lay.label(lay.w - 24, y, "sample data", "caption", "text-tertiary", 400, "end")
    cols = (("Name", 0.44), ("CPU", 0.14), ("Memory", 0.18), ("Disk", 0.14))
    cx = 24
    width = lay.w - 48
    for name, frac in cols:
        lay.label(cx, y + 28, name, "caption", "text-tertiary", 600)
        cx += width * frac
    rows = (("cosmic-comp", "2.1%", "312 MB", "idle"),
            ("aether", "0.4%", "26 MB", "idle"),
            ("firefox", "4.8%", "940 MB", "read"),
            ("llama-server", "-", "-", "unloaded"))
    for i, row in enumerate(rows):
        ry = y + 60 + i * 38
        if i == 2:
            lay.rect(16, ry - 24, lay.w - 32, 34, "surface-2", radius="sm")
        cx = 24
        for value, (_, frac) in zip(row, cols):
            lay.label(cx, ry, value, "meta",
                      "text-primary" if value == row[0] else "text-secondary",
                      400, max_w=width * frac - 12)
            cx += width * frac
    lay.label(24, lay.h - 28, "PSS summed separately from RSS; cached memory "
              "reported, not hidden.", "caption", "text-tertiary")


def assistant(lay: Layout) -> None:
    panel(lay)
    w = 408.0 if lay.w < 1800 else 440.0
    panel_h = 560.0
    x, y = lay.w - w - 24, lay.h - panel_h - 72
    # The assistant is an overlay on the work you were doing, so the proof
    # shows a muted window behind it, not a void.
    bw = x - 72
    lay.rect(40, 84, bw, lay.h - 200, "surface-1", stroke="border-subtle", radius="md")
    lay.rect(40, 84, bw, 34, "surface-2", stroke="border-subtle", radius="md")
    lay.label(60, 105, "kestrel-runbook.md", "meta", "text-secondary", 500, max_w=bw - 40)
    lay.label(68, 156, "Kestrel service runbook", "heading", "text-primary", 600,
              max_w=bw - 96)
    body = (
        "The kestrel service listens on port 7443 and restarts nightly at 03:00 UTC. "
        "The on-call rotation lives in the team wiki; the service has no manual "
        "pre-restart step. Alerts page the primary on-call after two failed health "
        "checks, and the runbook is reviewed at the start of each quarter."
    )
    words, line, lines = body.split(), "", []
    for word in words:
        trial = f"{line} {word}".strip()
        if len(trial) * 8.0 > bw - 120 and line:
            lines.append(line)
            line = word
        else:
            line = trial
    lines.append(line)
    for i, text in enumerate(lines[:9]):
        lay.label(68, 186 + i * 26, text, "body", "text-secondary")
    lay.rect(x, y, w, panel_h, "surface-2", stroke="border-subtle", radius="md")
    lay.label(x + 20, y + 30, "Aether", "window-title", "text-primary", 600)
    lay.dot(x + 84, y + 25, 3.5, "success")
    lay.label(x + 98, y + 30, "Local \u00b7 1.5B \u00b7 26 MB", "caption", "text-tertiary")
    lay.button(x + w - 88, y + 12, 68, 26, "Stop")
    lay.rule(x, y + 48, x + w, y + 48)
    lay.label(x + 20, y + 76, "what does the kestrel runbook say about restarts",
              "meta", "text-secondary", max_w=w - 40)
    lay.rect(x + 20, y + 92, w - 40, 74, "surface-3", stroke="border-subtle", radius="sm")
    lay.label(x + 32, y + 114, "It restarts nightly at 03:00 UTC.",
              "body", "text-primary")
    lay.label(x + 32, y + 134, "The runbook lists no manual step.",
              "body", "text-primary")
    lay.label(x + 32, y + 156, "kestrel-runbook.md - chunk 1", "caption",
              "accent", 500, max_w=w - 64)
    lay.label(x + 20, y + 196, "Action", "caption", "text-tertiary", 600)
    lay.rect(x + 20, y + 206, w - 40, 54, "surface-1", stroke="border-subtle", radius="sm")
    lay.rule(x + 20, y + 216, x + 20, y + 250, "accent", 2)
    lay.label(x + 36, y + 230, "Read 1 file", "body", "text-primary", 500)
    lay.label(x + 36, y + 248, "kestrel-runbook.md - read-only - 12 KB",
              "caption", "text-tertiary", max_w=w - 80)
    lay.label(x + w - 32, y + 240, "done", "caption", "text-secondary", 400, "end")
    # permission request: a distinct block, not another chat bubble
    py = y + 284
    lay.rect(x + 20, py, w - 40, 116, "surface-4", stroke="border-strong", radius="sm")
    lay.label(x + 36, py + 24, "Allow Aether to read this folder?", "body",
              "text-primary", 500, max_w=w - 80)
    lay.label(x + 36, py + 44, "~/Documents - 2 files - read only", "caption",
              "text-secondary", max_w=w - 80)
    lay.button(x + 36, py + 64, 88, 32, "Allow once", primary=True)
    lay.button(x + 132, py + 64, 104, 32, "Always allow")
    lay.button(x + w - 132, py + 64, 96, 32, "Not now", tone="text-secondary")
    lay.rect(x + 20, y + panel_h - 68, w - 40, 40, "surface-1", stroke="border-strong", radius="sm")
    lay.label(x + 34, y + panel_h - 43, "Ask, or describe a task", "body", "text-tertiary")
    lay.label(x + w - 34, y + panel_h - 43, "Enter", "caption", "text-tertiary", 400, "end")
    lay.label(x + 20, y + panel_h - 80, "A local model. No account, no cloud fallback.",
              "caption", "text-tertiary")


def menus(lay: Layout) -> None:
    panel(lay)
    lay.label(64, 120, "Window", "heading", "text-primary", 600)
    lay.label(64, 144, "Context menus and dialogs share one surface and one border. "
              "Destructive actions never sit next to routine ones.", "meta",
              "text-secondary", max_w=520)
    lay.rect(64, 180, 320, 268, "surface-4", stroke="border-subtle", radius="md")
    items = (("Open", "Enter", False), ("Open with...", "", False),
             ("-", "", False), ("Cut", "Ctrl X", False), ("Copy", "Ctrl C", False),
             ("Paste", "Ctrl V", False), ("-", "", False),
             ("Move to Trash", "Del", True))
    for i, (label, shortcut, danger) in enumerate(items):
        iy = 180 + 16 + i * 30
        if label == "-":
            lay.rule(80, iy + 12, 368, iy + 12)
            continue
        lay.label(88, iy + 18, label, "meta", "danger" if danger else "text-primary",
                  400, max_w=180)
        lay.label(368, iy + 18, shortcut, "caption", "text-tertiary", 400, "end")
    # confirmation dialog
    dx, dy, dw, dh = 440, 220, 440, 196
    lay.rect(dx, dy, dw, dh, "surface-4", stroke="border-strong", radius="lg")
    lay.label(dx + 24, dy + 36, "Move 3 files to Trash?", "window-title",
              "text-primary", 600, max_w=dw - 48)
    lay.label(dx + 24, dy + 62, "They stay in Trash until you empty it or the",
              "body", "text-secondary", max_w=dw - 48)
    lay.label(dx + 24, dy + 82, "30-day cleanup runs.", "body", "text-secondary")
    lay.button(dx + dw - 260, dy + 132, 96, 34, "Cancel")
    lay.button(dx + dw - 152, dy + 132, 128, 34, "Move to Trash", primary=True)
    lay.label(dx + 24, dy + 154, "Escape cancels. Enter confirms.", "caption",
              "text-tertiary")


def installer(lay: Layout) -> None:
    rail = 280.0
    lay.rect(0, 0, rail, lay.h, "surface-1")
    lay.rule(rail, 0, rail, lay.h)
    lay.label(32, 56, "AetherOS", "window-title", "text-primary", 600)
    lay.label(32, 78, "Install 1.0", "caption", "text-tertiary")
    steps = ("Language", "Disk", "Encryption", "Account", "Summary")
    for i, step in enumerate(steps):
        sy = 132 + i * 52
        if i == 2:
            lay.rect(20, sy - 22, rail - 40, 36, "surface-3", radius="sm")
            lay.rect(20, sy - 22, 2.5, 36, "accent", radius="xs")
        lay.label(36, sy, f"{i + 1}", "caption", "text-tertiary", 600, mono=True)
        lay.label(62, sy, step, "body",
                  "text-primary" if i == 2 else "text-secondary", 500)
    lay.label(32, lay.h - 32, "No telemetry. No account required.", "caption",
              "text-tertiary")
    x = rail + 48
    lay.label(x, 76, "Disk encryption", "display", "text-primary", 600,
              max_w=lay.w - x - 48)
    lay.label(x, 106, "LUKS2 protects the disk when the machine is off. "
              "You will enter this passphrase at every boot.", "body",
              "text-secondary", max_w=lay.w - x - 120)
    y = 156
    lay.rect(x, y, min(lay.w - x - 120, 680), 92, "surface-2",
             stroke="border-subtle", radius="sm")
    lay.label(x + 20, y + 28, "Encrypt this disk", "body", "text-primary", 500)
    lay.label(x + 20, y + 50, "Recommended. Argon2id, 4 s target on this CPU.",
              "caption", "text-secondary")
    lay.rect(x + 600, y + 24, 36, 20, "accent", radius="full")
    lay.dot(x + 624, y + 34, 7, "on-accent")
    y += 116
    for i, (name, hint) in enumerate((("Passphrase", "At least 12 characters"),
                                      ("Confirm passphrase", ""))):
        lay.label(x, y + i * 84, name, "caption", "text-tertiary", 500)
        lay.rect(x, y + 8 + i * 84, 360, 36, "surface-1", stroke="border-strong",
                 radius="sm")
        lay.label(x + 12, y + 31 + i * 84, hint or "Repeat passphrase", "body",
                  "text-tertiary")
    lay.rect(x, lay.h - 84, 360, 40, "surface-1", stroke="border-subtle", radius="sm")
    lay.label(x + 12, lay.h - 59, "Passphrase strength: strong", "caption",
              "success", 500)
    lay.button(lay.w - 220, lay.h - 84, 88, 40, "Back")
    lay.button(lay.w - 120, lay.h - 84, 96, 40, "Continue", primary=True)


def first_boot(lay: Layout) -> None:
    lay.label(lay.w / 2, 132, "Welcome to AetherOS", "display", "text-primary",
              600, "middle")
    lay.label(lay.w / 2, 166, "Three things, then you are done.", "body",
              "text-secondary", 400, "middle")
    w = min(lay.w - 96, 560)
    x = (lay.w - w) / 2
    rows = (("Appearance", "Dark, with the copper accent", "Change"),
            ("Aether AI", "Local model, 1.5B, not yet loaded", "Set up"),
            ("Online accounts", "Optional. Nothing is required.", "Add"))
    for i, (name, detail, action) in enumerate(rows):
        y = 232 + i * 84
        lay.rect(x, y, w, 68, "surface-1", stroke="border-subtle", radius="sm")
        lay.label(x + 20, y + 28, name, "body", "text-primary", 500)
        lay.label(x + 20, y + 48, detail, "caption", "text-secondary", max_w=w - 140)
        lay.label(x + w - 20, y + 40, action, "meta", "accent", 500, "end")
    lay.button((lay.w - 180) / 2, 528, 180, 40, "Finish setup", primary=True)
    lay.label(lay.w / 2, 596, "You can change all of this in Settings.",
              "caption", "text-tertiary", 400, "middle")


def app_window(lay: Layout) -> None:
    top = panel(lay)
    x, y = 48, 88
    w, h = lay.w - 96, lay.h - 160
    lay.rect(x, y, w, h, "surface-0", stroke="border-strong", radius="lg")
    lay.rect(x, y, w, 40, "surface-2", stroke="border-subtle", radius="lg")
    lay.rect(x, y + 28, w, 12, "surface-2")
    lay.label(x + 20, y + 25, "Archive", "body", "text-primary", 600)
    tabs = ("All", "Recent", "Unfiled")
    for i, tab in enumerate(tabs):
        tx = x + 120 + i * 76
        if i == 0:
            lay.rule(tx - 12, y + 34, tx + 36, y + 34, "accent", 2)
        lay.label(tx, y + 25, tab, "meta",
                  "text-primary" if i == 0 else "text-secondary", 500)
    for i in range(3):
        lay.dot(x + w - 24 - i * 22, y + 20, 5, "text-tertiary")
    lay.rect(x, y + 40, 260, h - 40, "surface-1")
    lay.rule(x + 260, y + 40, x + 260, y + h)
    lay.label(x + 20, y + 72, "Folders", "caption", "text-tertiary", 600)
    for i, name in enumerate(("2026", "Contracts", "Reference", "Scans")):
        ly = y + 96 + i * 34
        lay.label(x + 20, ly, name, "body",
                  "text-primary" if i == 1 else "text-secondary", 400, max_w=220)
        lay.label(x + 232, ly, "12" if i == 1 else "4", "caption",
                  "text-tertiary", 400, "end")
    lay.label(x + 292, y + 76, "Contracts", "window-title", "text-primary", 600)
    lay.label(x + 292, y + 98, "8 files - 14.2 MB", "caption", "text-tertiary")
    rows = (("supply-2027.pdf", "2.1 MB", "3 Dec"), ("lease-final.pdf", "840 KB", "1 Dec"),
            ("nda-acme.pdf", "120 KB", "28 Nov"))
    for i, (name, size, when) in enumerate(rows):
        ry = y + 130 + i * 46
        if i == 0:
            lay.rect(x + 280, ry - 26, w - 304, 38, "surface-2", radius="sm")
        lay.glyph(x + 292, ry - 18, 16)
        lay.label(x + 320, ry, name, "body", "text-primary", 400, max_w=w - 520)
        lay.label(x + w - 200, ry, size, "meta", "text-secondary", 400, "end")
        lay.label(x + w - 32, ry, when, "meta", "text-secondary", 400, "end")
    lay.label(x + 292, y + h - 24, "Preview pane: PDF pages render at 144 dpi.",
              "caption", "text-tertiary")


def recovery(lay: Layout) -> None:
    top = panel(lay)
    sb = 204.0
    sidebar(lay, 0, top, sb, lay.h - top, "Aether Recovery",
            ["Overview", "Snapshots", "Backups", "Updates", "Recovery"],
            active=0)
    lay.label(16, lay.h - 54, "Storage", "caption", "text-tertiary", 500)
    lay.label(16, lay.h - 35, "584.0 GB free of 930.2 GB", "caption",
              "text-secondary", max_w=sb - 32)
    lay.label(16, lay.h - 18, "Snapshots share this disk.", "caption",
              "text-tertiary", max_w=sb - 32)

    x = sb + 28
    width = lay.w - x - 28
    lay.label(x, top + 46, "Aether Recovery", "heading", "text-primary", 600)
    lay.label(x, top + 68,
              "Snapshots, independent backups and updates with a way back.",
              "body", "text-secondary", max_w=width)

    card_w = (width - 16) / 2
    y = top + 88
    for i, (title, value, detail, tone) in enumerate((
        ("System snapshots", "3 recovery points",
         "Newest: before the kernel update", "success"),
        ("Personal backup", "Yesterday, 02:00",
         "Studio SSD \u00b7 encrypted \u00b7 verified", "success"),
    )):
        cx = x + i * (card_w + 16)
        lay.rect(cx, y, card_w, 96, "surface-1", stroke="border-subtle",
                 radius="md")
        lay.dot(cx + 18, y + 20, 3, tone)
        lay.label(cx + 28, y + 25, title, "body", "text-primary", 500)
        lay.label(cx + 18, y + 52, value, "window-title", "text-primary", 600,
                  max_w=card_w - 36)
        lay.label(cx + 18, y + 76, detail, "caption", "text-tertiary",
                  max_w=card_w - 36)

    y += 112
    lay.rect(x, y, width, 84, "surface-1", stroke="border-subtle", radius="md")
    lay.label(x + 18, y + 24, "2 updates are waiting", "body", "text-primary", 500)
    lay.label(x + 18, y + 46, "linux-image 6.9.4 \u00b7 firefox 129.0",
              "caption", "text-secondary", max_w=width - 200)
    lay.label(x + 18, y + 66, "A recovery point is created before installing.",
              "caption", "text-tertiary")
    lay.button(x + width - 128, y + 30, 110, 28, "Install all", primary=True)

    y += 102
    lay.label(x, y + 10, "Recent activity", "body", "text-primary", 600)
    rows = (("update", "2 updates installed", "today 09:42"),
            ("backup", "Personal backup", "yesterday 02:00"),
            ("recovery point", "Before graphics driver", "2 Dec 18:23"))
    for i, (kind, detail, when) in enumerate(rows):
        ry = y + 26 + i * 34
        lay.rect(x, ry, width, 30, "surface-1", radius="sm")
        lay.dot(x + 16, ry + 15, 3, "text-tertiary")
        lay.label(x + 28, ry + 19, kind, "caption", "text-tertiary", max_w=90)
        lay.label(x + 126, ry + 19, detail, "meta", "text-primary",
                  max_w=width - 300)
        lay.label(x + width - 16, ry + 19, when, "caption", "text-tertiary",
                  400, "end")

    ey = lay.h - 92
    lay.rect(x, ey, width, 56, "surface-2", stroke="border-subtle", radius="md")
    lay.label(x + 18, ey + 24, "Recovery environment", "body",
              "text-primary", 500)
    lay.label(x + 18, ey + 43,
              "Boot independently to restore a snapshot or check the disk.",
              "caption", "text-tertiary", max_w=width - 230)
    lay.button(x + width - 176, ey + 14, 158, 28, "Open recovery")


def hardware(lay: Layout) -> None:
    top = panel(lay)
    sb = 196.0
    sidebar(lay, 0, top, sb, lay.h - top, "Aether Hardware",
            ["Overview", "Devices", "Drivers", "Diagnostics"], active=0)
    lay.label(16, lay.h - 74, "Package source", "caption", "text-tertiary", 500)
    lay.label(16, lay.h - 56, "apt", "meta", "text-primary", 500)
    lay.label(16, lay.h - 36, "Read-only scan. Changes ask first.", "caption",
              "text-tertiary", max_w=sb - 32)

    x = sb + 28
    width = lay.w - x - 28
    lay.label(x, top + 46, "Overview", "heading", "text-primary", 600)
    lay.button(x + width - 92, top + 30, 92, 28, "Rescan")
    lay.label(x, top + 68,
              "What is inside this machine, and whether anything is asking for attention.",
              "body", "text-secondary", max_w=width)

    card_w = (width - 30) / 4
    y = top + 92
    for i, (label, value, note, tone) in enumerate((
        ("Devices", "15", "12 classes", "text-primary"),
        ("Driver issues", "1", "open Drivers", "warning"),
        ("Sensors", "4", "52 \u00b0C max", "text-primary"),
        ("Diagnostics", "4/11", "0 need attention", "text-primary"),
    )):
        cx = x + i * (card_w + 10)
        lay.rect(cx, y, card_w, 84, "surface-1", stroke="border-subtle",
                 radius="md")
        lay.label(cx + 12, y + 20, label, "caption", "text-tertiary", 400,
                  max_w=card_w - 24)
        lay.label(cx + 12, y + 48, value, "window-title", tone, 600,
                  max_w=card_w - 24)
        lay.label(cx + 12, y + 70, note, "caption", "text-tertiary", 400,
                  max_w=card_w - 24)

    y += 100
    lay.rect(x, y, width, 84, "surface-1", stroke="border-subtle", radius="md")
    lay.label(x + 18, y + 26, "AETHER AI", "caption", "text-tertiary", 500)
    lay.label(x + 92, y + 26, "A driver needs attention", "body",
              "text-primary", 500, max_w=width - 120)
    lay.label(x + 18, y + 50,
              "One or more devices have no working driver. Open Drivers to see",
              "caption", "text-secondary", max_w=width - 40)
    lay.label(x + 18, y + 66,
              "the distribution package that provides it, and what changes.",
              "caption", "text-secondary", max_w=width - 40)

    y += 100
    lay.label(x, y + 8, "WHAT NEEDS ATTENTION", "caption", "text-tertiary", 600)
    y += 22
    for i, (title, body, tone) in enumerate((
        ("Wi-Fi has no driver",
         "The adapter has no kernel driver. firmware-iwlwifi", "warning"),
        ("Bluetooth is switched off",
         "Radio present but blocked; turn it back on in the panel.", "accent"),
    )):
        ry = y + i * 70
        lay.rect(x, ry, width, 60, "surface-1", stroke="border-subtle",
                 radius="md")
        lay.dot(x + 16, ry + 18, 3, tone)
        lay.label(x + 30, ry + 22, title, "meta", "text-primary", 500,
                  max_w=width - 220)
        lay.label(x + 30, ry + 40, body, "caption", "text-secondary",
                  max_w=width - 220)
        lay.label(x + width - 14, ry + 34,
                  "needs confirmation" if i == 0 else "nothing to install",
                  "caption", "text-tertiary", 400, "end")

    y += 148
    lay.rect(x, y, width, 52, "surface-1", stroke="border-subtle", radius="md")
    lay.label(x + 16, y + 22, "Measured, estimated, or unavailable", "caption",
              "text-primary", 500)
    lay.label(x + 16, y + 40,
              "Any reading a tool does not expose is labelled; one sensor is never a defect verdict.",
              "caption", "text-tertiary", max_w=width - 32)


def power(lay: Layout) -> None:
    top = panel(lay)
    sb = 196.0
    sidebar(lay, 0, top, sb, lay.h - top, "Aether Power",
            ["Overview", "Battery", "Performance", "Optimize"], active=0)
    lay.label(16, top + 48, "On battery", "caption", "text-tertiary", 400)
    lay.label(16, lay.h - 74, "Power source", "caption", "text-tertiary", 500)
    lay.label(16, lay.h - 56, "power-profiles-daemon", "meta", "text-primary", 500)
    lay.label(16, lay.h - 36, "Read-only by default. Changes ask first.", "caption",
              "text-tertiary", max_w=sb - 32)

    x = sb + 28
    width = lay.w - x - 28
    lay.label(x, top + 46, "Overview", "heading", "text-primary", 600)
    lay.button(x + width - 92, top + 30, 92, 28, "Rescan")
    lay.rect(x + width - 168, top + 30, 68, 28, "surface-2", radius="sm")
    lay.label(x + width - 134, top + 49, "Battery", "caption", "accent", 500, "middle")
    lay.label(x, top + 68,
              "How much charge is left, what is drawing it, and the profile in force.",
              "body", "text-secondary", max_w=width)

    card_w = (width - 30) / 4
    y = top + 92
    for i, (label, value, note, tone) in enumerate((
        ("Battery", "68%", "Discharging", "text-primary"),
        ("Time left", "3 h 12 min", "estimate", "text-primary"),
        ("Draw", "8.4 W", "measured", "text-primary"),
        ("Profile", "Balanced", "auto switch on", "accent"),
    )):
        cx = x + i * (card_w + 10)
        lay.rect(cx, y, card_w, 82, "surface-1", stroke="border-subtle", radius="md")
        lay.label(cx + 12, y + 20, label, "caption", "text-tertiary", 400,
                  max_w=card_w - 24)
        lay.label(cx + 12, y + 48, value, "window-title", tone, 600,
                  max_w=card_w - 24)
        lay.label(cx + 12, y + 70, note, "caption", "text-tertiary", 400,
                  max_w=card_w - 24)

    y += 94
    lay.rect(x, y, width, 112, "surface-1", stroke="border-subtle", radius="md")
    lay.label(x + 14, y + 22, "CHARGE THIS SESSION", "caption", "text-tertiary", 500)
    lay.label(x + width - 14, y + 22, "9 samples \u00b7 10 s cadence", "caption",
              "text-tertiary", 400, "end")
    gx, gy = x + 14, y + 34
    plot_h = 62
    heights = (0.72, 0.66, 0.60, 0.56, 0.50, 0.46, 0.40, 0.35, 0.30)
    step = (width - 28) / 9
    for i, fraction in enumerate(heights):
        bx = gx + i * step + step / 2 - 3
        lay.rect(bx, gy + plot_h - plot_h * 0.55 * fraction, 6,
                 plot_h * 0.55 * fraction, "surface-3", radius="xs")
        if i:
            px = gx + (i - 1) * step + step / 2
            py = gy + plot_h * (0.30 - 0.42 * (i - 1) / 8) + 6
            nx = gx + i * step + step / 2
            ny = gy + plot_h * (0.30 - 0.42 * i / 8) + 6
            lay.rule(px, py, nx, ny, "accent", 1.6)
    lay.dot(gx + (width - 28), gy + plot_h * 0.30 + 6, 3, "accent")
    lay.label(x + 14, y + 104, "09:10", "caption", "text-tertiary", 400)
    lay.label(x + width - 14, y + 104, "13:10 \u00b7 68%", "caption",
              "text-tertiary", 400, "end")

    y += 124
    lay.label(x, y + 8, "POWER PROFILE", "caption", "text-tertiary", 600)
    y += 18
    labels = ("Battery Saver", "Balanced", "Performance", "Maximum Performance")
    pw = (width - 24) / 4
    for i, label in enumerate(labels):
        px = x + i * (pw + 8)
        active = i == 1
        lay.rect(px, y, pw, 52, "surface-3" if active else "surface-1",
                 stroke="accent" if active else "border-subtle", radius="md")
        lay.label(px + 10, y + 22, label, "meta",
                  "text-primary" if active else "text-secondary", 500,
                  max_w=pw - 18)
        note = "current" if active else ("asks first" if i == 3 else "switch")
        lay.label(px + 10, y + 42, note, "caption", "text-tertiary", 400,
                  max_w=pw - 18)

    y += 60
    lay.rect(x, y, width, 38, "surface-1", stroke="border-subtle", radius="md")
    lay.label(x + 12, y + 16, "AUTOMATIC SWITCHING", "caption", "text-tertiary", 500)
    lay.label(x + 12, y + 31, "Follows the charger; the pair below applies on change.",
              "caption", "text-secondary", 400, max_w=width - 360)
    lay.label(x + width - 326, y + 26, "On", "caption", "text-primary", 500)
    lay.label(x + width - 242, y + 26, "AC: Performance", "caption", "text-primary", 500)
    lay.label(x + width - 126, y + 26, "Batt: Balanced", "caption", "text-primary", 500)

    y += 48
    lay.label(x, y + 8, "WHAT NEEDS ATTENTION", "caption", "text-tertiary", 600)
    y += 22
    lay.rect(x, y, width, 58, "surface-1", stroke="border-subtle", radius="md")
    lay.dot(x + 16, y + 18, 3, "accent")
    lay.label(x + 30, y + 20, "tracker-miner-fs is using the processor", "meta",
              "text-primary", 500, max_w=width - 160)
    lay.label(x + 30, y + 38,
              "31.8% of one CPU. The power cost is an estimate from its CPU share.",
              "caption", "text-secondary", max_w=width - 160)
    lay.label(x + width - 14, y + 20, "estimate", "caption", "text-tertiary", 400, "end")

    y += 70
    lay.rect(x, y, width, 76, "surface-1", stroke="border-subtle", radius="md")
    lay.label(x + 14, y + 22, "AETHER AI", "caption", "text-tertiary", 500)
    lay.label(x + 92, y + 22, "Running on battery", "meta", "text-primary", 500,
              max_w=width - 220)
    lay.label(x + 14, y + 44,
              "Balanced at 68%. Battery Saver gives the longest runtime.",
              "caption", "text-secondary", max_w=width - 150)
    lay.label(x + width - 14, y + 62, "Plan a trip\u2026", "caption",
              "text-tertiary", 400, "end")

    y += 88
    lay.rect(x, y, width, 50, "surface-1", stroke="border-subtle", radius="md")
    lay.label(x + 16, y + 20, "Measured, estimated, or unavailable", "caption",
              "text-primary", 500)
    lay.label(x + 16, y + 38,
              "Watts come from the battery; remaining time is derived; a missing reading is labelled.",
              "caption", "text-tertiary", max_w=width - 32)


def connect(lay: Layout) -> None:
    top = panel(lay)
    sb = 196.0
    sidebar(lay, 0, top, sb, lay.h - top, "Aether Connect",
            ["Overview", "Devices", "Transfers", "Security"], active=0)
    lay.label(16, top + 48, "local link · encrypted", "caption", "text-tertiary", 400)
    lay.label(16, lay.h - 92, "Transport", "caption", "text-tertiary", 500)
    lay.label(16, lay.h - 74, "Noise IK · per-device keys", "meta", "text-primary", 500)
    for i, line in enumerate(("Local link only.", "Pairing asks first.", "No credentials sync.")):
        lay.label(16, lay.h - 54 + i * 15, line, "caption", "text-tertiary", 400)

    x = sb + 28
    width = lay.w - x - 28
    lay.label(x, top + 46, "Overview", "heading", "text-primary", 600)
    lay.button(x + width - 96, top + 30, 96, 28, "Scan again")
    lay.label(x, top + 68,
              "Who is connected, what they may do, and what is moving right now.",
              "body", "text-secondary", max_w=width)

    card_w = (width - 30) / 4
    y = top + 90
    for i, (label, value, note) in enumerate((
        ("Paired", "3", "mutually authenticated"),
        ("Connected", "2", "on this network"),
        ("Active transfers", "1", "2 verified"),
        ("Nearby", "1", "waiting to pair"),
    )):
        cx = x + i * (card_w + 10)
        lay.rect(cx, y, card_w, 80, "surface-1", stroke="border-subtle", radius="md")
        lay.label(cx + 12, y + 20, label, "caption", "text-tertiary", 400)
        lay.label(cx + 12, y + 50, value, "window-title", "text-primary", 600)
        lay.label(cx + 12, y + 70, note, "caption", "text-tertiary", 400, max_w=card_w - 24)

    y += 96
    lay.label(x, y + 12, "CONNECTED DEVICES", "caption", "text-tertiary", 500)
    y += 24
    for name, meta, right in (
        ("Pixel 8", "Phone · Android · Wi-Fi · Bluetooth · 6 capabilities", "64%   connected"),
        ("Studio", "Laptop · Linux · Local network · Wi-Fi · 3 capabilities", "88%   connected"),
        ("iPad Air", "Tablet · iOS · Wi-Fi · 2 capabilities · clipboard restricted", "51%   paired"),
    ):
        lay.rect(x, y, width, 56, "surface-1", stroke="border-subtle", radius="sm")
        lay.label(x + 12, y + 20, name, "meta", "text-primary", 500, max_w=width - 240)
        lay.label(x + 12, y + 38, meta, "caption", "text-secondary", 400, max_w=width - 240)
        lay.label(x + width - 12, y + 32, right, "caption", "text-tertiary", 400, "right")
        y += 64

    lay.rect(x, y, width, 88, "surface-1", stroke="border-subtle", radius="md")
    lay.label(x + 14, y + 18, "AETHER AI", "caption", "text-tertiary", 500)
    lay.label(x + 88, y + 18, "Kitchen tablet is nearby and not paired", "meta",
              "text-primary", 500, max_w=width - 120)
    lay.label(x + 14, y + 36,
              "Android advertises Wi-Fi. Pairing needs the same code on both screens.",
              "caption", "text-secondary", max_w=width - 30)
    lay.rect(x + 14, y + 52, width - 150, 24, "surface-2", stroke="border-subtle", radius="sm")
    lay.label(x + 24, y + 68, "Send the review to my phone", "caption", "text-secondary", 400)
    lay.button(x + width - 124, y + 52, 98, 24, "Plan it")

    lay.label(16, lay.h - 112, "AETHER CONNECT", "caption", "text-tertiary", 500)


BUILDERS = {
    "desktop": desktop, "panel-dock": panel_dock, "launcher": launcher,
    "control-center": control_center, "notifications": notifications,
    "lockscreen": lockscreen, "files": files, "settings": settings,
    "monitor": monitor, "assistant": assistant, "menus": menus,
    "installer": installer, "first-boot": first_boot, "app-window": app_window,
    "store": store, "recovery": recovery, "hardware": hardware,
    "power": power,
    "connect": connect,
}


def render(screen: str, w: int, h: int, tokens: dict, mode: str) -> str:
    lay = Layout(w=w, h=h, tokens=tokens, mode=mode)
    BUILDERS[screen](lay)
    for x, y, bw, bh, _ in lay.boxes:
        if x < -0.5 or y < -0.5 or x + bw > w + 0.5 or y + bh > h + 0.5:
            raise SystemExit(
                f"layout error: {screen} at {w}x{h}: box {x:.0f},{y:.0f} "
                f"{bw:.0f}x{bh:.0f} leaves the canvas"
            )
    return lay.svg(f"AetherOS - {screen}")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", type=Path, default=ROOT / "design" / "renders")
    ap.add_argument("--mode", choices=("dark", "light"), default="dark")
    ap.add_argument("--check", action="store_true",
                    help="compare against the committed files instead of writing")
    args = ap.parse_args(argv)

    tokens = tomllib.loads(THEME.read_text(encoding="utf-8"))
    args.out.mkdir(parents=True, exist_ok=True)
    stale = 0
    for screen in SCREENS:
        for w, h in SIZES:
            svg = render(screen, w, h, tokens, args.mode)
            path = args.out / f"{screen}-{w}x{h}.svg"
            if args.check:
                if not path.is_file() or path.read_text(encoding="utf-8") != svg:
                    print(f"DRIFT {path.name}")
                    stale += 1
            else:
                path.write_text(svg, encoding="utf-8", newline="\n")
    if args.check:
        print(f"render-screens: {'FAIL' if stale else 'PASS'} "
              f"({len(SCREENS) * len(SIZES)} proofs, {stale} stale)")
        return 1 if stale else 0
    print(f"render-screens: wrote {len(SCREENS) * len(SIZES)} proofs to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
