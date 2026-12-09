"""Path validation and the Capability Broker.

This module is the security boundary. The model cannot call it to widen its own
access: `check_path` only consults grants the *user* created, and every denial is
raised as `Denial` before any file is opened.

Order of checks is deliberate:

  1. shape          - absolute, no NUL, no empty
  2. resolve        - symlinks resolved once, then everything uses the real path
  3. exclusions     - user rules override any grant
  4. protected      - credential stores and keys are never readable, granted or not
  5. grants         - some grant must cover the resolved path
  6. file type      - regular files and directories only, never devices/FIFOs
  7. mount boundary - a grant does not silently extend across filesystems

A check that runs later cannot weaken an earlier one, so revoking a grant or
adding an exclusion takes effect on the next call with no cache to invalidate.
"""

from __future__ import annotations

import fnmatch
import os
import stat
import time
import uuid
from dataclasses import dataclass, field
from pathlib import Path
from typing import Iterable

from .store import Store


class Denial(Exception):
    """A capability check refused. The message is user-facing and safe to log."""

    def __init__(self, reason: str, detail: str = "") -> None:
        super().__init__(reason if not detail else f"{reason}: {detail}")
        self.reason = reason
        self.detail = detail


# --- protected data ---------------------------------------------------------
# Hard denials. These are never overridable by a grant, because the point of a
# private assistant is that it cannot be talked into reading your keyring.
PROTECTED_DIR_NAMES = {
    ".ssh",
    ".gnupg",
    ".pki",
    ".password-store",
    "keyrings",
    ".local/share/keyrings",
    ".config/keepassxc",
    ".config/1password",
    ".config/bitwarden",
    ".mozilla/firefox",
    ".config/google-chrome",
    ".config/chromium",
    ".config/BraveSoftware",
    "/etc/ssh",
    "/etc/luks",
    "/var/lib/fprint",
}

PROTECTED_FILE_PATTERNS = (
    "id_rsa",
    "id_ecdsa",
    "id_ed25519",
    "*.pem",
    "*.key",
    "*.p12",
    "*.pfx",
    "*.kdbx",
    "*.kdb",
    "*.wallet",
    "wallet.dat",
    "logins.json",
    "key4.db",
    "key3.db",
    "cookies.sqlite",
    "cookies.sqlite-wal",
    "login data",
    "local state",
    "*.env",
    "shadow",
    "gshadow",
    "sudoers",
    "*.seed",
    "recovery*.txt",
)

PROTECTED_ABS_PREFIXES = (
    "/etc/shadow",
    "/etc/gshadow",
    "/etc/sudoers",
    "/etc/ssh/",
    "/var/lib/fprint/",
    "/run/credentials/",
    "/proc/",
    "/sys/",
)

TEXT_SUFFIXES = {
    ".txt", ".md", ".markdown", ".rst", ".org",
    ".py", ".js", ".ts", ".rs", ".c", ".h", ".go", ".sh",
    ".json", ".toml", ".yaml", ".yml", ".ini", ".conf", ".cfg",
    ".csv", ".tsv", ".log", ".sql", ".html", ".css", ".xml",
}


@dataclass(frozen=True)
class Grant:
    id: str
    capability: str
    roots: tuple[str, ...] = ()
    apps: tuple[str, ...] = ()
    metrics: tuple[str, ...] = ()
    created: float = field(default_factory=time.time)

    def covers_path(self, real: str) -> bool:
        for root in self.roots:
            root_real = os.path.realpath(root)
            if real == root_real or real.startswith(root_real.rstrip(os.sep) + os.sep):
                return True
        return False


class Broker:
    """Owns grants, exclusions and every permission decision."""

    def __init__(
        self,
        store: Store,
        *,
        home: str | None = None,
        clock=time.time,
        allow_mount_cross: bool = False,
        max_read_bytes: int = 32 * 1024 * 1024,
    ) -> None:
        self.store = store
        self.home = os.path.realpath(home or os.path.expanduser("~"))
        self.clock = clock
        self.allow_mount_cross = allow_mount_cross
        self.max_read_bytes = max_read_bytes

    # -- grants -----------------------------------------------------------
    def grant_paths(self, paths: Iterable[str], capability: str = "files:read") -> str:
        roots: list[str] = []
        for raw in paths:
            p = os.path.realpath(os.path.expanduser(raw))
            if not os.path.isdir(p) and not os.path.isfile(p):
                raise Denial("grant target does not exist", raw)
            if self.is_protected(Path(p)):
                raise Denial("cannot grant protected data", raw)
            roots.append(p)
        if not roots:
            raise Denial("grant needs at least one path")
        gid = f"g-{uuid.uuid4().hex[:12]}"
        self.store.add_grant(gid, capability, {"kind": "paths", "roots": roots})
        return gid

    def grant_apps(self, apps: Iterable[str]) -> str:
        names = tuple(sorted({a.strip().lower() for a in apps if a.strip()}))
        if not names:
            raise Denial("grant needs at least one app")
        gid = f"g-{uuid.uuid4().hex[:12]}"
        self.store.add_grant(gid, "apps:launch", {"kind": "apps", "apps": list(names)})
        return gid

    def grant_system(self, metrics: Iterable[str] = ("mem", "cpu", "disk", "uptime", "os")) -> str:
        """Grant read-only system metrics. Separate from file access by design."""
        allowed = {"mem", "cpu", "disk", "uptime", "load", "os"}
        chosen = sorted({m for m in metrics if m in allowed})
        if not chosen:
            raise Denial("no valid metrics requested")
        gid = f"g-{uuid.uuid4().hex[:12]}"
        self.store.add_grant(gid, "system:read", {"kind": "metrics", "metrics": chosen})
        return gid

    def grants(self) -> list[Grant]:
        out: list[Grant] = []
        import json

        for row in self.store.grants():
            scope = json.loads(row["scope"])
            out.append(
                Grant(
                    id=row["id"],
                    capability=row["capability"],
                    roots=tuple(scope.get("roots", ())),
                    apps=tuple(scope.get("apps", ())),
                    metrics=tuple(scope.get("metrics", ())),
                    created=row["created"],
                )
            )
        return out

    def revoke(self, grant_id: str) -> dict[str, int]:
        """Revoke a grant and delete everything derived from it.

        Revocation is not a flag: chunks, memories and cached retrievals that
        carry the grant id are deleted in the same transaction, so a later
        search cannot surface text the user has just withdrawn.
        """
        removed = {
            "chunks": self.store.execute("DELETE FROM chunks WHERE grant_id = ?", (grant_id,)).rowcount,
            "memories": self.store.execute("DELETE FROM memories WHERE grant_id = ?", (grant_id,)).rowcount,
            "cache": self.store.execute("DELETE FROM cache WHERE grant_id = ?", (grant_id,)).rowcount,
            "grants": self.store.execute("DELETE FROM grants WHERE id = ?", (grant_id,)).rowcount,
        }
        return removed

    # -- exclusions -------------------------------------------------------
    VALID_EXCLUSION_KINDS = {"path", "app", "process", "window", "region", "domain"}

    def add_exclusion(self, kind: str, pattern: str) -> None:
        if kind not in self.VALID_EXCLUSION_KINDS:
            raise Denial("unknown exclusion kind", kind)
        if not pattern.strip():
            raise Denial("empty exclusion pattern")
        self.store.add_exclusion(kind, pattern.strip())

    def is_excluded(self, path: Path | str) -> bool:
        """Any path exclusion matching the path or one of its parents wins."""
        target = str(path)
        candidates = {target, os.path.realpath(target)}
        for row in self.store.exclusions("path"):
            pattern = row["pattern"]
            expanded = os.path.expanduser(pattern)
            for cand in candidates:
                if fnmatch.fnmatch(cand, expanded) or fnmatch.fnmatch(cand, os.path.realpath(expanded) if os.path.exists(expanded) else expanded):
                    return True
                # Prefix match makes excluding a folder exclude its whole subtree.
                if not any(ch in expanded for ch in "*?["):
                    base = os.path.realpath(expanded) if os.path.exists(expanded) else expanded
                    if cand == base or cand.startswith(base.rstrip(os.sep) + os.sep):
                        return True
        return False

    def is_app_excluded(self, app: str) -> bool:
        low = app.strip().lower()
        return any(fnmatch.fnmatch(low, row["pattern"].lower()) for row in self.store.exclusions("app"))

    def is_domain_excluded(self, domain: str) -> bool:
        low = domain.strip().lower()
        return any(fnmatch.fnmatch(low, row["pattern"].lower()) for row in self.store.exclusions("domain"))

    # -- protected data ---------------------------------------------------
    def is_protected(self, path: Path | str) -> bool:
        real = os.path.realpath(str(path))
        if real.startswith(PROTECTED_ABS_PREFIXES):
            return True
        rel = real
        if real.startswith(self.home):
            rel = real[len(self.home):].lstrip(os.sep)
        parts = rel.split(os.sep)
        # A protected directory anywhere in the chain protects everything below.
        for name in PROTECTED_DIR_NAMES:
            probe = name
            if probe.startswith("/"):
                if real == probe or real.startswith(probe.rstrip("/") + "/"):
                    return True
            else:
                if name in parts or rel.startswith(name + "/") or rel == name:
                    return True
        base = os.path.basename(real).lower()
        if any(fnmatch.fnmatch(base, pat.lower()) for pat in PROTECTED_FILE_PATTERNS):
            return True
        return False

    # -- the check --------------------------------------------------------
    def check_path(
        self,
        raw: str,
        capability: str = "files:read",
        *,
        must_exist: bool = True,
        want_directory: bool | None = None,
    ) -> Path:
        if not isinstance(raw, str) or not raw.strip():
            raise Denial("invalid path")
        if "\0" in raw:
            raise Denial("invalid path", "contains NUL")
        p = Path(os.path.expanduser(raw))
        if not p.is_absolute():
            raise Denial("path must be absolute", raw)

        try:
            real = os.path.realpath(str(p))
        except OSError as exc:
            raise Denial("cannot resolve path", str(exc)) from exc

        # 3. exclusions override grants.
        if self.is_excluded(real) or self.is_excluded(str(p)):
            raise Denial("excluded by user rule", raw)

        # 4. protected data is never readable.
        if self.is_protected(real):
            raise Denial("protected data", raw)

        if must_exist and not os.path.exists(real):
            raise Denial("not found", raw)

        if os.path.exists(real):
            st = os.lstat(real)
            if stat.S_ISFIFO(st.st_mode) or stat.S_ISSOCK(st.st_mode) or stat.S_ISCHR(st.st_mode) or stat.S_ISBLK(st.st_mode):
                raise Denial("special file", raw)
            if want_directory is True and not stat.S_ISDIR(st.st_mode):
                raise Denial("not a directory", raw)
            if want_directory is False and not stat.S_ISREG(st.st_mode):
                raise Denial("not a regular file", raw)
            if stat.S_ISREG(st.st_mode) and st.st_size > self.max_read_bytes:
                raise Denial("file too large", f"{st.st_size} bytes")

        # 5. some grant must cover the resolved path.
        covering = [g for g in self.grants() if g.capability == capability and g.covers_path(real)]
        if not covering:
            raise Denial("no grant covers this path", raw)

        # 7. mount boundary: a grant on /home does not silently extend to a
        # USB disk or a bind mount inside it.
        if not self.allow_mount_cross and os.path.exists(real):
            real_dev = os.stat(real).st_dev
            for g in covering:
                for root in g.roots:
                    if os.path.exists(root) and os.stat(root).st_dev == real_dev:
                        return Path(real)
            raise Denial("path is on a different filesystem than the grant", raw)

        return Path(real)

    def check_app(self, app: str) -> str:
        if not isinstance(app, str) or not app.strip():
            raise Denial("invalid app")
        name = app.strip().lower()
        if self.is_app_excluded(name):
            raise Denial("app excluded by user rule", name)
        if not any(name in {a.lower() for a in g.apps} for g in self.grants() if g.capability == "apps:launch"):
            raise Denial("no grant covers this app", name)
        return name

    def check_metric(self, metric: str) -> str:
        if not isinstance(metric, str):
            raise Denial("invalid metric")
        m = metric.strip().lower()
        if m not in {"mem", "cpu", "disk", "uptime", "load", "os"}:
            raise Denial("unknown metric", metric)
        if not any(g.capability == "system:read" for g in self.grants()):
            raise Denial("no system:read grant")
        return m
