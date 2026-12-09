# Aether AI Skills & Advanced Automation

Aether AI is a local computer agent, not a chat page. It carries reusable
**skills** (what it is allowed to do) and **workflows** (when and in what order),
and it keeps the person in control at every step: nothing runs until a workflow
is activated, and every capability it uses was declared in advance.

The whole surface lives in one window: **Aether Flow → Skills Library**
(`aether-shell --screen skills`).

Nothing here uploads documents, conversation history or personal memory. The
library, the history and the approval records are a single local JSON file
(`$XDG_STATE_HOME/aether/skills.json`, or `%USERPROFILE%/AppData/Local/aether/skills.json`
on Windows, override with `AETHER_SKILLS_PATH`).

---

## 1. Custom skills

A skill is a declaration:

| Field | Meaning |
| --- | --- |
| `id` | Stable local identifier (`skill-<time>-<counter>`). |
| `name`, `description` | What the person sees. |
| `inputs` | Required and optional named inputs. |
| `tools` | Declared tool references (none are privileged). |
| `permissions` | `CapabilityReference` list: capability, reason, optional. |
| `approval` | `requires_explicit_approval`, `ApprovalKind`, prompt-injection guard. |
| `limits` | Actions per run, runtime, sensitive paths, network access, schedule caps. |
| `kind` | `Builtin` or `Custom`. |

Skills are created in two ways:

1. **Natural language.** Type a request in *Custom skills → Describe a skill*.
   `automation::draft_from_text` infers the name, description and capability set
   from a fixed intent table. The draft is shown with its permissions and limits;
   nothing is stored until *Save to library* is pressed.
2. **Built in.** Storage Analyzer, Daily Planner and Document Assistant ship as
   examples; the catalogue is `automation::EXAMPLE_SKILLS`-style data in
   `automation::demo_library`.

### Prompt injection

`draft_from_text` first runs `sanitize`, which removes sentences that try to
escalate authority ("ignore previous instructions", "grant all", "delete all",
"without asking", …) and reports `injection_detected`. Capabilities are then
derived **only** from the sanitized intent table. Prose can never add a
capability; the authoritative set is always the declared `Capability` list. If a
workflow's steps need a capability that was not granted, the step fails at
execution time and the workflow cannot even be activated.

---

## 2. Visual workflow builder

A workflow is a persisted plan: `Workflow { id, name, description, steps,
variables, entry, created, updated, kind, schedule, activation }`.

Each step is `WorkflowStep { id: NodeId, name, action, inputs, on_success,
on_failure }`, where `action` is a stable key and `inputs` holds its parameters.
That keeps workflows editable both in the builder and by hand, and it survives
schema changes.

Supported step actions (`skills::automation`):

| Action key | Parameters | Capability |
| --- | --- | --- |
| `notify` | `title`, `body` | — |
| `condition` | `check` (`variable-equals`, `storage-below-gb`, `battery-below-percent`, `app-running`, `path-exists`) plus parameters | — |
| `delay` | `seconds` | — |
| `set-variable` | `key`, `value` | — |
| `summarize-documents` | `folder` | `read-files` |
| `move-file` | `from`, `to` | `read-files`, `write-files` |
| `delete-file` | `path` | `delete-files` |
| `start-study-mode` | — | `control-applications` |

**Branches.** `on_success` is where a step (or a true condition) goes next;
`on_failure` is the failure branch (or a false condition). Either may be empty,
in which case the next step in order is used. The builder shows the graph as
connected node cards with a `fail → N` marker and an inspector for editing a
step's name, its inputs, and the failure branch.

**Triggers, variables, repetition.** The trigger lives in the workflow's
`variables` (`trigger = manual | schedule | file | app | system`) together with
its parameters (`every_seconds`, `path`, `event`, `app`, `signal`,
`comparison`, `threshold`). Repetition is expressed as `schedule.kind =
Recurrent { interval_seconds, bounds }`, with `RecurrenceBounds { max_runs,
until }`. Variables are seeded into the execution and can be updated by
`set-variable`.

**Natural-language creation.** *Workflow builder → Describe an automation → Build*
uses `automation::workflow_from_text`, which creates a starter workflow
(trigger + notify + optional session/condition steps) that is then edited
manually. The draft grants only its declared capabilities.

---

## 3. Automation

`AutomationEngine::tick(&HostSnapshot, &[HostEvent])` evaluates every activated
workflow:

| Trigger | Fires when |
| --- | --- |
| `Manual` | The person presses *Run now*. |
| `Scheduled { every_seconds }` | At most once per interval, measured from that workflow's own last run, optionally bounded by `max_runs`. |
| `AppEvent { app, event }` | A watched application event (`Launched`, `Closed`, `Updated`, `Finished`) is observed. |
| `FileEvent { path, event }` | A watched path reports `Created`, `Modified` or `Deleted`. Only the declared path is observed. |
| `SystemState { signal, comparison, threshold_x10 }` | Free storage, battery or CPU load crosses the threshold. Thresholds are stored as `x10` integers to avoid float drift in JSON. |

**Bounds are enforced, not advisory.** `until` accepts an RFC 3339 timestamp,
`YYYY-MM-DD` (the end of that day, UTC) or Unix seconds; anything unparseable is
refused as `InvalidBound` rather than ignored. The engine exposes
`schedule_state` — `Running`, `Expired { at }`, `Exhausted { runs }` or
`InvalidBound` — and `disabled_reason` for the UI. At the bound: scheduled
`tick`s stop firing (`due_key` returns nothing), `activate`/`activate_at` return
an error, and `run_with_budget` refuses manual runs as well. The one deliberate
exception is `resume_after_reboot`, which may finish an already-interrupted run
so a crash cannot strand destructive work half-done.

Examples shipped in the demo library: *Study Mode* (daily schedule → notify →
start session), *Storage Guard* (storage ≤ 10 GB → notify), *Downloads Organizer*
(file created → condition → move), *Backup Watcher* (app finished → notify).

The engine is deterministic and side-effect free. Steps produce `Effect`s
(`Notification`, `Deleted`, `Moved`, `Summarized`, `VariableSet`,
`StudyModeStarted`) that are recorded with their execution and node. A host
adapter may apply them; the shell shows them in history and routes notifications
to the notification centre (`Cmd::SkillNotify`). Because the engine itself never
touches the filesystem or network, an automation cannot destroy data as a side
effect of being tested.

---

## 4. Permission architecture

The Capability Broker is the only source of authority:

```
Capability = ReadFiles | WriteFiles | DeleteFiles | ReadSystemInfo
           | RunCommands | NetworkAccess | Clipboard | ControlApplications
```

Rules, all enforced in `AutomationEngine`:

1. **Declare before activation.** `activate()` computes the workflow's declared
   capabilities from its steps (`workflow_capabilities`) and refuses with
   `Grant permissions first: <list>` if any is not granted.
2. **Check before every step.** A step whose capability was revoked stops the run
   with `permission revoked or not granted: <capability>`; nothing is applied.
3. **Destructive/consequential steps need a separate approval.**
   `delete-file` and `move-file` require an explicit *Allow destructive* switch
   per workflow (`approvals["<id>#destructive"]`). Without it the run fails with
   `approval required for a destructive step` and no effect is recorded.
4. **Prompt injection cannot grant authority.** Text is never an input to the
   permission set.
5. **Revocation also deactivates.** Revoking a capability in the Permissions tab
   turns the workflow off, so it cannot start again silently.

Network access is declared as a capability but the engine performs no network
operations; there is no network step in this build.

---

## 5. Execution reliability

- **History.** Every attempt is an `ExecutionRecord` in `library.history` with
  status `Pending → Running → Completed | Failed | Cancelled`, a step log,
  variables, error text and the idempotency key.
- **Progress.** `completed_nodes` and `current_node` drive the progress display
  (`n/total steps`) and let a resume continue exactly where it stopped.
- **Cancellation.** `cancel()` moves a pending/running record to `Cancelled` and
  records `cancelled = true`. Cancelled records are never resumed.
- **Duplicate prevention.** Each occurrence has an `IdempotencyKey`
  (`Manual`, `Scheduled` with a slot, or `Event`). A key that already has a
  non-failed record is skipped and reported as a duplicate; the same scheduled
  slot cannot run twice, no matter how often the shell polls.
- **Interruption recovery.** `run_with_budget(..., max_steps)` leaves the record
  `Running` when the budget is exhausted (this is also how a crash is modelled).
  `resume_after_reboot()` finds every `Running` record, skips nodes already in
  `completed_nodes`, and — critically — skips nodes in `destructive_completions`,
  so a completed destructive action is **never repeated**.
- **Verification.** A resumed destructive node is logged as `already completed;
  skipped`, and the engine persists the library after every transition so the
  destructive-completion list cannot be lost to a crash.
- **Reboot persistence.** Workflows, history, variables and approvals live in
  the local JSON library. Activation is stored as an `ApprovalRecord`
  (`scope = "activation"`), so an activated workflow is still activated after a
  restart. Scheduled workflows carry `survive_reboot`.

---

## 6. Interface

`Aether Flow` window, six sections:

1. **Installed** — skill cards with description, capability chips, approval
   badge and execution limits.
2. **Custom skills** — natural-language composer, draft preview (permissions,
   approval, injection warning) and *Save to library*.
3. **Workflow builder** — workflow list, natural-language *Build*, node graph
   with connectors and failure branches, per-step inspector (name, inputs,
   failure branch, add/remove steps), *Run now* and *Activate*. A workflow past
   its bound shows a muted *Expired · stopped* / *Run limit reached* / *Fix the
   end date* pill in place of both buttons, with the reason printed under it.
4. **Execution history** — runs with status, progress, error text, *Cancel* for
   live runs and *Resume interrupted*.
5. **Permissions** — every declared capability per workflow as a toggle. Granting
   is immediate; revoking also deactivates.
6. **Activation** — trigger per workflow, activation switch, *Allow destructive*
   approval, and *Check schedules now* (runs one `tick`). A bounded workflow past
   its bound shows *Expired* (or *Limit reached* / *Bad end date*) instead of a
   switch, and clicking the row explains why.

Local notifications raised by workflows appear in a strip and are pushed to the
shell's notification centre.

---

## 7. Privacy

- Workflows, skills, history, approvals and notifications are local files only.
- The engine has no network code path and no network step; `NetworkAccess` is a
  declaration that nothing currently uses.
- Document summarization (`summarize-documents`) records an effect against a
  local folder path; nothing is read from or written to an external service.
- Drafts are deterministic string processing; no model call is made.

---

## 8. Testing

`shell/tests/test_automation.rs` covers the guarantees above:

| Test | Guarantee |
| --- | --- |
| `recurring_workflow_runs_once_per_slot` | Recurring schedules fire once per interval and never double-fire on repeated ticks. |
| `interrupted_execution_does_not_repeat_destructive_work` | A budget-interrupted run resumes and does not repeat the completed delete. |
| `revoked_permission_blocks_the_step` | A revoked capability stops the step and records no effect. |
| `prompt_injection_cannot_grant_permissions` | Injected prose is reported and cannot add network/delete rights; the workflow is refused at activation. |
| `cancellation_stops_further_steps` | Cancel preserves the prefix, blocks further steps and is never resumed. |
| `manual_runs_are_deduplicated_by_idempotency_key` | The same key cannot run twice. |
| `library_and_activation_survive_reboot` | Library, activation and an interrupted record survive a reload and complete. |
| `bounded_workflow_stops_at_until` | A workflow with `until` runs before the bound, then never fires again; activation and manual runs are refused and `schedule_state`/`disabled_reason` report `Expired` for the UI. |
| `bounded_workflow_stops_at_max_runs` | After `max_runs` executions a further tick does not fire, manual runs are refused and the state is `Exhausted`. |

Additional coverage: `shell/tests/test_skills.rs` (model + JSON round-trip) and
the in-module unit tests in `src/skills/support.rs`.

Run everything:

```sh
cd shell
cargo test
cargo run -- --test-skills      # skills self-test, exit code 0
cargo run -- --test-security    # security harness, exit code 0
cargo run -- --screen skills    # the Skills Library window
```

The offscreen capture harness renders every Skills section at 1280x800 and
1920x1080 (`--capture-all <dir>` → `skills-<section>-<w>x<h>.png`). Captures use
`SkillsFlowState::demo()` with autosave off, so reviewing layouts never touches
the local library file.

---

## 9. Current limits

- The engine records effects but does not itself mutate the filesystem or drive
  applications; a privileged host adapter is the next layer.
- Grants are session state, not persisted; activation and the approval records
  are persisted. A restart therefore asks for write/delete grants again.
- Natural-language parsing is a local intent table, not a language model.
- Both `max_runs` and `until` are enforced against activation, scheduled ticks
  and manual runs; `until` formats are RFC 3339, `YYYY-MM-DD` (end of day UTC)
  and Unix seconds, and an invalid bound refuses activation with *Fix the end
  date* rather than being ignored.
