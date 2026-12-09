"""Model manager: manifest, integrity, and load-on-demand lifecycle.

The runtime is llama.cpp (MIT) over GGUF files, chosen in ADR-0011. This module
never downloads anything: models are staged at build time, hashed, and verified
before load. A mismatch is a hard refusal, because a tampered model is a
tampered policy surface.
"""

from __future__ import annotations

import hashlib
import time
import tomllib
from dataclasses import dataclass
from pathlib import Path

DEFAULT_IDLE_UNLOAD_S = 300.0


class ModelError(Exception):
    pass


class ModelIntegrityError(ModelError):
    pass


@dataclass
class ModelSpec:
    name: str
    file: str
    sha256: str
    ram_mb: int
    context: int
    license: str


@dataclass
class LoadedModel:
    spec: ModelSpec
    loaded_at: float
    last_used: float


def sha256_of(path: Path, chunk: int = 1 << 20) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        while block := fh.read(chunk):
            digest.update(block)
    return digest.hexdigest()


class ModelManager:
    def __init__(self, root: str | Path, manifest_path: str | Path, clock=time.time) -> None:
        self.root = Path(root)
        self.manifest_path = Path(manifest_path)
        self.clock = clock
        self._loaded: LoadedModel | None = None
        self._specs = self._load_manifest()

    def _load_manifest(self) -> dict[str, ModelSpec]:
        if not self.manifest_path.exists():
            return {}
        with self.manifest_path.open("rb") as fh:
            doc = tomllib.load(fh)
        specs: dict[str, ModelSpec] = {}
        for key, entry in doc.get("models", {}).items():
            specs[key] = ModelSpec(
                name=entry.get("name", key),
                file=entry["file"],
                sha256=entry.get("sha256", ""),
                ram_mb=int(entry.get("ram_mb", 0)),
                context=int(entry.get("context", 4096)),
                license=entry.get("license", "unknown"),
            )
        return specs

    # -- integrity --------------------------------------------------------
    def verify(self, key: str) -> ModelSpec:
        spec = self._specs.get(key)
        if spec is None:
            raise ModelError(f"no model named {key!r} in the manifest")
        path = self.root / spec.file
        if not path.is_file():
            raise ModelIntegrityError(f"model file missing: {spec.file}")
        if not spec.sha256:
            raise ModelIntegrityError("manifest has no sha256 for this model; refusing to load")
        actual = sha256_of(path)
        if actual.lower() != spec.sha256.lower():
            raise ModelIntegrityError(
                f"sha256 mismatch for {spec.file}: expected {spec.sha256[:12]}..., got {actual[:12]}..."
            )
        return spec

    # -- lifecycle --------------------------------------------------------
    def load(self, key: str) -> LoadedModel:
        spec = self.verify(key)
        now = self.clock()
        self._loaded = LoadedModel(spec=spec, loaded_at=now, last_used=now)
        return self._loaded

    def touch(self) -> None:
        if self._loaded:
            self._loaded.last_used = self.clock()

    def unload(self) -> bool:
        was = self._loaded is not None
        self._loaded = None
        return was

    def maybe_unload(self, idle_s: float = DEFAULT_IDLE_UNLOAD_S) -> bool:
        if self._loaded is None:
            return False
        if self.clock() - self._loaded.last_used >= idle_s:
            self._loaded = None
            return True
        return False

    def status(self) -> dict[str, object]:
        if self._loaded is None:
            return {"loaded": False, "ram_mb": 0, "model": None}
        return {
            "loaded": True,
            "model": self._loaded.spec.name,
            "ram_mb": self._loaded.spec.ram_mb,
            "license": self._loaded.spec.license,
            "idle_s": round(self.clock() - self._loaded.last_used, 1),
        }

    def available(self) -> list[str]:
        return sorted(self._specs)
