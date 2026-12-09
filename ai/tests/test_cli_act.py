"""CLI smoke test for `aether act`.

The agent loop was reachable only from the evidence script. These tests drive
`main()` with a scripted model to pin the shipped command: one decision, one
Broker-checked tool call, a grounded answer, and a refusal that exits 3.
"""

from __future__ import annotations

import io
import sqlite3
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

from aether_ai.cli import build_parser, main
from aether_ai.inference import ScriptedInference
from aether_ai.runtime import Runtime

DECIDE_NONE = '{"tool":"none","args":{}}'
DECIDE_MEM = '{"tool":"sys.info","args":{"metric":"mem"}}'
ANSWER_JSON = '{"answer":"The kestrel service listens on port 7443.","used":"1"}'


def close_quietly(rt: Runtime) -> None:
    """main() already closes the runtime; a second close must not fail the test."""
    try:
        rt.close()
    except Exception:
        pass


class ActCommandTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.docs = self.root / "docs"
        self.docs.mkdir()
        (self.docs / "runbook.md").write_text(
            "Kestrel service runbook.\n\nThe kestrel service listens on port 7443.\n",
            encoding="utf-8",
        )

    def run_act(self, replies: list[str], request: str) -> tuple[int, str, Runtime]:
        model = ScriptedInference(replies)
        rt = Runtime.build(
            state_dir=self.root / "state", inference=model, home=str(self.root)
        )
        self.addCleanup(close_quietly, rt)
        gid = rt.broker.grant_paths([str(self.docs)])
        rt.index.index_paths([str(self.docs)], gid)
        rt.broker.grant_system(["mem"])
        out = io.StringIO()
        with mock.patch("aether_ai.cli.Runtime.build", return_value=rt), \
                mock.patch(
                    "builtins.input",
                    side_effect=AssertionError("act must not read stdin"),
                ), redirect_stdout(out):
            code = main(["--state-dir", str(self.root / "state"), "act", request])
        return code, out.getvalue(), rt

    def test_document_answer_is_grounded_and_cites_its_source(self) -> None:
        code, out, _ = self.run_act(
            [DECIDE_NONE, ANSWER_JSON], "what port does the kestrel service use"
        )

        self.assertEqual(code, 0)
        self.assertIn("7443", out)
        self.assertIn("source:", out)
        self.assertIn("tool: none (not run)", out)
        # `act` is not chat: it must not write chat rows.
        connection = sqlite3.connect(self.root / "state" / "state.db")
        try:
            count = connection.execute("SELECT COUNT(*) FROM messages").fetchone()[0]
        finally:
            connection.close()
        self.assertEqual(count, 0)

    def test_tool_call_runs_through_the_registry(self) -> None:
        code, out, _ = self.run_act(
            [DECIDE_MEM, "Memory in use is 12 MiB."], "how much memory is in use"
        )

        self.assertEqual(code, 0)
        self.assertIn("tool: sys.info (ran)", out)
        self.assertIn("MiB", out)

    def test_protected_path_is_refused_and_exits_denied(self) -> None:
        secret = self.root / ".ssh" / "id_ed25519"
        secret.parent.mkdir(parents=True, exist_ok=True)
        secret.write_text("PRIVATE", encoding="utf-8")
        decision = (
            '{"tool":"files.read","args":{"path":"'
            + secret.as_posix()
            + '","max_chars":4000}}'
        )

        code, out, _ = self.run_act([decision], f"read {secret.as_posix()}")

        self.assertEqual(code, 3)
        self.assertIn("tool: files.read (denied)", out)
        self.assertNotIn("PRIVATE", out)
        self.assertNotIn("sources:", out, "a refused read used no excerpt, so it cites none")

    def test_parser_requires_a_request(self) -> None:
        self.assertEqual(build_parser().parse_args(["act", "hi"]).request, "hi")
        with self.assertRaises(SystemExit):
            with redirect_stdout(io.StringIO()):
                build_parser().parse_args(["act"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
