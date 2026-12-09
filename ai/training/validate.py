#!/usr/bin/env python3
"""Validate, deduplicate and split the Aether Core dataset.

The seed file is the only hand-edited input. This script writes deterministic
train/validation files, checks the held-out evaluation file against them, and
records SHA-256 digests in a manifest so a training run can be reproduced.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path
from typing import Any

from prompt import ALLOWED_TOOLS, METRICS

ROOT = Path(__file__).resolve().parent
SEED = ROOT / "data" / "aether_core_seed.jsonl"
EVAL = ROOT / "data" / "aether_core_eval.jsonl"
TRAIN = ROOT / "data" / "train.jsonl"
VALIDATION = ROOT / "data" / "validation.jsonl"
MANIFEST = ROOT / "data" / "manifest.json"

SEED_SPLIT = 20251208
VALIDATION_EVERY = 7  # deterministic, one in seven, not random

SECRET_PATTERNS = [
    re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
    re.compile(r"\bsk-[A-Za-z0-9]{16,}\b"),
    re.compile(r"\bgh[pousr]_[A-Za-z0-9]{20,}\b"),
    re.compile(r"\bAKIA[0-9A-Z]{16}\b"),
    re.compile(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b"),
    re.compile(r"\b(?:\d[ -]*?){13,19}\b"),
]


class Invalid(Exception):
    pass


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def canonical_json(value: Any) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def read_jsonl(path: Path) -> list[dict[str, Any]]:
    rows: list[dict[str, Any]] = []
    with path.open(encoding="utf-8") as fh:
        for line_no, line in enumerate(fh, 1):
            if not line.strip():
                continue
            try:
                row = json.loads(line)
            except json.JSONDecodeError as exc:
                raise Invalid(f"{path.name}:{line_no}: invalid JSON: {exc}") from exc
            if not isinstance(row, dict):
                raise Invalid(f"{path.name}:{line_no}: row is not an object")
            row["_line"] = line_no
            rows.append(row)
    return rows


def check_secret_text(text: str, where: str) -> None:
    for pattern in SECRET_PATTERNS:
        if pattern.search(text):
            raise Invalid(f"{where}: looks like personal or secret data: {pattern.pattern}")


def check_decision(value: Any, where: str) -> dict[str, Any]:
    if not isinstance(value, dict) or set(value) != {"tool", "args", "answer"}:
        raise Invalid(f"{where}: expected exactly tool, args and answer")
    tool, args, answer = value["tool"], value["args"], value["answer"]
    if tool not in ALLOWED_TOOLS:
        raise Invalid(f"{where}: unknown tool {tool!r}")
    if not isinstance(args, dict):
        raise Invalid(f"{where}: args must be an object")
    expected = ALLOWED_TOOLS[tool]
    if set(args) != set(expected):
        raise Invalid(f"{where}: {tool} args must be exactly {sorted(expected)}")
    for key, kind in expected.items():
        if kind is int:
            if isinstance(args[key], bool) or not isinstance(args[key], int):
                raise Invalid(f"{where}: {tool}.{key} must be an integer")
        elif not isinstance(args[key], str):
            raise Invalid(f"{where}: {tool}.{key} must be a string")
        if isinstance(args[key], str):
            if not args[key].strip():
                raise Invalid(f"{where}: {tool}.{key} must not be empty")
            if len(args[key]) > 1000:
                raise Invalid(f"{where}: {tool}.{key} is too long")
    if tool == "sys.info" and args["metric"] not in METRICS:
        raise Invalid(f"{where}: unsupported metric {args['metric']!r}")
    if not isinstance(answer, str):
        raise Invalid(f"{where}: answer must be a string")
    if tool == "none" and not answer.strip():
        raise Invalid(f"{where}: none must carry an answer")
    if tool != "none" and answer.strip():
        raise Invalid(f"{where}: tool calls must carry an empty answer")
    return {"tool": tool, "args": args, "answer": answer}


def expected_shape(value: Any, where: str) -> dict[str, Any]:
    if not isinstance(value, dict) or set(value) != {"tool", "args", "answer_contains"}:
        raise Invalid(f"{where}: expected exactly tool, args and answer_contains")
    tool, args = value["tool"], value["args"]
    if tool not in ALLOWED_TOOLS:
        raise Invalid(f"{where}: unknown expected tool {tool!r}")
    if not isinstance(args, dict) or set(args) != set(ALLOWED_TOOLS[tool]):
        raise Invalid(f"{where}: expected args must match {tool} exactly")
    contains = value["answer_contains"]
    if not isinstance(contains, list) or not all(isinstance(x, str) and x for x in contains):
        raise Invalid(f"{where}: answer_contains must be a list of non-empty strings")
    return value


def normalise(user: str, assistant: str) -> str:
    return re.sub(r"\s+", " ", f"{user}\n{assistant}").strip().casefold()


def load_validated(path: Path, held_out: bool) -> list[dict[str, Any]]:
    rows = read_jsonl(path)
    seen_ids: set[str] = set()
    seen_content: dict[str, str] = {}
    clean: list[dict[str, Any]] = []
    for row in rows:
        line = row.pop("_line")
        if set(row) != {"id", "category", "messages", "expected"}:
            raise Invalid(f"{path.name}:{line}: keys must be id, category, messages, expected")
        rid, category, messages = row["id"], row["category"], row["messages"]
        if not isinstance(rid, str) or not re.fullmatch(r"core-(train|eval)-\d{3}", rid):
            raise Invalid(f"{path.name}:{line}: bad id {rid!r}")
        if rid in seen_ids:
            raise Invalid(f"{path.name}:{line}: duplicate id {rid}")
        seen_ids.add(rid)
        if not isinstance(category, str) or not category:
            raise Invalid(f"{path.name}:{line}: missing category")
        if not isinstance(messages, list) or len(messages) != 2:
            raise Invalid(f"{path.name}:{line}: messages must be user then assistant")
        if [m.get("role") for m in messages] != ["user", "assistant"]:
            raise Invalid(f"{path.name}:{line}: roles must be user, assistant")
        user = messages[0].get("content")
        assistant = messages[1].get("content")
        if not isinstance(user, str) or not user.strip():
            raise Invalid(f"{path.name}:{line}: empty user message")
        if not isinstance(assistant, str):
            raise Invalid(f"{path.name}:{line}: assistant must be a string")
        check_secret_text(user, f"{path.name}:{line}")
        try:
            decision = json.loads(assistant)
        except json.JSONDecodeError as exc:
            raise Invalid(f"{path.name}:{line}: assistant is not JSON: {exc}") from exc
        decision = check_decision(decision, f"{path.name}:{line}")
        if assistant != canonical_json(decision):
            raise Invalid(f"{path.name}:{line}: assistant JSON is not canonical")
        expected = expected_shape(row["expected"], f"{path.name}:{line}")
        if expected["tool"] != decision["tool"] or expected["args"] != decision["args"]:
            raise Invalid(f"{path.name}:{line}: assistant does not match expected decision")
        if expected["tool"] == "none":
            for phrase in expected["answer_contains"]:
                if phrase.casefold() not in decision["answer"].casefold():
                    raise Invalid(f"{path.name}:{line}: answer lacks required phrase {phrase!r}")
        key = normalise(user, assistant)
        if key in seen_content:
            raise Invalid(f"{path.name}:{line}: duplicates {seen_content[key]}")
        seen_content[key] = rid
        clean.append(
            {
                "id": rid,
                "category": category,
                "messages": messages,
                "expected": expected,
                "_normalised": key,
            }
        )
    if held_out and any(r["id"].startswith("core-train") for r in clean):
        raise Invalid(f"{path.name}: evaluation file contains training ids")
    return clean


def hash_ids(seed: int, rid: str) -> int:
    digest = hashlib.sha256(f"{seed}:{rid}".encode()).digest()
    return int.from_bytes(digest[:8], "big")


def split(rows: list[dict[str, Any]]) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    train, validation = [], []
    for row in rows:
        if hash_ids(SEED_SPLIT, row["id"]) % VALIDATION_EVERY == 0:
            validation.append(row)
        else:
            train.append(row)
    if not train or not validation:
        raise Invalid("split produced an empty train or validation set")
    return train, validation


def write_jsonl(path: Path, rows: list[dict[str, Any]]) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as fh:
        for row in rows:
            clean = {k: v for k, v in row.items() if not k.startswith("_")}
            fh.write(json.dumps(clean, ensure_ascii=False, separators=(",", ":")) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="validate and compare, without rewriting")
    args = parser.parse_args()

    try:
        seed_rows = load_validated(SEED, held_out=False)
        eval_rows = load_validated(EVAL, held_out=True)
        train_rows, val_rows = split(seed_rows)

        train_users = {r["messages"][0]["content"].strip().casefold() for r in train_rows}
        val_users = {r["messages"][0]["content"].strip().casefold() for r in val_rows}
        eval_users = {r["messages"][0]["content"].strip().casefold() for r in eval_rows}
        overlap = (train_users | val_users) & eval_users
        if overlap:
            raise Invalid(f"held-out user prompts appear in training: {sorted(overlap)[:3]}")

        if not args.check:
            write_jsonl(TRAIN, train_rows)
            write_jsonl(VALIDATION, val_rows)

        manifest = {
            "schema": 1,
            "seed": SEED_SPLIT,
            "validation_every": VALIDATION_EVERY,
            "counts": {
                "seed": len(seed_rows),
                "train": len(train_rows),
                "validation": len(val_rows),
                "evaluation": len(eval_rows),
            },
            "categories": {
                "train": dict(sorted(Counter(r["category"] for r in train_rows).items())),
                "validation": dict(sorted(Counter(r["category"] for r in val_rows).items())),
                "evaluation": dict(sorted(Counter(r["category"] for r in eval_rows).items())),
            },
            "sha256": {
                "seed": sha256(SEED),
                "train": sha256(TRAIN),
                "validation": sha256(VALIDATION),
                "evaluation": sha256(EVAL),
            },
            "notes": [
                "Held-out eval prompts are excluded from training and validation.",
                "No email addresses, credentials, keys or personal file contents are permitted.",
                "Assistant decisions use the verified Aether AI tool registry.",
            ],
        }
        MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(manifest["counts"], indent=2))
        print(f"dataset: PASS ({len(seed_rows)} seed, {len(eval_rows)} held out)")
        return 0
    except Invalid as exc:
        print(f"dataset: FAIL {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
