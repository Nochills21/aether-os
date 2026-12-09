"""Test harness: a throwaway runtime per test, with a fake model."""

from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from aether_ai.inference import FakeInference  # noqa: E402
from aether_ai.runtime import Runtime  # noqa: E402


class Env:
    def __init__(self, script: list[str] | None = None) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="aether-ai-test-"))
        self.home = self.tmp / "home"
        self.home.mkdir(parents=True)
        self.state = self.tmp / "state"
        self.model = FakeInference(script=script or ["answer from the document"])
        self.rt = Runtime.build(state_dir=self.state, inference=self.model, home=str(self.home))

    def file(self, rel: str, content: str = "hello") -> Path:
        path = self.home / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        return path

    def outside(self, rel: str, content: str = "outside") -> Path:
        path = self.tmp / "outside" / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")
        return path

    def close(self) -> None:
        try:
            self.rt.close()
        finally:
            pass


class RTTestCase(unittest.TestCase):
    script: list[str] | None = None

    def setUp(self) -> None:
        self.env = Env(self.script)
        self.rt = self.env.rt

    def tearDown(self) -> None:
        self.env.close()


def can_symlink() -> bool:
    try:
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "t"
            target.write_text("x")
            link = Path(tmp) / "l"
            os.symlink(target, link)
            return True
    except (OSError, NotImplementedError, AttributeError):
        return False
