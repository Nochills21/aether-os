"""Index, model manager and audit log."""

from __future__ import annotations

import hashlib
import unittest
import zipfile

from support import RTTestCase

from aether_ai.index import chunk_text, extract_text
from aether_ai.model import ModelIntegrityError, ModelManager, ModelError


class TestChunking(unittest.TestCase):
    def test_short_text_single_chunk(self) -> None:
        self.assertEqual(chunk_text("hello"), ["hello"])

    def test_long_text_splits_with_overlap(self) -> None:
        text = ("word " * 400).strip()
        chunks = chunk_text(text, size=200, overlap=40)
        self.assertGreater(len(chunks), 1)
        self.assertTrue(all(len(c) <= 200 for c in chunks))
        # Overlap means consecutive chunks share content.
        self.assertIn(chunks[1][:10], text)

    def test_empty_text_no_chunks(self) -> None:
        self.assertEqual(chunk_text("   \n\n "), [])


class TestExtraction(RTTestCase):
    def test_plain_text(self) -> None:
        p = self.env.file("docs/a.md", "# Title\n\nBody text.")
        self.assertIn("Body text", extract_text(p) or "")

    def test_docx(self) -> None:
        path = self.env.home / "docs" / "report.docx"
        path.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(path, "w") as zf:
            zf.writestr("word/document.xml", "<w:t>Quarterly numbers</w:t>")
        self.assertIn("Quarterly numbers", extract_text(path) or "")

    def test_unknown_binary_is_unsupported(self) -> None:
        path = self.env.home / "docs" / "blob.bin"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"\x00\x01\x02")
        self.assertIsNone(extract_text(path))

    def test_index_counts_unsupported(self) -> None:
        self.env.file("docs/a.txt", "apple banana")
        (self.env.home / "docs" / "blob.bin").write_bytes(b"\x00\x01")
        gid = self.rt.broker.grant_paths([str(self.env.home / "docs")])
        stats = self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        self.assertEqual(stats["files"], 1)
        self.assertEqual(stats["unsupported"], 1)

    def test_reindex_replaces_chunks_instead_of_duplicating(self) -> None:
        self.env.file("docs/a.txt", "apple banana")
        gid = self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        count = self.rt.store.query("SELECT COUNT(*) AS n FROM chunks")[0]["n"]
        self.assertEqual(count, 1)


class TestModelManager(RTTestCase):
    def _write_model(self, content: bytes = b"weights", *, hash_ok: bool = True) -> ModelManager:
        models = self.env.state / "models"
        models.mkdir(parents=True, exist_ok=True)
        (models / "m.gguf").write_bytes(content)
        digest = hashlib.sha256(content).hexdigest() if hash_ok else "0" * 64
        (models / "models.toml").write_text(
            f"""
[models.default]
name = "Test 1.5B"
file = "m.gguf"
sha256 = "{digest}"
ram_mb = 1250
context = 4096
license = "Apache-2.0"
""",
            encoding="utf-8",
        )
        return ModelManager(models, models / "models.toml")

    def test_verify_ok(self) -> None:
        mm = self._write_model()
        self.assertEqual(mm.verify("default").ram_mb, 1250)

    def test_hash_mismatch_refused(self) -> None:
        mm = self._write_model(hash_ok=False)
        with self.assertRaises(ModelIntegrityError):
            mm.verify("default")
        with self.assertRaises(ModelIntegrityError):
            mm.load("default")

    def test_missing_file_refused(self) -> None:
        mm = self._write_model()
        (self.env.state / "models" / "m.gguf").unlink()
        with self.assertRaises(ModelIntegrityError):
            mm.load("default")

    def test_missing_hash_refused(self) -> None:
        models = self.env.state / "models"
        models.mkdir(parents=True, exist_ok=True)
        (models / "m.gguf").write_bytes(b"x")
        (models / "models.toml").write_text(
            '[models.default]\nfile = "m.gguf"\nram_mb = 10\n', encoding="utf-8"
        )
        mm = ModelManager(models, models / "models.toml")
        with self.assertRaises(ModelIntegrityError):
            mm.verify("default")

    def test_unknown_model(self) -> None:
        mm = self._write_model()
        with self.assertRaises(ModelError):
            mm.verify("nope")

    def test_load_and_idle_unload(self) -> None:
        now = {"t": 0.0}
        models = self.env.state / "models"
        mm = self._write_model()
        mm.clock = lambda: now["t"]
        mm.load("default")
        self.assertTrue(mm.status()["loaded"])
        now["t"] = 100.0
        self.assertFalse(mm.maybe_unload(idle_s=300))
        now["t"] = 400.0
        self.assertTrue(mm.maybe_unload(idle_s=300))
        self.assertFalse(mm.status()["loaded"])


class TestAudit(RTTestCase):
    def test_redacts_secret_keys(self) -> None:
        self.rt.audit.record("test.event", password="hunter2", token="abc123", note="fine")
        row = self.rt.audit.tail(1)[0]
        self.assertEqual(row["password"], "[redacted]")
        self.assertEqual(row["token"], "[redacted]")
        self.assertEqual(row["note"], "fine")
        self.assertNotIn("hunter2", str(row))

    def test_redacts_secret_values(self) -> None:
        self.rt.audit.record("test.event", blob="sk-abcdefghijklmnopqrstuvwxyz012345")
        row = self.rt.audit.tail(1)[0]
        self.assertIn("redacted", row["blob"])

    def test_redacts_private_key_marker(self) -> None:
        self.rt.audit.record("test.event", data="-----BEGIN OPENSSH PRIVATE KEY-----")
        self.assertIn("redacted", self.rt.audit.tail(1)[0]["data"])

    def test_truncates_long_text_with_digest(self) -> None:
        self.rt.audit.record("test.event", body="y" * 1000)
        row = self.rt.audit.tail(1)[0]
        self.assertIn("truncated", row["body"])
        self.assertIn("sha256:", row["body"])

    def test_safe_path_keeps_basename_only(self) -> None:
        from aether_ai.audit import safe_path

        rendered = safe_path("/home/user/very/private/path/document.txt")
        self.assertIn("document.txt", rendered)
        self.assertNotIn("very/private", rendered)

    def test_tail_is_newest_first(self) -> None:
        self.rt.audit.record("first")
        self.rt.audit.record("second")
        rows = self.rt.audit.tail(2)
        self.assertEqual(rows[0]["event"], "second")

    def test_no_delete_api(self) -> None:
        # Append-only by construction: there is no method that mutates history.
        for name in ("delete", "clear", "update", "purge"):
            self.assertFalse(hasattr(self.rt.audit, name), f"audit.{name} should not exist")


if __name__ == "__main__":
    unittest.main(verbosity=2)
