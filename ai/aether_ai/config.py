"""Paths and defaults. Everything lives under the user's own directories."""

from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path


def state_dir() -> Path:
    override = os.environ.get("AETHER_AI_STATE_DIR")
    if override:
        return Path(override)
    if os.name == "nt":
        base = os.environ.get("LOCALAPPDATA", os.path.expanduser("~"))
        return Path(base) / "aether-ai"
    base = os.environ.get("XDG_DATA_HOME", os.path.expanduser("~/.local/share"))
    return Path(base) / "aether-ai"


@dataclass
class Paths:
    state: Path
    models: Path
    manifest: Path

    @classmethod
    def default(cls) -> "Paths":
        root = state_dir()
        return cls(
            state=root / "state.db",
            models=Path(os.environ.get("AETHER_AI_MODELS", root / "models")),
            manifest=Path(os.environ.get("AETHER_AI_MANIFEST", root / "models" / "models.toml")),
        )

    def ensure(self) -> "Paths":
        self.state.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        self.models.mkdir(parents=True, exist_ok=True, mode=0o700)
        return self


DEFAULT_IDLE_UNLOAD_S = 300.0
MAX_TOOL_STRING = 4096
