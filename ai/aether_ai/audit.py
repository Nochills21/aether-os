"""Activity log with redaction.

Append-only by construction: there is no update or delete path in this module.
Logs record what happened (tool, decision, counts, path *basenames*), never file
contents, prompt text, clipboard data or credential values.

Redaction is applied twice: to keys that are secret by name, and to values that
look like secrets (long hex/base64 blobs, PEM headers, bearer tokens). That is
deliberate belt-and-braces, because the first rule is easy to defeat by naming a
field differently.
"""

from __future__ import annotations

import hashlib
import re
import time
from typing import Any

from .store import Store

SECRET_KEYS = re.compile(
    r"(pass(word|phrase)?|secret|token|api[_-]?key|credential|cookie|session|"
    r"authorization|private[_-]?key|seed|otp|pin)",
    re.IGNORECASE,
)

SECRET_VALUE_PATTERNS = (
    re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
    re.compile(r"\b(?:ghp|gho|ghs|github_pat)_[A-Za-z0-9_]{16,}"),
    re.compile(r"\bsk-[A-Za-z0-9]{20,}"),
    re.compile(r"\bBearer\s+[A-Za-z0-9._-]{16,}"),
    re.compile(r"\b[0-9a-fA-F]{32,}\b"),
    re.compile(r"\b[A-Za-z0-9+/]{40,}={0,2}\b"),
)

MAX_FIELD_CHARS = 240


def _redact_value(value: Any) -> Any:
    if isinstance(value, str):
        if len(value) > MAX_FIELD_CHARS:
            preview = value[:MAX_FIELD_CHARS]
            digest = hashlib.sha256(value.encode("utf-8", "replace")).hexdigest()[:12]
            return f"{preview}... [truncated, sha256:{digest}]"
        for pattern in SECRET_VALUE_PATTERNS:
            if pattern.search(value):
                return "[redacted: value matched a secret pattern]"
        return value
    if isinstance(value, dict):
        return redact_dict(value)
    if isinstance(value, (list, tuple)):
        return [_redact_value(v) for v in value]
    return value


def redact_dict(data: dict[str, Any]) -> dict[str, Any]:
    out: dict[str, Any] = {}
    for key, value in data.items():
        if SECRET_KEYS.search(str(key)) and not str(key).endswith("_count"):
            out[key] = "[redacted]"
        else:
            out[key] = _redact_value(value)
    return out


def safe_path(path: str) -> str:
    """Log a path without leaking the full directory tree.

    The basename and a short hash of the full path are enough to correlate
    events; the rest of someone's directory structure is not our business.
    """
    if not path:
        return ""
    digest = hashlib.sha256(path.encode("utf-8", "replace")).hexdigest()[:8]
    base = path.replace("\\", "/").rstrip("/").split("/")[-1]
    return f"{base}#{digest}"


class AuditLog:
    def __init__(self, store: Store, clock=time.time) -> None:
        self.store = store
        self.clock = clock

    def record(self, event: str, **fields: Any) -> None:
        detail = redact_dict(fields)
        self.store.append_audit(self.clock(), event, detail)

    def tail(self, limit: int = 100) -> list[dict[str, Any]]:
        import json

        return [
            {
                "at": row["at"],
                "event": row["event"],
                **json.loads(row["detail"]),
            }
            for row in self.store.audit_rows(limit)
        ]
