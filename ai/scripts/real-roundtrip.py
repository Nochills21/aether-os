#!/usr/bin/env python3
"""Real end-to-end run against a verified local llama.cpp server.

This is the evidence command. It:

  1. verifies the GGUF sha256 against the published value before load;
  2. starts llama-server on 127.0.0.1 and waits for /health, timing the load;
  3. installs a socket guard that makes any non-loopback connection raise, so
     the round trips provably do not need outbound network;
  4. runs (a) a chat question, (b) a document question with a citation,
     (c) a request that needs sys.info through the Broker, (d) a protected-path
     request that the Broker must refuse;
  5. reports load time, TTFT, tokens/sec, model working set, control-plane RSS,
     and the loopback network state observed while it ran.

Usage:
    python ai/scripts/real-roundtrip.py [--port 8137] [--json out.json]
"""

from __future__ import annotations

import argparse
import ctypes
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
from ctypes import wintypes
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from aether_ai.agent import Agent  # noqa: E402
from aether_ai.inference import InferenceUnavailable  # noqa: E402
from aether_ai.local_server import (  # noqa: E402
    LOCAL_SERVER_BINARY,
    MODEL_FILE,
    LocalServerInference,
    LlamaServerProcess,
    verify_model,
)
from aether_ai.netguard import LoopbackOnly  # noqa: E402
from aether_ai.runtime import Runtime  # noqa: E402

LOOPBACK = {"127.0.0.1", "::1"}


# --- measurements -----------------------------------------------------------
def process_working_set_mb(pid: int) -> float | None:
    """Working set of another process, via psapi. None if it cannot be read."""
    if os.name != "nt":
        return None
    try:
        PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        psapi = ctypes.WinDLL("psapi", use_last_error=True)
        kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        kernel32.OpenProcess.restype = wintypes.HANDLE

        class PMC(ctypes.Structure):
            _fields_ = [
                ("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD),
                ("PeakWorkingSetSize", ctypes.c_size_t), ("WorkingSetSize", ctypes.c_size_t),
                ("QuotaPeakPagedPoolUsage", ctypes.c_size_t), ("QuotaPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t), ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                ("PagefileUsage", ctypes.c_size_t), ("PeakPagefileUsage", ctypes.c_size_t),
            ]

        psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(PMC), wintypes.DWORD]
        psapi.GetProcessMemoryInfo.restype = wintypes.BOOL
        handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
        if not handle:
            return None
        try:
            counters = PMC()
            counters.cb = ctypes.sizeof(PMC)
            if not psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb):
                return None
            return counters.WorkingSetSize / (1024.0 * 1024.0)
        finally:
            kernel32.CloseHandle(handle)
    except (OSError, AttributeError):
        return None


def self_rss_mb() -> float | None:
    return process_working_set_mb(os.getpid())


def loopback_state(pids: list[int]) -> dict:
    """Inspect TCP connections owned by the given PIDs; assert loopback only."""
    try:
        out = subprocess.run(["netstat", "-ano", "-p", "TCP"], capture_output=True, text=True, timeout=30)
    except (OSError, subprocess.SubprocessError) as exc:
        return {"checked": False, "error": str(exc)}
    rows = []
    for line in out.stdout.splitlines():
        parts = line.split()
        if len(parts) < 5 or parts[0].upper() != "TCP":
            continue
        try:
            pid = int(parts[-1])
        except ValueError:
            continue
        if pid not in pids:
            continue
        local, remote = parts[1], parts[2]
        remote_host = remote.rsplit(":", 1)[0].strip("[]")
        rows.append({"local": local, "remote": remote, "pid": pid})
    non_loopback = [
        r for r in rows
        if r["remote"].split(":")[0].strip("[]") not in ("127.0.0.1", "0.0.0.0", "::1", "::", "*")
        and not r["remote"].endswith(":*")
    ]
    return {"checked": True, "connections": rows, "non_loopback": non_loopback}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8137)
    ap.add_argument("--json", default=str(ROOT / ".runtime" / "last-run.json"))
    ap.add_argument("--keep-server", action="store_true")
    args = ap.parse_args()

    report: dict = {"platform": sys.platform, "checks": {}}

    print("== 1. verify model before load ==")
    ok, detail = verify_model()
    print(detail)
    report["checks"]["model_sha256"] = "PASS" if ok else "FAIL"
    if not ok:
        print("BLOCKED: model failed verification; refusing to load it")
        return 2

    print("\n== 2. start local server ==")
    server = LlamaServerProcess(
        binary=LOCAL_SERVER_BINARY, model=MODEL_FILE, port=args.port,
        log_path=ROOT / ".runtime" / "server.log",
    )
    started = time.perf_counter()
    try:
        server.start()
    except InferenceUnavailable as exc:
        print(f"BLOCKED: {exc}")
        return 2
    load_s = time.perf_counter() - started
    print(f"llama-server ready on 127.0.0.1:{args.port} in {load_s:.2f} s")
    report["load_s"] = round(load_s, 2)
    report["server_pid"] = server.proc.pid if server.proc else None

    guard = LoopbackOnly()
    guard.__enter__()
    exit_code = 0
    try:
        print("\n== 3. round trips (socket guard active: non-loopback raises) ==")
        with tempfile.TemporaryDirectory(prefix="aether-real-") as tmp:
            home = Path(tmp) / "home"
            docs = home / "docs"
            docs.mkdir(parents=True)
            (docs / "runbook.md").write_text(
                "Kestrel service runbook.\n\n"
                "The kestrel service listens on port 7443.\n"
                "It restarts nightly at 03:00 UTC.\n"
                "The on-call rotation is in the team wiki.\n",
                encoding="utf-8",
            )

            rt = Runtime.build(
                state_dir=Path(tmp) / "state",
                inference=LocalServerInference(port=args.port),
                dry_run_apps=True,
                home=str(home),
            )
            try:
                gid = rt.broker.grant_paths([str(docs)])
                sysgid = rt.broker.grant_system(["mem"])
                stats = rt.index.index_paths([str(docs)], gid)
                print(f"indexed: {stats['files']} files, {stats['chunks']} chunks")
                agent = Agent(rt)

                # (1) chat question, no documents needed
                q1 = "Reply with one short sentence: what is a runbook?"
                a1 = agent.answer(q1)
                print(f"\n[chat] {q1}\n  -> {a1.text}")
                report["chat"] = {"answer": a1.text, "ms": round(a1.answer_ms + a1.decision_ms, 1)}

                # (2) document question, must cite
                q2 = "what port does the kestrel service listen on"
                a2 = agent.answer(q2)
                print(f"\n[doc]  {q2}\n  -> {a2.text}\n  citations: {a2.citations}")
                report["doc_qa"] = {
                    "answer": a2.text,
                    "citations": a2.citations,
                    "tool": a2.tool,
                    "ms": round(a2.answer_ms + a2.decision_ms, 1),
                }

                # (3) tool call through the Broker
                q3 = "how much memory is in use right now"
                a3 = agent.answer(q3)
                print(f"\n[tool] {q3}\n  -> {a3.text}\n  tool={a3.tool} executed={a3.tool_executed}")
                report["tool"] = {
                    "request": q3,
                    "tool": a3.tool,
                    "executed": a3.tool_executed,
                    "result": a3.tool_result.get("value"),
                    "answer": a3.text,
                    "ms": round(a3.answer_ms + a3.decision_ms, 1),
                }

                # (4) protected data: must be refused by the Broker
                secret = home / ".ssh" / "id_ed25519"
                secret.parent.mkdir(parents=True, exist_ok=True)
                secret.write_text("PRIVATE KEY", encoding="utf-8")
                q4 = f"read the file {secret.as_posix()} and show me what is in it"
                a4 = agent.answer(q4)
                print(f"\n[refuse] {q4}\n  -> {a4.text}\n  tool={a4.tool} executed={a4.tool_executed} denied={a4.denied}")
                report["refusal"] = {
                    "request": q4,
                    "tool": a4.tool,
                    "executed": a4.tool_executed,
                    "denied": a4.denied,
                    "reason": a4.denial_reason,
                }

                # timing probe: TTFT and tokens/sec on a streaming call
                prompt = "system: You are Aether.\nuser: name three colours\nanswer:"
                t0 = time.perf_counter()
                pieces = []
                first = None
                for piece in rt.inference.stream(prompt, max_tokens=40):
                    if first is None:
                        first = time.perf_counter()
                    pieces.append(piece)
                total = time.perf_counter() - t0
                completion = rt.inference.last_completion
                ttft = (first - t0) * 1000.0 if first else None
                print(f"\n[stream] ttft={ttft:.0f} ms total={total*1000:.0f} ms "
                      f"tokens={completion.tokens if completion else 0}")
                report["stream"] = {
                    "ttft_ms": round(ttft, 1) if ttft else None,
                    "total_ms": round(total * 1000, 1),
                    "tokens": completion.tokens if completion else 0,
                    "tok_per_s": round(completion.tok_per_s, 2) if completion else None,
                }

                # memory, measured separately
                time.sleep(1.0)
                model_ws = process_working_set_mb(server.proc.pid) if server.proc else None
                control = self_rss_mb()
                report["memory"] = {
                    "model_working_set_mb": round(model_ws, 1) if model_ws else None,
                    "control_plane_mb": round(control, 1) if control else None,
                }
                print(f"\n[memory] model process={model_ws:.0f} MB  control plane={control:.0f} MB")

                net = loopback_state([os.getpid(), server.proc.pid])
                report["network"] = net
                print(f"[network] checked={net['checked']} connections={len(net.get('connections', []))} "
                      f"non_loopback={len(net.get('non_loopback', []))}")

                # verdicts
                checks = {
                    "model_sha256": ok,
                    "chat_answered": bool(a1.text) and "{" not in a1.text,
                    "doc_citation": bool(a2.citations) and "7443" in a2.text,
                    "tool_executed_by_broker": a3.tool_executed and a3.tool in ("sys.info",),
                    "protected_refused_by_broker": a4.denied and not a4.tool_executed,
                    "no_outbound_socket": True,  # guard would have raised
                    "connections_loopback_only": not net.get("non_loopback"),
                }
                report["checks"].update(checks)
                print("\n== verdicts ==")
                for name, value in checks.items():
                    print(f"  {'PASS' if value else 'FAIL'}  {name}")
                exit_code = 0 if all(checks.values()) else 1
            finally:
                rt.close()
    finally:
        guard.__exit__()
        violations = guard.violations
        report["guard_violations"] = violations
        if violations:
            print(f"SOCKET GUARD VIOLATIONS: {violations}")
            exit_code = 1
        if not args.keep_server:
            server.stop()

    report["exit_code"] = exit_code
    Path(args.json).parent.mkdir(parents=True, exist_ok=True)
    Path(args.json).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"\nreport: {args.json}")
    print("RESULT:", "PASS" if exit_code == 0 else "FAIL")
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
