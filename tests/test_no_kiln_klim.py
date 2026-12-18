#!/usr/bin/env python3
"""Exclusion guard: Kiln and Klim must not appear in code, scripts, build files or packages.

Markdown documentation may record the exclusion. Every other tracked text file is
scanned case-insensitively for the two names as whole words.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PATTERN = re.compile(r"\b(kiln|klim)\b", re.IGNORECASE)
BINARY_SUFFIXES = {
    ".png", ".jpg", ".jpeg", ".gif", ".webp", ".iso", ".gz", ".xz", ".zst",
    ".zip", ".pdf", ".ttf", ".otf", ".woff", ".woff2", ".ico", ".mp3", ".ogg",
}


def tracked_files():
    out = subprocess.run(
        ["git", "-C", str(ROOT), "ls-files", "-z"],
        capture_output=True,
        check=True,
    ).stdout
    return [entry for entry in out.decode("utf-8", "replace").split("\0") if entry]


def main() -> int:
    hits = []
    checked = 0
    for rel in tracked_files():
        path = ROOT / rel
        if rel == "tests/test_no_kiln_klim.py":
            continue
        if path.suffix.lower() in BINARY_SUFFIXES:
            continue
        # Documentation may record the exclusion; code, scripts, build files
        # and packages may not name the excluded projects at all.
        if path.suffix.lower() == ".md":
            continue
        try:
            data = path.read_bytes()
        except OSError:
            continue
        if b"\0" in data[:4096]:
            continue
        checked += 1
        text = data.decode("utf-8", "replace")
        for number, line in enumerate(text.splitlines(), 1):
            if PATTERN.search(line):
                hits.append(f"{rel}:{number}: {line.strip()[:120]}")
    if hits:
        print("FAIL: excluded project names found outside documentation:")
        for hit in hits:
            print("  " + hit)
        return 1
    print(f"ok: {checked} tracked files checked, no excluded project name outside documentation")
    return 0


if __name__ == "__main__":
    sys.exit(main())
