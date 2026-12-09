"""
Deterministic split of the curated seed into train.jsonl and validation.jsonl.

The held-out evaluation prompts (aether_core_eval.jsonl) are kept completely
separate and are never used to derive the split. The split is deterministic and
uses the same seed and rule as validate.py so train.py sees the same files.
"""

from __future__ import annotations

import hashlib
import json
import pathlib
import sys
from collections import Counter

SEED_SPLIT = 20251208
VALIDATION_EVERY = 7


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def hash_ids(seed: int, rid: str) -> int:
    digest = hashlib.sha256(f"{seed}:{rid}".encode()).digest()
    return int.from_bytes(digest[:8], "big")


def load(path: pathlib.Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def split(rows: list[dict]) -> tuple[list[dict], list[dict]]:
    train, validation = [], []
    for row in rows:
        if hash_ids(SEED_SPLIT, row["id"]) % VALIDATION_EVERY == 0:
            validation.append(row)
        else:
            train.append(row)
    return train, validation


def main() -> int:
    root = pathlib.Path("ai/training").resolve()
    seed = root / "data" / "aether_core_seed.jsonl"
    if not seed.exists():
        print("MISSING: ai/training/data/aether_core_seed.jsonl", file=sys.stderr)
        return 1

    seed_rows = load(seed)
    if not seed_rows:
        print("EMPTY: aether_core_seed.jsonl", file=sys.stderr)
        return 1

    train_rows, val_rows = split(seed_rows)
    if not train_rows or not val_rows:
        print("SPLIT EMPTY", file=sys.stderr)
        return 1

    train_path = root / "data" / "train.jsonl"
    val_path = root / "data" / "validation.jsonl"

    train_path.parent.mkdir(parents=True, exist_ok=True)

    def write(path: pathlib.Path, rows: list[dict]) -> None:
        with path.open("w", encoding="utf-8", newline="\n") as fh:
            for row in rows:
                clean = {k: v for k, v in row.items() if not str(k).startswith("_")}
                fh.write(json.dumps(clean, ensure_ascii=False, separators=(",", ":")) + "\n")

    write(train_path, train_rows)
    write(val_path, val_rows)

    manifest = {
        "schema": 1,
        "seed": SEED_SPLIT,
        "validation_every": VALIDATION_EVERY,
        "counts": {
            "seed": len(seed_rows),
            "train": len(train_rows),
            "validation": len(val_rows),
        },
        "categories": {
            "train": dict(sorted(Counter(r["category"] for r in train_rows).items())),
            "validation": dict(sorted(Counter(r["category"] for r in val_rows).items())),
        },
        "sha256": {
            "seed": sha256(seed),
            "train": sha256(train_path),
            "validation": sha256(val_path),
        },
        "notes": [
            "Held-out evaluation prompts are never used to derive this split.",
            "Disjointness: train+validation union is a subset of the curated seed only.",
        ],
    }
    manifest_path = root / "data" / "split_manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    print(
        f"split: {len(train_rows)} train, {len(val_rows)} validation, "
        f"from {len(seed_rows)} seed\n"
        f"files:\n"
        f"  {train_path}\n"
        f"  {val_path}\n"
        f"  {manifest_path}\n"
        f"\nSHA-256:\n"
        f"  seed:  {manifest['sha256']['seed']}\n"
        f"  train: {manifest['sha256']['train']}\n"
        f"  val:   {manifest['sha256']['validation']}\n"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
