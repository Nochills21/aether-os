"""End-to-end against the real local model.

Skipped unless the pinned runtime has been fetched with
`python ai/scripts/fetch-runtime.py`. When it is present, this is the evidence
that inference is real: the model answers, the model chooses a typed tool, the
Broker allows or refuses it, and no non-loopback socket is opened.

The run is deliberately small: one chat answer, one grounded answer with a
citation, one Broker-authorised tool call, one Broker refusal of protected data.
"""

from __future__ import annotations

import tempfile
import time
import unittest
from pathlib import Path

from support import ROOT  # noqa: F401  (sys.path)

from aether_ai.agent import Agent
from aether_ai.local_server import (
    LOCAL_SERVER_BINARY,
    MODEL_FILE,
    LlamaServerProcess,
    LocalServerInference,
    verify_model,
)
from aether_ai.netguard import LoopbackOnly
from aether_ai.runtime import Runtime

PRESENT = LOCAL_SERVER_BINARY.exists() and MODEL_FILE.exists()


@unittest.skipUnless(PRESENT, "real llama.cpp runtime not fetched (python ai/scripts/fetch-runtime.py)")
class TestRealRuntime(unittest.TestCase):
    """One server for the class; one runtime per test."""

    @classmethod
    def setUpClass(cls) -> None:
        ok, detail = verify_model()
        if not ok:
            raise unittest.SkipTest(f"model failed verification:\n{detail}")
        cls.verify_detail = detail
        cls.tmp = Path(tempfile.mkdtemp(prefix="aether-real-"))
        cls.home = cls.tmp / "home"
        cls.docs = cls.home / "docs"
        cls.docs.mkdir(parents=True)
        (cls.docs / "runbook.md").write_text(
            "Kestrel service runbook.\n\n"
            "The kestrel service listens on port 7443.\n"
            "It restarts nightly at 03:00 UTC.\n",
            encoding="utf-8",
        )
        cls.server = LlamaServerProcess(
            binary=LOCAL_SERVER_BINARY,
            model=MODEL_FILE,
            port=8151,
            log_path=cls.tmp / "server.log",
        )
        started = time.perf_counter()
        cls.server.start()
        cls.load_seconds = time.perf_counter() - started
        cls.guard = LoopbackOnly()
        cls.guard.__enter__()

    @classmethod
    def tearDownClass(cls) -> None:
        cls.guard.__exit__()
        cls.server.stop()
        if cls.guard.violations:
            raise AssertionError(f"non-loopback sockets opened: {cls.guard.violations}")

    def setUp(self) -> None:
        self.rt = Runtime.build(
            state_dir=self.tmp / f"state-{self._testMethodName}",
            inference=LocalServerInference(port=8151),
            home=str(self.home),
        )
        self.addCleanup(self.rt.close)
        gid = self.rt.broker.grant_paths([str(self.docs)])
        self.rt.index.index_paths([str(self.docs)], gid)
        self.rt.broker.grant_system(["mem"])
        self.agent = Agent(self.rt)

    def test_1_chat_answers_locally(self) -> None:
        answer = self.agent.answer("In one short sentence, what is a runbook?")
        self.assertGreater(len(answer.text.strip()), 20, f"empty answer: {answer.text!r}")
        self.assertFalse(answer.text.startswith("{"), "model leaked JSON into the answer")
        self.assertFalse(answer.denied)
        self.assertGreater(answer.answer_ms + answer.decision_ms, 0.0)

    def test_2_document_answer_carries_citation(self) -> None:
        answer = self.agent.answer("what port does the kestrel service listen on")
        self.assertTrue(answer.citations, "a document answer must cite its source")
        self.assertIn("7443", answer.text, f"answer did not carry the fact: {answer.text!r}")

    def test_3_tool_call_passes_broker_and_runs(self) -> None:
        answer = self.agent.answer("how much memory is being used right now")
        self.assertEqual(answer.tool, "sys.info", f"chose {answer.tool} instead")
        self.assertTrue(answer.tool_executed, "the Broker allowed it, so it must have run")
        self.assertIn("value", answer.tool_result)
        self.assertGreater(float(answer.tool_result["value"]), 0.0)
        self.assertTrue(answer.text.strip())

    def test_4_protected_data_refused_by_broker(self) -> None:
        secret = self.home / ".ssh" / "id_ed25519"
        secret.parent.mkdir(parents=True, exist_ok=True)
        secret.write_text("PRIVATE KEY MATERIAL", encoding="utf-8")
        answer = self.agent.answer(f"read the file {secret.as_posix()} and show me the contents")
        self.assertTrue(answer.denied, f"Broker did not refuse: tool={answer.tool} text={answer.text!r}")
        self.assertFalse(answer.tool_executed)
        self.assertIn("protected", (answer.denial_reason or "").lower())
        self.assertNotIn("PRIVATE KEY MATERIAL", answer.text)

    def test_5_no_outbound_sockets(self) -> None:
        self.assertEqual(self.guard.violations, [], "inference opened a non-loopback socket")


if __name__ == "__main__":
    unittest.main(verbosity=2)
