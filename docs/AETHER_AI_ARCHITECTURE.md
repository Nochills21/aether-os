# Aether AI architecture

Companion to `AETHER_AI_SPEC.md` (the product spec) and `ADR.md` (why these
components). This document describes what is actually built.

## Components

```
                         +---------------------------+
  aether chat/ask  ----> |  CLI  (aether_ai/cli.py)  |
  aether privacy         +-------------+-------------+
                                       | typed tool calls
                                       v
+------------------+        +--------------------------+
| Capability       |<------>|  Registry (tools.py)     |
| Broker (broker.py)|       |  validate -> execute     |
| grants/exclusions|        +----+-------+-------+-----+
| protected data   |             |       |       |
+------------------+             v       v       v
        ^                 +-------+ +-------+ +--------+
        |                 | Index | | Sched | | Memory |
        |                 | BM25  | | sqlite| | opt-in |
        |                 +-------+ +-------+ +--------+
        |                     |         |         |
        +---------------------+---------+---------+
                              v
                    +-----------------------+
                    | SQLite state (local)  |
                    | grants, chunks,       |
                    | reminders, audit      |
                    +-----------------------+

  agent.py (request -> tool -> answer)
     |
     '- docs.ask --> inference.Inference
                 |- FakeInference (tests / no model installed)
                 |- LlamaCppSocketInference -> AF_UNIX -> llama-server (Linux)
                 '- LocalServerInference     -> 127.0.0.1 -> llama-server (Windows)
                                                          (local GGUF, no cloud)
```

No component reaches a cloud API. `inference.py` contains no HTTP client, and
`tests/test_privacy_boundary.py` asserts that the package imports no HTTP library
and contains no URL or API-key literal. The Windows adapter speaks HTTP/1.1 over
a raw socket to a literal loopback address: `_guard_host` rejects every host but
`127.0.0.1`, `::1` and `localhost`, there is no TLS, no proxy and no redirect
handling. `netguard.LoopbackOnly` makes any non-loopback connect or DNS lookup
raise, and both the round-trip script and the real-runtime test run inside it.

## Tool selection is constrained, not requested

`grammar.py` holds a GBNF grammar with four productions, one per action:

```
root ::= search | read | sysinfo | none
read ::= "{\"tool\":\"files.read\",\"args\":{\"path\":\"" body "\",\"max_chars\":4000}}"
```

Each production carries the complete argument set the registry requires, so a
syntactically valid decision is also a callable one. The model cannot invent a
tool name, a key or a type. Grammar shapes the output; it grants nothing. The
Broker still decides whether the call may run, and an unknown tool that somehow
reached the registry is rejected there.

Prompts are ChatML with worked examples (`agent.chatml`). The same questions with
a plain `system:` prefix produced rambling, JSON echo and wrong tool choices from
the 1.5B model; the chat template plus five examples fixed all three.

## Request flow: `aether act "<request>"` (Agent.answer)

1. `Indexer.search` retrieves excerpts, re-checking the Broker per chunk.
2. `Agent.decide` asks the model for one grammar-constrained action.
3. `none`: answer from the excerpts under `ANSWER_GBNF`, and only accept the
   answer if it names the excerpt it used; otherwise fall back to plain chat.
4. `files.search`: run the tool, then answer from its results with a citation.
5. `files.read`: the Broker checks the path first; the file text is capped and
   cited by file name.
6. `sys.info`: the tool reads the metric; the model may phrase it, but every
   number in the sentence must appear in the tool output, else the tool's own
   message is shown.
7. Any refusal is returned as `denied=True, tool_executed=False` with the
   Broker's reason. A malformed call (for example a relative path) is not a
   refusal; it falls back to the documents and is logged as
   `agent.fallback_to_docs`.

## Trust boundaries

| Boundary | Who is untrusted | Control |
|---|---|---|
| Model → tools | the model | typed tool registry; unknown tools and arguments rejected |
| Model → permissions | the model | Broker only consults user grants; model has no API to create one |
| Document → model | file contents | untrusted envelope; injection detector warns in the UI |
| Tool → filesystem | tool arguments | Broker path check: realpath, exclusions, protected list, grant coverage, mount boundary |
| Tool → OS | app launch | fixed executable name resolved on PATH, no shell, no argument string |
| Network | everything | no client in the package; an AppArmor profile denying `network` is written in `ai/packaging/` but is not loaded or tested (see the status note below) |
| Storage | other users | state directory mode 0700, single-user SQLite |

## Module map

| Module | Responsibility | Tests |
|---|---|---|
| `broker.py` | grants, exclusions, protected data, path/mount/symlink validation, revocation | `test_broker.py`, `test_exclusions.py` |
| `policy.py` | risk classes, single-use approvals bound to argument hashes | `test_policy_planner.py` |
| `tools.py` | typed registry, argument validation, V1 tool executors | `test_tools.py` |
| `planner.py` | plan validation, approval gating, duplicates, verification receipts | `test_policy_planner.py` |
| `index.py` | exclusion-aware crawl, chunking, BM25 retrieval, docx/pdf extraction | `test_exclusions.py`, `test_index_model_audit.py` |
| `scheduler.py` | reminders, time zones, persistence | `test_scheduler_memory.py` |
| `memory.py` | opt-in facts, secret refusal, per-row delete, grant purge | `test_scheduler_memory.py` |
| `model.py` | manifest, sha256 verification, load/unload lifecycle | `test_index_model_audit.py` |
| `inference.py` | local socket client, untrusted envelope, injection scan, cancellation | `test_privacy_boundary.py` |
| `local_server.py` | loopback HTTP client for llama-server, SSE and chunked parsing, server lifecycle, model hash check | `test_local_server.py`, `test_real_runtime.py` |
| `agent.py` | request loop: retrieve, constrained decision, Broker-enforced execution, grounded answer | `test_agent_unit.py`, `test_real_runtime.py` |
| `grammar.py` | GBNF for tool decisions and grounded answers | `test_real_runtime.py` (the model runs under it) |
| `netguard.py` | blocks non-loopback sockets for a run | `test_local_server.py` |
| `audit.py` | append-only activity log with redaction | `test_index_model_audit.py` |
| `evidence.py` | system metrics without a shell | `test_tools.py` |
| `cli.py`, `theme.py` | user surface, design tokens for the terminal | `test_cli_chat.py` (chat), `test_cli_act.py` (agent command); other commands smoke-tested manually (see `AETHER_AI_TESTS.md`) |

## Request flow: `aether ask "what port does kestrel use"`

1. CLI parses arguments; no shell is involved at any point.
2. `docs.ask` validates `{question: str}`; unknown keys are rejected.
3. `Indexer.search` runs BM25 over stored chunks, then re-checks the Broker for
   each candidate path so an exclusion or revocation added after indexing still
   wins.
4. `build_prompt` prepends the system rules, wraps each excerpt in
   `<<<UNTRUSTED_DOCUMENT>>>`, and appends the question.
5. `Inference.generate` streams tokens; cancellation is checked between chunks.
6. `scan_injection` results are attached to the response as warnings.
7. Citations travel with the answer; the audit log records counts, not text.

## Chat and local history

`aether chat` persists both turns of every exchange in the `messages` table of
the local state database: one row for the question, one for the answer. `--once`
sends a single question, prints one answer, writes the same two rows and exits
without reading stdin. Interactive mode repeats that per line until Ctrl-D.
`test_cli_chat.py` drives `main()` both ways and reads the rows back.

History is not exposed by any command yet: there is no `aether history` and no
delete command, so removing the state file is the only way to clear it.

## Scheduler flow

`reminder.create` stores an absolute UTC instant plus the originating zone.
`aether tick` fires anything due exactly once and marks `fired_at`; that path is
covered by `test_scheduler_memory`.

`ai/packaging/aether-ai-reminders.timer` and its service are written to run
`aether tick` every minute, but nothing installs or enables them: they are files
in the repository, not a running unit, and timer delivery is **NOT TESTED**.
Because state is in SQLite, a reboot or a closed panel does not lose a reminder,
and no daemon has to stay resident.

## What is not built

- A socket-activated long-running daemon (each command is a short process).
- Screen understanding or control: no portal interface exists for it on COSMIC.
- Voice input or output.
- Model-driven plan synthesis: `Planner` validates and executes plans, but the
  step that turns a sentence into a plan is not implemented.
- File write tools: V1 has none, so an injected document has nothing to aim at.
- Installed or enabled systemd units: `ai/packaging/` holds a reminder timer and
  service plus an AppArmor profile, and no code installs or loads them.
