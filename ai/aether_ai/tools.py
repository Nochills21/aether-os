"""Typed tools and their executors.

Design rules enforced here rather than documented and hoped for:

* Every tool declares its parameters as Python types; arguments are validated
  before execution and unknown keys are rejected.
* There is no shell, exec, eval or "run command" tool. Diagnostics are a fixed
  set of metric names, not a command string.
* Every filesystem tool goes through the Broker, so a tool cannot widen access
  that the broker refused.
* Each tool returns structured data; the CLI and planner render it, so nothing
  is formatted into a shell.
"""

from __future__ import annotations

import os
import shutil
import subprocess
from dataclasses import dataclass, field
from typing import Any, Callable

from . import evidence
from .audit import AuditLog
from .broker import Broker, Denial
from .config import MAX_TOOL_STRING
from .index import Hit, Indexer
from .inference import Cancelled, Inference, build_prompt, scan_injection
from .memory import Memory, MemoryDisabled, MemoryRefused
from .policy import Risk
from .scheduler import Scheduler, available_zone


class ToolError(Exception):
    pass


@dataclass
class ToolResult:
    ok: bool
    message: str
    data: dict[str, Any] = field(default_factory=dict)


@dataclass
class ToolContext:
    broker: Broker
    index: Indexer
    scheduler: Scheduler
    memory: Memory
    inference: Inference
    audit: AuditLog
    apps: "AppLauncher"


class AppLauncher:
    """Launches a granted app by executable name. No shell, no arguments string."""

    def __init__(self, dry_run: bool = True) -> None:
        self.dry_run = dry_run or os.name == "nt"

    def launch(self, app: str) -> str:
        exe = shutil.which(app)
        if exe is None:
            raise ToolError(f"app not found on PATH: {app}")
        if self.dry_run:
            return f"dry-run: would launch {exe}"
        subprocess.Popen([exe], start_new_session=True, close_fds=True)
        return f"launched {app}"


@dataclass(frozen=True)
class ToolSpec:
    name: str
    risk: Risk
    summary: str
    params: dict[str, type]
    execute: Callable[[ToolContext, dict[str, Any]], ToolResult]
    postcondition: Callable[[ToolContext, dict[str, Any], ToolResult], bool] | None = None
    undoable: bool = False


class Registry:
    def __init__(self) -> None:
        self._tools: dict[str, ToolSpec] = {}

    def register(self, spec: ToolSpec) -> None:
        if spec.name in self._tools:
            raise ToolError(f"duplicate tool {spec.name}")
        self._tools[spec.name] = spec

    def get(self, name: str) -> ToolSpec:
        if name not in self._tools:
            raise ToolError(f"unknown tool: {name}")
        return self._tools[name]

    def names(self) -> list[str]:
        return sorted(self._tools)

    def specs(self) -> list[ToolSpec]:
        return [self._tools[n] for n in sorted(self._tools)]

    def validate_args(self, name: str, args: dict[str, Any]) -> dict[str, Any]:
        spec = self.get(name)
        if not isinstance(args, dict):
            raise ToolError("arguments must be an object")
        unknown = set(args) - set(spec.params)
        if unknown:
            raise ToolError(f"unknown argument(s): {', '.join(sorted(unknown))}")
        missing = [key for key in spec.params if key not in args]
        if missing:
            raise ToolError(f"missing argument(s): {', '.join(missing)}")
        clean: dict[str, Any] = {}
        for key, expected in spec.params.items():
            value = args[key]
            if expected is int:
                if isinstance(value, bool) or not isinstance(value, int):
                    raise ToolError(f"argument {key} must be an integer")
                if value < 0 or value > 100000:
                    raise ToolError(f"argument {key} out of range")
            elif expected is str:
                if not isinstance(value, str):
                    raise ToolError(f"argument {key} must be a string")
                if len(value) > MAX_TOOL_STRING:
                    raise ToolError(f"argument {key} too long")
                if "\0" in value:
                    raise ToolError(f"argument {key} contains NUL")
            else:
                raise ToolError(f"tool {name} declares an unsupported type")
            clean[key] = value
        return clean

    def invoke(self, ctx: ToolContext, name: str, args: dict[str, Any]) -> ToolResult:
        clean = self.validate_args(name, args)
        spec = self.get(name)
        try:
            result = spec.execute(ctx, clean)
        except Denial as exc:
            ctx.audit.record("tool.denied", tool=name, reason=exc.reason)
            return ToolResult(False, f"denied: {exc.reason}", {"denied": exc.reason})
        except (ToolError, MemoryDisabled, MemoryRefused, ValueError) as exc:
            ctx.audit.record("tool.error", tool=name, error=str(exc))
            return ToolResult(False, str(exc))
        if spec.postcondition is not None and result.ok:
            try:
                result.data["verified"] = bool(spec.postcondition(ctx, clean, result))
            except Exception:
                result.data["verified"] = False
        ctx.audit.record(
            "tool.ok" if result.ok else "tool.failed",
            tool=name,
            verified=result.data.get("verified"),
        )
        return result


# --- executors --------------------------------------------------------------

def _files_search(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    hits: list[Hit] = ctx.index.search(args["query"], limit=args["limit"])
    if not hits:
        return ToolResult(True, "No matching documents in the index.", {"hits": []})
    data = [
        {"path": os.path.basename(h.path), "chunk": h.ord + 1, "score": round(h.score, 3), "excerpt": h.text[:200]}
        for h in hits
    ]
    return ToolResult(True, f"{len(hits)} matching chunk(s).", {"hits": data})


def _files_read(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    path = ctx.broker.check_path(args["path"], "files:read", want_directory=False)
    with open(path, encoding="utf-8", errors="replace") as fh:
        text = fh.read(args["max_chars"])
    return ToolResult(True, f"Read {len(text)} characters.", {"path": args["path"], "text": text})


def _docs_ask(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    hits = ctx.index.search(args["question"], limit=4)
    docs = [(h.cite(), h.text) for h in hits]
    flags = []
    for _, text in docs:
        flags.extend(scan_injection(text))
    prompt = build_prompt(args["question"], docs)
    pieces: list[str] = []
    for piece in ctx.inference.generate(prompt):
        pieces.append(piece)
    answer = "".join(pieces).strip() or "I could not find that in the files you gave me."
    return ToolResult(
        True,
        answer,
        {
            "answer": answer,
            "citations": [h.cite() for h in hits],
            "injection_warnings": [f.describe() for f in flags],
        },
    )


def _sys_info(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    metric = ctx.broker.check_metric(args["metric"])
    reading = evidence.collect(metric)
    return ToolResult(True, reading.render(), {"metric": reading.name, "value": reading.value, "source": reading.source})


def _apps_launch(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    app = ctx.broker.check_app(args["app"])
    message = ctx.apps.launch(app)
    return ToolResult(True, message, {"app": app, "dry_run": ctx.apps.dry_run})


def _reminder_create(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    zone = available_zone(args["zone"])
    reminder = ctx.scheduler.add(args["text"], args["at"], zone)
    return ToolResult(
        True,
        f"Reminder set for {reminder.local_text} ({reminder.zone}).",
        {"id": reminder.id, "due": reminder.local_text, "zone": reminder.zone},
    )


def _reminder_verify(ctx: ToolContext, args: dict[str, Any], result: ToolResult) -> bool:
    rid = result.data.get("id")
    return any(r.id == rid for r in ctx.scheduler.list())


def _reminder_list(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    rows = ctx.scheduler.list()
    return ToolResult(
        True,
        f"{len(rows)} reminder(s).",
        {"reminders": [{"id": r.id, "text": r.text, "due": r.local_text, "zone": r.zone} for r in rows]},
    )


def _reminder_cancel(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    removed = ctx.scheduler.cancel(args["id"])
    return ToolResult(removed, "Reminder cancelled." if removed else "No such pending reminder.", {"id": args["id"]})


def _memory_add(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    row = ctx.memory.add(args["key"], args["value"])
    return ToolResult(True, "Remembered.", {"id": row.id})


def _memory_delete(ctx: ToolContext, args: dict[str, Any]) -> ToolResult:
    removed = ctx.memory.delete(args["id"])
    return ToolResult(removed, "Deleted." if removed else "No such memory.", {"id": args["id"]})


def default_registry() -> Registry:
    reg = Registry()
    reg.register(ToolSpec("files.search", Risk.READ_ONLY, "Search the local index.", {"query": str, "limit": int}, _files_search))
    reg.register(ToolSpec("files.read", Risk.READ_ONLY, "Read a granted text file.", {"path": str, "max_chars": int}, _files_read))
    reg.register(ToolSpec("docs.ask", Risk.READ_ONLY, "Answer from granted documents.", {"question": str}, _docs_ask))
    reg.register(ToolSpec("sys.info", Risk.READ_ONLY, "Read one system metric.", {"metric": str}, _sys_info))
    reg.register(ToolSpec("apps.launch", Risk.LOW_RISK, "Launch a granted app.", {"app": str}, _apps_launch))
    reg.register(
        ToolSpec(
            "reminder.create",
            Risk.LOW_RISK,
            "Create a persistent reminder.",
            {"text": str, "at": str, "zone": str},
            _reminder_create,
            postcondition=_reminder_verify,
            undoable=True,
        )
    )
    reg.register(ToolSpec("reminder.list", Risk.READ_ONLY, "List pending reminders.", {}, _reminder_list))
    reg.register(ToolSpec("reminder.cancel", Risk.LOW_RISK, "Cancel a reminder.", {"id": str}, _reminder_cancel, undoable=False))
    reg.register(ToolSpec("memory.add", Risk.LOW_RISK, "Store a user-approved fact.", {"key": str, "value": str}, _memory_add))
    reg.register(ToolSpec("memory.delete", Risk.CONSEQUENTIAL, "Delete a stored fact.", {"id": str}, _memory_delete))
    return reg
