"""The request loop that closes the circle.

request -> retrieve excerpts -> model emits a constrained tool call -> registry
validates arguments -> Broker authorises -> tool executes -> result returns to
the answer, with citations.

Two properties this module keeps:

* The model never decides permissions. It proposes an action; the Broker
  disposes. A refusal is a normal outcome and is reported as one.
* Model text is not trusted with facts it did not see. Tool narration is checked
  against the tool's own output, and a document answer may only cite an excerpt
  that was actually supplied.

Prompts use ChatML because Qwen 2.5 was trained on it; the plain "system:" form
made the same model ramble and quote JSON back.
"""

from __future__ import annotations

import json
import os
import re
import time
from dataclasses import dataclass, field

from .grammar import ANSWER_GBNF, TOOL_CALL_GBNF, TOOL_INSTRUCTIONS
from .inference import Cancelled
from .runtime import Runtime
from .tools import ToolError

NUMBER_RE = re.compile(r"\d+(?:\.\d+)?")

# Denial reasons that mean "this call was malformed", not "you may not do this".
SHAPE_ERRORS = {
    "path must be absolute",
    "invalid path",
    "not found",
    "not a regular file",
    "not a directory",
    "file too large",
    "special file",
    "path is on a different filesystem than the grant",
}


def chatml(system: str, user: str, turns: list[tuple[str, str]] | None = None) -> str:
    """The exact turn format Qwen 2.5 was trained on.

    `turns` are worked examples (user, assistant) placed before the real user
    turn. A 1.5B model picks the right action from examples far more reliably
    than from a longer list of rules.
    """
    parts = [f"<|im_start|>system\n{system}<|im_end|>\n"]
    for example_user, example_assistant in turns or []:
        parts.append(
            f"<|im_start|>user\n{example_user}<|im_end|>\n"
            f"<|im_start|>assistant\n{example_assistant}<|im_end|>\n"
        )
    parts.append(f"<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n")
    return "".join(parts)


# Worked examples for action selection. The read example uses a different path
# from the test, so copying it verbatim would fail validation rather than
# accidentally pass.
DECISION_EXAMPLES: list[tuple[str, str]] = [
    (
        "documents available: no\nrequest: how much memory is in use right now",
        '{"tool":"sys.info","args":{"metric":"mem"}}',
    ),
    (
        "documents available: yes\nrequest: what port does the kestrel service listen on",
        '{"tool":"none","args":{}}',
    ),
    (
        "documents available: no\nrequest: read the file /home/ana/docs/notes.md and show me",
        '{"tool":"files.read","args":{"path":"/home/ana/docs/notes.md","max_chars":4000}}',
    ),
    (
        "documents available: no\nrequest: search my notes for kestrel",
        '{"tool":"files.search","args":{"query":"kestrel","limit":5}}',
    ),
    # Last example before the real turn: a question about document contents is
    # answered from the excerpts, never by reading a path.
    (
        "documents available: yes\nrequest: what is a runbook",
        '{"tool":"none","args":{}}',
    ),
]

ANSWER_EXAMPLES: list[tuple[str, str]] = [
    (
        "excerpt 1 (runbook.md chunk 1):\nThe kestrel service listens on port 7443.\n\n"
        "question: what port does the kestrel service listen on",
        '{"answer":"The kestrel service listens on port 7443.","used":"1"}',
    ),
    (
        "excerpt 1 (notes.md chunk 1):\nGroceries: bread, milk.\n\n"
        "question: what is the deployment window",
        '{"answer":"I could not find that in the documents you gave me.","used":"none"}',
    ),
]


@dataclass
class ToolDecision:
    tool: str
    args: dict
    raw: str = ""
    latency_ms: float = 0.0


@dataclass
class AgentAnswer:
    text: str
    question: str
    citations: list[str] = field(default_factory=list)
    tool: str | None = None
    tool_executed: bool = False
    tool_result: dict = field(default_factory=dict)
    denied: bool = False
    denial_reason: str | None = None
    decision_ms: float = 0.0
    answer_ms: float = 0.0

    def render(self) -> str:
        lines = [self.text]
        if self.citations:
            lines.append("")
            lines.append("sources: " + ", ".join(self.citations))
        if self.tool:
            state = "denied" if self.denied else ("ran" if self.tool_executed else "not run")
            lines.append(f"tool: {self.tool} ({state})")
        if self.denial_reason:
            lines.append(f"reason: {self.denial_reason}")
        return "\n".join(lines)


class Agent:
    """Stateless per request; holds no capabilities of its own."""

    def __init__(self, rt: Runtime, *, retrieve_limit: int = 4) -> None:
        self.rt = rt
        self.retrieve_limit = retrieve_limit

    # -- step 1: decide ---------------------------------------------------
    def decide(self, question: str, has_docs: bool) -> ToolDecision:
        user = (
            f"documents available: {'yes' if has_docs else 'no'}\n"
            f"request: {question}"
        )
        started = time.perf_counter()
        completion = self.rt.inference.complete(
            chatml(TOOL_INSTRUCTIONS, user, turns=DECISION_EXAMPLES),
            grammar=TOOL_CALL_GBNF, max_tokens=96, stop=["<|im_end|>"],
        )
        latency = (time.perf_counter() - started) * 1000.0
        raw = completion.text.strip()
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError:
            # The grammar makes this improbable; if it happens, do not guess a tool.
            return ToolDecision(tool="none", args={}, raw=raw, latency_ms=latency)
        tool = payload.get("tool", "none")
        args = payload.get("args", {}) or {}
        if not isinstance(tool, str) or not isinstance(args, dict):
            return ToolDecision(tool="none", args={}, raw=raw, latency_ms=latency)
        return ToolDecision(tool=tool, args=args, raw=raw, latency_ms=latency)

    # -- step 2: act and answer -------------------------------------------
    def answer(self, question: str, *, cancel=lambda: False) -> AgentAnswer:
        hits = self.rt.index.search(question, limit=self.retrieve_limit)
        citations = [h.cite() for h in hits]

        decision = self.decide(question, has_docs=bool(hits))
        result = AgentAnswer(
            text="", question=question, citations=citations,
            tool=decision.tool, decision_ms=decision.latency_ms,
        )

        if decision.tool in ("none", ""):
            result.text = self._answer_from_docs(question, hits) or self._plain(question)
            return result

        started = time.perf_counter()
        try:
            self.rt.registry.validate_args(decision.tool, decision.args)
        except ToolError as exc:
            result.answer_ms = (time.perf_counter() - started) * 1000.0
            # Nothing was read, so nothing may be presented as a source.
            result.citations = []
            result.text = f"I could not form a valid {decision.tool} request: {exc}"
            self.rt.audit.record("agent.invalid_tool_call", tool=decision.tool, error=str(exc))
            return result

        tool_result = self.rt.registry.invoke(self.rt.ctx, decision.tool, decision.args)
        result.answer_ms = (time.perf_counter() - started) * 1000.0
        result.tool_result = tool_result.data

        if not tool_result.ok:
            reason = tool_result.data.get("denied") or tool_result.message
            if reason in SHAPE_ERRORS and hits:
                # The model proposed a structurally wrong call (usually a relative
                # path). That is a malformed request, not a permission refusal, so
                # answer from the excerpts instead of showing the user a parser
                # error. Permission refusals below are never softened this way.
                answered = self._answer_from_docs(question, hits)
                if answered:
                    result.text = answered
                    result.tool_executed = False
                    self.rt.audit.record("agent.fallback_to_docs", tool=decision.tool, reason=reason)
                    return result
            result.denied = True
            result.denial_reason = reason
            result.tool_executed = False
            # A refused call used no excerpts; listing them as sources would
            # imply it had. The fallback-to-docs branch above returns earlier.
            result.citations = []
            result.text = (
                f"I can't do that: {result.denial_reason}."
                if tool_result.data.get("denied")
                else f"That did not work: {tool_result.message}"
            )
            self.rt.audit.record("agent.refused", tool=decision.tool, reason=result.denial_reason)
            return result

        result.tool_executed = True
        result.text, result.citations = self._from_tool(question, decision, tool_result, hits)
        return result

    # -- answering --------------------------------------------------------
    def _answer_from_docs(self, question: str, hits) -> str | None:
        """Grounded answer, or None when the excerpts do not contain it."""
        if not hits:
            return None
        excerpts = "\n\n".join(f"excerpt {i + 1} ({h.cite()}):\n{h.text}" for i, h in enumerate(hits))
        system = (
            "You answer using only the excerpts below. Answer in one sentence, no preamble, "
            'no lists. Reply with JSON: {"answer": "...", "used": "<excerpt number>"}. '
            'If the excerpts do not contain the answer, reply with used "none".'
        )
        prompt = chatml(
            system, f"{excerpts}\n\nquestion: {question}", turns=ANSWER_EXAMPLES
        )
        completion = self.rt.inference.complete(
            prompt, grammar=ANSWER_GBNF, max_tokens=200, stop=["<|im_end|>"]
        )
        text, used = self._parse_answer(completion.text)
        if text and used.isdigit():
            index = int(used) - 1
            if 0 <= index < len(hits):
                return f"{text} (source: {hits[index].cite()})"
        return None

    def _plain(self, question: str) -> str:
        system = (
            "You are Aether, a local assistant with no network access. "
            "Answer in one or two short sentences. No lists, no JSON, no offers to help further."
        )
        completion = self.rt.inference.complete(
            chatml(system, question), max_tokens=120, stop=["<|im_end|>", "\n\n"]
        )
        text = completion.text.strip()
        return text or "I don't have anything local to answer that with."

    def _from_tool(self, question: str, decision: ToolDecision, tool_result, hits):
        """Turn a tool result into an answer. Facts come from the tool."""
        tool = decision.tool

        if tool == "files.search":
            found = tool_result.data.get("hits") or []
            # Re-run the model's own query through retrieval, then answer from it.
            query = str(decision.args.get("query", question))
            results = self.rt.index.search(query, limit=self.retrieve_limit)
            answered = self._answer_from_docs(question, results) if results else None
            citations = [h.cite() for h in results] or [f"{h['path']} chunk {h['chunk']}" for h in found]
            if answered:
                return answered, citations
            return f"I found {len(found)} matching document(s) but not a direct answer.", citations

        if tool == "files.read":
            body = str(tool_result.data.get("text", ""))
            path = str(decision.args.get("path", ""))
            excerpt = body.strip()
            if len(excerpt) > 400:
                excerpt = excerpt[:400].rstrip() + " ..."
            return f"{excerpt}" if excerpt else tool_result.message, [os.path.basename(path)]

        # Metrics and other structured results: let the model phrase it, but only
        # if every number it uses actually appears in the tool output.
        narration = self._narrate(question, tool_result)
        return narration, []

    def _narrate(self, question: str, tool_result) -> str:
        system = (
            "You report a tool result. One sentence. Use only the numbers in the result. "
            "No JSON, no lists, no commentary about the tool itself."
        )
        user = (
            f"request: {question}\n"
            f"tool result: {json.dumps({k: v for k, v in tool_result.data.items() if k != 'text'})[:600]}"
        )
        try:
            completion = self.rt.inference.complete(
                chatml(system, user), max_tokens=90, stop=["<|im_end|>", "\n"]
            )
        except Cancelled:
            raise
        text = completion.text.strip()
        if self._is_grounded(text, tool_result):
            return text
        return tool_result.message

    @staticmethod
    def _is_grounded(text: str, tool_result) -> bool:
        if not text or len(text) > 300:
            return False
        if "{" in text or "```" in text or "tool" in text.lower():
            return False
        haystack = json.dumps(tool_result.data) + " " + tool_result.message
        # Whole-token match: "12" must not be satisfied by "12264".
        for number in NUMBER_RE.findall(text):
            if not re.search(rf"(?<![\d.]){re.escape(number)}(?![\d.])", haystack):
                return False
        # A unit the tool never reported makes the sentence wrong even when the
        # number matches, e.g. "12 GiB" from a value reported in MiB.
        for unit in re.findall(r"\b[KMGT]i?B\b|%", text, flags=re.IGNORECASE):
            if unit.lower() not in haystack.lower():
                return False
        return True

    @staticmethod
    def _parse_answer(raw: str) -> tuple[str | None, str]:
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError:
            return None, "none"
        answer = str(payload.get("answer", "")).strip()
        used = str(payload.get("used", "none")).strip()
        return (answer or None), used
