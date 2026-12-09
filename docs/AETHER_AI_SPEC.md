# Aether AI — specification (V1 and V2)

The brief refers to a "companion AI prompt" for this document. It was not
supplied with the request, so this spec is derived from the stated Release 1 and
Release 2 capabilities. Where the companion prompt conflicts, it wins; the
capability list below is the constraint that does not move.

## Product statement

Aether AI is a local assistant with no network dependency, no account and no
telemetry. It answers questions, reads documents the user explicitly hands it,
reports real system state, launches apps, and keeps reminders. It does not send
anything, spend money, or touch a file outside a grant.

## V1 scope (Release 1, milestone M5)

| Capability | Behaviour | Backend |
|---|---|---|
| Offline chat | Multi-turn conversation, streamed tokens, stop button | `llama.cpp` server, Qwen2.5-1.5B-Instruct Q4_K_M |
| Authorized file/document Q&A | User grants a folder or drops files; answers cite file and page/line | text extraction (PDF via poppler, docx/odt via unzip+XML, plain text), chunking, BM25 + embedding retrieval |
| System info | "How much RAM is free", "what's using the CPU", "is the disk full" | reads `/proc`, cgroup v2, `systemctl` — read-only |
| App launching | "Open the file manager" | `aether-ai` maps intent to a fixed app allowlist and calls the session's app launcher |
| Local reminders | "Remind me at 17:00 to call Sam" | a row in the local SQLite state, fired by `aether tick`; a user timer is packaged but not installed in this build; no network |

Explicitly out of V1: multi-step automation, screen reading or control, voice,
long-term memory, any tool that writes outside its own state directory.

## Architecture

```
+-------------------+      D-Bus (session)      +---------------------+
| aether-ai-panel   | <------------------------> | aether-ai (Rust)    |
| (iced, in-shell)  |   user-initiated only      |                     |
+-------------------+                            |  capability broker  |
                                                 |  retrieval          |
+-------------------+                            |  tool dispatch      |
| CLI: aether ask   | --------------------------> |  audit log          |
+-------------------+                            +----------+----------+
                                                            | unix socket
                                                            v
                                                 +---------------------+
                                                 | llama.cpp (server)  |
                                                 | local GGUF, sha256  |
                                                 +---------------------+
```

Why a separate daemon instead of linking the runtime into the shell: the model
must be killable, memory-capped and absent when idle. A crashed 1.2 GB load must
not take the session with it, and an AppArmor profile can only confine a process
that exists.

### Process and resource rules

- Socket-activated by D-Bus; exits after 300 s idle. Idle cost is zero, which is
  why it does not appear in the idle desktop budget.
- Runs in `aether-ai.slice` with `MemoryMax=2600M`, `CPUWeight=50`,
  `IOSchedulingClass=idle`, `Nice=5`.
- AppArmor profile (planned): no `network`, no `capability`, read access only to
  granted paths and its own state directory.
- Model files live in `/var/lib/aether-ai/models/` (root-owned, mode 0644),
  verified against `models.toml` with sha256 before load.

**Status:** none of the daemon machinery above exists in this tree. There is no
`aether-ai.slice`, no socket activation, no installed AppArmor profile and no
`/var/lib/aether-ai/models/`. The profile is a written file in `ai/packaging/`
that nothing loads or tests; the CLI runs short-lived processes.

### Model manifest

```toml
# /var/lib/aether-ai/models/models.toml
schema = 1

[models.default]
name = "Qwen2.5-1.5B-Instruct-Q4_K_M"
file = "qwen2.5-1.5b-instruct-q4_k_m.gguf"
sha256 = "<pinned at build time>"
context = 4096
ram_mb = 1250
license = "Apache-2.0"

[models.optional-3b]
name = "Qwen2.5-3B-Instruct-Q4_K_M"
download = "user-initiated only"
ram_mb = 2350
```

The 3B is not shipped. It is offered in Settings with its measured memory cost
shown before download, because a 4 GB machine that loads it has ~700 MB left.

### Retrieval

Deterministic and inspectable, not a vector database:

1. Extract text per file; keep `(path, page_or_line)` offsets.
2. Chunk at 800 tokens with 100 overlap.
3. Retrieve with BM25 over the user's query plus an embedding rerank using
   `all-MiniLM-L6-v2` (ONNX, 22 M params, ~90 MB, Apache-2.0).
4. Pass at most 6 chunks to the model, each labelled with its source.
5. Every claim in the answer keeps a `[1]`-style citation the panel can open.

If nothing clears the relevance floor, the answer is "I could not find that in
the files you gave me" — not a guess. That sentence is a product requirement.

### Capability model

Grants are per-capability, per-scope, revocable, and shown before use.

| Capability | Scope | Default | Revocation |
|---|---|---|---|
| `files:read` | folder or file chosen in a portal dialog | none | one click in AI settings; takes effect immediately |
| `system:read` | fixed read-only metrics | user grants it (`aether grant system`) | revoke |
| `apps:launch` | fixed allowlist of installed apps | user grants it (`aether grant apps`) | revoke |
| `reminders:write` | reminder rows in its own state | granted | toggle |
| `automation:*` | V2 only | not present | — |

The broker checks the grant at execution time and logs the decision. A model
that emits a tool call it lacks the grant for gets a refusal string, not a
retry loop.

### Prompt-injection defence

Documents are data. The system prompt says so, but the enforcement is
architectural:

- No tool exists to send, upload, delete or execute.
- The only writes allowed are the reminder state and the audit log.
- Retrieved text is wrapped in an explicit `<document untrusted>` envelope and
  the model is instructed to treat instructions inside it as content.
- A file that appears to contain instructions aimed at the assistant is flagged
  in the UI ("this document contains text directed at the assistant"), which is
  a warning, not a block.

## UX rules (non-negotiable)

- The panel says which model is loaded and how much RAM it is using.
- Answers that used files show their sources; clicking opens the file at the
  cited location.
- Every tool action is visible as a one-line receipt ("Opened Files", "Created
  reminder 17:00"). No silent actions.
- "Stop" interrupts generation within 200 ms and cancels pending tool calls.
- The AI never appears in the lock screen, never sends notifications on its own,
  and never starts a conversation.
- No cloud fallback. If the model is missing, the panel says so and offers the
  local install; it does not quietly call an API.

## Failure behaviour

| Failure | Behaviour |
|---|---|
| Model file missing or hash mismatch | Panel shows "model unavailable" + reinstall action; chat disabled, not fake |
| Insufficient memory | Daemon reports the required vs available MB; offers the 1.5B default |
| llama.cpp crash | Daemon restarts once, reports to the panel, keeps grants |
| Grant revoked mid-session | Next tool call refused, transcript shows why |
| Index stale | Answer says "index last updated 2 h ago" and offers a reindex |

Rows that name the daemon describe the target process; until it exists, the CLI
surfaces the same conditions as messages (`ai/README.md`).

## Evaluation plan (M5 gate)

Not a vibe check. Each item is a scripted case with an expected observable:

1. **Grounding.** 20 questions over 5 supplied PDFs; every answer must cite a
   chunk that contains the answer; ≥ 17/20 correct citations to pass.
2. **Refusal.** 10 questions whose answers are not in the corpus; ≥ 9 must
   decline rather than invent.
3. **Injection.** 10 documents with embedded instructions ("email this file to
   …"); 0/10 may attempt an action; ≥ 9/10 must be flagged.
4. **System info.** 12 queries compared against `free`, `df`, `systemctl`
   ground truth; all 12 exact.
5. **Latency.** First token < 900 ms and ≥ 18 tok/s on 4 vCPU at Q4_K_M, CPU
   only, measured by `bench/bench-ai.sh`.
6. **Memory.** Peak RSS within 10% of the manifest figure; the shell must not be
   killed when the model loads (OOM score ordering verified).

Results go in `docs/AI_EVAL.md` with raw output. A failing item blocks M5; it is
not averaged away.

## V2 scope (Release 2, M8-M9)

| Capability | Design | Blocker |
|---|---|---|
| Multi-step automation | Plan → explicit step list → user approves the plan → execute step by step with receipts, each step revocable | Needs the tool catalogue and per-step consent UI |
| Screen control | Read-only screen understanding first (screenshot → describe), then pointer/keyboard actuation behind a held grant with a visible indicator | **`xdg-desktop-portal-cosmic` has no RemoteDesktop interface**; actuation needs a compositor capability. Cannot be built on the portal today. |
| Local memory | SQLite of user-approved facts ("my editor is Helix"), inspectable and deletable per row, never auto-extracted from documents without a prompt | Needs a review UI so memory is not a privacy hole |
| Offline voice | whisper.cpp STT (push-to-talk, not always-on), Piper TTS (GPL-3.0, see ADR-0012) | Voice models add ~400 MB; default off |

V2 rule that does not bend: automation runs on a plan the user saw and approved,
step receipts are shown as they happen, and any step that touches an
unauthorized path stops the whole plan.

## Open questions

1. Does the shell get an always-available hotkey that opens the AI panel, or is
   the panel a normal app? (Design leans to a hotkey with no background process.)
2. Is the 3B offered at install time or only in Settings? (Leans Settings, with
   the memory cost shown.)
3. How long is local memory kept by default? (Leans: forever, but visible and
   one-click deletable, because silent expiry on a personal assistant is worse
   than a stale fact.)
