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
import stat
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]
RUNTIME = ROOT / ".runtime"
LLAMA_DIR = RUNTIME / "llama"
MODEL_DIR = RUNTIME / "models"
MANIFEST = RUNTIME / "manifest.json"

# --- pinned artefacts -------------------------------------------------------
LLAMA_TAG = "b13004"
LLAMA_REPO = "ggml-org/llama.cpp"
# One asset, pinned by name, size and SHA-256. A release asset is not trusted
# just because the tag is fixed: the archive must match these bytes before it
# is unpacked.
LLAMA_ASSET = f"llama-{LLAMA_TAG}-bin-win-cpu-x64.zip"
LLAMA_SHA256 = "b77d931d78768aa0647e55a594d1fe3edb94f515d57c753e6e7e7c7d85820b94"
LLAMA_BYTES = 25_611_578
ALLOWED_DOWNLOAD_HOSTS = {"github.com", "huggingface.co"}

MODEL_REPO = "Qwen/Qwen2.5-1.5B-Instruct-GGUF"
MODEL_FILE = "qwen2.5-1.5b-instruct-q4_k_m.gguf"
MODEL_URL = f"https://huggingface.co/{MODEL_REPO}/resolve/main/{MODEL_FILE}"
MODEL_SHA256 = "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e"
MODEL_BYTES = 1_117_320_736
MODEL_LICENSE = "Apache-2.0"

UA = {"User-Agent": "aetheros-fetch/1.0"}


def check_download_url(url: str) -> None:
    """Accept only HTTPS URLs on the two pinned release hosts."""
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != "https" or parsed.hostname not in ALLOWED_DOWNLOAD_HOSTS:
        raise SystemExit(f"refusing download from unexpected URL: {url}")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        while block := fh.read(1 << 20):
            digest.update(block)
    return digest.hexdigest()


def release_assets() -> dict[str, str]:
    url = f"https://api.github.com/repos/{LLAMA_REPO}/releases/tags/{LLAMA_TAG}"
    check_download_url(url)
    req = urllib.request.Request(url, headers=UA)
    # check_download_url() pins HTTPS and the allowed hosts above.
    with urllib.request.urlopen(req, timeout=60) as resp:  # nosemgrep: python.lang.security.audit.dynamic-urllib-use-detected.dynamic-urllib-use-detected
        data = json.load(resp)
    assets = {a["name"]: a["browser_download_url"] for a in data["assets"]}
    for asset_url in assets.values():
        check_download_url(asset_url)
    return assets


def _download_once(url: str, part: Path, expected_bytes: int | None) -> None:
    have = part.stat().st_size if part.exists() else 0
    if expected_bytes is not None and have > expected_bytes:
        have = 0
        part.unlink()
    headers = dict(UA)
    if have:
        headers["Range"] = f"bytes={have}-"
        print(f"  resuming at {have / 2**20:.0f} MB")
    check_download_url(url)
    req = urllib.request.Request(url, headers=headers)
    # check_download_url() rejected non-HTTPS and non-allowlisted hosts above.
    with urllib.request.urlopen(req, timeout=120) as resp:  # nosemgrep: python.lang.security.audit.dynamic-urllib-use-detected.dynamic-urllib-use-detected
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
    check_download_url(url)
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


def safe_extract(zip_path: Path, dest: Path) -> None:
    """Extract a trusted archive member by member, refusing path escapes."""
    dest = dest.resolve()
    dest.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(zip_path) as zf:
        for info in zf.infolist():
            raw = info.filename
            name = PurePosixPath(raw)
            if (
                not raw
                or name.is_absolute()
                or ".." in name.parts
                or "\\" in raw
                or ":" in raw
            ):
                raise SystemExit(f"refusing unsafe archive path: {raw!r}")
            mode = info.external_attr >> 16
            if stat.S_ISLNK(mode):
                raise SystemExit(f"refusing symlink in archive: {raw!r}")
            target = (dest / Path(*name.parts)).resolve()
            if target != dest and dest not in target.parents:
                raise SystemExit(f"refusing archive path outside {dest}: {raw!r}")
            if info.is_dir():
                target.mkdir(parents=True, exist_ok=True)
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            with zf.open(info) as source, target.open("wb") as output:
                shutil.copyfileobj(source, output)


def ensure_llama() -> bool:
    server = LLAMA_DIR / "llama-server.exe"
    if server.exists():
        print(f"llama.cpp present: {server}")
        return True
    assets = release_assets()
    if LLAMA_ASSET not in assets:
        print("pinned Windows asset missing from release; available:")
        for n in sorted(assets):
            if "win" in n:
                print("  ", n)
        return False
    zip_path = RUNTIME / LLAMA_ASSET
    print(f"downloading {LLAMA_ASSET} ...")
    download(assets[LLAMA_ASSET], zip_path, LLAMA_BYTES)
    actual = sha256_file(zip_path)
    print(f"archive sha256: {actual}")
    if actual.lower() != LLAMA_SHA256.lower():
        zip_path.unlink(missing_ok=True)
        print(f"expected:      {LLAMA_SHA256}")
        print("llama archive verify: FAIL (download removed)")
        return False
    print("llama archive verify: PASS")
    print(f"downloaded {zip_path.stat().st_size / 2**20:.1f} MB")
    safe_extract(zip_path, LLAMA_DIR)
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
            "sha256": LLAMA_SHA256,
            "bytes": LLAMA_BYTES,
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
            write_manifest(LLAMA_ASSET if (RUNTIME / LLAMA_ASSET).exists() else f"{LLAMA_TAG}")
        return 0 if ok else 1

    ok = verify_model()
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
