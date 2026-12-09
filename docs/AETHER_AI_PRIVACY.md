# Aether AI privacy

What is stored, where it goes (nowhere), and how the user takes it back.

## Data inventory

| Data | Where | Retention | Leaves the machine |
|---|---|---|---|
| Chat history | `state.db` `messages` | until the state file is removed (no delete command yet) | no |
| Index chunks | `state.db` `chunks` | until the granting revoke or reindex | no |
| Reminders | `state.db` `reminders` | until cancelled or fired | no |
| Memory facts | `state.db` `memories` | until deleted; purged with the grant | no |
| Grants and exclusions | `state.db` | until revoked/removed | no |
| Activity log | `state.db` `audit` | capped by query, no rotation yet | no |
| Model weights | `models/*.gguf` | until removed | no |
| Prompts and answers | memory only, during a request | not persisted unless chat writes them | no |

The state directory is created mode 0700 and holds one SQLite file. There is no
sync, no account, no identifier and no device key.

## Network

There is no network client in the package. `tests/test_privacy_boundary.py`
fails the build if an HTTP library, a URL, or a key assignment appears, and
asserts that the only socket family used is `AF_UNIX`. An AppArmor profile in
`ai/packaging/` would deny `network`; it is written, not loaded or tested here
(see `AETHER_AI_SECURITY.md`).

"Authorized web access" in the broader product is a separate component and, by
design, would never receive private files, chat history or prompts. It is not
built, and nothing in this package can reach it.

## Exclusions

Kinds: `path`, `app`, `process`, `window`, `region`, `domain`.

- Path exclusions apply to indexing, retrieval, embeddings, caches and memory
  references. They match the path or any parent, so excluding a folder excludes
  everything under it.
- They are re-checked at retrieval time. Excluding a folder after indexing stops
  its chunks being served, even though the rows remain until reindexed.
- App exclusions gate launching. Domain exclusions gate the helpers that will
  exist when browsing is wired in.

`process`, `window` and `region` are accepted and stored, but nothing consumes
them yet because screen access is not implemented. They are recorded honestly as
PARTIAL rather than claimed as working filters.

## Revocation

`aether revoke <grant>` deletes the grant and every row derived from it (chunks,
memory, cache) and returns the counts. Access is refused from the next call
onwards; there is no cached capability to expire.

```
$ aether revoke g-33dff5523e59
revoked g-33dff5523e59: chunks=14, memories=2, cache=0, grants=1
```

## Memory

Off by default. Enabling requires explicit consent (`aether memory enable`).
Facts are added by the user, never scraped from documents. Each row is listed by
`aether memory list`, deleted by id, and purged when its source grant is revoked.
Values that look like credentials, or that reference a protected path, are
refused at write time.

## Logging

The activity log is append-only. It stores event names, tool names, decisions,
counts and a hashed basename. It does not store file contents, prompt text,
clipboard data or credentials; key names and values matching secret patterns are
redacted before the row is written.

## Telemetry

None. No crash upload, no usage counters, no feature pings. `aether doctor` and
`aether privacy` run locally and send nothing.

## What privacy cannot promise

- A granted folder is readable. If it contains sensitive material, that material
  can be retrieved unless it matches a protected pattern or an exclusion.
- The model runs in local memory. Another process with debug rights could read
  it; the OS-level defence is the sandbox, not the assistant.
- Reminders are plaintext in the local database. Full-disk encryption (LUKS2, see
  ADR-0004) is what protects them at rest, not the assistant.
