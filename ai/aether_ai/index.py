"""Local index: exclusion-aware crawling, chunking and BM25 retrieval.

Two rules shape this module:

1. The index never reads a file the Broker would refuse. Every file goes through
   `broker.check_path` at crawl time, so a protected credential store cannot be
   indexed by being inside a granted folder.
2. Chunks carry the grant id that authorised them, so revocation deletes them.

BM25 is used instead of a vector database because it is inspectable: for a
personal corpus of thousands of files, exact term statistics are enough, and a
user can see why a chunk matched.
"""

from __future__ import annotations

import math
import os
import re
import zipfile
from dataclasses import dataclass
from pathlib import Path

from .audit import AuditLog, safe_path
from .broker import Broker, Denial, TEXT_SUFFIXES
from .store import Store

WORD_RE = re.compile(r"[a-z0-9_]+")
CHUNK_CHARS = 700
CHUNK_OVERLAP = 80
MAX_CHUNKS_PER_FILE = 400


@dataclass
class Hit:
    path: str
    text: str
    score: float
    ord: int

    def cite(self) -> str:
        return f"{os.path.basename(self.path)} chunk {self.ord + 1}"


def tokenize(text: str) -> list[str]:
    return WORD_RE.findall(text.lower())


def chunk_text(text: str, size: int = CHUNK_CHARS, overlap: int = CHUNK_OVERLAP) -> list[str]:
    text = text.strip()
    if not text:
        return []
    if len(text) <= size:
        return [text]
    chunks: list[str] = []
    start = 0
    while start < len(text) and len(chunks) < MAX_CHUNKS_PER_FILE:
        end = min(start + size, len(text))
        # Prefer a paragraph boundary near the end of the window.
        if end < len(text):
            window = text[start:end]
            cut = window.rfind("\n\n")
            if cut > size // 2:
                end = start + cut
        chunks.append(text[start:end].strip())
        if end >= len(text):
            break
        start = max(end - overlap, start + 1)
    return [c for c in chunks if c]


def extract_text(path: Path) -> str | None:
    """Return plain text, or None when this format is not supported.

    No guessing: if a PDF has no pdf text extractor available, the caller records
    the file as unsupported instead of indexing binary noise.
    """
    suffix = path.suffix.lower()
    if suffix in TEXT_SUFFIXES:
        try:
            return path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            return None
    if suffix == ".docx":
        try:
            with zipfile.ZipFile(path) as zf:
                with zf.open("word/document.xml") as fh:
                    xml = fh.read().decode("utf-8", "replace")
            return re.sub(r"<[^>]+>", " ", xml)
        except (OSError, KeyError, zipfile.BadZipFile):
            return None
    if suffix == ".pdf":
        # Deliberately minimal: only if poppler's pdftotext is installed.
        # Imported here so the module has no hard dependency on it.
        import shutil
        import subprocess

        exe = shutil.which("pdftotext")
        if not exe:
            return None
        try:
            result = subprocess.run(
                [exe, "-q", "-l", "50", str(path), "-"],
                capture_output=True,
                timeout=20,
                check=False,
            )
            if result.returncode == 0:
                return result.stdout.decode("utf-8", "replace")
        except (OSError, subprocess.SubprocessError):
            return None
    return None


class Indexer:
    def __init__(self, store: Store, broker: Broker, audit: AuditLog) -> None:
        self.store = store
        self.broker = broker
        self.audit = audit

    # -- crawl ------------------------------------------------------------
    def index_paths(self, paths: list[str], grant_id: str, max_files: int = 5000) -> dict[str, int]:
        stats = {"files": 0, "chunks": 0, "denied": 0, "unsupported": 0, "skipped_excluded": 0}
        seen = 0
        for raw in paths:
            # Resolve once: the Broker requires absolute paths, and a relative
            # argument used to grant fine and then index nothing.
            root = Path(raw).resolve()
            walker = [root] if root.is_file() else sorted(root.rglob("*")) if root.is_dir() else []
            for candidate in walker:
                if seen >= max_files:
                    break
                if not candidate.is_file():
                    continue
                seen += 1
                if self.broker.is_excluded(candidate):
                    stats["skipped_excluded"] += 1
                    continue
                try:
                    real = self.broker.check_path(str(candidate), "files:read", want_directory=False)
                except Denial:
                    stats["denied"] += 1
                    continue
                text = extract_text(real)
                if text is None:
                    stats["unsupported"] += 1
                    continue
                chunks = chunk_text(text)
                if not chunks:
                    continue
                mtime = os.path.getmtime(real)
                self.store.execute("DELETE FROM chunks WHERE path = ?", (str(real),))
                for i, chunk in enumerate(chunks):
                    self.store.execute(
                        "INSERT INTO chunks(grant_id, path, ord, text, mtime) VALUES (?,?,?,?,?)",
                        (grant_id, str(real), i, chunk, mtime),
                    )
                stats["files"] += 1
                stats["chunks"] += len(chunks)
        self.audit.record(
            "index.completed",
            grant_id=grant_id,
            files=stats["files"],
            chunks=stats["chunks"],
            denied=stats["denied"],
            unsupported=stats["unsupported"],
        )
        return stats

    # -- retrieval --------------------------------------------------------
    def search(self, query: str, limit: int = 6) -> list[Hit]:
        terms = tokenize(query)
        if not terms:
            return []
        rows = self.store.query(
            "SELECT c.id, c.grant_id, c.path, c.ord, c.text FROM chunks c "
            "JOIN grants g ON g.id = c.grant_id"
        )
        if not rows:
            return []

        docs = [(row["path"], row["ord"], row["text"], tokenize(row["text"])) for row in rows]
        n_docs = len(docs)
        avg_len = sum(len(d[3]) for d in docs) / n_docs or 1.0
        k1, b = 1.5, 0.75

        def idf(term: str) -> float:
            df = sum(1 for d in docs if term in set(d[3]))
            return math.log(1 + (n_docs - df + 0.5) / (df + 0.5))

        scored: list[Hit] = []
        for path, ord_, text, tokens in docs:
            score = 0.0
            counts = {t: tokens.count(t) for t in set(terms)}
            length = len(tokens)
            for term, tf in counts.items():
                if tf == 0:
                    continue
                denom = tf + k1 * (1 - b + b * length / avg_len)
                score += idf(term) * (tf * (k1 + 1)) / denom
            if score > 0:
                scored.append(Hit(path=path, text=text, score=score, ord=ord_))

        scored.sort(key=lambda h: h.score, reverse=True)
        # Re-check the broker at retrieval time: a revocation between crawl and
        # query must not leak a chunk. Denied rows are dropped, not served.
        allowed: list[Hit] = []
        for hit in scored:
            try:
                self.broker.check_path(hit.path, "files:read", want_directory=False)
            except Denial:
                continue
            allowed.append(hit)
            if len(allowed) >= limit:
                break
        self.audit.record("index.search", query_len=len(query), hits=len(allowed))
        return allowed
