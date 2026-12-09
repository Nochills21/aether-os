"""Reminders must survive restarts, land at the right instant, and never invent
time zones; memory must be off until consented, and must refuse secrets."""

from __future__ import annotations

import time
import unittest
from datetime import datetime, timezone

from support import RTTestCase

from aether_ai.memory import MemoryDisabled, MemoryRefused
from aether_ai.runtime import Runtime
from aether_ai.scheduler import FixedOffset, Zone


def local_ts(iso: str) -> float:
    return datetime.fromisoformat(iso).replace(tzinfo=timezone.utc).timestamp()


class DstZone(Zone):
    """Synthetic zone: standard offset +1h, +2h after the transition instant.

    Used instead of relying on tzdata being installed on the test host; the code
    path under test is the same.
    """

    name = "Test/Summer"

    def __init__(self, transition_utc: float) -> None:
        self.transition = transition_utc

    def utcoffset(self, instant: float) -> int:
        return 7200 if instant >= self.transition else 3600


class TestReminders(RTTestCase):
    def test_create_and_list(self) -> None:
        r = self.rt.scheduler.add("call Sam", "2026-12-06T17:00", FixedOffset("UTC", 0))
        self.assertEqual(r.local_text, "2026-12-06 17:00")
        self.assertEqual([x.id for x in self.rt.scheduler.list()], [r.id])

    def test_utc_zone_due_instant(self) -> None:
        r = self.rt.scheduler.add("x", "2026-12-06T17:00", FixedOffset("UTC", 0))
        self.assertAlmostEqual(r.due_utc, local_ts("2026-12-06T17:00"), places=3)

    def test_fixed_offset_shifts_due_instant(self) -> None:
        r = self.rt.scheduler.add("x", "2026-12-06T17:00", FixedOffset("Europe/Berlin", 3600))
        self.assertAlmostEqual(r.due_utc, local_ts("2026-12-06T16:00"), places=3)

    def test_dst_transition_uses_target_offset(self) -> None:
        transition = local_ts("2026-03-29T01:00")
        zone = DstZone(transition)
        winter = self.rt.scheduler.add("winter", "2026-03-01T12:00", zone)
        summer = self.rt.scheduler.add("summer", "2026-04-01T12:00", zone)
        self.assertAlmostEqual(winter.due_utc, local_ts("2026-03-01T11:00"), places=3)
        self.assertAlmostEqual(summer.due_utc, local_ts("2026-04-01T10:00"), places=3)

    def test_rejects_aware_datetime(self) -> None:
        with self.assertRaises(ValueError):
            self.rt.scheduler.add("x", "2026-12-06T17:00+02:00", FixedOffset("UTC", 0))

    def test_empty_text_rejected(self) -> None:
        with self.assertRaises(ValueError):
            self.rt.scheduler.add("   ", "2026-12-06T17:00", FixedOffset("UTC", 0))

    def test_tick_fires_once(self) -> None:
        r = self.rt.scheduler.add("x", "2026-12-06T17:00", FixedOffset("UTC", 0))
        fired = self.rt.scheduler.tick(now=r.due_utc + 1)
        self.assertEqual([f.id for f in fired], [r.id])
        self.assertEqual(self.rt.scheduler.tick(now=r.due_utc + 100), [])
        self.assertEqual(self.rt.scheduler.list(), [])

    def test_not_yet_due_does_not_fire(self) -> None:
        r = self.rt.scheduler.add("x", "2026-12-06T17:00", FixedOffset("UTC", 0))
        self.assertEqual(self.rt.scheduler.tick(now=r.due_utc - 60), [])

    def test_cancel(self) -> None:
        r = self.rt.scheduler.add("x", "2026-12-06T17:00", FixedOffset("UTC", 0))
        self.assertTrue(self.rt.scheduler.cancel(r.id))
        self.assertFalse(self.rt.scheduler.cancel(r.id))
        self.assertEqual(self.rt.scheduler.tick(now=r.due_utc + 10), [])

    def test_survives_restart(self) -> None:
        r = self.rt.scheduler.add("persist me", "2026-12-06T17:00", FixedOffset("UTC", 0))
        self.rt.close()
        second = Runtime.build(state_dir=self.env.state, home=str(self.env.home))
        try:
            rows = second.scheduler.list()
            self.assertEqual(len(rows), 1)
            self.assertEqual(rows[0].text, "persist me")
            self.assertAlmostEqual(rows[0].due_utc, r.due_utc, places=3)
        finally:
            second.close()

    def test_due_in_human_string(self) -> None:
        r = self.rt.scheduler.add("x", "2026-12-06T17:00", FixedOffset("UTC", 0))
        self.assertEqual(r.due_in(r.due_utc + 10), "due")
        self.assertIn("in", r.due_in(r.due_utc - 3600))


class TestMemory(RTTestCase):
    def test_off_by_default(self) -> None:
        self.assertFalse(self.rt.memory.enabled)
        with self.assertRaises(MemoryDisabled):
            self.rt.memory.add("editor", "helix")

    def test_enable_requires_consent(self) -> None:
        with self.assertRaises(MemoryDisabled):
            self.rt.memory.enable(consent=False)
        self.rt.memory.enable(consent=True)
        self.assertTrue(self.rt.memory.enabled)

    def test_add_list_delete(self) -> None:
        self.rt.memory.enable(consent=True)
        row = self.rt.memory.add("editor", "helix")
        self.assertEqual(len(self.rt.memory.list()), 1)
        self.assertTrue(self.rt.memory.delete(row.id))
        self.assertEqual(self.rt.memory.list(), [])

    def test_refuses_credential_like_values(self) -> None:
        self.rt.memory.enable(consent=True)
        for value in ("sk-abcdefghijklmnopqrstuvwxyz", "-----BEGIN PRIVATE KEY-----", "a" * 64):
            with self.subTest(value=value[:12]):
                with self.assertRaises(MemoryRefused):
                    self.rt.memory.add("k", value)

    def test_refuses_protected_paths(self) -> None:
        self.rt.memory.enable(consent=True)
        with self.assertRaises(MemoryRefused):
            self.rt.memory.add("ssh", "key lives at /home/u/.ssh/id_ed25519")

    def test_disable_with_purge(self) -> None:
        self.rt.memory.enable(consent=True)
        self.rt.memory.add("a", "b")
        self.rt.memory.disable(purge=True)
        self.assertEqual(self.rt.memory.list(), [])
        self.assertFalse(self.rt.memory.enabled)

    def test_revocation_purges_memory_from_grant(self) -> None:
        self.rt.memory.enable(consent=True)
        gid = self.rt.broker.grant_paths([str(self.env.home)])
        self.rt.memory.add("project", "kestrel", grant_id=gid)
        self.assertEqual(len(self.rt.memory.list()), 1)
        self.rt.broker.revoke(gid)
        self.assertEqual(self.rt.memory.list(), [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
