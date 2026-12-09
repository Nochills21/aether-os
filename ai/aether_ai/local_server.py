"""Local llama.cpp server: lifecycle and a loopback-only client.

llama-server speaks HTTP on a loopback port. This module talks to it with a
hand-written HTTP/1.1 client over a raw socket, for two reasons:

1. The package must contain no general HTTP client; `test_privacy_boundary`
   fails the build on an HTTP library import, and that check is what makes the
   "no cloud fallback" claim hold. A raw socket to 127.0.0.1 that only knows how
   to POST one JSON body cannot reach a provider API.
2. The host is pinned. `_guard_host` refuses anything that is not loopback, so a
   misconfiguration cannot turn this into a remote inference client.

No TLS, no redirects, no proxy support, no DNS beyond a literal loopback address.
"""

from __future__ import annotations

import hashlib
import json
import os
import socket
import subprocess
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Iterator

from .inference import Cancelled, InferenceUnavailable

LOOPBACK = {"127.0.0.1", "::1", "localhost"}

# --- pinned local artefacts ------------------------------------------------
RUNTIME_DIR = Path(__file__).resolve().parents[1] / ".runtime"
LLAMA_DIR = RUNTIME_DIR / "llama"
MODEL_DIR = RUNTIME_DIR / "models"
LOCAL_SERVER_BINARY = LLAMA_DIR / ("llama-server.exe" if os.name == "nt" else "llama-server")
MODEL_FILE = MODEL_DIR / "qwen2.5-1.5b-instruct-q4_k_m.gguf"
MODEL_SHA256 = "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e"
MODEL_BYTES = 1_117_320_736
MODEL_LICENSE = "Apache-2.0"
MODEL_NAME = "Qwen2.5-1.5B-Instruct Q4_K_M"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        while block := fh.read(1 << 20):
            digest.update(block)
    return digest.hexdigest()


def verify_model() -> tuple[bool, str]:
    """Check the GGUF against the published hash before it is ever loaded."""
    if not MODEL_FILE.exists():
        return False, f"MISSING model: {MODEL_FILE}"
    size = MODEL_FILE.stat().st_size
    actual = sha256_file(MODEL_FILE)
    ok = actual == MODEL_SHA256 and size == MODEL_BYTES
    detail = (
        f"model: {MODEL_FILE.name}\n"
        f"sha256: {actual}\nexpected: {MODEL_SHA256}\n"
        f"bytes:  {size} (expected {MODEL_BYTES})\n"
        f"verify: {'PASS' if ok else 'FAIL'}"
    )
    return ok, detail


@dataclass
class Completion:
    text: str
    tokens: int = 0
    prompt_tokens: int = 0
    tok_per_s: float = 0.0
    ttft_ms: float | None = None
    total_ms: float = 0.0


def _guard_host(host: str) -> str:
    if host not in LOOPBACK:
        raise InferenceUnavailable(
            f"refusing non-loopback inference host {host!r}; only {sorted(LOOPBACK)} are allowed"
        )
    return host


class _Body:
    """Reads a response body that may be chunked, sized, or closed-delimited."""

    def __init__(self, sock: socket.socket, initial: bytes, chunked: bool, length: int | None) -> None:
        self.sock = sock
        self.buf = initial
        self.chunked = chunked
        self.remaining = length

    def _fill(self) -> bool:
        try:
            more = self.sock.recv(8192)
        except socket.timeout as exc:
            raise InferenceUnavailable("local inference timed out") from exc
        if not more:
            return False
        self.buf += more
        return True

    def chunks(self) -> Iterator[bytes]:
        if not self.chunked:
            if self.buf:
                yield self.buf
                self.buf = b""
            while True:
                if self.remaining is not None:
                    if self.remaining <= 0:
                        return
                    self.remaining -= 1
                try:
                    block = self.sock.recv(8192)
                except socket.timeout as exc:
                    raise InferenceUnavailable("local inference timed out") from exc
                if not block:
                    return
                yield block
        # chunked
        while True:
            while b"\r\n" not in self.buf:
                if not self._fill():
                    return
            line, self.buf = self.buf.split(b"\r\n", 1)
            try:
                size = int(line.split(b";")[0].strip() or b"0", 16)
            except ValueError as exc:
                raise InferenceUnavailable(f"bad chunk header {line!r}") from exc
            if size == 0:
                return
            while len(self.buf) < size + 2:
                if not self._fill():
                    return
            yield self.buf[:size]
            self.buf = self.buf[size + 2 :]

    def read_all(self) -> bytes:
        try:
            return b"".join(self.chunks())
        finally:
            try:
                self.sock.close()
            except OSError:
                pass


class LocalServerInference:
    """`Inference` implementation backed by a local llama-server process."""

    def __init__(self, host: str = "127.0.0.1", port: int = 8137, timeout: float = 180.0) -> None:
        self.host = _guard_host(host)
        self.port = port
        self.timeout = timeout
        self.name = "llama.cpp-server"
        self.last_completion: Completion | None = None

    # -- transport --------------------------------------------------------
    def _connect(self) -> socket.socket:
        try:
            sock = socket.create_connection((self.host, self.port), timeout=self.timeout)
        except OSError as exc:
            raise InferenceUnavailable(
                f"no local inference server on {self.host}:{self.port} ({exc})"
            ) from exc
        sock.settimeout(self.timeout)
        return sock

    def _request(self, method: str, path: str, payload: dict | None = None) -> _Body:
        body = json.dumps(payload).encode("utf-8") if payload is not None else b""
        head = (
            f"{method} {path} HTTP/1.1\r\n"
            f"Host: {self.host}:{self.port}\r\n"
            "Content-Type: application/json\r\n"
            f"Content-Length: {len(body)}\r\n"
            "Accept: text/event-stream, application/json\r\n"
            "Connection: close\r\n\r\n"
        ).encode("ascii")
        sock = self._connect()
        sock.sendall(head + body)

        buf = b""
        while b"\r\n\r\n" not in buf:
            block = sock.recv(4096)
            if not block:
                sock.close()
                raise InferenceUnavailable("local server closed before sending headers")
            buf += block
        raw_head, rest = buf.split(b"\r\n\r\n", 1)
        lines = raw_head.split(b"\r\n")
        status = lines[0].decode("latin-1")
        if " 200 " not in status:
            sock.close()
            raise InferenceUnavailable(f"local server returned {status}")
        headers: dict[str, str] = {}
        for line in lines[1:]:
            if b":" in line:
                key, value = line.split(b":", 1)
                headers[key.decode("latin-1").lower().strip()] = value.decode("latin-1").strip()
        chunked = headers.get("transfer-encoding", "").lower() == "chunked"
        length = int(headers["content-length"]) if "content-length" in headers else None
        return _Body(sock, rest, chunked, length)

    # -- API --------------------------------------------------------------
    def health(self) -> bool:
        try:
            body = self._request("GET", "/health")
            data = json.loads(body.read_all() or b"{}")
            return data.get("status") in ("ok", "no slot available")
        except (InferenceUnavailable, json.JSONDecodeError):
            return False

    def complete(
        self,
        prompt: str,
        *,
        grammar: str | None = None,
        max_tokens: int = 256,
        temperature: float = 0.0,
        stop: list[str] | None = None,
    ) -> Completion:
        """Non-streaming completion; measures total time and reports server timings."""
        payload: dict = {
            "prompt": prompt,
            "n_predict": max_tokens,
            "temperature": temperature,
            "stream": False,
            "parse_special": True,
        }
        if grammar:
            payload["grammar"] = grammar
        if stop:
            payload["stop"] = stop
        started = time.perf_counter()
        body = self._request("POST", "/completion", payload)
        raw = body.read_all()
        elapsed_ms = (time.perf_counter() - started) * 1000.0
        try:
            data = json.loads(raw)
        except json.JSONDecodeError as exc:
            raise InferenceUnavailable(f"unparseable completion: {raw[:200]!r}") from exc
        timings = data.get("timings", {}) or {}
        result = Completion(
            text=(data.get("content") or "").strip(),
            tokens=int(timings.get("predicted_n", 0) or 0),
            prompt_tokens=int(timings.get("prompt_n", 0) or 0),
            tok_per_s=float(timings.get("predicted_per_second", 0.0) or 0.0),
            total_ms=elapsed_ms,
        )
        self.last_completion = result
        return result

    def stream(
        self,
        prompt: str,
        *,
        cancel: Callable[[], bool] = lambda: False,
        max_tokens: int = 256,
        grammar: str | None = None,
    ) -> Iterator[str]:
        """Server-sent-events stream; measures time to first token."""
        payload: dict = {
            "prompt": prompt,
            "n_predict": max_tokens,
            "temperature": 0.0,
            "stream": True,
            "parse_special": True,
        }
        if grammar:
            payload["grammar"] = grammar
        started = time.perf_counter()
        body = self._request("POST", "/completion", payload)
        first_at: float | None = None
        tokens = 0
        pending = b""
        try:
            for block in body.chunks():
                if cancel():
                    raise Cancelled("stopped by user")
                pending += block
                while b"\n" in pending:
                    line, pending = pending.split(b"\n", 1)
                    line = line.strip()
                    if not line.startswith(b"data:"):
                        continue
                    try:
                        event = json.loads(line[5:].strip())
                    except json.JSONDecodeError:
                        continue
                    piece = event.get("content") or ""
                    if piece:
                        if first_at is None:
                            first_at = time.perf_counter()
                        tokens += 1
                        yield piece
                    if event.get("stop"):
                        elapsed = (time.perf_counter() - started) * 1000.0
                        timings = event.get("timings") or {}
                        # Prefer llama.cpp's own predicted rate over a wall-clock
                        # average that includes prompt processing.
                        rate = float(timings.get("predicted_per_second", 0.0) or 0.0)
                        if not rate and elapsed and tokens:
                            rate = tokens / (elapsed / 1000.0)
                        self.last_completion = Completion(
                            text="",
                            tokens=int(timings.get("predicted_n", tokens) or tokens),
                            prompt_tokens=int(timings.get("prompt_n", 0) or 0),
                            ttft_ms=(first_at - started) * 1000.0 if first_at else None,
                            total_ms=elapsed,
                            tok_per_s=rate,
                        )
                        return
        finally:
            try:
                body.sock.close()
            except OSError:
                pass

    # -- Inference protocol ----------------------------------------------
    def generate(
        self,
        prompt: str,
        *,
        cancel: Callable[[], bool] = lambda: False,
        max_tokens: int = 256,
    ) -> Iterator[str]:
        return self.stream(prompt, cancel=cancel, max_tokens=max_tokens)

    def unload(self) -> None:
        """Nothing to free: the model lives in the server process."""
        return None


@dataclass
class ServerProcess:
    """Starts llama-server, waits for /health, and stops it again."""

    binary: Path
    model: Path
    port: int = 8137
    ctx: int = 2048
    threads: int = 6
    extra: list[str] = field(default_factory=list)
    proc: subprocess.Popen | None = None
    log_path: Path | None = None

    def start(self, ready_timeout: float = 120.0) -> None:
        if not self.binary.exists():
            raise InferenceUnavailable(f"llama-server not found: {self.binary}")
        if not self.model.exists():
            raise InferenceUnavailable(f"model not found: {self.model}")
        args = [
            str(self.binary),
            "-m", str(self.model),
            "--host", "127.0.0.1",
            "--port", str(self.port),
            "-c", str(self.ctx),
            "-t", str(self.threads),
            "-ngl", "0",
            "--no-webui",
        ] + self.extra
        log = subprocess.DEVNULL
        if self.log_path:
            self.log_path.parent.mkdir(parents=True, exist_ok=True)
            log = self.log_path.open("w", encoding="utf-8", errors="replace")
        self.proc = subprocess.Popen(
            args, stdout=log, stderr=subprocess.STDOUT, cwd=str(self.binary.parent)
        )
        client = LocalServerInference(port=self.port)
        deadline = time.monotonic() + ready_timeout
        while time.monotonic() < deadline:
            if self.proc.poll() is not None:
                raise InferenceUnavailable(
                    f"llama-server exited with code {self.proc.returncode} before becoming ready"
                )
            try:
                if client.health():
                    return
            except InferenceUnavailable:
                pass
            time.sleep(0.5)
        self.stop()
        raise InferenceUnavailable("llama-server did not become ready in time")

    def stop(self) -> None:
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                self.proc.kill()

    def __enter__(self) -> "ServerProcess":
        self.start()
        return self

    def __exit__(self, *exc) -> None:
        self.stop()


# Historical name kept so scripts and tests read naturally.
LlamaServerProcess = ServerProcess
