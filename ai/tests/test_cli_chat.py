"""Chat history: the CLI writes both turns to the local messages table.

This pins the behaviour the architecture doc claims. `aether chat --once` used
to invoke docs.ask, throw the result away and then enter the interactive loop;
these tests call main() the way a user does and would catch that regression by
failing on the input() call.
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


class ChatHistoryTest(unittest.TestCase):
    def _rows(self, state_dir: str) -> list[tuple[str, str]]:
        connection = sqlite3.connect(Path(state_dir) / "state.db")
        try:
            return [
                (row[0], row[1])
                for row in connection.execute(
                    "SELECT role, text FROM messages ORDER BY id"
                )
            ]
        finally:
            connection.close()

    def test_once_answers_without_prompting_and_persists_both_turns(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = io.StringIO()
            with mock.patch(
                "builtins.input",
                side_effect=AssertionError("--once must not read stdin"),
            ), redirect_stdout(out):
                code = main(
                    ["--state-dir", tmp, "chat", "--once", "what is a runbook"]
                )

            self.assertEqual(code, 0)
            self.assertTrue(out.getvalue().strip(), "no answer printed")
            self.assertNotIn("you>", out.getvalue())
            rows = self._rows(tmp)
            self.assertEqual([role for role, _ in rows], ["user", "assistant"])
            self.assertEqual(rows[0][1], "what is a runbook")
            self.assertTrue(rows[1][1], "assistant row is empty")

    def test_interactive_chat_persists_each_turn(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = io.StringIO()
            with mock.patch("builtins.input", side_effect=["hello", EOFError]), \
                    redirect_stdout(out):
                code = main(["--state-dir", tmp, "chat"])

            self.assertEqual(code, 0)
            # input() prints its own prompt, so the transcript starts at the reply.
            self.assertIn("aether>", out.getvalue())
            rows = self._rows(tmp)
            self.assertEqual([role for role, _ in rows], ["user", "assistant"])
            self.assertEqual(rows[0][1], "hello")

    def test_parser_keeps_once(self) -> None:
        args = build_parser().parse_args(["chat", "--once", "hi"])
        self.assertEqual(args.once, "hi")
        self.assertEqual(build_parser().parse_args(["chat"]).once, None)


if __name__ == "__main__":
    unittest.main(verbosity=2)
