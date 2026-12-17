# Aether AI

The private on-device assistant for AetherOS. Local inference, local files, local
history. No cloud AI API, no fallback, no telemetry.

This is a working V1 control plane: 143 tests. Two symlink tests skip when
symlinks are unavailable; five real-runtime tests skip when the fetched runtime
is absent. On a clean Linux tree 138 pass and 5 skip; on a Windows host with the
fetched runtime and no symlink privilege, 141 pass and 2 skip. The security
logic is deliberately platform-independent and the Linux-only pieces are behind
adapters that fail closed.

## Status

| Capability | State | Evidence |
|---|---|---|
| Local chat over local inference | IMPLEMENTED, PARTIAL | adapter + streaming + cancellation tested; real llama-server over loopback verified on Windows (5 December 2026); the Linux AF_UNIX socket path is NOT TESTED |
| Model manager (manifest, sha256, load/unload) | IMPLEMENTED, TESTED | `tests/test_index_model_audit.py` |
| Constrained tool call + grounded answer (`act`) | IMPLEMENTED, TESTED | one model decision, registry validation, Broker check, then an answer built from the tool output or the excerpts; run through the shipped CLI against the pinned 1.5B model: `sys.info` ran, the document answer cited its chunk, the protected path exited 3 (`tests/test_cli_act.py`, `docs/AETHER_AI_TESTS.md`) |
| Local chat history | IMPLEMENTED, TESTED | each `chat --once` and interactive turn stores one `user` and one `assistant` row in `messages`; no command lists, views or deletes history (`tests/test_cli_chat.py`) |
| Permitted file search | IMPLEMENTED, TESTED | BM25 index, exclusion-aware, revocation-aware |
| Document Q&A with citations | IMPLEMENTED, TESTED | `docs.ask`, citations asserted |
| System information | IMPLEMENTED, TESTED | `/proc` on Linux, `GlobalMemoryStatusEx` on Windows |
| App launching | IMPLEMENTED (dry-run default) | `apps.launch`, grant + exclusion checked |
| Persistent reminders + time zones | IMPLEMENTED, TESTED | survives process restart; `aether tick` fires due reminders. The timer unit in `ai/packaging/` is not installed, so unattended delivery is NOT TESTED |
| Exclusions (path/app/process/window/region/domain) | IMPLEMENTED, TESTED | override grants everywhere, including retrieval |
| Activity log | IMPLEMENTED, TESTED | append-only, key and value redaction |
| Capability Broker | IMPLEMENTED, TESTED | grants, protected data, symlink escape, mount boundary |
| Privacy dashboard | IMPLEMENTED | `aether privacy` |
| Local memory | PARTIAL | opt-in, inspectable, deletable; no extraction from documents yet |
| Multi-step tasks with approvals | PARTIAL | planner + approvals + duplicate protection tested; plan building from a real model is NOT TESTED |
| Screen control | NOT IMPLEMENTED | blocked: COSMIC portal has no RemoteDesktop interface |
| Offline voice | NOT IMPLEMENTED | whisper.cpp + Piper not bundled |
| User-defined skills, recurring workflows | NOT IMPLEMENTED | V3 |

Deliberately absent: any shell/exec tool, any file-write tool, any network client
in the package.

## Run

```bash
cd ai
python -m aether_ai doctor                 # feature and capability status
python -m aether_ai grant paths ~/Documents
python -m aether_ai grant system all                      # metrics for sys.info
python -m aether_ai index ~/Documents
python -m aether_ai ask "what port does kestrel use"
python -m aether_ai chat
python -m aether_ai chat --once "summarize today's note"   # one turn, then exit
python -m aether_ai act "how much memory is in use"       # one tool call, then an answer
python -m aether_ai remind "call Sam" --at 2026-12-06T17:00 --zone Europe/Berlin
python -m aether_ai privacy
```

State lives in `~/.local/share/aether-ai/` (or `%LOCALAPPDATA%\aether-ai`), or
`--state-dir`. Nothing is created until you run a command.

To use a real model, install `llama-server`, place a GGUF plus `models.toml`
under the state's `models/` directory, and expose the socket at
`/run/aether-ai/llama.sock` (override with `AETHER_AI_SOCKET`). On a host without
AF_UNIX, run `llama-server` yourself and set
`AETHER_AI_SERVER=127.0.0.1:<port>`. Without either, the assistant says it has no
model instead of pretending to answer.

## Test

```bash
cd ai
python -m unittest discover -s tests -t tests -v   # 143 tests
python scripts/measure-control-plane.py            # 23.6 MB measured on win32
bash scripts/run-tests.sh                          # both, with a summary
```

Two tests are skipped on Windows because creating symlinks needs a privilege the
test runner does not have; they cover symlink escape and symlink-inside-grant.
Five real-runtime tests skip when the pinned runtime and model have not been
fetched (`python ai/scripts/fetch-runtime.py`); they are not stored in git.

## How the security works

The model is never the security boundary. `aether_ai/broker.py` decides every
permission in trusted code:

- grants are created only by the user, never by the model;
- user exclusions override grants, and are re-checked at retrieval time;
- credential stores, keys and password databases are refused even inside a
  granted folder;
- `realpath` resolves symlinks before the grant check, so a link cannot escape;
- a grant does not extend across a filesystem boundary;
- revocation deletes the index chunks and memories that grant produced.

Approvals are single-use tokens bound to a hash of the exact arguments, issued by
the CLI after showing a preview. A model-supplied approval is rejected by type.

See `docs/AETHER_AI_SECURITY.md` for the threat model and
`docs/AETHER_AI_TESTS.md` for the test matrix.

## Limitations, stated plainly

- No long-running daemon in this build: each command is a short-lived process.
  That makes idle cost effectively zero. Unattended reminder delivery would need
  the timer unit in `ai/packaging/`, which nothing installs, so `aether tick`
  (run by hand or by your own scheduler) is the only tested path and delivery is
  NOT TESTED. A socket-activated daemon is unfinished work.
- The AppArmor profile and systemd units are written files in `ai/packaging/`;
  nothing installs or loads them, and none is validated (no Linux host).
- Chat history is written, not browsable: there is no `history`, `export` or
  `delete` command for it. It lives in the `messages` table of the state database
  and can only be removed by deleting that database.
- `docs.ask` quality depends on the model; the bundled fallback model is a stub
  that says it cannot answer.
- PDF text extraction only works when `pdftotext` is installed.
- Memory never ingests documents automatically; it only stores facts the user
  explicitly adds.
