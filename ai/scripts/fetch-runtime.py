#!/usr/bin/env python3
"""Fetch the pinned local runtime: llama.cpp binary + GGUF model.

Everything is pinned: release tag, asset name, model repo, file name, byte size
and sha256. The model hash is checked against the value published by the model
repository before the file is moved into place, so a corrupted or substituted
download never becomes loadable.

Layout:
    ai/.runtime/llama/      llama-server.exe, llama-cli.exe, dlls
    ai/.runtime/models/     qwen2.5-1.5b-instruct-q4_k_m.gguf
    ai/.runtime/manifest.json   what was fetched, from where, with which hash

Usage:
    python ai/scripts/fetch-runtime.py            # download what is missing
    python ai/scripts/fetch-runtime.py --verify   # verify only, no network
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import sys
import time
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUNTIME = ROOT / ".runtime"
LLAMA_DIR = RUNTIME / "llama"
MODEL_DIR = RUNTIME / "models"
MANIFEST = RUNTIME / "manifest.json"

# --- pinned artefacts -------------------------------------------------------
LLAMA_TAG = "b13004"
LLAMA_REPO = "ggml-org/llama.cpp"
# Preference order; the first asset present in the release wins.
LLAMA_ASSET_PREFERENCE = (
    f"llama-{LLAMA_TAG}-bin-win-avx2-x64.zip",
    f"llama-{LLAMA_TAG}-bin-win-cpu-x64.zip",
)

MODEL_REPO = "Qwen/Qwen2.5-1.5B-Instruct-GGUF"
MODEL_FILE = "qwen2.5-1.5b-instruct-q4_k_m.gguf"
MODEL_URL = f"https://huggingface.co/{MODEL_REPO}/resolve/main/{MODEL_FILE}"
MODEL_SHA256 = "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e"
MODEL_BYTES = 1_117_320_736
MODEL_LICENSE = "Apache-2.0"

UA = {"User-Agent": "aetheros-fetch/1.0"}


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        while block := fh.read(1 << 20):
            digest.update(block)
    return digest.hexdigest()


def release_assets() -> dict[str, str]:
    url = f"https://api.github.com/repos/{LLAMA_REPO}/releases/tags/{LLAMA_TAG}"
    req = urllib.request.Request(url, headers=UA)
    with urllib.request.urlopen(req, timeout=60) as resp:
        data = json.load(resp)
    return {a["name"]: a["browser_download_url"] for a in data["assets"]}


def _download_once(url: str, part: Path, expected_bytes: int | None) -> None:
    have = part.stat().st_size if part.exists() else 0
    if expected_bytes is not None and have > expected_bytes:
        have = 0
        part.unlink()
    headers = dict(UA)
    if have:
        headers["Range"] = f"bytes={have}-"
        print(f"  resuming at {have / 2**20:.0f} MB")
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=120) as resp:
        status = getattr(resp, "status", 200)
        if have and status != 206:
            # Server ignored the range; start over rather than append a duplicate.
            have = 0
            part.unlink(missing_ok=True)
        mode = "ab" if have else "wb"
        total = expected_bytes or 0
        seen = have
        with part.open(mode) as fh:
            while True:
                block = resp.read(1 << 20)
                if not block:
                    break
                fh.write(block)
                seen += len(block)
                if total and seen % (64 << 20) < (1 << 20):
                    print(f"  {seen / 2**20:7.0f} / {total / 2**20:.0f} MB", flush=True)


def download(url: str, dest: Path, expected_bytes: int | None = None, attempts: int = 12) -> None:
    """Download, resuming across dropped connections until the size is right.

    A short read is not completion: Hugging Face gave a truncated body once and
    the truncated file hashed differently, so this loops until the byte count
    matches rather than renaming whatever arrived.
    """
    dest.parent.mkdir(parents=True, exist_ok=True)
    part = dest.with_suffix(dest.suffix + ".part")
    for attempt in range(1, attempts + 1):
        have = part.stat().st_size if part.exists() else 0
        if expected_bytes is not None and have == expected_bytes:
            break
        try:
            _download_once(url, part, expected_bytes)
        except (urllib.error.URLError, OSError) as exc:
            print(f"  attempt {attempt} interrupted: {exc}", flush=True)
            time.sleep(min(2 * attempt, 10))
            continue
        now = part.stat().st_size if part.exists() else 0
        if expected_bytes is None or now >= expected_bytes:
            break
        print(f"  short read: {now / 2**20:.0f} MB of {expected_bytes / 2**20:.0f} MB", flush=True)
        time.sleep(1)
    else:
        raise SystemExit("download did not reach the expected size")
    size = part.stat().st_size
    if expected_bytes is not None and size != expected_bytes:
        raise SystemExit(f"incomplete download: {size} of {expected_bytes} bytes")
    part.replace(dest)


def verify_model() -> bool:
    path = MODEL_DIR / MODEL_FILE
    if not path.exists():
        print(f"MISSING model: {path}")
        return False
    actual = sha256_file(path)
    size = path.stat().st_size
    ok = actual.lower() == MODEL_SHA256.lower() and size == MODEL_BYTES
    print(f"model sha256: {actual}")
    print(f"expected:     {MODEL_SHA256}")
    print(f"size:         {size} bytes (expected {MODEL_BYTES})")
    print("model verify:", "PASS" if ok else "FAIL")
    return ok


def ensure_llama() -> bool:
    server = LLAMA_DIR / "llama-server.exe"
    if server.exists():
        print(f"llama.cpp present: {server}")
        return True
    assets = release_assets()
    name = next((n for n in LLAMA_ASSET_PREFERENCE if n in assets), None)
    if name is None:
        print("no suitable Windows asset in release; available:")
        for n in sorted(assets):
            if "win" in n:
                print("  ", n)
        return False
    zip_path = RUNTIME / name
    print(f"downloading {name} ...")
    download(assets[name], zip_path)
    print(f"downloaded {zip_path.stat().st_size / 2**20:.1f} MB")
    LLAMA_DIR.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(zip_path) as zf:
        zf.extractall(LLAMA_DIR)
    # Some releases nest everything in a subdirectory.
    if not server.exists():
        for candidate in LLAMA_DIR.rglob("llama-server.exe"):
            for item in candidate.parent.iterdir():
                shutil.move(str(item), str(LLAMA_DIR / item.name))
            break
    print("llama-server:", "present" if server.exists() else "MISSING")
    return server.exists()


def write_manifest(llama_zip: str) -> None:
    data = {
        "llama": {
            "repo": LLAMA_REPO,
            "tag": LLAMA_TAG,
            "asset": llama_zip,
            "license": "MIT",
            "source": f"https://github.com/{LLAMA_REPO}/releases/tag/{LLAMA_TAG}",
        },
        "model": {
            "repo": MODEL_REPO,
            "file": MODEL_FILE,
            "url": MODEL_URL,
            "sha256": MODEL_SHA256,
            "bytes": MODEL_BYTES,
            "license": MODEL_LICENSE,
            "quantisation": "Q4_K_M",
            "params": "1.5B",
        },
        "platform": sys.platform,
    }
    MANIFEST.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
    print(f"manifest: {MANIFEST}")


def main() -> int:
    verify_only = "--verify" in sys.argv
    RUNTIME.mkdir(parents=True, exist_ok=True)

    if not verify_only:
        if not ensure_llama():
            print("BLOCKED: no llama.cpp Windows binary obtained")
            return 2
        model_path = MODEL_DIR / MODEL_FILE
        if not model_path.exists():
            print(f"downloading {MODEL_FILE} ({MODEL_BYTES / 2**30:.2f} GiB) ...")
            download(MODEL_URL, model_path, MODEL_BYTES)
        ok = verify_model()
        if ok:
            llama_asset = next(
                (n for n in LLAMA_ASSET_PREFERENCE if (RUNTIME / n).exists()), f"{LLAMA_TAG}"
            )
            write_manifest(llama_asset)
        return 0 if ok else 1

    ok = verify_model()
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
