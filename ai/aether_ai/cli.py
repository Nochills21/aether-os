"""`aether` - the user-facing surface.

Every command renders facts from the runtime. Nothing here claims a capability
the runtime does not have: `dashboard` shows BLOCKED/NOT IMPLEMENTED for screen
control and voice because those modules do not exist yet.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import time

from . import __version__, feature_state
from .agent import Agent
from .broker import Denial
from .inference import Cancelled, InferenceUnavailable, scan_injection
from .planner import Planner
from .policy import Risk
from .runtime import Runtime
from .theme import load_palette

EXIT_OK = 0
EXIT_USAGE = 2
EXIT_DENIED = 3


def _out(text: str = "") -> None:
    print(text)


def _json(obj) -> None:
    print(json.dumps(obj, indent=2, default=str))


def cmd_doctor(rt: Runtime, args, ui) -> int:
    from .inference import FakeInference

    model = rt.models.status()
    checks = [
        ("runtime", "IMPLEMENTED", "control plane is running"),
        ("local-inference", "BLOCKED" if isinstance(rt.inference, FakeInference) else "IMPLEMENTED",
         "no llama.cpp socket found" if isinstance(rt.inference, FakeInference) else f"{rt.inference.name} socket present"),
        ("model", "IMPLEMENTED" if model["loaded"] else "NOT LOADED", f"{model['ram_mb']} MB when loaded"),
        ("screen-control", feature_state("screen-control"), "needs a compositor capability; the COSMIC portal has no RemoteDesktop interface"),
        ("voice", feature_state("voice"), "whisper.cpp + Piper not bundled in V1"),
        ("memory", feature_state("memory"), f"opt-in; currently {'on' if rt.memory.enabled else 'off'}"),
        ("file-write-tools", feature_state("file-write-tools"), "V1 has no write tools by design"),
    ]
    _out(ui.primary(f"Aether AI {__version__}"))
    for name, state, detail in checks:
        paint = ui.success if state in ("IMPLEMENTED",) else ui.muted
        _out(f"  {name:<18} {paint(state):<16} {detail}")
    _out()
    _out(f"state: {rt.paths.state}")
    _out(f"models: {rt.paths.models}")
    return EXIT_OK


def cmd_grant(rt: Runtime, args, ui) -> int:
    try:
        if args.what == "paths":
            gid = rt.broker.grant_paths(args.values)
            _out(ui.success(f"granted read access: {gid}"))
        elif args.what == "system":
            metrics = None if "all" in args.values else args.values
            gid = rt.broker.grant_system(metrics) if metrics else rt.broker.grant_system()
            _out(ui.success(f"granted system metrics: {gid}"))
        else:
            gid = rt.broker.grant_apps(args.values)
            _out(ui.success(f"granted app launch: {gid}"))
    except Denial as exc:
        _out(ui.danger(f"refused: {exc}"))
        return EXIT_DENIED
    return EXIT_OK


def cmd_grants(rt: Runtime, args, ui) -> int:
    grants = rt.broker.grants()
    if args.json:
        _json([{"id": g.id, "capability": g.capability, "roots": g.roots, "apps": g.apps} for g in grants])
        return EXIT_OK
    if not grants:
        _out(ui.muted("no grants. the assistant can read nothing until you grant a folder."))
        return EXIT_OK
    for g in grants:
        target = ", ".join(g.roots) or ", ".join(g.apps) or ", ".join(g.metrics)
        _out(f"{g.id}  {g.capability:<14} {target}")
    return EXIT_OK


def cmd_revoke(rt: Runtime, args, ui) -> int:
    removed = rt.broker.revoke(args.grant_id)
    if removed["grants"] == 0:
        _out(ui.danger("no such grant"))
        return EXIT_DENIED
    _out(ui.success(f"revoked {args.grant_id}: " + ", ".join(f"{k}={v}" for k, v in removed.items())))
    return EXIT_OK


def cmd_exclude(rt: Runtime, args, ui) -> int:
    rt.broker.add_exclusion(args.kind, args.pattern)
    rt.audit.record("exclusion.added", kind=args.kind, pattern_len=len(args.pattern))
    _out(ui.success(f"excluded {args.kind}: {args.pattern}"))
    return EXIT_OK


def cmd_index(rt: Runtime, args, ui) -> int:
    # An index needs a grant first; granting is the user's act, not the model's.
    try:
        gid = rt.broker.grant_paths(args.paths)
    except Denial as exc:
        _out(ui.danger(f"refused: {exc}"))
        return EXIT_DENIED
    stats = rt.index.index_paths(args.paths, gid)
    _out(f"indexed {stats['files']} files, {stats['chunks']} chunks "
         f"({stats['denied']} denied, {stats['skipped_excluded']} excluded, {stats['unsupported']} unsupported)")
    _out(ui.muted(f"grant {gid}"))
    return EXIT_OK


def cmd_search(rt: Runtime, args, ui) -> int:
    hits = rt.index.search(args.query, limit=args.limit)
    if args.json:
        _json([{"path": h.path, "chunk": h.ord + 1, "score": h.score} for h in hits])
        return EXIT_OK
    if not hits:
        _out(ui.muted("no matches"))
        return EXIT_OK
    for h in hits:
        _out(f"{ui.accent(os.path.basename(h.path))}  chunk {h.ord + 1}  {h.score:.2f}")
        _out(ui.muted("  " + h.text[:160].replace("\n", " ")))
    return EXIT_OK


def cmd_ask(rt: Runtime, args, ui) -> int:
    if args.json:
        result = rt.registry.invoke(rt.ctx, "docs.ask", {"question": args.question})
        _json(result.data)
        return EXIT_OK if result.ok else 1
    result = rt.registry.invoke(rt.ctx, "docs.ask", {"question": args.question})
    if not result.ok:
        _out(ui.danger(result.message))
        return EXIT_DENIED
    _out(result.data.get("answer", result.message))
    if result.data.get("citations"):
        _out()
        _out(ui.muted("sources: " + ", ".join(result.data["citations"])))
    if result.data.get("injection_warnings"):
        _out(ui.danger("warning: a document contains instruction-shaped text:"))
        for warning in result.data["injection_warnings"]:
            _out(ui.muted(f"  - {warning}"))
    return EXIT_OK


def _remember(rt: Runtime, role: str, text: str) -> None:
    rt.store.execute("INSERT INTO messages(at, role, text) VALUES (?,?,?)", (time.time(), role, text))


def _chat_once(rt: Runtime, question: str, ui) -> int:
    """One turn: ask, answer, persist both rows, exit. Never reads stdin."""
    _remember(rt, "user", question)
    result = rt.registry.invoke(rt.ctx, "docs.ask", {"question": question})
    if not result.ok:
        _out(ui.danger(result.message))
        return EXIT_DENIED
    answer = result.data.get("answer", result.message)
    _out(answer)
    if result.data.get("citations"):
        _out(ui.muted("sources: " + ", ".join(result.data["citations"])))
    if result.data.get("injection_warnings"):
        _out(ui.danger("warning: a document contains instruction-shaped text:"))
        for warning in result.data["injection_warnings"]:
            _out(ui.muted(f"  - {warning}"))
    _remember(rt, "assistant", answer)
    return EXIT_OK


def cmd_chat(rt: Runtime, args, ui) -> int:
    """One message with --once, otherwise an interactive loop. Ctrl-D exits."""
    if args.once:
        return _chat_once(rt, args.once, ui)
    _out(ui.primary("Aether") + ui.muted("  /quit to exit, Ctrl-C to stop generation"))
    if rt.degraded:
        _out(ui.muted("no local model installed: answers will say so instead of guessing"))
    while True:
        try:
            line = input(ui.accent("you> ")).strip()
        except (EOFError, KeyboardInterrupt):
            _out()
            return EXIT_OK
        if not line:
            continue
        if line in ("/quit", "/exit"):
            return EXIT_OK
        if line == "/stop":
            _out(ui.muted("nothing running"))
            continue
        _remember(rt, "user", line)

        start = time.time()
        try:
            result = rt.registry.invoke(rt.ctx, "docs.ask", {"question": line})
        except KeyboardInterrupt:
            _out(ui.muted("\n[stopped]"))
            continue
        elapsed = (time.time() - start) * 1000
        _out(ui.primary("aether> ") + result.data.get("answer", result.message))
        if result.data.get("citations"):
            _out(ui.muted("  sources: " + ", ".join(result.data["citations"])))
        if result.data.get("injection_warnings"):
            _out(ui.danger("  warning: document contains instruction-shaped text"))
        _out(ui.muted(f"  {elapsed:.0f} ms"))
        _remember(rt, "assistant", result.data.get("answer", result.message))


def cmd_act(rt: Runtime, args, ui) -> int:
    """One agent turn: retrieve, one constrained tool call, grounded answer."""
    answer = Agent(rt).answer(args.request)
    if args.json:
        _json({
            "answer": answer.text,
            "citations": answer.citations,
            "tool": answer.tool,
            "tool_executed": answer.tool_executed,
            "denied": answer.denied,
            "denial_reason": answer.denial_reason,
            "tool_result": answer.tool_result,
            "decision_ms": round(answer.decision_ms, 1),
            "answer_ms": round(answer.answer_ms, 1),
        })
        return EXIT_DENIED if answer.denied else EXIT_OK
    _out(answer.text)
    if answer.citations:
        _out()
        _out(ui.muted("sources: " + ", ".join(answer.citations)))
    if answer.tool:
        state = "denied" if answer.denied else ("ran" if answer.tool_executed else "not run")
        _out(ui.muted(f"tool: {answer.tool} ({state})"))
    return EXIT_DENIED if answer.denied else EXIT_OK


def cmd_remind(rt: Runtime, args, ui) -> int:
    result = rt.registry.invoke(rt.ctx, "reminder.create",
                                {"text": args.text, "at": args.at, "zone": args.zone})
    _out(result.message if result.ok else ui.danger(result.message))
    return EXIT_OK if result.ok else EXIT_DENIED


def cmd_reminders(rt: Runtime, args, ui) -> int:
    now = time.time()
    rows = rt.scheduler.list()
    if not rows:
        _out(ui.muted("no pending reminders"))
        return EXIT_OK
    for r in rows:
        _out(f"{r.id}  {r.local_text} {r.zone}  {r.due_in(now)}  {r.text}")
    return EXIT_OK


def cmd_unremind(rt: Runtime, args, ui) -> int:
    ok = rt.scheduler.cancel(args.reminder_id)
    _out(ui.success("cancelled") if ok else ui.danger("no such pending reminder"))
    return EXIT_OK if ok else EXIT_DENIED


def cmd_tick(rt: Runtime, args, ui) -> int:
    fired = rt.scheduler.tick()
    for r in fired:
        _out(ui.accent(f"reminder: {r.text}") + ui.muted(f"  ({r.local_text} {r.zone})"))
    if not fired:
        _out(ui.muted("nothing due"))
    return EXIT_OK


def cmd_memory(rt: Runtime, args, ui) -> int:
    if args.memory_action == "enable":
        rt.memory.enable(consent=True)
        _out(ui.success("memory enabled (local, inspectable, deletable)"))
        return EXIT_OK
    if args.memory_action == "disable":
        rt.memory.disable(purge=args.purge)
        _out(ui.success("memory disabled" + (" and purged" if args.purge else "")))
        return EXIT_OK
    if args.memory_action == "add":
        result = rt.registry.invoke(rt.ctx, "memory.add", {"key": args.key, "value": args.value})
        _out(result.message if result.ok else ui.danger(result.message))
        return EXIT_OK if result.ok else EXIT_DENIED
    if args.memory_action == "delete":
        result = rt.registry.invoke(rt.ctx, "memory.delete", {"id": args.memory_id})
        _out(result.message if result.ok else ui.danger(result.message))
        return EXIT_OK if result.ok else EXIT_DENIED
    if args.memory_action == "list":
        if not rt.memory.enabled:
            _out(ui.muted("memory is off"))
            return EXIT_OK
        rows = rt.memory.list()
        if not rows:
            _out(ui.muted("nothing remembered"))
        for row in rows:
            _out(f"{row.id}  {row.key} = {row.value}")
        return EXIT_OK
    _out("unknown memory action")
    return EXIT_USAGE


def cmd_privacy(rt: Runtime, args, ui) -> int:
    """Privacy dashboard: what is granted, what is excluded, what is stored."""
    grants = rt.broker.grants()
    exclusions = rt.store.exclusions()
    chunk_count = rt.store.query("SELECT COUNT(*) AS n FROM chunks")[0]["n"]
    memory_rows = rt.store.query("SELECT COUNT(*) AS n FROM memories")[0]["n"]
    model = rt.models.status()
    data = {
                    "grants": [
            {"id": g.id, "capability": g.capability, "roots": g.roots, "apps": g.apps, "metrics": g.metrics} for g in grants
        ],
        "exclusions": [{"kind": r["kind"], "pattern": r["pattern"]} for r in exclusions],
        "index": {"chunks": chunk_count},
        "memory": {"enabled": rt.memory.enabled, "rows": memory_rows},
        "model": model,
        "network": {"ai_inference": "local only", "cloud_fallback": "none", "telemetry": "none"},
        "screen_control": feature_state("screen-control"),
        "voice": feature_state("voice"),
    }
    if args.json:
        _json(data)
        return EXIT_OK
    _out(ui.primary("Privacy dashboard"))
    _out(f"  grants       {len(grants)}")
    for g in grants:
        _out(ui.muted(f"    {g.id}  {g.capability}  {', '.join(g.roots) or ', '.join(g.apps) or ', '.join(g.metrics)}"))
    _out(f"  exclusions   {len(exclusions)}")
    for r in exclusions:
        _out(ui.muted(f"    {r['kind']}: {r['pattern']}"))
    _out(f"  index        {chunk_count} chunks")
    _out(f"  memory       {'on' if rt.memory.enabled else 'off'}, {memory_rows} rows")
    _out(f"  model        {model['model'] or 'none loaded'} ({model['ram_mb']} MB when loaded)")
    _out(f"  network      inference local only, no cloud fallback, no telemetry")
    _out(f"  screen       {feature_state('screen-control')}")
    _out(f"  voice        {feature_state('voice')}")
    return EXIT_OK


def cmd_audit(rt: Runtime, args, ui) -> int:
    rows = rt.audit.tail(args.limit)
    if args.json:
        _json(rows)
        return EXIT_OK
    for row in rows:
        detail = {k: v for k, v in row.items() if k not in ("at", "event")}
        _out(f"{time.strftime('%H:%M:%S', time.localtime(row['at']))}  {row['event']:<24} {detail}")
    return EXIT_OK


def cmd_serve(rt: Runtime, args, ui) -> int:
    """Serve the local GGUF model on loopback for the desktop shell.

    Tasky's AI Planner and AI Meeting Summary and the Assistant panel call
    http://127.0.0.1:8137/completion. Nothing leaves the machine: the server
    binds to loopback only.
    """
    import shutil
    from pathlib import Path

    from .local_server import LOCAL_SERVER_BINARY, MODEL_DIR, MODEL_FILE, ServerProcess

    override_bin = os.environ.get("AETHER_LLAMA_SERVER", "")
    binary = Path(override_bin) if override_bin else LOCAL_SERVER_BINARY
    if not binary.exists():
        found = shutil.which("llama-server")
        if found:
            binary = Path(found)
    if not binary.exists():
        _out(ui.danger(f"llama-server not found at {binary} and not on PATH."))
        _out("Put the llama.cpp server binary there, or set AETHER_LLAMA_SERVER=/path/to/llama-server.")
        return 1
    override_model = os.environ.get("AETHER_AI_MODEL", "")
    model = Path(override_model) if override_model else MODEL_FILE
    if not model.exists():
        candidates = sorted(MODEL_DIR.glob("*.gguf")) + sorted((Path(__file__).resolve().parents[1] / "models").glob("*.gguf"))
        model = candidates[0] if candidates else model
    if not model.exists():
        _out(ui.danger(f"no GGUF model found (expected {MODEL_FILE.name} in {MODEL_DIR})."))
        _out("Put a model in that folder, or set AETHER_AI_MODEL=/path/to/model.gguf.")
        return 1
    port = args.port
    _out(f"serving {model.name} on http://127.0.0.1:{port} (loopback only)")
    _out(ui.muted("Tasky AI and the Assistant connect to this endpoint. Press Ctrl+C to stop."))
    server = ServerProcess(binary=binary, model=model, port=port)
    try:
        server.start()
    except InferenceUnavailable as exc:
        _out(ui.danger(f"local inference unavailable: {exc}"))
        return EXIT_DENIED
    try:
        proc = server.proc
        while proc is not None and proc.poll() is None:
            time.sleep(0.4)
    except KeyboardInterrupt:
        _out(ui.muted("stopping local model server"))
    finally:
        server.stop()
    return EXIT_OK


def cmd_model(rt: Runtime, args, ui) -> int:
    if args.model_action == "list":
        available = rt.models.available()
        if not available:
            _out(ui.muted("no models in the manifest"))
        for key in available:
            _out(key)
        return EXIT_OK
    if args.model_action == "verify":
        try:
            spec = rt.models.verify(args.key)
        except Exception as exc:
            _out(ui.danger(str(exc)))
            return 1
        _out(ui.success(f"verified {spec.name} ({spec.license}, {spec.ram_mb} MB)"))
        return EXIT_OK
    if args.model_action == "status":
        _json(rt.models.status())
        return EXIT_OK
    return EXIT_USAGE


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="aether", description="Aether AI - local assistant for AetherOS")
    p.add_argument("--state-dir", default=None, help="override state directory")
    p.add_argument("--json", action="store_true", help="machine-readable output")
    p.add_argument("--no-color", action="store_true")
    p.add_argument("--live-apps", action="store_true", help="actually launch apps (default: dry run)")
    sub = p.add_subparsers(dest="command", required=True)

    sub.add_parser("doctor", help="capability and feature status")
    sub.add_parser("privacy", help="privacy dashboard")

    g = sub.add_parser("grant", help="grant a capability")
    g.add_argument("what", choices=["paths", "apps", "system"],
                   help="paths, apps, or system metrics (mem/cpu/disk/uptime/load/os, or all)")
    g.add_argument("values", nargs="+")

    sub.add_parser("grants", help="list grants")
    rv = sub.add_parser("revoke", help="revoke a grant and its derived data")
    rv.add_argument("grant_id")

    ex = sub.add_parser("exclude", help="add an exclusion (overrides grants)")
    ex.add_argument("kind", choices=["path", "app", "process", "window", "region", "domain"])
    ex.add_argument("pattern")

    ix = sub.add_parser("index", help="grant and index folders")
    ix.add_argument("paths", nargs="+")

    s = sub.add_parser("search", help="search the local index")
    s.add_argument("query")
    s.add_argument("--limit", type=int, default=6)

    a = sub.add_parser("ask", help="ask a question over granted documents")
    a.add_argument("question")

    c = sub.add_parser("chat", help="interactive chat")
    c.add_argument("--once", default=None, help="send one message and exit")

    ac = sub.add_parser("act", help="one constrained tool call, then a grounded answer")
    ac.add_argument("request")

    rm = sub.add_parser("remind", help="create a reminder")
    rm.add_argument("text")
    rm.add_argument("--at", required=True, help="local time, e.g. 2026-12-06T17:00")
    rm.add_argument("--zone", default="UTC")

    sub.add_parser("reminders", help="list pending reminders")
    ur = sub.add_parser("unremind", help="cancel a reminder")
    ur.add_argument("reminder_id")
    sub.add_parser("tick", help="fire due reminders once")

    m = sub.add_parser("memory", help="local memory (opt-in)")
    m.add_argument("memory_action", choices=["enable", "disable", "add", "delete", "list"])
    m.add_argument("key", nargs="?", default="")
    m.add_argument("value", nargs="?", default="")
    m.add_argument("--id", dest="memory_id", default="")
    m.add_argument("--purge", action="store_true")

    au = sub.add_parser("audit", help="activity log")
    au.add_argument("limit", nargs="?", type=int, default=30)

    mo = sub.add_parser("model", help="model manager")
    mo.add_argument("model_action", choices=["list", "verify", "status"])
    mo.add_argument("key", nargs="?", default="")

    sv = sub.add_parser("serve", help="serve the local model on 127.0.0.1 for the desktop shell")
    sv.add_argument("--port", type=int, default=8137)

    return p


COMMANDS = {
    "doctor": cmd_doctor,
    "privacy": cmd_privacy,
    "grant": cmd_grant,
    "grants": cmd_grants,
    "revoke": cmd_revoke,
    "exclude": cmd_exclude,
    "index": cmd_index,
    "search": cmd_search,
    "ask": cmd_ask,
    "chat": cmd_chat,
    "act": cmd_act,
    "remind": cmd_remind,
    "reminders": cmd_reminders,
    "unremind": cmd_unremind,
    "tick": cmd_tick,
    "memory": cmd_memory,
    "audit": cmd_audit,
    "model": cmd_model,
    "serve": cmd_serve,
}


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.no_color:
        os.environ["AETHER_AI_NO_COLOR"] = "1"
    ui = load_palette()
    rt = Runtime.build(
        state_dir=args.state_dir,
        dry_run_apps=not args.live_apps,
    )
    try:
        return COMMANDS[args.command](rt, args, ui)
    except InferenceUnavailable as exc:
        _out(ui.danger(f"local inference unavailable: {exc}"))
        return EXIT_DENIED
    except Cancelled:
        _out(ui.muted("[stopped]"))
        return EXIT_OK
    except BrokenPipeError:
        return EXIT_OK
    finally:
        rt.close()
