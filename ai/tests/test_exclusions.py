"""Exclusions must win over grants, everywhere, including data already derived."""

from __future__ import annotations

import unittest

from support import RTTestCase

from aether_ai.broker import Denial


class TestPathExclusions(RTTestCase):
    def test_folder_exclusion_beats_grant(self) -> None:
        self.env.file("docs/private/diary.txt", "secret plans")
        self.env.file("docs/public/notes.txt", "public notes")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.broker.add_exclusion("path", str(self.env.home / "docs" / "private"))

        self.rt.broker.check_path(str(self.env.home / "docs" / "public" / "notes.txt"))
        with self.assertRaises(Denial) as ctx:
            self.rt.broker.check_path(str(self.env.home / "docs" / "private" / "diary.txt"))
        self.assertEqual(ctx.exception.reason, "excluded by user rule")

    def test_exclusion_applies_to_subtree(self) -> None:
        deep = self.env.file("docs/private/a/b/c.txt", "x")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.broker.add_exclusion("path", str(self.env.home / "docs" / "private"))
        with self.assertRaises(Denial):
            self.rt.broker.check_path(str(deep))

    def test_glob_exclusion(self) -> None:
        f = self.env.file("docs/notes-secret.md", "x")
        self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.broker.add_exclusion("path", str(self.env.home / "docs" / "*-secret.md"))
        with self.assertRaises(Denial):
            self.rt.broker.check_path(str(f))

    def test_index_respects_exclusion(self) -> None:
        self.env.file("docs/keep.txt", "keep this apple")
        self.env.file("docs/private/drop.txt", "drop this apple")
        gid = self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.broker.add_exclusion("path", str(self.env.home / "docs" / "private"))
        stats = self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        self.assertEqual(stats["skipped_excluded"], 1)
        paths = [h.path for h in self.rt.index.search("apple", limit=10)]
        self.assertTrue(all("private" not in p for p in paths))
        self.assertTrue(any("keep.txt" in p for p in paths))

    def test_exclusion_added_after_index_hides_results(self) -> None:
        self.env.file("docs/a.txt", "pineapple")
        gid = self.rt.broker.grant_paths([str(self.env.home / "docs")])
        self.rt.index.index_paths([str(self.env.home / "docs")], gid)
        self.assertTrue(self.rt.index.search("pineapple"))
        # Exclude after the fact: retrieval re-checks the broker, so stale
        # chunks are not served even though they are still on disk.
        self.rt.broker.add_exclusion("path", str(self.env.home / "docs" / "a.txt"))
        self.assertEqual(self.rt.index.search("pineapple"), [])


class TestAppAndDomainExclusions(RTTestCase):
    def test_app_exclusion_beats_app_grant(self) -> None:
        self.rt.broker.grant_apps(["cosmic-term", "cosmic-files"])
        self.rt.broker.add_exclusion("app", "cosmic-term")
        self.rt.broker.check_app("cosmic-files")
        with self.assertRaises(Denial) as ctx:
            self.rt.broker.check_app("cosmic-term")
        self.assertEqual(ctx.exception.reason, "app excluded by user rule")

    def test_app_without_grant_denied(self) -> None:
        with self.assertRaises(Denial):
            self.rt.broker.check_app("cosmic-term")

    def test_domain_exclusion(self) -> None:
        self.rt.broker.add_exclusion("domain", "*.bank.example")
        self.assertTrue(self.rt.broker.is_domain_excluded("login.bank.example"))
        self.assertFalse(self.rt.broker.is_domain_excluded("docs.example"))

    def test_unknown_exclusion_kind_rejected(self) -> None:
        with self.assertRaises(Denial):
            self.rt.broker.add_exclusion("vibes", "x")


if __name__ == "__main__":
    unittest.main(verbosity=2)
