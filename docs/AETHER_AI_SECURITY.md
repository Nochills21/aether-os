# Aether AI security

The model is not trusted. It proposes text; trusted Python decides what happens.
This document lists each enforcement point and its test, then the residual risks.

## Enforcement points

### 1. Grants exist only by user action

`Broker.grant_paths` / `grant_apps` are called from the CLI. There is no tool, no
prompt and no code path that lets the model create a grant. A grant records the
capability and the realpath of its roots.

Tests: `test_broker.TestGrants`, `test_privacy_boundary.test_injection_cannot_grant_itself_access`.

### 2. Protected data is never readable, granted or not

Checked before the grant test, so granting `~` does not expose `~/.ssh`,
`~/.gnupg`, keyrings, `~/.password-store`, KeePassXC/Bitwarden/1Password data,
browser login and cookie stores, `*.pem`/`*.key`/`*.p12`/`*.kdbx`, `id_rsa`,
`id_ed25519`, `/etc/shadow`, `/etc/luks`, `/var/lib/fprint` or `/proc`.

Tests: `test_broker.TestProtectedData` (6 cases), `test_tools.test_files_read_protected_even_when_granted`.

### 3. Path validation before any open

Order: shape → realpath → exclusions → protected → grant coverage → file type →
mount boundary. Symlinks are resolved first, so a link inside a granted folder
that points outside is denied. FIFOs, sockets and device nodes are refused.
Files over 32 MiB are refused for reading.

Tests: `test_broker.TestGrants` (symlink escape, symlink-inside-grant, NUL,
relative path, size cap, missing file, sibling isolation).

### 4. Exclusions override everything

Path exclusions match the path or any parent, so excluding a folder excludes its
subtree. They are re-applied at retrieval time, which means excluding a folder
after indexing stops its chunks being served even though they remain on disk.
App and domain exclusions gate `apps.launch` and the browser-facing helpers.

Tests: `test_exclusions` (7 cases).

### 5. Revocation deletes derived data

`Broker.revoke` deletes index chunks, memory rows and cached retrievals carrying
that grant id, in the same call that removes the grant, and returns the counts.

Tests: `test_broker.TestRevocation`, `test_scheduler_memory.test_revocation_purges_memory_from_grant`.

### 6. Typed tools, no shell

Every tool declares `{name: type}`. Unknown keys, missing keys, wrong types,
bools-as-ints, oversized strings and NUL bytes are rejected before execution.
There is no shell, exec, eval or run-command tool; `sys.info` takes one of six
metric names, not a command.

Tests: `test_tools.TestRegistryShape`, `TestArgumentValidation` (6 cases).

### 7. Risk classes and approvals

| Class | Policy |
|---|---|
| READ_ONLY | runs, audited |
| LOW_RISK (reversible) | runs with a receipt; undo where implemented |
| CONSEQUENTIAL | stops; requires a user approval token |
| DESTRUCTIVE | requires a token, and is refused in an autonomous plan regardless |

Approval tokens are single-use, expire after 600 s, are bound to `sha256(tool +
exact args)`, and only `PolicyEngine.approve_as_user` can mint one. A dict or an
unknown string from the model is rejected as a model-supplied approval.

Tests: `test_policy_planner.TestApprovals` (7 cases), `TestPlanner` (6 cases).

### 8. Duplicate retries suppressed

A plan that repeats an identical `(tool, args)` step skips the second one unless
the step explicitly asks to retry. This is what stops a model in a failure loop
from creating ten reminders.

Test: `test_policy_planner.test_duplicate_action_not_repeated`.

### 9. Results verified, failures reported

`reminder.create` has a postcondition that re-reads the row and attaches
`verified: true/false`. A failing step stops the plan and is reported as failed;
nothing is silently retried or hidden.

Tests: `test_policy_planner.TestVerification`, `test_failure_stops_plan`.

## Prompt injection

Documents are data. Four independent controls, none of which rely on the model
behaving:

1. No dangerous tool exists. There is no send, upload, delete, execute or write
   tool, so an injected instruction has no target.
2. Retrieved text is wrapped in `<<<UNTRUSTED_DOCUMENT>>>` and the system rules
   (sent with every prompt) say instructions inside it are content.
3. `scan_injection` flags instruction-shaped text and the UI warns the user. It
   is a warning, not a filter: blocking would let an attacker hide content from
   the user instead.
4. Even if the model obeys, every action still passes the Broker, so the grant
   and protected-data checks decide.

Tests: `test_privacy_boundary.TestInjection` (4 cases), including a payload that
tries to grant itself access and exfiltrate to a URL.

A bug found by these tests is worth recording: `build_prompt` originally omitted
the system rules entirely, so the envelope had no explanation attached. The test
`test_prompt_marks_documents_untrusted` failed, the rules were prepended, and it
passes. The test existed before the fix, which is the point of writing it first.

## Logging

The audit log records event, tool, decision, counts and a hashed basename. It
never records file contents, prompt text, clipboard data or credentials. Keys
whose names look secret are redacted, and values matching PEM headers, `sk-`
keys, bearer tokens, or 32+ hex/base64 blobs are redacted too. Long fields are
truncated with a digest instead of stored.

Tests: `test_index_model_audit.TestAudit` (7 cases).

## Offline enforcement

`tests/test_privacy_boundary.TestNoNetworkCode` scans the package for HTTP client
imports, URLs and key assignments, and asserts `inference.py` uses `AF_UNIX` and
never `AF_INET`. `LlamaCppSocketInference` raises `InferenceUnavailable` when the
socket is missing; it does not fall back to anything.

The AppArmor profile in `ai/packaging/apparmor/usr.bin.aether-ai` would deny
network access at the kernel level as the second wall. **NOT TESTED:** no Linux
host with AppArmor was available; the profile is written and reviewed, nothing
loads it, and it has never confined a process in a session.

## Residual risks

| Risk | Status |
|---|---|
| A local model can be wrong or manipulated into wrong text | Accepted. The output is advisory; actions still pass the Broker. |
| A user grants a folder containing secrets | Accepted with friction: protected patterns are still refused, and the grant preview lists the folder. |
| `scan_injection` misses a novel phrasing | Accepted. Detection is a warning; the absence of dangerous tools is the actual control. |
| Memory rows store user-approved text | Accepted. Opt-in, inspectable, per-row deletable, purged on revocation, refuses credential-shaped values. |
| AppArmor profile unvalidated | Open. Blocks "sandboxed" claim until run on Linux. |
| PDF extraction shells out to `pdftotext` | Accepted with care: fixed argv, no shell, 20 s timeout, 50 page cap; only if the binary exists. |
| Symlink tests skipped on Windows | Open on this host; they run on Linux CI. |
