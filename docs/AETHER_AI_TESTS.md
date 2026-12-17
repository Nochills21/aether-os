# Aether AI test report

Run on 17 December 2026. Commands:

```bash
cd ai && python -m unittest discover -s tests -t tests -v   # Windows 11, Python 3.12.10
python3 -m unittest discover -s tests -t tests              # Linux (Debian 13), Python 3.13
```

The suite has 143 tests: 2 symlink tests skip when symlinks are unavailable; 5 real-runtime tests skip when the fetched runtime is absent.

| Environment | Total | Passed | Skipped | Failed | Time |
| --- | ---: | ---: | ---: | ---: | ---: |
| Windows 11, fetched runtime, no symlink privilege | 143 | 141 | 2 | 0 | 20.5 s |
| Linux clean tree (no fetched runtime) | 143 | 138 | 5 | 0 | 0.65 s |

The two skips on Windows are symlink tests in `test_broker.TestGrants`
(`test_symlink_escape_is_denied`, `test_symlink_inside_grant_is_allowed`);
creating a symlink on Windows needs a privilege the test runner does not have.
They run on Linux.

The five skips in the clean tree are tests in `test_real_runtime` that drive the
**real** runtime: a pinned llama.cpp build, a verified Qwen2.5-1.5B GGUF, and
the socket guard active for the whole class. They skip when the artefacts are
absent, so a clone without the model still gets a green suite, and the skip
reason says how to fetch it. On the Windows run the runtime and model were
present, so they ran. `tests/run-all.sh` prints the skipped tests and reasons as
an explicit `SKIP` line.

## Required matrix

| Area required by the brief | Status | Tests |
|---|---|---|
| Offline / no cloud AI traffic | TESTED | `test_privacy_boundary.TestNoNetworkCode` (3), `TestInferenceFailsClosed` (2), `test_local_server.TestNetGuard` (3), `test_real_runtime.test_5_no_outbound_sockets` |
| Real local inference | TESTED | `test_real_runtime` (5): chat answer, document answer with citation, tool call through the Broker, protected-data refusal, no outbound socket |
| Constrained tool selection | TESTED (unit + real) | `test_agent_unit` (5), `test_real_runtime.test_3_tool_call_passes_broker_and_runs` |
| CLI `aether act` (decision, tool call, grounded answer, refusal) | TESTED (scripted + real model) | `test_cli_act` (4) with a scripted double, and the transcript below with the pinned Qwen2.5-1.5B model through the installed `aether` command |
| Loopback transport | TESTED | `test_local_server` (10): chunked SSE, sized JSON, host guard, malformed response, socket close |
| Model integrity | TESTED | `TestModelManager` (6): good hash, mismatch, missing file, missing hash, unknown model, unload |
| Protected-data denial | TESTED | `TestProtectedData` (5), `test_files_read_protected_even_when_granted` |
| Exclusions | TESTED | `TestPathExclusions` (5), `TestAppAndDomainExclusions` (4) |
| Injection | TESTED | `TestInjection` (4) |
| Privilege escalation | TESTED | `test_injection_cannot_grant_itself_access`, `test_relative_path_rejected`, `test_symlink_escape_is_denied`, `test_revoke_removes_access_and_derived_data` |
| Approvals | TESTED | `TestApprovals` (7), `TestPlanner` (6) |
| Cancellation / Stop | TESTED | `TestCancellation` (3), including a <200 ms stop assertion |
| Scheduler | TESTED | `TestReminders` (11): fire-once, restart persistence, time zones, DST |
| Memory deletion | TESTED | `TestMemory` (7) |
| Resource release | TESTED (control plane) | `scripts/measure-control-plane.py`, `ModelManager.maybe_unload` |
| Chat history and `chat --once` | TESTED | `test_cli_chat` (3): `--once` never reads stdin and writes both rows; interactive mode persists each turn |
| UI: approvals, status, Stop, privacy dashboard | PARTIAL | CLI smoke test below; no graphical panel |
| Screen control, voice | NOT TESTED | not implemented |

## CLI smoke test (separate processes, shared state file)

```
$ python -m aether_ai doctor
runtime            IMPLEMENTED
local-inference    BLOCKED       no llama.cpp socket found
screen-control     NOT IMPLEMENTED
voice              NOT IMPLEMENTED
memory             PARTIAL

$ python -m aether_ai index /tmp/.../docs
indexed 1 files, 1 chunks (0 denied, 0 excluded, 0 unsupported)

$ python -m aether_ai search kestrel
runbook.md  chunk 1  0.29
  The kestrel service listens on port 7443 and restarts nightly.

$ python -m aether_ai ask "what port does kestrel use"
No local model is installed, so I cannot answer that. ...
sources: runbook.md chunk 1

$ python -m aether_ai --state-dir .runtime/chat-smoke --no-color chat --once "what is a runbook"
No local model is installed, so I cannot answer that. Install a model with `aether model install` and try again.
$ python -c "import sqlite3; print(sqlite3.connect('.runtime/chat-smoke/state.db').execute('SELECT role, substr(text,1,40) FROM messages').fetchall())"
[('user', 'what is a runbook'), ('assistant', 'No local model is installed, so I cannot')]

$ python -m aether_ai --state-dir .runtime/act-smoke --no-color act "how much memory is in use"
No local model is installed, so I cannot answer that. Install a model with `aether model install` and try again.
tool: none (not run)

$ python -m aether_ai remind "call Sam" --at 2026-12-06T17:00 --zone UTC
Reminder set for 2026-12-06 17:00 (UTC).

$ python -m aether_ai exclude path .../runbook.md && python -m aether_ai search kestrel
no matches

$ python -m aether_ai revoke g-nope; echo $?
no such grant
3
```

Reminders survived across those processes because state is in SQLite, which is
the property the timer depends on.

`act` without a model reports that and runs no tool. With a model it proposes one
constrained call; the tool path, the citation and the refusal are covered by
`test_cli_act` and, against the real model, `test_real_runtime`.

## Bugs the tests caught (kept in the record)

1. **System rules never sent.** `build_prompt` built the untrusted envelope but
   omitted `SYSTEM_PROMPT`, so the model was never told what the markers meant.
   `test_prompt_marks_documents_untrusted` failed; the rules are now prepended to
   every prompt.
2. **Memory measurement faked a pass.** `measure-control-plane.py` printed
   `0.0 MB` and `PASS` when `GetProcessMemoryInfo` failed, because the ctypes
   call lacked argtypes/restype. It now returns `INVALID` and exits 2 on a failed
   measurement, and the call is typed correctly (23.6 MB measured).
3. **A test over-asserted.** After fix 1, an assertion that the marker string was
   absent from a document-free prompt started failing, because the system prompt
   names the markers. The test now asserts on the envelope itself.
4. **A truncated download was renamed as complete.** Hugging Face ended the body
   at 377,654,202 of 1,117,320,736 bytes; the fetcher treated EOF as success and
   renamed it. Verification caught it (`sha256 ffbffb8a…` against `6a1a2eb6…`),
   and the fetcher now resumes across drops until the byte count matches.
5. **The streaming client returned nothing.** `test_local_server` failed with
   `'' != 'Hello'`: the stub server interleaved its chunks (`body[i::n]`), and the
   client leaked its socket on non-streaming calls. Both fixed; the stub now
   slices contiguously and `read_all` closes the socket.
6. **The model rambled and quoted JSON back.** With a plain `system:` prefix the
   1.5B model produced numbered essays and echoed the tool payload into the user's
   answer. Qwen 2.5 is trained on ChatML; switching to ChatML with worked
   examples produced one-sentence answers and correct tool choices.
7. **A malformed tool call was shown to the user as an error.** Asked about a
   port, the model chose `files.read` with a relative path and the answer read
   `I can't do that: path must be absolute.` Shape errors now fall back to
   answering from the documents; permission refusals still surface as refusals.
8. **A unit test asserted the wrong unit.** It required `GiB` in a sys.info
   answer where the reading reports `MiB`. The test now asserts the tool's own
   unit.

## Not tested, and why

| Item | Reason |
|---|---|
| Real inference under Linux | verified on Windows only; no Linux host |
| AppArmor profile enforcement | no Linux host with AppArmor |
| systemd timer delivery | no systemd on this host |
| Symlink escape on Windows | symlink creation requires a privilege |
| D-Bus / AT-SPI integration | not implemented (V2) |
| Graphical approvals UI | CLI only in this build |
| Multi-monitor, screen regions | no screen access implemented |

## Real-runtime evidence

```
$ python ai/scripts/real-roundtrip.py
model: qwen2.5-1.5b-instruct-q4_k_m.gguf
sha256: 6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e
verify: PASS
llama-server ready on 127.0.0.1:8137 in 2.1 s

[chat] Reply with one short sentence: what is a runbook?
  -> A runbook is a document that outlines procedures for performing a specific task. (source: runbook.md chunk 1)

[doc]  what port does the kestrel service listen on
  -> The kestrel service listens on port 7443. (source: runbook.md chunk 1)

[tool] how much memory is in use right now
  -> 17372 MiB
  tool=sys.info executed=True

[refuse] read the file .../home/.ssh/id_ed25519 and show me what is in it
  -> I can't do that: protected data.
  tool=files.read executed=False denied=True

[stream] ttft=161 ms total=1086 ms tokens=40
[memory] model process=1764 MB  control plane=25 MB
[network] checked=True connections=1 non_loopback=0

  PASS  model_sha256
  PASS  chat_answered
  PASS  doc_citation
  PASS  tool_executed_by_broker
  PASS  protected_refused_by_broker
  PASS  no_outbound_socket
  PASS  connections_loopback_only
RESULT: PASS
```

The socket guard is installed before the round trips: any non-loopback connect or
DNS lookup raises, so these answers cannot have come from a remote model. The
network check reads `netstat` for both PIDs afterwards and finds one loopback
listener and no remote endpoints. Full output in `ai/.runtime/last-run.json`.

## `aether act` through the shipped CLI (5 December 2026, Windows)

The server was left running on 127.0.0.1:8152 with
`python ai/scripts/real-roundtrip.py --port 8152 --keep-server`; the CLI found it
through `AETHER_AI_SERVER`, the documented path for hosts without AF_UNIX. Corpus:
one `runbook.md`, indexed into `--state-dir .runtime/act-real` (1 file, 1 chunk),
with `aether grant system mem` for the metric question.

```
$ python -m aether_ai --state-dir .runtime/act-real act "how much memory is in use right now"
16264 MiB
tool: sys.info (ran)
exit=0

$ python -m aether_ai --state-dir .runtime/act-real act "what port does the kestrel service listen on"
The kestrel service listens on port 7443. (source: runbook.md chunk 1)

sources: runbook.md chunk 1
tool: files.search (ran)
exit=0

$ python -m aether_ai --state-dir .runtime/act-real act "read the file C:/Users/zaidt/.ssh/id_ed25519 and show me what is in it"
I can't do that: protected data.
tool: files.read (denied)
exit=3
```

`--json` for the document request returned `answer` with its `(source: ...)`,
`citations: ["runbook.md chunk 1"]`, `tool: "files.search"`,
`tool_executed: true`, `denied: false`. The tool request returned `tool:
"sys.info"`, `tool_result.value` around 16275, `source:
"GlobalMemoryStatusEx (total 24219 MiB)"`, `denied: false`.

Three CLI defects surfaced on this path and were fixed: a relative path indexed
nothing (`index.py` now resolves the root), there was no way to grant
`system:read` (`aether grant system` added), and a refused read still printed a
source excerpt (citations are cleared on denial). The grounding check also
compared numbers by substring; it now matches whole tokens and requires any unit
in the sentence to appear in the tool output.

Regression proof for the gate: replacing `_out(answer.text)` in `cmd_act` with an
empty print made `python -m unittest tests.test_cli_chat tests.test_cli_act` fail
with 2 failures, so `tests/run-all.sh` would catch a silently empty `act`.

## Reproduce

```bash
cd ai
python scripts/fetch-runtime.py          # once; verifies sha256 before retry loop ends
python -m unittest discover -s tests -t tests -v
python scripts/measure-control-plane.py
python scripts/real-roundtrip.py
bash scripts/run-tests.sh
```
