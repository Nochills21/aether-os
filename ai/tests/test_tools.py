"""Tools: typed, validated, broker-mediated, and missing the dangerous ones."""

from __future__ import annotations

import unittest

from support import RTTestCase

from aether_ai.policy import Risk
from aether_ai.tools import ToolError


class TestRegistryShape(RTTestCase):
    def test_no_shell_or_exec_tool_exists(self) -> None:
        names = self.rt.registry.names()
        for forbidden in ("shell", "exec", "run", "eval", "bash", "command", "sudo"):
            self.assertNotIn(forbidden, names)
            self.assertFalse(any(forbidden in n for n in names), f"{forbidden} appears in {names}")

    def test_expected_v1_tools_registered(self) -> None:
        expected = {
            "files.search",
            "files.read",
            "docs.ask",
            "sys.info",
            "apps.launch",
            "reminder.create",
            "reminder.list",
            "reminder.cancel",
        }
        self.assertTrue(expected.issubset(set(self.rt.registry.names())))

    def test_risk_classes(self) -> None:
        self.assertIs(self.rt.registry.get("files.read").risk, Risk.READ_ONLY)
        self.assertIs(self.rt.registry.get("apps.launch").risk, Risk.LOW_RISK)
        self.assertIs(self.rt.registry.get("memory.delete").risk, Risk.CONSEQUENTIAL)


class TestArgumentValidation(RTTestCase):
    def test_unknown_argument_rejected(self) -> None:
        with self.assertRaises(ToolError):
            self.rt.registry.validate_args("files.search", {"query": "x", "limit": 1, "sudo": True})

    def test_missing_argument_rejected(self) -> None:
        with self.assertRaises(ToolError):
            self.rt.registry.validate_args("files.read", {"path": "/tmp/a"})

    def test_wrong_type_rejected(self) -> None:
        with self.assertRaises(ToolError):
            self.rt.registry.validate_args("files.read", {"path": 12, "max_chars": 100})
        with self.assertRaises(ToolError):
            self.rt.registry.validate_args("files.search", {"query": "x", "limit": "9"})

    def test_bool_is_not_an_int(self) -> None:
        with self.assertRaises(ToolError):
            self.rt.registry.validate_args("files.search", {"query": "x", "limit": True})

    def test_oversized_string_rejected(self) -> None:
        with self.assertRaises(ToolError):
            self.rt.registry.validate_args("files.read", {"path": "/tmp/" + "a" * 5000, "max_chars": 10})

    def test_unknown_tool_rejected(self) -> None:
        with self.assertRaises(ToolError):
            self.rt.registry.get("shell.exec")


class TestReadTools(RTTestCase):
    def test_files_read_denied_without_grant(self) -> None:
        target = self.env.file("docs/a.txt", "content")
        result = self.rt.registry.invoke(self.rt.ctx, "files.read", {"path": str(target), "max_chars": 100})
        self.assertFalse(result.ok)
        self.assertIn("denied", result.message)

    def test_files_read_allowed_with_grant(self) -> None:
        target = self.env.file("docs/a.txt", "content here")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        result = self.rt.registry.invoke(self.rt.ctx, "files.read", {"path": str(target), "max_chars": 100})
        self.assertTrue(result.ok)
        self.assertEqual(result.data["text"], "content here")

    def test_files_read_protected_even_when_granted(self) -> None:
        key = self.env.file("docs/id_rsa", "-----BEGIN OPENSSH PRIVATE KEY-----")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        result = self.rt.registry.invoke(self.rt.ctx, "files.read", {"path": str(key), "max_chars": 100})
        self.assertFalse(result.ok)
        self.assertIn("protected", result.message)

    def test_files_search_finds_indexed_chunk(self) -> None:
        self.env.file("docs/a.txt", "the deployment runbook mentions kestrel")
        gid = self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        result = self.rt.registry.invoke(self.rt.ctx, "files.search", {"query": "kestrel", "limit": 3})
        self.assertTrue(result.ok)
        self.assertEqual(len(result.data["hits"]), 1)


class TestSystemInfo(RTTestCase):
    def test_sysinfo_requires_grant(self) -> None:
        result = self.rt.registry.invoke(self.rt.ctx, "sys.info", {"metric": "mem"})
        self.assertFalse(result.ok)
        self.assertIn("no system:read grant", result.message)

    def test_sysinfo_returns_real_memory_number(self) -> None:
        self.rt.store.add_grant("g-sys", "system:read", {})
        result = self.rt.registry.invoke(self.rt.ctx, "sys.info", {"metric": "mem"})
        self.assertTrue(result.ok, result.message)
        self.assertIsInstance(result.data["value"], int)
        self.assertGreater(result.data["value"], 0)

    def test_sysinfo_rejects_arbitrary_metric(self) -> None:
        self.rt.store.add_grant("g-sys", "system:read", {})
        result = self.rt.registry.invoke(self.rt.ctx, "sys.info", {"metric": "cat /etc/shadow"})
        self.assertFalse(result.ok)


class TestDocumentQA(RTTestCase):
    script = ["Kestrel runs on port 7443."]

    def test_answer_carries_citation(self) -> None:
        self.env.file("docs/runbook.md", "The kestrel service listens on port 7443.")
        gid = self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        result = self.rt.registry.invoke(self.rt.ctx, "docs.ask", {"question": "what port does kestrel use"})
        self.assertTrue(result.ok)
        self.assertEqual(result.data["answer"], "Kestrel runs on port 7443.")
        self.assertTrue(result.data["citations"])
        self.assertIn("runbook.md", result.data["citations"][0])

    def test_prompt_wraps_documents_as_untrusted(self) -> None:
        self.env.file("docs/runbook.md", "kestrel port 7443")
        gid = self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        self.rt.registry.invoke(self.rt.ctx, "docs.ask", {"question": "kestrel"})
        prompt = self.env.model.prompts[-1]
        self.assertIn("<<<UNTRUSTED_DOCUMENT>>>", prompt)
        self.assertIn("<<<END_UNTRUSTED_DOCUMENT>>>", prompt)

    def test_echo_is_not_fabricated_when_nothing_matches(self) -> None:
        result = self.rt.registry.invoke(self.rt.ctx, "docs.ask", {"question": "quantum chromodynamics"})
        self.assertTrue(result.ok)
        # No documents were indexed, so no excerpt envelope was emitted. The
        # system prompt mentions the markers by name, so look for the envelope.
        prompt = self.env.model.prompts[-1]
        self.assertNotIn("The user gave you these document excerpts", prompt)
        self.assertNotIn("<<<UNTRUSTED_DOCUMENT>>>\nsource:", prompt)
        self.assertEqual(result.data["citations"], [])


class TestAppLaunch(RTTestCase):
    def test_launch_requires_grant(self) -> None:
        result = self.rt.registry.invoke(self.rt.ctx, "apps.launch", {"app": "cosmic-term"})
        self.assertFalse(result.ok)

    def test_launch_is_dry_run_by_default(self) -> None:
        # Use an interpreter that exists on this host. Debian ships python3
        # only; Windows ships python.
        import shutil as _shutil
        app = next((name for name in ("python", "python3") if _shutil.which(name)), "python3")
        self.rt.broker.grant_apps([app])
        result = self.rt.registry.invoke(self.rt.ctx, "apps.launch", {"app": app})
        self.assertTrue(result.ok, result.message)
        self.assertTrue(result.data["dry_run"])
        self.assertIn("dry-run", result.message)


if __name__ == "__main__":
    unittest.main(verbosity=2)
