"""Persistent reminders.

A reminder stores an absolute UTC instant plus the zone it was created in, so it
fires once at the right moment, survives a reboot (state is in SQLite) and
reports its time in the user's own zone afterwards.

Recurring reminders are V3. Pretending DST-safe recurrence works with a single
stored instant would be wrong, so it is not offered.
"""

from __future__ import annotations

import time
import uuid
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone

from .audit import AuditLog
from .store import Store


class ZoneUnavailable(Exception):
    pass


class Zone:
    """Minimal interface so tests can supply a DST rule without tzdata."""

    name: str = "UTC"

    def utcoffset(self, instant: float) -> int:  # seconds east of UTC
        return 0


class FixedOffset(Zone):
    def __init__(self, name: str, offset_s: int) -> None:
        self.name = name
        self._offset = offset_s

    def utcoffset(self, instant: float) -> int:
        return self._offset


class IanaZone(Zone):
    """IANA zone via zoneinfo, available on Linux from the OS tz database."""

    def __init__(self, name: str) -> None:
        try:
            from zoneinfo import ZoneInfo
        except ImportError as exc:  # pragma: no cover - Python < 3.9
            raise ZoneUnavailable("zoneinfo not available") from exc
        try:
            self._tz = ZoneInfo(name)
        except Exception as exc:
            raise ZoneUnavailable(f"unknown time zone: {name}") from exc
        self.name = name

    def utcoffset(self, instant: float) -> int:
        dt = datetime.fromtimestamp(instant, tz=timezone.utc).astimezone(self._tz)
        return int(dt.utcoffset().total_seconds())


def available_zone(name: str) -> Zone:
    if name in ("UTC", "utc"):
        return FixedOffset("UTC", 0)
    try:
        return IanaZone(name)
    except ZoneUnavailable:
        raise


@dataclass
class Reminder:
    id: str
    text: str
    due_utc: float
    zone: str
    local_text: str
    fired_at: float | None = None

    def local(self) -> str:
        return self.local_text

    def due_in(self, now: float) -> str:
        delta = self.due_utc - now
        if delta <= 0:
            return "due"
        minutes = int(delta // 60)
        if minutes < 60:
            return f"in {minutes} min"
        hours = minutes // 60
        if hours < 24:
            return f"in {hours} h"
        return f"in {hours // 24} d"


class Scheduler:
    def __init__(self, store: Store, audit: AuditLog, clock=time.time) -> None:
        self.store = store
        self.audit = audit
        self.clock = clock

    def add(self, text: str, local_iso: str, zone: Zone) -> Reminder:
        if not text.strip():
            raise ValueError("reminder text is empty")
        try:
            local_dt = datetime.fromisoformat(local_iso)
        except ValueError as exc:
            raise ValueError(f"invalid local time: {local_iso}") from exc
        if local_dt.tzinfo is not None:
            raise ValueError("pass a naive local time plus a zone")
        local_ts = local_dt.replace(tzinfo=timezone.utc).timestamp()
        # Offset is evaluated at the target instant, not now, so a reminder
        # scheduled across a DST boundary lands where the user meant.
        offset = zone.utcoffset(local_ts)
        due_utc = local_ts - offset
        rid = f"r-{uuid.uuid4().hex[:10]}"
        row = Reminder(
            id=rid,
            text=text.strip(),
            due_utc=due_utc,
            zone=zone.name,
            local_text=local_dt.strftime("%Y-%m-%d %H:%M"),
        )
        self.store.execute(
            "INSERT INTO reminders(id, text, due_utc, zone, local_text, created) VALUES (?,?,?,?,?,?)",
            (rid, row.text, row.due_utc, row.zone, row.local_text, self.clock()),
        )
        self.audit.record("reminder.created", reminder_id=rid, due=row.local_text, zone=row.zone)
        return row

    def list(self, include_fired: bool = False) -> list[Reminder]:
        sql = "SELECT * FROM reminders"
        if not include_fired:
            sql += " WHERE fired_at IS NULL"
        sql += " ORDER BY due_utc"
        return [
            Reminder(
                id=r["id"],
                text=r["text"],
                due_utc=r["due_utc"],
                zone=r["zone"],
                local_text=r["local_text"],
                fired_at=r["fired_at"],
            )
            for r in self.store.query(sql)
        ]

    def cancel(self, reminder_id: str) -> bool:
        cur = self.store.execute("DELETE FROM reminders WHERE id = ? AND fired_at IS NULL", (reminder_id,))
        removed = cur.rowcount > 0
        if removed:
            self.audit.record("reminder.cancelled", reminder_id=reminder_id)
        return removed

    def tick(self, now: float | None = None) -> list[Reminder]:
        now = self.clock() if now is None else now
        fired: list[Reminder] = []
        for row in self.store.query(
            "SELECT * FROM reminders WHERE fired_at IS NULL AND due_utc <= ? ORDER BY due_utc",
            (now,),
        ):
            self.store.execute("UPDATE reminders SET fired_at = ? WHERE id = ?", (now, row["id"]))
            reminder = Reminder(
                id=row["id"],
                text=row["text"],
                due_utc=row["due_utc"],
                zone=row["zone"],
                local_text=row["local_text"],
                fired_at=now,
            )
            fired.append(reminder)
            self.audit.record("reminder.fired", reminder_id=reminder.id, due=reminder.local_text)
        return fired
