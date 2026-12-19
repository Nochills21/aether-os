#!/usr/bin/env python3
"""Verify that the unified roadmap cites real files and covers all 23 specs.

This is a repository gate, not a documentation formatter: it fails when a
specification, module, test or document named by docs/IMPLEMENTATION_ROADMAP.md
disappears, or when the specification set no longer has 23 entries. It does not
attempt to run the tests named there; those commands are in the evidence
register and MISSION_LOG.md.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROADMAP = ROOT / "docs" / "IMPLEMENTATION_ROADMAP.md"

SPEC_IDS = [f"S{i:02d}" for i in range(1, 24)]
PREFIXES = ("docs/", "shell/", "ai/", "design/", "scripts/", "tests/", "build/", "services/")
EXACT = {"ARCHITECTURE.md", "MISSION_LOG.md", "README.md"}
SKIP = ("{", "}", "*", "<", ">", " ", "...", "…")


def main() -> int:
    if not ROADMAP.is_file():
        print(f"FAIL missing {ROADMAP.relative_to(ROOT)}")
        return 1
    text = ROADMAP.read_text(encoding="utf-8")
    failures: list[str] = []

    rows = re.findall(r"^\|\s*(S\d{2})\s*\|\s*`([^`]+)`\s*\|", text, re.MULTILINE)
    seen: dict[str, str] = {}
    for spec_id, path in rows:
        seen[spec_id] = path
    for spec_id in SPEC_IDS:
        if spec_id not in seen:
            failures.append(f"roadmap has no row for specification {spec_id}")
            continue
        if not (ROOT / seen[spec_id]).is_file():
            failures.append(f"{spec_id} cites missing specification {seen[spec_id]}")
    duplicates = {spec_id for spec_id in seen if list(seen).count(spec_id) > 1}
    if duplicates:
        failures.append(f"duplicate specification rows: {', '.join(sorted(duplicates))}")

    cited: set[str] = set()
    for token in re.findall(r"`([^`\n]+)`", text):
        token = token.strip()
        if not token or any(marker in token for marker in SKIP):
            continue
        if token in EXACT or token.startswith(PREFIXES):
            cited.add(token)
    for token in sorted(cited):
        if not (ROOT / token).exists():
            failures.append(f"roadmap cites missing path: {token}")

    for command in ("bash scripts/lint-design.sh", "ai/scripts/run-tests.sh", "cargo test --tests"):
        if command not in text:
            failures.append(f"evidence register lost: {command}")

    if failures:
        for failure in failures:
            print(f"FAIL {failure}")
        return 1
    print(f"roadmap: PASS ({len(SPEC_IDS)} specifications, {len(cited)} paths, evidence register present)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
