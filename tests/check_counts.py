#!/usr/bin/env python3
"""Check every documented count against the tree it describes.

The docs quote numbers: shell tests, test binaries, live captures, SVG proofs,
ADR decisions, lint checks, roadmap paths, AI tests, interaction assertions.
Those numbers drifted twice already (244 captures, 158 tests). This script
recomputes each one from the real source or the real gate output and fails when
a document disagrees.

Rules:
  * A claim that no longer appears in its file is a failure. Counts may not be
    deleted to make this check pass.
  * Every measured value must be claimed by at least one document, so a new
    count cannot be added to the tree without being documented.
  * Exit code is 0 only when every claim matches.

Run it directly, or through `bash tests/run-all.sh`.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = os.path.expanduser("~")
    for name in ("cargo.exe", "cargo"):
        candidate = os.path.join(home, ".cargo", "bin", name)
        if os.path.exists(candidate):
            return candidate
    raise RuntimeError("cargo not found: install Rust or put it on PATH")


def run(args, cwd=None, timeout=900):
    try:
        return subprocess.run(
            args, cwd=cwd or ROOT, capture_output=True, text=True, timeout=timeout
        )
    except FileNotFoundError as error:
        raise RuntimeError(f"cannot run {args[0]}: {error}") from error


def count_files(directory, suffix=None):
    path = os.path.join(ROOT, directory)
    if not os.path.isdir(path):
        return 0
    names = [n for n in os.listdir(path) if os.path.isfile(os.path.join(path, n))]
    if suffix:
        names = [n for n in names if n.endswith(suffix)]
    return len(names)


def count_matches(rel_path, pattern):
    path = os.path.join(ROOT, rel_path)
    if not os.path.exists(path):
        return 0
    with open(path, encoding="utf-8", errors="replace") as handle:
        return len(re.findall(pattern, handle.read(), re.MULTILINE))


def measure():
    """Recompute every documented number. Raises RuntimeError on a broken source."""
    values = {}

    # Shell suite: one real run, so the totals are what the gate actually runs.
    shell = os.path.join(ROOT, "shell")
    result = run([cargo(), "test", "--tests", "--quiet"], cwd=shell)
    output = result.stdout + result.stderr
    if result.returncode != 0:
        raise RuntimeError("cargo test --tests failed:\n" + output[-3000:])
    rows = re.findall(r"^test result: ok\. (\d+) passed; (\d+) failed", output, re.MULTILINE)
    if not rows:
        raise RuntimeError("no test result lines from cargo test --tests")
    values["shell_tests"] = sum(int(passed) for passed, _ in rows)
    values["shell_binaries"] = len(rows)
    values["shell_failures"] = sum(int(failed) for _, failed in rows)

    values["live_captures"] = count_files("design/renders/live", ".png")
    values["live_files"] = count_files("design/renders/live")
    values["browser_captures"] = len(
        [n for n in os.listdir(os.path.join(ROOT, "design/renders/live"))
         if n.startswith("browser-") and n.endswith(".png")]
    )
    values["svg_proofs"] = count_files("design/renders", ".svg")
    values["adr_decisions"] = count_matches("docs/ADR.md", r"^## ADR-")
    values["screen_specs"] = count_matches("docs/DESIGN_DIRECTION.md", r"^### \d+\.")

    lint = run(["bash", "scripts/lint-design.sh"])
    match = re.search(r"PASS \((\d+) checks", lint.stdout + lint.stderr)
    if lint.returncode != 0 or not match:
        raise RuntimeError("lint-design did not report a check count:\n" + lint.stdout[-2000:])
    values["lint_checks"] = int(match.group(1))

    roadmap = run([sys.executable, "scripts/check-roadmap.py"])
    match = re.search(r"PASS \((\d+) specifications, (\d+) paths", roadmap.stdout + roadmap.stderr)
    if roadmap.returncode != 0 or not match:
        raise RuntimeError("check-roadmap did not report counts:\n" + roadmap.stdout[-2000:])
    values["roadmap_specs"] = int(match.group(1))
    values["roadmap_paths"] = int(match.group(2))

    ai = run([sys.executable, "-m", "unittest", "discover", "-s", "tests", "-t", "tests"],
             cwd=os.path.join(ROOT, "ai"))
    ai_output = ai.stdout + ai.stderr
    ran = re.search(r"^Ran (\d+) tests", ai_output, re.MULTILINE)
    skipped = re.search(r"skipped=(\d+)", ai_output)
    if ai.returncode != 0 or not ran:
        raise RuntimeError("AI suite failed:\n" + ai_output[-3000:])
    values["ai_tests"] = int(ran.group(1))
    values["ai_skipped"] = int(skipped.group(1)) if skipped else 0
    values["ai_passed"] = values["ai_tests"] - values["ai_skipped"]

    binary = os.path.join(
        ROOT, "shell", "target", "release",
        "aether-shell.exe" if os.name == "nt" else "aether-shell",
    )
    if not os.path.exists(binary):
        raise RuntimeError("release binary missing; build it first: cargo build --release")
    interactions = run([binary, "--test-interactions"], timeout=1800)
    match = re.search(r"interaction: total (\d+) passed, (\d+) failed", interactions.stdout)
    if interactions.returncode != 0 or not match:
        raise RuntimeError("interaction suite failed:\n" + (interactions.stdout + interactions.stderr)[-3000:])
    values["interaction_assertions"] = int(match.group(1))

    # The shell's own self-tests, each printing its own total.
    self_tests = {
        "organization_checks": ("--test-organization", r"(\d+) checks, 0 failures"),
        "builder_checks": ("--test-builder", r"(\d+) checks, 0 failures"),
        "connect_checks": ("--test-connect", r": (\d+) passed, 0 failed"),
        "gaming_checks": ("--test-gaming", r": (\d+) passed, 0 failed"),
        "dev_checks": ("--test-dev", r": (\d+) passed, 0 failed"),
        "hardware_checks": ("--test-hardware", r": (\d+) passed, 0 failed"),
        "store_checks": ("--test-store", r": (\d+) passed, 0 failed"),
        "recovery_checks": ("--test-recovery", r": (\d+) passed, 0 failed"),
    }
    for key, (flag, pattern) in self_tests.items():
        suite = run([binary, flag], timeout=300)
        output = suite.stdout + suite.stderr
        total = re.search(pattern, output)
        if suite.returncode != 0 or not total:
            raise RuntimeError(f"{flag} failed:\n" + output[-3000:])
        values[key] = int(total.group(1))

    return values


def ai_scenario():
    """Return (symlinks available, fetched runtime present) for this host."""
    try:
        with tempfile.TemporaryDirectory() as tmp:
            target = os.path.join(tmp, "t")
            with open(target, "w", encoding="utf-8") as handle:
                handle.write("x")
            os.symlink(target, os.path.join(tmp, "l"))
        symlinks = True
    except (OSError, NotImplementedError, AttributeError):
        symlinks = False
    exe = "llama-server.exe" if os.name == "nt" else "llama-server"
    runtime = os.path.exists(
        os.path.join(ROOT, "ai", ".runtime", "llama", exe)
    ) and os.path.exists(
        os.path.join(
            ROOT, "ai", ".runtime", "models", "qwen2.5-1.5b-instruct-q4_k_m.gguf"
        )
    )
    return symlinks, runtime


# (file, regex with one group per key, keys in group order[, host condition])
# A claim marked "nt" or "posix" is active only on that host. The AI rule
# claims capture (total, symlink tests, real-runtime tests); the pass and skip
# split is derived from the capabilities of this host and compared with the run.
AI_RULE = (
    r"(\d+) tests:\s+(\d+) symlink tests skip\s+when symlinks are unavailable;\s+"
    r"(\d+) real-runtime tests skip\s+when the fetched runtime is\s+absent"
)

CLAIMS = [
    # README: the front page quotes the gate and the evidence.
    ("README.md", r"# (\d+) contrast/scale/type/radius checks", ["lint_checks"]),
    ("README.md", r"# (\d+) synthetic-input assertions", ["interaction_assertions"], "nt"),
    ("README.md", r"(\d+) on Linux synthetic-input assertions", ["interaction_assertions"], "posix"),
    ("README.md", r"as (\d+) SVG proofs in", ["svg_proofs"]),
    ("README.md", r"\((\d+) captures: every", ["live_captures"]),
    ("README.md", r"(\d+) layout proofs plus a contact sheet", ["svg_proofs"]),
    ("README.md", r"live/\s+(\d+) captures from the compiled shell", ["live_captures"]),
    ("README.md", r"(\d+) screen specs", ["screen_specs"]),
    ("README.md", r"(\d+) architecture decisions", ["adr_decisions"]),
    ("README.md", r"the (\d+) specifications mapped", ["roadmap_specs"]),

    ("ARCHITECTURE.md", r"as (\d+) SVG proofs, and", ["svg_proofs"]),
    ("ARCHITECTURE.md", r"lint (\d+) checks", ["lint_checks"]),
    ("ARCHITECTURE.md", AI_RULE, ["ai_rule"]),

    ("MISSION_LOG.md", r"(\d+) SVG/proof PNGs", ["svg_proofs"]),
    ("MISSION_LOG.md", r"\((\d+) captures in (\d+) files\)", ["live_captures", "live_files"]),
    ("MISSION_LOG.md", r"(\d+) catalog captures", ["live_captures"]),
    ("MISSION_LOG.md", r"(\d+) tests in `ai/tests/`", ["ai_tests"]),
    ("MISSION_LOG.md", r"Design lint: (\d+) checks", ["lint_checks"]),
    ("MISSION_LOG.md", r"Roadmap checker: (\d+) specifications, (\d+) paths",
     ["roadmap_specs", "roadmap_paths"]),
    ("MISSION_LOG.md", AI_RULE, ["ai_rule"]),

    ("docs/IMPLEMENTATION_ROADMAP.md", r"## The (\d+) specifications", ["roadmap_specs"]),
    ("docs/IMPLEMENTATION_ROADMAP.md", r"\((\d+) accepted decisions\)", ["adr_decisions"]),
    ("docs/IMPLEMENTATION_ROADMAP.md", r"\((\d+) lint checks; (\d+) shell tests",
     ["lint_checks", "shell_tests"]),
    ("docs/IMPLEMENTATION_ROADMAP.md", r"\*\*(\d+) passed, (\d+) failed\*\* across (\d+) binaries",
     ["shell_tests", "shell_failures", "shell_binaries"]),
    ("docs/IMPLEMENTATION_ROADMAP.md", AI_RULE, ["ai_rule"]),
    ("docs/IMPLEMENTATION_ROADMAP.md", r"\| (\d+) checks, 0 warnings", ["lint_checks"]),
    ("docs/IMPLEMENTATION_ROADMAP.md", r"\*\*(\d+)\*\* files: (\d+) compiled captures",
     ["live_files", "live_captures"]),
    ("docs/IMPLEMENTATION_ROADMAP.md", r"(\d+) offscreen captures", ["live_captures"]),

    ("docs/AETHER_DEV.md", r"is (\d+) tests across (\d+) binaries", ["shell_tests", "shell_binaries"]),
    ("docs/AETHER_GAMING.md", r"\*\*(\d+) tests across (\d+) binaries",
     ["shell_tests", "shell_binaries"]),
    ("docs/AETHER_DISPLAY_AUDIO.md", r"\*\*(\d+) tests across (\d+) test",
     ["shell_tests", "shell_binaries"]),
    ("docs/HOST_INSPECTION.md", r"its (\d+) shell tests", ["shell_tests"]),
    ("docs/AETHER_AI_TESTS.md", AI_RULE, ["ai_rule"]),
    ("ai/README.md", r"control plane: (\d+) tests", ["ai_tests"]),
    ("ai/README.md", r"# (\d+) tests", ["ai_tests"]),
    ("design/tokens-spec.md", r"runs (\d+) checks per run", ["lint_checks"]),
    ("design/tokens-spec.md", r"writes (\d+) SVGs", ["svg_proofs"]),
    ("docs/ZEN_LITE.md", r"\| (\d+) captures at 1280", ["browser_captures"]),

    # The shell's self-tests, quoted by the document that owns each screen.
    ("docs/IMPLEMENTATION_ROADMAP.md", r"`aether-shell --test-organization` \| (\d+) checks",
     ["organization_checks"]),
    ("docs/IMPLEMENTATION_ROADMAP.md", r"`aether-shell --test-builder` \| (\d+) checks",
     ["builder_checks"]),
    ("docs/AETHER_CONNECT.md", r"--test-connect\s+# (\d+) passed, 0 failed", ["connect_checks"]),
    ("docs/AETHER_GAMING.md", r"--test-gaming` — \*\*(\d+) passed, 0 failed\*\*",
     ["gaming_checks"]),
    ("docs/AETHER_GAMING.md", r"--test-dev` — \*\*(\d+) passed, 0 failed\*\*", ["dev_checks"]),
    ("docs/AETHER_HARDWARE.md", r": \*\*(\d+) checks, 0 failures\*\*", ["hardware_checks"]),
    ("docs/AETHER_STORE.md", r"self-test \((\d+) checks\)", ["store_checks"]),
    ("docs/AETHER_RECOVERY.md", r"runs (\d+) checks against a scripted runner",
     ["recovery_checks"]),
]


def main():
    try:
        values = measure()
    except RuntimeError as error:
        print(f"FAIL  counts: {error}")
        return 1

    failures = []
    claims = 0
    claimed = set()
    symlinks_available, runtime_present = ai_scenario()

    for claim in CLAIMS:
        rel_path, pattern, keys = claim[0], claim[1], claim[2]
        when = claim[3] if len(claim) > 3 else None
        if when == "nt" and os.name != "nt":
            continue
        if when == "posix" and os.name == "nt":
            continue
        path = os.path.join(ROOT, rel_path)
        if not os.path.exists(path):
            failures.append(f"{rel_path}: file is missing")
            continue
        with open(path, encoding="utf-8", errors="replace") as handle:
            text = handle.read()
        matches = list(re.finditer(pattern, text, re.MULTILINE))
        if not matches:
            failures.append(
                f"{rel_path}: claim not found for /{pattern}/ — restore the count, "
                "do not delete it"
            )
            continue
        for match in matches:
            claims += 1
            line = text.count("\n", 0, match.start()) + 1
            if keys == ["ai_rule"]:
                total, symlink_tests, runtime_tests = (
                    int(match.group(index)) for index in (1, 2, 3)
                )
                claimed.update({"ai_tests", "ai_passed", "ai_skipped"})
                if total != values["ai_tests"]:
                    failures.append(
                        f"{rel_path}:{line} ai_tests: documented {total}, "
                        f"measured {values['ai_tests']}"
                    )
                expected_skipped = (
                    (0 if symlinks_available else symlink_tests)
                    + (0 if runtime_present else runtime_tests)
                )
                expected_passed = total - expected_skipped
                if expected_passed != values["ai_passed"]:
                    failures.append(
                        f"{rel_path}:{line} ai_passed: documented rule gives "
                        f"{expected_passed}, measured {values['ai_passed']}"
                    )
                if expected_skipped != values["ai_skipped"]:
                    failures.append(
                        f"{rel_path}:{line} ai_skipped: documented rule gives "
                        f"{expected_skipped}, measured {values['ai_skipped']}"
                    )
                continue
            for index, key in enumerate(keys, start=1):
                documented = int(match.group(index))
                measured = values[key]
                claimed.add(key)
                if documented != measured:
                    failures.append(
                        f"{rel_path}:{line} {key}: documented {documented}, measured {measured}"
                    )

    for key in sorted(values):
        if key not in claimed:
            failures.append(f"{key}: measured {values[key]} but no document states it")

    # This checker states its own size in MISSION_LOG; keep that number honest.
    log_path = os.path.join(ROOT, "MISSION_LOG.md")
    if os.path.exists(log_path):
        with open(log_path, encoding="utf-8", errors="replace") as handle:
            log_text = handle.read()
        stated = re.search(r"claims over (\d+) files", log_text)
        if stated:
            file_count = len({claim[0] for claim in CLAIMS})
            if int(stated.group(1)) != file_count:
                failures.append(
                    f"MISSION_LOG.md: claims over {stated.group(1)} files, measured {file_count}"
                )
        size = re.search(r"counts\.py`: PASS, (\d+) claims over", log_text)
        if size and int(size.group(1)) != claims:
            failures.append(
                f"MISSION_LOG.md: documented {size.group(1)} claims, measured {claims}"
            )

    summary = ", ".join(f"{key}={values[key]}" for key in sorted(values))
    if failures:
        for failure in failures:
            print(f"FAIL  counts: {failure}")
        print(f"\ncounts: FAIL ({len(failures)} problem(s), {claims} claims checked)")
        print(f"counts: measured {summary}")
        return 1

    print(f"counts: PASS ({claims} claims over {len({c[0] for c in CLAIMS})} files)")
    print(f"counts: measured {summary}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
