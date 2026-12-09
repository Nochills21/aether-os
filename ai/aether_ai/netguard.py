"""Process-level network guard.

The design claim is that inference needs no outbound network. Rather than assert
it, a run can install this guard: any connect or DNS lookup to a non-loopback
address raises, and every attempt is recorded. If the local model path needed the
network, the run would fail instead of silently succeeding.

This is not a firewall. It stops code in *this* process from opening a socket;
it cannot sandbox a child process. The round-trip script records that limit.
"""

from __future__ import annotations

import socket

LOOPBACK = {"127.0.0.1", "::1", "localhost"}


class LoopbackOnly:
    """Blocks non-loopback sockets for the duration of the with-block."""

    def __init__(self) -> None:
        self.violations: list[str] = []
        self._saved: list[tuple[str, object]] = []

    def __enter__(self) -> "LoopbackOnly":
        saved_connect = socket.socket.connect
        saved_connect_ex = socket.socket.connect_ex
        saved_getaddrinfo = socket.getaddrinfo
        self._saved = [
            ("connect", saved_connect),
            ("connect_ex", saved_connect_ex),
            ("getaddrinfo", saved_getaddrinfo),
        ]

        def check(address) -> None:
            host = address[0] if isinstance(address, tuple) else str(address)
            if host in LOOPBACK:
                return
            self.violations.append(str(address))
            raise OSError(f"outbound network blocked by guard: {address}")

        def connect(sock, address):
            check(address)
            return saved_connect(sock, address)

        def connect_ex(sock, address):
            check(address)
            return saved_connect_ex(sock, address)

        def getaddrinfo(host, *args, **kwargs):
            if host not in LOOPBACK and host not in (None, ""):
                self.violations.append(f"dns:{host}")
                raise OSError(f"dns blocked by guard: {host}")
            return saved_getaddrinfo(host, *args, **kwargs)

        socket.socket.connect = connect  # type: ignore[assignment]
        socket.socket.connect_ex = connect_ex  # type: ignore[assignment]
        socket.getaddrinfo = getaddrinfo  # type: ignore[assignment]
        return self

    def __exit__(self, *exc) -> None:
        for name, original in self._saved:
            if name == "connect":
                socket.socket.connect = original  # type: ignore[assignment]
            elif name == "connect_ex":
                socket.socket.connect_ex = original  # type: ignore[assignment]
            else:
                socket.getaddrinfo = original  # type: ignore[assignment]
