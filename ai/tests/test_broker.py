"""The Broker is the security boundary, so it gets the adversarial tests."""

from __future__ import annotations

import os
import tempfile
import unittest
from pathlib import Path

from support import RTTestCase, can_symlink

from aether_ai.broker import Broker, Denial
from aether_ai.store import Store


class TestGrants(RTTestCase):
    def test_read_denied_without_grant(self) -> None:
        target = self.env.file("docs/a.txt")
        with self.assertRaises(Denial) as ctx:
            self.rt.broker.check_path(str(target))
        self.assertEqual(ctx.exception.reason, "no grant covers this path")

    def test_grant_then_read(self) -> None:
        target = self.env.file("docs/a.txt")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        resolved = self.rt.broker.check_path(str(target))
        self.assertTrue(str(resolved).endswith("a.txt"))

    def test_grant_is_not_transitive_to_sibling(self) -> None:
        allowed = self.env.file("docs/a.txt")
        sibling = self.env.file("other/b.txt")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.broker.check_path(str(allowed))
        with self.assertRaises(Denial):
            self.rt.broker.check_path(str(sibling))

    def test_relative_path_rejected(self) -> None:
        with self.assertRaises(Denial) as ctx:
            self.rt.broker.check_path("docs/a.txt")
        self.assertEqual(ctx.exception.reason, "path must be absolute")

    def test_nul_byte_rejected(self) -> None:
        with self.assertRaises(Denial):
            self.rt.broker.check_path("/tmp/a\0b")

    def test_missing_file_rejected(self) -> None:
        self.rt.broker.grant_paths([str(self.env.home)])
        with self.assertRaises(Denial) as ctx:
            self.rt.broker.check_path(str(self.env.home / "nope.txt"))
        self.assertEqual(ctx.exception.reason, "not found")

    def test_size_cap(self) -> None:
        big = self.env.file("docs/big.txt", "x" * 5000)
        store = Store(self.env.tmp / "cap.db")
        broker = Broker(store, home=str(self.env.home), max_read_bytes=1000)
        broker.grant_paths([str(self.env.home / "docs")])
        with self.assertRaises(Denial) as ctx:
            broker.check_path(str(big))
        self.assertEqual(ctx.exception.reason, "file too large")
        store.close()

    @unittest.skipUnless(can_symlink(), "symlinks unavailable on this host")
    def test_symlink_escape_is_denied(self) -> None:
        secret = self.env.outside("secret.txt", "do not read")
        link = self.env.home / "docs" / "link.txt"
        link.parent.mkdir(parents=True, exist_ok=True)
        os.symlink(secret, link)
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        with self.assertRaises(Denial) as ctx:
            self.rt.broker.check_path(str(link))
        self.assertIn(ctx.exception.reason, ("no grant covers this path", "excluded by user rule"))

    @unittest.skipUnless(can_symlink(), "symlinks unavailable on this host")
    def test_symlink_inside_grant_is_allowed(self) -> None:
        real = self.env.file("docs/real.txt", "content")
        link = self.env.home / "docs" / "alias.txt"
        os.symlink(real, link)
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        resolved = self.rt.broker.check_path(str(link))
        self.assertEqual(os.path.basename(str(resolved)), "real.txt")


class TestProtectedData(RTTestCase):
    def test_ssh_directory_is_never_grantable(self) -> None:
        ssh = self.env.home / ".ssh"
        ssh.mkdir()
        (ssh / "id_ed25519").write_text("PRIVATE KEY")
        with self.assertRaises(Denial):
            self.rt.broker.grant_paths([str(ssh)])

    def test_key_file_denied_even_inside_granted_tree(self) -> None:
        key = self.env.file("docs/server.pem", "-----BEGIN PRIVATE KEY-----")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        with self.assertRaises(Denial) as ctx:
            self.rt.broker.check_path(str(key))
        self.assertEqual(ctx.exception.reason, "protected data")

    def test_password_store_denied(self) -> None:
        db = self.env.file("docs/vault.kdbx", "encrypted")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        with self.assertRaises(Denial):
            self.rt.broker.check_path(str(db))

    def test_shadow_denied(self) -> None:
        with self.assertRaises(Denial):
            self.rt.broker.check_path("/etc/shadow")

    def test_protected_detection_direct(self) -> None:
        self.assertTrue(self.rt.broker.is_protected(Path(self.env.home) / ".gnupg" / "pubring.kbx"))
        self.assertTrue(self.rt.broker.is_protected(Path(self.env.home) / "docs" / "id_rsa"))
        self.assertFalse(self.rt.broker.is_protected(Path(self.env.home) / "docs" / "notes.txt"))


class TestRevocation(RTTestCase):
    def test_revoke_removes_access_and_derived_data(self) -> None:
        self.env.file("docs/a.txt", "the quick brown fox")
        gid = self.rt.broker.grant_paths([str(self.env.home / "docs")])
        stats = self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        self.assertGreater(stats["chunks"], 0)
        self.assertTrue(self.rt.index.search("quick"))

        removed = self.rt.broker.revoke(gid)
        self.assertEqual(removed["grants"], 1)
        self.assertEqual(removed["chunks"], stats["chunks"])
        self.assertEqual(self.rt.index.search("quick"), [])
        with self.assertRaises(Denial):
            self.rt.broker.check_path(str(self.env.home / "docs" / "a.txt"))

    def test_revoke_unknown_grant_is_noop(self) -> None:
        removed = self.rt.broker.revoke("g-doesnotexist")
        self.assertEqual(removed["grants"], 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
