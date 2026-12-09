"""The loopback client, tested against a hand-built stub server.

The stub speaks the two response shapes llama-server uses (Content-Length JSON
and chunked SSE), so the parser is proven before a model is loaded. These are
unit tests of the transport; they are not evidence of real inference.
"""

from __future__ import annotations

import json
import socket
import threading
import unittest

from support import ROOT  # noqa: F401  (puts the package on sys.path)

from aether_ai.inference import InferenceUnavailable
from aether_ai.local_server import LocalServerInference
from aether_ai.netguard import LoopbackOnly


class StubServer:
    """Minimal HTTP/1.1 server: returns a fixed body, chunked or sized."""

    def __init__(self, body: bytes, chunked: bool, chunks: int = 1) -> None:
        self.body = body
        self.chunked = chunked
        self.chunks = chunks
        self.requests: list[bytes] = []
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.sock.bind(("127.0.0.1", 0))
        self.sock.listen(4)
        self.port = self.sock.getsockname()[1]
        self.thread = threading.Thread(target=self._serve, daemon=True)

    def start(self) -> "StubServer":
        self.thread.start()
        return self

    def _serve(self) -> None:
        while True:
            try:
                conn, _ = self.sock.accept()
            except OSError:
                return
            with conn:
                data = b""
                while b"\r\n\r\n" not in data:
                    block = conn.recv(4096)
                    if not block:
                        break
                    data += block
                head, _, rest = data.partition(b"\r\n\r\n")
                length = 0
                for line in head.split(b"\r\n"):
                    if line.lower().startswith(b"content-length:"):
                        length = int(line.split(b":")[1])
                while len(rest) < length:
                    block = conn.recv(4096)
                    if not block:
                        break
                    rest += block
                self.requests.append(head + b"\r\n\r\n" + rest)
                if self.chunked:
                    payload = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"
                    step = -(-len(self.body) // max(1, self.chunks))
                    parts = [self.body[i : i + step] for i in range(0, len(self.body), step)]
                    for part in parts:
                        payload += f"{len(part):x}\r\n".encode() + part + b"\r\n"
                    payload += b"0\r\n\r\n"
                else:
                    payload = (
                        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n"
                        + f"Content-Length: {len(self.body)}\r\n\r\n".encode()
                        + self.body
                    )
                conn.sendall(payload)

    def close(self) -> None:
        self.sock.close()


SSE = (
    b'data: {"content":"Hel"}\n\n'
    b'data: {"content":"lo"}\n\n'
    b'data: {"content":"","stop":true}\n\n'
)

COMPLETION = json.dumps(
    {
        "content": "  {\"tool\":\"none\",\"args\":{}}  ",
        "timings": {"predicted_n": 9, "prompt_n": 40, "predicted_per_second": 21.5},
    }
).encode()


class TestClientParsing(unittest.TestCase):
    def _client(self, server: StubServer) -> LocalServerInference:
        return LocalServerInference(port=server.port, timeout=5)

    def test_non_streaming_json(self) -> None:
        server = StubServer(COMPLETION, chunked=False).start()
        try:
            completion = self._client(server).complete("prompt")
        finally:
            server.close()
        self.assertEqual(completion.text, '{"tool":"none","args":{}}')
        self.assertEqual(completion.tokens, 9)
        self.assertAlmostEqual(completion.tok_per_s, 21.5, places=1)

    def test_streaming_chunked_sse(self) -> None:
        server = StubServer(SSE, chunked=True, chunks=3).start()
        try:
            pieces = list(self._client(server).stream("prompt"))
        finally:
            server.close()
        self.assertEqual("".join(pieces), "Hello")

    def test_request_is_one_json_post(self) -> None:
        server = StubServer(COMPLETION, chunked=False).start()
        try:
            self._client(server).complete("hello", grammar="root ::= \"a\"")
        finally:
            server.close()
        raw = server.requests[0]
        self.assertTrue(raw.startswith(b"POST /completion HTTP/1.1"))
        body = json.loads(raw.split(b"\r\n\r\n", 1)[1])
        self.assertEqual(body["grammar"], 'root ::= "a"')
        self.assertEqual(body["stream"], False)

    def test_reachable_only_through_loopback(self) -> None:
        server = StubServer(COMPLETION, chunked=False).start()
        try:
            with LoopbackOnly() as guard:
                self._client(server).complete("p")
            self.assertEqual(guard.violations, [])
        finally:
            server.close()


class TestHostGuard(unittest.TestCase):
    def test_remote_host_is_refused(self) -> None:
        for host in ("10.0.0.5", "example.org", "0.0.0.0", "192.168.1.1"):
            with self.assertRaises(InferenceUnavailable):
                LocalServerInference(host=host)

    def test_loopback_hosts_accepted(self) -> None:
        for host in ("127.0.0.1", "::1", "localhost"):
            self.assertEqual(LocalServerInference(host=host).host, host)

    def test_missing_server_raises_instead_of_falling_back(self) -> None:
        client = LocalServerInference(port=1, timeout=1)
        with self.assertRaises(InferenceUnavailable):
            client.complete("prompt")


class TestNetGuard(unittest.TestCase):
    def test_blocks_remote_connect(self) -> None:
        with LoopbackOnly() as guard:
            with self.assertRaises(OSError):
                socket.socket().connect(("93.184.216.34", 80))
        self.assertEqual(len(guard.violations), 1)

    def test_blocks_dns(self) -> None:
        with LoopbackOnly() as guard:
            with self.assertRaises(OSError):
                socket.getaddrinfo("example.org", 80)
        self.assertEqual(guard.violations, ["dns:example.org"])

    def test_restores_after_exit(self) -> None:
        original = socket.socket.connect
        with LoopbackOnly():
            pass
        self.assertIs(socket.socket.connect, original)


if __name__ == "__main__":
    unittest.main(verbosity=2)
