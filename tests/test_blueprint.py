#!/usr/bin/env python3
"""The master blueprint is the evidence-based source of truth.

Checks:
1. Aether_OS_Master_Build_Blueprint.md exists at the repository root;
2. every required heading exists;
3. every repository path it names (backticked or linked) exists;
4. all five status labels and the B0-B11 roadmap are present;
5. the 17 mission ecosystem additions are listed;
6. hardware rows stay NOT TESTED;
7. no positive "implemented" claim lacks an evidence link on its line.
"""

import os
import re
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BLUEPRINT = os.path.join(ROOT, "Aether_OS_Master_Build_Blueprint.md")

REQUIRED_HEADINGS = [
    "## Vision",
    "## Hardware tiers",
    "## Foundation",
    "## Architecture",
    "## Boot chain",
    "## Disk layouts",
    "## Service inventory",
    "## Desktop",
    "## Design system",
    "## Applications",
    "### Mission ecosystem additions",
    "## Security",
    "## Permission model",
    "## Privacy and no-telemetry policy",
    "## Updates and recovery",
    "## Installability plan",
    "## Performance budgets",
    "## Build",
    "## Quality assurance",
    "## Status matrix",
    "## Hardware test status",
    "## Known limitations",
    "## Risks",
    "## Dependencies",
    "## Decision log",
    "## Release qualification checklist",
    "## Roadmap",
    "## Evidence index",
]

ECOSYSTEM_ITEMS = [
    "Control Centre",
    "System Health",
    "App Shelf",
    "Rescue",
    "Focus",
    "Connect",
    "Welcome",
    "Quick Settings",
    "Search",
    "Files",
    "Notifications",
    "Clipboard",
    "Capture",
    "Backup",
    "Update",
    "Network Tools",
    "Themes",
]

STATUS_LABELS = [
    "VERIFIED",
    "HOST-VERIFIED",
    "TARGET-UNVERIFIED",
    "PARTIAL",
    "PLANNED/BLOCKED",
]

PREFIXES = ("docs/", "shell/", "ai/", "design/", "scripts/", "tests/",
            "build/", "release/", "bench/", "dist/", "services/")
EXACT = {"ARCHITECTURE.md", "MISSION_LOG.md", "README.md", "BOOT_READINESS.md",
         "BOOT_REPORT.md", "Aether_OS_Master_Build_Blueprint.md"}
SKIP_MARKERS = ("{", "}", "*", "<", ">", " ", "…", "...", ":", "|", "=")


def read_text():
    with open(BLUEPRINT, encoding="utf-8") as handle:
        return handle.read()


def non_code_lines(text):
    """Yield (line_number, line) outside fenced code blocks."""
    fenced = False
    for number, line in enumerate(text.splitlines(), start=1):
        if line.strip().startswith("```"):
            fenced = not fenced
            continue
        if not fenced:
            yield number, line


class BlueprintTest(unittest.TestCase):
    def setUp(self):
        if not os.path.isfile(BLUEPRINT):
            self.fail("Aether_OS_Master_Build_Blueprint.md is missing at the root")
        self.text = read_text()
        self.lines = list(non_code_lines(self.text))

    def test_required_headings_exist(self):
        present = {line.strip() for _, line in self.lines}
        missing = [heading for heading in REQUIRED_HEADINGS if heading not in present]
        self.assertEqual(missing, [], f"missing blueprint headings: {missing}")

    def test_every_named_repository_path_exists(self):
        missing = []
        for number, line in self.lines:
            for token in re.findall(r"`([^`\n]+)`", line):
                token = token.strip()
                if not token or any(marker in token for marker in SKIP_MARKERS):
                    continue
                if token.startswith("/") or token.startswith("~"):
                    continue
                if not (token in EXACT or token.startswith(PREFIXES)):
                    continue
                if not os.path.exists(os.path.join(ROOT, token.rstrip("/"))):
                    missing.append(f"line {number}: {token}")
            for target in re.findall(r"\[[^\]]+\]\(([^)]+)\)", line):
                if target.startswith(("http://", "https://", "#")):
                    continue
                local = target.split("#", 1)[0]
                if local and not os.path.exists(os.path.join(ROOT, local)):
                    missing.append(f"line {number}: link {local}")
        self.assertEqual(missing, [], "blueprint names missing paths:\n" + "\n".join(missing))

    def test_status_labels_and_roadmap_present(self):
        for label in STATUS_LABELS:
            self.assertIn(label, self.text, f"status label {label} is missing")
        for batch in range(0, 12):
            self.assertIn(f"| B{batch} |", self.text, f"roadmap row B{batch} is missing")

    def test_ecosystem_additions_are_listed(self):
        missing = [item for item in ECOSYSTEM_ITEMS if f"| {item} |" not in self.text]
        self.assertEqual(missing, [], f"ecosystem items missing: {missing}")

    def test_hardware_rows_stay_not_tested(self):
        start = self.text.index("## Hardware test status")
        end = self.text.index("## Known limitations")
        section = self.text[start:end]
        rows = [line for line in section.splitlines()
                if line.startswith("| ") and " NOT TESTED " not in line
                and "VERIFIED in QEMU only" not in line and "---" not in line
                and not line.startswith("| Hardware / function")]
        self.assertEqual(rows, [], f"hardware rows without NOT TESTED: {rows}")

    def test_implemented_claims_cite_evidence(self):
        claim = re.compile(r"(?<!not )(?<!un)(?<!never )implemented", re.IGNORECASE)
        bad = []
        for number, line in self.lines:
            match = claim.search(line)
            if not match:
                continue
            prefix = line[max(0, match.start() - 20):match.start()].lower()
            if "not " in prefix or "planned" in line.lower() and "not implemented" in line.lower():
                continue
            has_evidence = (
                "]( " in line
                or "](" in line
                or "evidence" in line.lower()
                or re.search(r"`[^`/ ]+/[^` ]+`", line) is not None
            )
            if not has_evidence:
                bad.append(f"line {number}: {line.strip()}")
        self.assertEqual(bad, [], "implemented claims without evidence:\n" + "\n".join(bad))


if __name__ == "__main__":
    unittest.main(verbosity=2)
