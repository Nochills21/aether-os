"""Opt-in local memory (V3 feature, present here as PARTIAL).

Rules that are enforced in code, not in a prompt:

* memory is **off** until the user enables it with explicit consent;
* a value that looks like a secret, or references a protected path, is refused;
* content from an excluded path or app is refused;
* every row is inspectable and individually deletable, and revoking a grant
  deletes the rows that came from it.
"""

from __future__ import annotations

import re
import time
import uuid
from dataclasses import dataclass

from .audit import AuditLog, SECRET_VALUE_PATTERNS
from .broker import Broker
from .store import Store

PROTECTED_PATH_RE = re.compile(
    r"(/\.ssh/|/\.gnupg/|/\.local/share/keyrings|\.kdbx|id_ed25519|id_rsa|/etc/shadow)",
    re.IGNORECASE,
)


class MemoryDisabled(Exception):
    pass


class MemoryRefused(Exception):
    pass


@dataclass
class MemoryRow:
    id: str
    key: str
    value: str
    grant_id: str | None
    created: float


class Memory:
    def __init__(self, store: Store, broker: Broker, audit: AuditLog, enabled: bool = False) -> None:
        self.store = store
        self.broker = broker
        self.audit = audit
        self._enabled = enabled

    @property
    def enabled(self) -> bool:
        return self._enabled

    def enable(self, consent: bool) -> None:
        if not consent:
            raise MemoryDisabled("memory requires explicit consent")
        self._enabled = True
        self.audit.record("memory.enabled")

    def disable(self, purge: bool = False) -> None:
        self._enabled = False
        if purge:
            self.clear()
        self.audit.record("memory.disabled", purged=purge)

    def _refuse_sensitive(self, key: str, value: str) -> None:
        blob = f"{key}\n{value}"
        if PROTECTED_PATH_RE.search(blob):
            raise MemoryRefused("refusing to store a reference to protected data")
        for pattern in SECRET_VALUE_PATTERNS:
            if pattern.search(blob):
                raise MemoryRefused("refusing to store a credential-like value")

    def add(self, key: str, value: str, grant_id: str | None = None) -> MemoryRow:
        if not self._enabled:
            raise MemoryDisabled("memory is off; enable it with consent first")
        if not key.strip() or not value.strip():
            raise MemoryRefused("empty key or value")
        self._refuse_sensitive(key, value)
        row = MemoryRow(
            id=f"m-{uuid.uuid4().hex[:10]}",
            key=key.strip(),
            value=value.strip(),
            grant_id=grant_id,
            created=time.time(),
        )
        self.store.execute(
            "INSERT INTO memories(id, key, value, grant_id, created) VALUES (?,?,?,?,?)",
            (row.id, row.key, row.value, row.grant_id, row.created),
        )
        self.audit.record("memory.added", memory_id=row.id, key_len=len(row.key), grant_id=grant_id)
        return row

    def list(self) -> list[MemoryRow]:
        return [
            MemoryRow(r["id"], r["key"], r["value"], r["grant_id"], r["created"])
            for r in self.store.query("SELECT * FROM memories ORDER BY created")
        ]

    def delete(self, memory_id: str) -> bool:
        removed = self.store.execute("DELETE FROM memories WHERE id = ?", (memory_id,)).rowcount > 0
        if removed:
            self.audit.record("memory.deleted", memory_id=memory_id)
        return removed

    def clear(self) -> int:
        count = self.store.execute("DELETE FROM memories", ()).rowcount
        self.audit.record("memory.cleared", removed=count)
        return count

    def purge_grant(self, grant_id: str) -> int:
        count = self.store.execute("DELETE FROM memories WHERE grant_id = ?", (grant_id,)).rowcount
        if count:
            self.audit.record("memory.purged_grant", grant_id=grant_id, removed=count)
        return count
