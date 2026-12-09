"""Local state store: SQLite, single file, no network.

Every table is local to the user's account. Derived data (index chunks, memory
rows, retrieval cache) carries the id of the grant that authorised it, so
revoking a grant can delete exactly what it produced.
"""

from __future__ import annotations

import json
import sqlite3
import time
from pathlib import Path
from typing import Any, Iterable

SCHEMA = """
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;

CREATE TABLE IF NOT EXISTS grants (
    id          TEXT PRIMARY KEY,
    capability  TEXT NOT NULL,
    scope       TEXT NOT NULL,
    created     REAL NOT NULL
);

CREATE TABLE IF NOT EXISTS exclusions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    kind        TEXT NOT NULL,
    pattern     TEXT NOT NULL,
    created     REAL NOT NULL
);

CREATE TABLE IF NOT EXISTS chunks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    grant_id    TEXT NOT NULL,
    path        TEXT NOT NULL,
    ord         INTEGER NOT NULL,
    text        TEXT NOT NULL,
    mtime       REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS chunks_grant ON chunks(grant_id);
CREATE INDEX IF NOT EXISTS chunks_path ON chunks(path);

CREATE TABLE IF NOT EXISTS reminders (
    id          TEXT PRIMARY KEY,
    text        TEXT NOT NULL,
    due_utc     REAL NOT NULL,
    zone        TEXT NOT NULL,
    local_text  TEXT NOT NULL,
    created     REAL NOT NULL,
    fired_at    REAL
);

CREATE TABLE IF NOT EXISTS memories (
    id          TEXT PRIMARY KEY,
    key         TEXT NOT NULL,
    value       TEXT NOT NULL,
    grant_id    TEXT,
    created     REAL NOT NULL
);

CREATE TABLE IF NOT EXISTS audit (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    at          REAL NOT NULL,
    event       TEXT NOT NULL,
    detail      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cache (
    key         TEXT PRIMARY KEY,
    value       TEXT NOT NULL,
    grant_id    TEXT
);

CREATE TABLE IF NOT EXISTS messages (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    at          REAL NOT NULL,
    role        TEXT NOT NULL,
    text        TEXT NOT NULL
);
"""


class Store:
    """Thin, explicit wrapper. No ORM, no hidden queries."""

    def __init__(self, path: str | Path) -> None:
        self.path = Path(path)
        if str(self.path) != ":memory:":
            self.path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        self.db = sqlite3.connect(str(self.path))
        self.db.row_factory = sqlite3.Row
        self.db.executescript(SCHEMA)

    # -- grants -----------------------------------------------------------
    def add_grant(self, grant_id: str, capability: str, scope: dict[str, Any]) -> None:
        self.db.execute(
            "INSERT INTO grants(id, capability, scope, created) VALUES (?,?,?,?)",
            (grant_id, capability, json.dumps(scope, sort_keys=True), time.time()),
        )
        self.db.commit()

    def grants(self) -> list[sqlite3.Row]:
        return list(self.db.execute("SELECT * FROM grants ORDER BY created"))

    def delete_grant(self, grant_id: str) -> None:
        self.db.execute("DELETE FROM grants WHERE id = ?", (grant_id,))
        self.db.commit()

    # -- exclusions -------------------------------------------------------
    def add_exclusion(self, kind: str, pattern: str) -> None:
        self.db.execute(
            "INSERT INTO exclusions(kind, pattern, created) VALUES (?,?,?)",
            (kind, pattern, time.time()),
        )
        self.db.commit()

    def exclusions(self, kind: str | None = None) -> list[sqlite3.Row]:
        if kind is None:
            return list(self.db.execute("SELECT * FROM exclusions ORDER BY created"))
        return list(self.db.execute("SELECT * FROM exclusions WHERE kind = ?", (kind,)))

    # -- audit ------------------------------------------------------------
    def append_audit(self, at: float, event: str, detail: dict[str, Any]) -> None:
        self.db.execute(
            "INSERT INTO audit(at, event, detail) VALUES (?,?,?)",
            (at, event, json.dumps(detail, sort_keys=True)),
        )
        self.db.commit()

    def audit_rows(self, limit: int = 200) -> list[sqlite3.Row]:
        return list(
            self.db.execute(
                "SELECT * FROM audit ORDER BY id DESC LIMIT ?", (limit,)
            )
        )

    # -- generic helpers ---------------------------------------------------
    def execute(self, sql: str, params: Iterable[Any] = ()) -> sqlite3.Cursor:
        cur = self.db.execute(sql, tuple(params))
        self.db.commit()
        return cur

    def query(self, sql: str, params: Iterable[Any] = ()) -> list[sqlite3.Row]:
        return list(self.db.execute(sql, tuple(params)))

    def close(self) -> None:
        self.db.close()
