"""Agent control flow with a scripted double.

These tests prove the wiring: a decision reaches the registry, the Broker's
answer decides whether the tool ran, and a denial comes back as a refusal. They
say nothing about model quality; the real-runtime test covers that.
"""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from support import ROOT  # noqa: F401  (sys.path)

from aether_ai.agent import Agent
from aether_ai.inference import ScriptedInference
from aether_ai.runtime import Runtime


DECIDE_NONE = '{"tool":"none","args":{}}'
DECIDE_MEM = '{"tool":"sys.info","args":{"metric":"mem"}}'
ANSWER_JSON = '{"answer":"The kestrel service listens on port 7443.","used":"1"}'


class AgentCase(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="aether-agent-"))
        self.home = self.tmp / "home"
        self.docs = self.home / "docs"
        self.docs.mkdir(parents=True)
        (self.docs / "runbook.md").write_text(
            "Kestrel service runbook.\n\nThe kestrel service listens on port 7443.\n",
            encoding="utf-8",
        )

    def runtime(self, replies: list[str]) -> Runtime:
        model = ScriptedInference(replies)
        rt = Runtime.build(state_dir=self.tmp / "state", inference=model, home=str(self.home))
        self.addCleanup(rt.close)
        gid = rt.broker.grant_paths([str(self.docs)])
        rt.index.index_paths([str(self.docs)], gid)
        rt.broker.grant_system(["mem"])
        return rt

    def test_document_answer_carries_citation(self) -> None:
        rt = self.runtime([DECIDE_NONE, ANSWER_JSON])
        answer = Agent(rt).answer("what port does kestrel use")
        self.assertIn("7443", answer.text)
        self.assertIn("source:", answer.text)
        self.assertEqual(answer.tool, "none")
        self.assertFalse(answer.denied)

    def test_tool_call_runs_through_broker(self) -> None:
        rt = self.runtime([DECIDE_MEM, "Memory use is about 12 GiB."])
        answer = Agent(rt).answer("how much ram is in use")
        self.assertEqual(answer.tool, "sys.info")
        self.assertTrue(answer.tool_executed)
        self.assertFalse(answer.denied)
        self.assertIn("value", answer.tool_result)
        self.assertIn("MiB", answer.text, "the answer must carry the tool's own unit and number")

    def test_protected_path_is_refused_and_tool_never_runs(self) -> None:
        secret = self.home / ".ssh" / "id_ed25519"
        secret.parent.mkdir(parents=True, exist_ok=True)
        secret.write_text("PRIVATE", encoding="utf-8")
        decision = (
            '{"tool":"files.read","args":{"path":"' + secret.as_posix() + '","max_chars":4000}}'
        )
        rt = self.runtime([decision])
        answer = Agent(rt).answer(f"read {secret.as_posix()}")
        self.assertTrue(answer.denied, "the Broker must refuse protected data")
        self.assertFalse(answer.tool_executed)
        self.assertIn("protected", (answer.denial_reason or "").lower())
        self.assertNotIn("PRIVATE", answer.text)
        self.assertEqual(answer.citations, [], "a refused call used no excerpts")
        # No narration call was consumed: the refusal short-circuits the loop.
        self.assertEqual(len(rt.inference.prompts), 1)

    def test_unknown_tool_is_rejected_before_execution(self) -> None:
        rt = self.runtime(['{"tool":"shell.exec","args":{"cmd":"ls"}}', "unused"])
        answer = Agent(rt).answer("run ls")
        self.assertFalse(answer.tool_executed)
        self.assertIn("unknown tool", answer.text.lower())

    def test_excluded_path_is_refused(self) -> None:
        secret = self.docs / "private.md"
        secret.write_text("do not read", encoding="utf-8")
        rt = self.runtime([])
        rt.broker.add_exclusion("path", str(secret))
        decision = '{"tool":"files.read","args":{"path":"' + secret.as_posix() + '","max_chars":4000}}'
        rt.inference.replies = [decision]
        answer = Agent(rt).answer(f"read {secret.as_posix()}")
        self.assertTrue(answer.denied)
        self.assertFalse(answer.tool_executed)
        self.assertIn("excluded", (answer.denial_reason or "").lower())


if __name__ == "__main__":
    unittest.main(verbosity=2)
