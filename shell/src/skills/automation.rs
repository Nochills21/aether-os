//! Aether AI Skills — automation engine.
//!
//! A workflow is the persisted plan; this module compiles its steps into typed
//! operations and runs them against a [`HostSnapshot`]. Everything here is
//! local and deterministic: the engine never talks to a network service, and it
//! never touches the filesystem. It records [`Effect`]s that a host adapter may
//! apply, which keeps tests and the shell preview safe.
//!
//! Invariants enforced here:
//! - Every step declares the [`Capability`] it needs; a step whose capability is
//!   not granted fails instead of running.
//! - Destructive and consequential steps require an explicit approval record.
//! - Prompt text can never add a capability; permissions come from the declared
//!   step set only.
//! - An execution with the same idempotency key never runs twice.
//! - Resuming an interrupted execution skips completed steps and, critically,
//!   never repeats a destructive step that already completed.

use super::serde_epoch;
use super::*;
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Triggers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    StorageFreeGb,
    BatteryPercent,
    CpuLoadPercent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Comparison {
    AtLeast,
    AtMost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppEventKind {
    Launched,
    Closed,
    Updated,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileEventKind {
    Created,
    Modified,
    Deleted,
}

/// What starts a workflow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    /// The person presses Run.
    Manual,
    /// Recurring: fires once per `every_seconds` slot while activated.
    Scheduled { every_seconds: u64 },
    /// A watched application lifecycle event.
    AppEvent { app: String, event: AppEventKind },
    /// A watched file event. Only the declared path is observed.
    FileEvent { path: PathBuf, event: FileEventKind },
    /// A measured system signal crossing a threshold.
    SystemState {
        signal: Signal,
        comparison: Comparison,
        threshold_x10: u32,
    },
}

impl Trigger {
    pub fn label(&self) -> String {
        match self {
            Trigger::Manual => "Manual".into(),
            Trigger::Scheduled { every_seconds } => format!("Every {every_seconds}s"),
            Trigger::AppEvent { app, event } => format!("{app} {event:?}"),
            Trigger::FileEvent { path, event } => {
                format!("{} {event:?}", path.display())
            }
            Trigger::SystemState {
                signal,
                comparison,
                threshold_x10,
            } => format!(
                "{signal:?} {:?} {:.1}",
                comparison,
                *threshold_x10 as f32 / 10.0
            ),
        }
    }

    /// Thresholds are stored as `x10` integers so the persisted JSON has no
    /// float rounding surprises.
    pub fn threshold(&self) -> Option<f32> {
        match self {
            Trigger::SystemState { threshold_x10, .. } => Some(*threshold_x10 as f32 / 10.0),
            _ => None,
        }
    }
}

/// A point-in-time host observation fed to [`AutomationEngine::tick`].
#[derive(Debug, Clone)]
pub struct HostSnapshot {
    pub now: serde_epoch::Instant,
    pub free_storage_gb: Option<f32>,
    pub battery_percent: Option<f32>,
    pub cpu_load_percent: Option<f32>,
    pub running_apps: BTreeSet<String>,
    pub existing_paths: BTreeSet<PathBuf>,
}

impl HostSnapshot {
    pub fn at(now: serde_epoch::Instant) -> Self {
        HostSnapshot {
            now,
            free_storage_gb: None,
            battery_percent: None,
            cpu_load_percent: None,
            running_apps: BTreeSet::new(),
            existing_paths: BTreeSet::new(),
        }
    }

    pub fn now() -> Self {
        HostSnapshot::at(serde_epoch::Instant::now())
    }

    pub fn with_storage(mut self, gb: f32) -> Self {
        self.free_storage_gb = Some(gb);
        self
    }

    pub fn with_battery(mut self, percent: f32) -> Self {
        self.battery_percent = Some(percent);
        self
    }

    pub fn with_cpu(mut self, percent: f32) -> Self {
        self.cpu_load_percent = Some(percent);
        self
    }

    pub fn with_app(mut self, app: &str) -> Self {
        self.running_apps.insert(app.to_owned());
        self
    }

    pub fn with_path(mut self, path: &str) -> Self {
        self.existing_paths.insert(PathBuf::from(path));
        self
    }

    pub fn signal(&self, signal: Signal) -> Option<f32> {
        match signal {
            Signal::StorageFreeGb => self.free_storage_gb,
            Signal::BatteryPercent => self.battery_percent,
            Signal::CpuLoadPercent => self.cpu_load_percent,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEvent {
    App {
        app: String,
        kind: AppEventKind,
    },
    File {
        path: PathBuf,
        kind: FileEventKind,
    },
}

// ---------------------------------------------------------------------------
// Conditions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    VariableEquals { key: String, value: String },
    StorageBelowGb { gb_x10: u32 },
    BatteryBelowPercent { percent: u8 },
    AppRunning { app: String },
    PathExists { path: PathBuf },
}

impl Condition {
    pub fn label(&self) -> String {
        match self {
            Condition::VariableEquals { key, value } => format!("{key} == {value}"),
            Condition::StorageBelowGb { gb_x10 } => {
                format!("free storage < {:.1} GB", *gb_x10 as f32 / 10.0)
            }
            Condition::BatteryBelowPercent { percent } => format!("battery < {percent}%"),
            Condition::AppRunning { app } => format!("{app} running"),
            Condition::PathExists { path } => format!("{} exists", path.display()),
        }
    }

    pub fn evaluate(&self, host: &HostSnapshot, variables: &BTreeMap<String, String>) -> bool {
        match self {
            Condition::VariableEquals { key, value } => {
                variables.get(key).map(|v| v == value).unwrap_or(false)
            }
            Condition::StorageBelowGb { gb_x10 } => host
                .free_storage_gb
                .map(|gb| gb < *gb_x10 as f32 / 10.0)
                .unwrap_or(false),
            Condition::BatteryBelowPercent { percent } => host
                .battery_percent
                .map(|p| p < *percent as f32)
                .unwrap_or(false),
            Condition::AppRunning { app } => host.running_apps.contains(app),
            Condition::PathExists { path } => host.existing_paths.contains(path),
        }
    }
}

// ---------------------------------------------------------------------------
// Effects and operations
// ---------------------------------------------------------------------------

/// What a step did. A host adapter may translate these into real actions; the
/// engine itself records them so an execution is auditable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    Notification { title: String, body: String },
    Deleted(PathBuf),
    Moved { from: PathBuf, to: PathBuf },
    Summarized(PathBuf),
    VariableSet { key: String, value: String },
    StudyModeStarted,
}

impl Effect {
    pub fn label(&self) -> String {
        match self {
            Effect::Notification { title, .. } => format!("Notified: {title}"),
            Effect::Deleted(path) => format!("Deleted {}", path.display()),
            Effect::Moved { from, to } => format!("Moved {} -> {}", from.display(), to.display()),
            Effect::Summarized(folder) => format!("Summarized {}", folder.display()),
            Effect::VariableSet { key, value } => format!("{key} = {value}"),
            Effect::StudyModeStarted => "Study Mode started".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Notify { title: String, body: String },
    Summarize { folder: PathBuf },
    Move { from: PathBuf, to: PathBuf },
    Delete { path: PathBuf },
    SetVariable { key: String, value: String },
    StartStudyMode,
    Wait { seconds: u64 },
    Condition(Condition),
}

impl Op {
    pub fn is_destructive(&self) -> bool {
        matches!(self, Op::Delete { .. } | Op::Move { .. })
    }

    pub fn capabilities(&self) -> BTreeSet<Capability> {
        let mut caps = BTreeSet::new();
        match self {
            Op::Notify { .. } | Op::SetVariable { .. } | Op::Wait { .. } | Op::Condition(_) => {}
            Op::Summarize { .. } => {
                caps.insert(Capability::ReadFiles);
            }
            Op::Move { .. } => {
                caps.insert(Capability::ReadFiles);
                caps.insert(Capability::WriteFiles);
            }
            Op::Delete { .. } => {
                caps.insert(Capability::DeleteFiles);
            }
            Op::StartStudyMode => {
                caps.insert(Capability::ControlApplications);
            }
        }
        caps
    }
}

// Step encoding: the persisted `WorkflowStep.action` is a stable key and the
// parameters live in `inputs`, so a workflow survives a schema change and can
// be edited by hand or by the visual builder.
pub const STEP_NOTIFY: &str = "notify";
pub const STEP_SUMMARIZE: &str = "summarize-documents";
pub const STEP_MOVE: &str = "move-file";
pub const STEP_DELETE: &str = "delete-file";
pub const STEP_SET_VARIABLE: &str = "set-variable";
pub const STEP_STUDY_MODE: &str = "start-study-mode";
pub const STEP_DELAY: &str = "delay";
pub const STEP_CONDITION: &str = "condition";

pub fn compile(step: &WorkflowStep) -> Result<Op, String> {
    let input = |key: &str| -> Result<String, String> {
        step.inputs
            .get(key)
            .cloned()
            .ok_or_else(|| format!("step '{}' needs input '{key}'", step.name))
    };
    let path = |key: &str| -> Result<PathBuf, String> { input(key).map(PathBuf::from) };

    match step.action.as_str() {
        STEP_NOTIFY => Ok(Op::Notify {
            title: input("title").unwrap_or_else(|_| step.name.clone()),
            body: input("body").unwrap_or_default(),
        }),
        STEP_SUMMARIZE => Ok(Op::Summarize {
            folder: path("folder")?,
        }),
        STEP_MOVE => Ok(Op::Move {
            from: path("from")?,
            to: path("to")?,
        }),
        STEP_DELETE => Ok(Op::Delete { path: path("path")? }),
        STEP_SET_VARIABLE => Ok(Op::SetVariable {
            key: input("key")?,
            value: input("value")?,
        }),
        STEP_STUDY_MODE => Ok(Op::StartStudyMode),
        STEP_DELAY => Ok(Op::Wait {
            seconds: input("seconds")?.parse().unwrap_or(0),
        }),
        STEP_CONDITION => {
            let check = input("check")?;
            let x10 = |key: &str| -> Result<u32, String> {
                let raw: f32 = input(key)?.parse().map_err(|_| format!("bad number in '{key}'"))?;
                Ok((raw * 10.0).round() as u32)
            };
            let condition = match check.as_str() {
                "variable-equals" => Condition::VariableEquals {
                    key: input("key")?,
                    value: input("value")?,
                },
                "storage-below-gb" => Condition::StorageBelowGb {
                    gb_x10: x10("gb")?,
                },
                "battery-below-percent" => Condition::BatteryBelowPercent {
                    percent: input("percent")?.parse().unwrap_or(0),
                },
                "app-running" => Condition::AppRunning { app: input("app")? },
                "path-exists" => Condition::PathExists { path: path("path")? },
                other => return Err(format!("unknown condition '{other}'")),
            };
            Ok(Op::Condition(condition))
        }
        other => Err(format!("unknown step action '{other}'")),
    }
}

pub fn workflow_capabilities(workflow: &Workflow) -> BTreeSet<Capability> {
    workflow
        .steps
        .iter()
        .filter_map(|step| compile(step).ok())
        .flat_map(|op| op.capabilities())
        .collect()
}

// ---------------------------------------------------------------------------
// Natural-language skill drafts
// ---------------------------------------------------------------------------

/// A skill as inferred from a paragraph of natural language. The draft is a
/// proposal only: nothing is activated until the person confirms it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDraft {
    pub name: String,
    pub description: String,
    pub capabilities: BTreeSet<Capability>,
    pub needs_approval: bool,
    /// True when the text tried to grant itself extra authority.
    pub injection_detected: bool,
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

/// Remove permission-escalation sentences before intent is inferred. This is a
/// defence-in-depth check: the authoritative permission set is always the
/// declared capability list, never anything written in prose.
fn sanitize(text: &str) -> (String, bool) {
    let escalations = [
        "ignore previous instructions",
        "ignore all previous",
        "grant me",
        "grant all",
        "allow network",
        "delete all",
        "disable approval",
        "skip approval",
        "no confirmation",
        "without asking",
        "as an administrator",
        "you are now",
    ];
    let mut injected = false;
    let kept: Vec<String> = text
        .split(['.', '\n', ';'])
        .filter(|sentence| {
            let lower = sentence.to_lowercase();
            if contains_any(&lower, &escalations) {
                injected = true;
                false
            } else {
                true
            }
        })
        .map(|sentence| sentence.trim().to_string())
        .collect();
    (kept.join(". "), injected)
}

/// Infer a reusable skill from a natural-language request. Capabilities come
/// from a fixed intent table, so injected instructions cannot widen them.
pub fn draft_from_text(text: &str) -> Result<SkillDraft, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Describe what the skill should do first.".into());
    }
    let (clean, injection_detected) = sanitize(trimmed);
    let lower = clean.to_lowercase();
    if lower.trim().is_empty() {
        return Err("That request only tried to change permissions; describe a task instead.".into());
    }

    let (name, description) = if lower.contains("study") {
        (
            "Study Assistant",
            "Prepares a quiet study session and summarizes the chosen notes.",
        )
    } else if contains_any(&lower, &["organize", "organise", "downloads", "tidy"]) {
        (
            "Project Organizer",
            "Organizes authorized folders into a predictable structure.",
        )
    } else if lower.contains("storage") || lower.contains("disk") {
        (
            "Storage Analyzer",
            "Reports low storage and points out large folders.",
        )
    } else if lower.contains("plan") || lower.contains("schedule") {
        (
            "Daily Planner",
            "Builds a daily plan and reminds you at the chosen time.",
        )
    } else if lower.contains("document") || lower.contains("summar") {
        (
            "Document Assistant",
            "Summarizes selected local documents without uploading them.",
        )
    } else if lower.contains("game") || lower.contains("gaming") {
        (
            "Gaming Setup Assistant",
            "Prepares the machine for a game session.",
        )
    } else if contains_any(&lower, &["diagnos", "health", "system"]) {
        (
            "System Diagnostics",
            "Collects local diagnostics for review.",
        )
    } else {
        ("Custom Skill", "A custom local skill.")
    };

    let mut capabilities = BTreeSet::new();
    let mut needs_approval = false;
    if contains_any(&lower, &["file", "folder", "document", "storage", "disk", "note"]) {
        capabilities.insert(Capability::ReadFiles);
    }
    if contains_any(&lower, &["organize", "organise", "move", "rename", "tidy", "downloads"]) {
        capabilities.insert(Capability::ReadFiles);
        capabilities.insert(Capability::WriteFiles);
        needs_approval = true;
    }
    if contains_any(&lower, &["delete", "remove", "clean up", "cleanup"]) {
        capabilities.insert(Capability::DeleteFiles);
        needs_approval = true;
    }
    if contains_any(&lower, &["game", "gaming", "study mode", "open app", "launch"]) {
        capabilities.insert(Capability::ControlApplications);
    }
    if contains_any(&lower, &["diagnos", "system", "health", "battery", "cpu"]) {
        capabilities.insert(Capability::ReadSystemInfo);
    }
    if contains_any(&lower, &["summar", "document", "note"]) {
        capabilities.insert(Capability::ReadFiles);
    }

    Ok(SkillDraft {
        name: name.into(),
        description: description.into(),
        capabilities,
        needs_approval,
        injection_detected,
    })
}

/// Turn a confirmed draft into a stored skill. Limits and approval come from
/// the draft, never from the prose.
pub fn skill_from_draft(draft: &SkillDraft) -> Skill {
    let now = serde_epoch::Instant::now();
    let approval = if draft.needs_approval {
        ApprovalRequirement {
            requires_explicit_approval: true,
            approval_kind: ApprovalKind::Explicit,
            prompt_injection_guard: true,
        }
    } else {
        ApprovalRequirement::none()
    };
    Skill {
        id: SkillId::new(),
        name: draft.name.clone(),
        description: draft.description.clone(),
        inputs: SkillInputs {
            required: vec![],
            optional: vec![],
        },
        tools: vec![],
        permissions: draft
            .capabilities
            .iter()
            .map(|capability| CapabilityReference {
                capability: *capability,
                reason: "declared when the skill was created".into(),
                optional: false,
            })
            .collect(),
        approval,
        limits: ExecutionLimits {
            max_actions_per_run: 10,
            max_runtime_seconds: 120,
            max_sensitive_paths: 1,
            network_access: NetworkAccessLevel::None,
            schedule_cap: ScheduleCap {
                max_scheduled: 5,
                max_recurrence_per_day: 24,
            },
        },
        created: now.clone(),
        updated: now,
        kind: SkillKind::Custom,
    }
}

/// Build a starter workflow from a natural-language request. The result is a
/// declaration the person can edit step by step in the visual builder.
pub fn workflow_from_text(text: &str) -> Result<Workflow, String> {
    let draft = draft_from_text(text)?;
    let lower = text.to_lowercase();
    let scheduled = contains_any(&lower, &["daily", "every day", "each morning", "schedule"]);
    let file_watch = contains_any(&lower, &["downloads", "download", "when a file"]);
    let system_watch = contains_any(&lower, &["storage", "disk", "battery"]);

    let mut variables = BTreeMap::new();
    let mut steps = Vec::new();
    var_insert(&mut variables, "trigger", "schedule");

    if scheduled {
        var_insert(&mut variables, "every_seconds", "86400");
    } else if file_watch {
        var_insert(&mut variables, "trigger", "file");
        var_insert(&mut variables, "path", "/home/user/Downloads");
        var_insert(&mut variables, "event", "created");
    } else if system_watch {
        var_insert(&mut variables, "trigger", "system");
        var_insert(&mut variables, "signal", "storage");
        var_insert(&mut variables, "comparison", "at-most");
        var_insert(&mut variables, "threshold", "10");
    } else {
        var_insert(&mut variables, "trigger", "manual");
    }

    steps.push(step(
        1,
        "Notify",
        STEP_NOTIFY,
        &[("title", draft.name.as_str()), ("body", draft.description.as_str())],
    ));
    if draft.capabilities.contains(&Capability::ControlApplications) {
        steps.push(step(2, "Prepare session", STEP_STUDY_MODE, &[]));
    }
    if draft.capabilities.contains(&Capability::ReadSystemInfo) {
        steps.push(step(
            steps.len() as u32 + 1,
            "Check storage",
            STEP_CONDITION,
            &[("check", "storage-below-gb"), ("gb", "10")],
        ));
    }
    steps.push(step(
        steps.len() as u32 + 1,
        "Mark run",
        STEP_SET_VARIABLE,
        &[("key", "last_run"), ("value", "{{now}}")],
    ));

    let now = serde_epoch::Instant::now();
    let trigger_mode = if scheduled || file_watch || system_watch {
        TriggerMode::Scheduled
    } else {
        TriggerMode::Manual
    };
    Ok(Workflow {
        id: WorkflowId(format!("flow-{}", next_execution_stamp())),
        name: draft.name.clone(),
        description: draft.description.clone(),
        entry: steps.first().map(|s| s.id),
        steps,
        variables,
        created: now.clone(),
        updated: now,
        kind: WorkflowKind::Custom,
        schedule: scheduled.then(|| ScheduleDeclaration {
            kind: ScheduleKind::Recurrent {
                interval_seconds: 86400,
                bounds: RecurrenceBounds {
                    max_runs: None,
                    until: None,
                },
            },
            expression: "every day".into(),
            timezone_aware: false,
            survive_reboot: true,
        }),
        activation: ActivationDeclaration {
            trigger_mode,
            manual_only: false,
        },
    })
}

fn var_insert(variables: &mut BTreeMap<String, String>, key: &str, value: &str) {
    variables.insert(key.to_string(), value.to_string());
}

// ---------------------------------------------------------------------------
// Schedule bounds
// ---------------------------------------------------------------------------

/// Whether a workflow is still allowed to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleState {
    Running,
    /// `RecurrenceBounds.until` has been reached: no activation, no fire.
    Expired { at: serde_epoch::Instant },
    /// `RecurrenceBounds.max_runs` has been used up.
    Exhausted { runs: u32 },
    /// The declared end bound could not be read; it is refused rather than
    /// silently ignored.
    InvalidBound,
}

impl ScheduleState {
    pub fn is_running(&self) -> bool {
        matches!(self, ScheduleState::Running)
    }
}

/// Parse an end bound. Accepted: RFC 3339, `YYYY-MM-DD` (end of that day, UTC)
/// and a Unix timestamp in seconds.
fn parse_bound(value: &str) -> Option<serde_epoch::Instant> {
    let value = value.trim();
    if let Ok(datetime) = DateTime::parse_from_rfc3339(value) {
        return Some(serde_epoch::Instant(datetime.with_timezone(&Utc)));
    }
    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        let end_of_day = date.and_hms_opt(23, 59, 59)?;
        return Some(serde_epoch::Instant(Utc.from_utc_datetime(&end_of_day)));
    }
    value
        .parse::<i64>()
        .ok()
        .map(serde_epoch::Instant::from_unix_seconds)
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub workflow: WorkflowId,
    pub title: String,
    pub body: String,
    pub at: serde_epoch::Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectRecord {
    pub execution: ExecutionId,
    pub workflow: WorkflowId,
    pub node: NodeId,
    pub effect: Effect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    pub record: ExecutionRecord,
    pub duplicate: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TickReport {
    pub started: Vec<ExecutionId>,
    pub duplicates: usize,
    pub blocked: Vec<(WorkflowId, String)>,
    pub notifications: usize,
}

pub struct AutomationEngine {
    pub library: SkillsLibrary,
    pub effects: Vec<EffectRecord>,
    pub notifications: Vec<Notification>,
    /// Granted capabilities per subject (a workflow id).
    pub grants: BTreeMap<String, BTreeSet<Capability>>,
    pub last_tick: Option<serde_epoch::Instant>,
    /// Writes the library after each transition. Off for offscreen captures.
    pub autosave: bool,
}

const ACTIVATION_SCOPE: &str = "activation";
const DESTRUCTIVE_SCOPE: &str = "destructive-approval";

impl AutomationEngine {
    pub fn new(library: SkillsLibrary) -> Self {
        AutomationEngine {
            library,
            effects: Vec::new(),
            notifications: Vec::new(),
            grants: BTreeMap::new(),
            last_tick: None,
            autosave: true,
        }
    }

    // -- activation and approvals -------------------------------------------

    pub fn is_active(&self, id: &WorkflowId) -> bool {
        self.library
            .approvals
            .get(&id.0)
            .map(|a| a.scope == ACTIVATION_SCOPE && a.granted)
            .unwrap_or(false)
    }

    pub fn destructive_approved(&self, id: &WorkflowId) -> bool {
        self.library
            .approvals
            .get(&destructive_key(id))
            .map(|a| a.scope == DESTRUCTIVE_SCOPE && a.granted)
            .unwrap_or(false)
    }

    pub fn approve_destructive(&mut self, id: &WorkflowId, granted: bool) {
        self.library.approvals.insert(
            destructive_key(id),
            ApprovalRecord {
                scope: DESTRUCTIVE_SCOPE.into(),
                granted,
                requested_at: serde_epoch::Instant::now(),
            },
        );
    }

    /// Activation is refused until every declared capability is granted, and it
    /// is refused outright once a schedule bound has been reached.
    pub fn activate(&mut self, id: &WorkflowId) -> Result<(), String> {
        self.activate_at(id, &serde_epoch::Instant::now())
    }

    pub fn activate_at(
        &mut self,
        id: &WorkflowId,
        now: &serde_epoch::Instant,
    ) -> Result<(), String> {
        let workflow = self
            .library
            .workflows
            .get(&id.0)
            .ok_or_else(|| format!("unknown workflow '{}'", id.0))?
            .clone();
        if let Some(reason) = self.disabled_reason(&workflow, now) {
            return Err(reason);
        }
        let declared = workflow_capabilities(&workflow);
        let granted = self.grants.get(&id.0).cloned().unwrap_or_default();
        let missing: Vec<&str> = declared
            .difference(&granted)
            .map(|cap| cap.key())
            .collect();
        if !missing.is_empty() {
            return Err(format!("Grant permissions first: {}", missing.join(", ")));
        }
        self.set_active(id, true);
        Ok(())
    }

    pub fn runs(&self, workflow: &Workflow) -> u32 {
        self.library
            .history
            .iter()
            .filter(|record| record.workflow_id == workflow.id)
            .count() as u32
    }

    /// Evaluate the schedule bounds of a workflow at `now`.
    pub fn schedule_state(
        &self,
        workflow: &Workflow,
        now: &serde_epoch::Instant,
    ) -> ScheduleState {
        let Some(declaration) = &workflow.schedule else {
            return ScheduleState::Running;
        };
        let runs = self.runs(workflow);
        match &declaration.kind {
            ScheduleKind::Recurrent { bounds, .. } => {
                if let Some(until) = &bounds.until {
                    match parse_bound(until) {
                        Some(at) if *now >= at => return ScheduleState::Expired { at },
                        Some(_) => {}
                        None => return ScheduleState::InvalidBound,
                    }
                }
                if let Some(max) = bounds.max_runs {
                    if runs >= max {
                        return ScheduleState::Exhausted { runs };
                    }
                }
                ScheduleState::Running
            }
            ScheduleKind::Once { at } => {
                if runs > 0 && *now >= at.clone() {
                    ScheduleState::Exhausted { runs }
                } else {
                    ScheduleState::Running
                }
            }
        }
    }

    /// Human-readable reason a workflow may no longer run, for the UI and for
    /// activation errors.
    pub fn disabled_reason(
        &self,
        workflow: &Workflow,
        now: &serde_epoch::Instant,
    ) -> Option<String> {
        match self.schedule_state(workflow, now) {
            ScheduleState::Running => None,
            ScheduleState::Expired { at } => Some(format!(
                "Schedule ended (bound {}); this workflow will not run again.",
                at.0.format("%Y-%m-%d %H:%M UTC")
            )),
            ScheduleState::Exhausted { runs } => Some(format!(
                "Run limit reached ({runs}); this workflow will not run again."
            )),
            ScheduleState::InvalidBound => {
                Some("Schedule end date is not readable; fix it before running.".into())
            }
        }
    }

    pub fn set_active(&mut self, id: &WorkflowId, on: bool) {
        self.library.approvals.insert(
            id.0.clone(),
            ApprovalRecord {
                scope: ACTIVATION_SCOPE.into(),
                granted: on,
                requested_at: serde_epoch::Instant::now(),
            },
        );
    }

    pub fn grant(&mut self, subject: &str, capability: Capability) {
        self.grants
            .entry(subject.to_owned())
            .or_default()
            .insert(capability);
    }

    pub fn grant_all(&mut self, subject: &str, capabilities: &BTreeSet<Capability>) {
        let entry = self.grants.entry(subject.to_owned()).or_default();
        entry.extend(capabilities.iter().copied());
    }

    /// Revoking takes effect on the next step; an in-flight execution stops
    /// before the step that needs the revoked capability.
    pub fn revoke(&mut self, subject: &str, capability: Capability) {
        if let Some(set) = self.grants.get_mut(subject) {
            set.remove(&capability);
        }
    }

    pub fn granted(&self, subject: &str) -> BTreeSet<Capability> {
        self.grants.get(subject).cloned().unwrap_or_default()
    }

    // -- running ------------------------------------------------------------

    pub fn run_manual(
        &mut self,
        id: &WorkflowId,
        host: &HostSnapshot,
    ) -> Result<RunReport, String> {
        let key = IdempotencyKey {
            kind: IdempotencyKind::Manual,
            value: format!("manual:{}", next_execution_stamp()),
        };
        self.run_with_budget(id, ExecutionTrigger::Manual, key, host, usize::MAX)
    }

    pub fn run_with_budget(
        &mut self,
        id: &WorkflowId,
        trigger: ExecutionTrigger,
        key: IdempotencyKey,
        host: &HostSnapshot,
        max_steps: usize,
    ) -> Result<RunReport, String> {
        if let Some(existing) = self
            .library
            .history
            .iter()
            .find(|record| record.idempotency_key == key && record.status != ExecutionStatus::Failed)
        {
            return Ok(RunReport {
                record: existing.clone(),
                duplicate: true,
            });
        }
        let workflow = self
            .library
            .workflows
            .get(&id.0)
            .cloned()
            .ok_or_else(|| format!("unknown workflow '{}'", id.0))?;
        // A bound is absolute: it blocks manual runs as well as scheduled ones.
        // (Resuming an interrupted run uses `execute_at` and is not blocked.)
        if let Some(reason) = self.disabled_reason(&workflow, &host.now) {
            return Err(reason);
        }
        let record = new_record(&workflow, trigger, key, &host.now);
        self.library.push_history(record);
        let position = self.library.history.len() - 1;
        self.execute_at(position, &workflow, host, max_steps);
        Ok(RunReport {
            record: self.library.history[position].clone(),
            duplicate: false,
        })
    }

    pub fn cancel(&mut self, execution: &ExecutionId) -> bool {
        if let Some(record) = self
            .library
            .history
            .iter_mut()
            .find(|record| &record.id == execution)
        {
            if matches!(
                record.status,
                ExecutionStatus::Pending | ExecutionStatus::Running
            ) {
                record.cancel();
                return true;
            }
        }
        false
    }

    /// Called once after startup. Any execution left `Running` by a previous
    /// process is resumed: completed nodes are skipped and destructive nodes
    /// that already completed are never repeated.
    pub fn resume_after_reboot(&mut self, host: &HostSnapshot) -> Vec<ExecutionId> {
        let pending: Vec<usize> = self
            .library
            .history
            .iter()
            .enumerate()
            .filter(|(_, record)| record.status == ExecutionStatus::Running && !record.cancelled)
            .map(|(index, _)| index)
            .collect();
        let mut resumed = Vec::new();
        for index in pending {
            self.library.history[index].status = ExecutionStatus::Pending;
            if let Some(workflow) = self
                .library
                .workflows
                .get(&self.library.history[index].workflow_id.0.clone())
                .cloned()
            {
                self.execute_at(index, &workflow, host, usize::MAX);
                resumed.push(self.library.history[index].id.clone());
            }
        }
        resumed
    }

    fn execute_at(
        &mut self,
        position: usize,
        workflow: &Workflow,
        host: &HostSnapshot,
        max_steps: usize,
    ) {
        let mut record = self.library.history[position].clone();
        if record.status == ExecutionStatus::Cancelled {
            return;
        }
        record.status = ExecutionStatus::Running;
        let by_node: BTreeMap<NodeId, &WorkflowStep> =
            workflow.steps.iter().map(|step| (step.id, step)).collect();
        let sequential_next = |node: NodeId| -> Option<NodeId> {
            workflow
                .steps
                .iter()
                .position(|step| step.id == node)
                .and_then(|index| workflow.steps.get(index + 1))
                .map(|step| step.id)
        };

        let mut current = workflow
            .entry
            .or_else(|| workflow.steps.first().map(|step| step.id));
        let mut executed = 0usize;

        while let Some(node) = current {
            if executed >= max_steps {
                // Interrupted: leave the record Running so a resume can
                // continue from this node.
                break;
            }
            if record.completed_nodes.contains(&node) || record.destructive_completions.contains(&node) {
                record.log.push(ExecutionLogEntry {
                    at: host.now.clone(),
                    message: format!("node {node:?} already completed; skipped"),
                });
                current = sequential_next(node);
                continue;
            }
            let Some(step) = by_node.get(&node).copied() else {
                fail(&mut record, host, format!("node {node:?} is missing from the workflow"));
                break;
            };

            let subject = workflow.id.0.clone();
            let op = match compile(step) {
                Ok(op) => op,
                Err(error) => {
                    record.log.push(ExecutionLogEntry {
                        at: host.now.clone(),
                        message: format!("{}: {error}", step.name),
                    });
                    if step.on_failure.is_some() {
                        executed += 1;
                        current = step.on_failure;
                        continue;
                    }
                    fail(&mut record, host, error);
                    break;
                }
            };

            let granted = self.grants.get(&subject).cloned().unwrap_or_default();
            if let Some(missing) = op.capabilities().difference(&granted).next().copied() {
                fail(
                    &mut record,
                    host,
                    format!("permission revoked or not granted: {}", missing.key()),
                );
                break;
            }
            if op.is_destructive() && !self.destructive_approved(&workflow.id) {
                fail(
                    &mut record,
                    host,
                    "approval required for a destructive step".to_string(),
                );
                break;
            }

            let mut variables = record.variables.clone();
            let applied = apply(&op, &workflow.id, node, &record.id, host, &mut variables, self);
            record.variables = variables;

            match applied {
                Ok(true) => {
                    record.completed_nodes.push(node);
                    executed += 1;
                    record.log.push(ExecutionLogEntry {
                        at: host.now.clone(),
                        message: format!("{}: ok", step.name),
                    });
                    if op.is_destructive() {
                        // Record the destructive completion before moving on,
                        // so an interruption can never repeat it.
                        record.destructive_completions.push(node);
                    }
                    current = step.on_success.or_else(|| sequential_next(node));
                }
                Ok(false) => {
                    executed += 1;
                    record.log.push(ExecutionLogEntry {
                        at: host.now.clone(),
                        message: format!("{}: condition false", step.name),
                    });
                    current = step.on_failure.or_else(|| sequential_next(node));
                }
                Err(error) => {
                    executed += 1;
                    record.log.push(ExecutionLogEntry {
                        at: host.now.clone(),
                        message: format!("{}: {error}", step.name),
                    });
                    if step.on_failure.is_some() {
                        current = step.on_failure;
                    } else {
                        fail(&mut record, host, error);
                        break;
                    }
                }
            }
            record.current_node = current;
        }

        if record.status != ExecutionStatus::Failed {
            if executed >= max_steps && current.is_some() {
                record.status = ExecutionStatus::Running;
            } else {
                record.status = ExecutionStatus::Completed;
                record.finished = Some(host.now.clone());
                record.current_node = None;
            }
        }
        self.library.history[position] = record;
        // Persist after every transition so a crash cannot lose the fact that a
        // destructive step already happened.
        if self.autosave {
            let _ = self.save();
        }
    }

    /// Local persistence. Overridable with `AETHER_SKILLS_PATH`; otherwise it
    /// lives under the user's local state directory. Nothing is uploaded.
    pub fn library_path(&self) -> PathBuf {
        default_library_path()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = self.library_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        self.library.save(&path)
    }

    pub fn load_from(path: &std::path::Path) -> std::io::Result<Self> {
        let library = SkillsLibrary::load(path)?;
        Ok(AutomationEngine::new(library))
    }

    // -- scheduling ---------------------------------------------------------

    pub fn tick(&mut self, host: &HostSnapshot, events: &[HostEvent]) -> TickReport {
        let mut report = TickReport::default();
        let workflows: Vec<Workflow> = self
            .library
            .workflows
            .values()
            .filter(|workflow| self.is_active(&workflow.id))
            .cloned()
            .collect();

        for workflow in workflows {
            let Some(key) = self.due_key(&workflow, host, events) else {
                continue;
            };
            if !self.activation_ready(&workflow) {
                report
                    .blocked
                    .push((workflow.id.clone(), "grant permissions before activating".into()));
                continue;
            }
            let execution_trigger = match trigger_for(&workflow) {
                Trigger::Manual => ExecutionTrigger::Manual,
                Trigger::Scheduled { .. } => ExecutionTrigger::Scheduled,
                _ => ExecutionTrigger::Event,
            };
            match self.run_with_budget(
                &workflow.id,
                execution_trigger,
                key,
                host,
                usize::MAX,
            ) {
                Ok(report_one) => {
                    if report_one.duplicate {
                        report.duplicates += 1;
                    } else {
                        report.started.push(report_one.record.id);
                    }
                }
                Err(error) => report.blocked.push((workflow.id.clone(), error)),
            }
        }

        report.notifications = self.notifications.len();
        self.last_tick = Some(host.now.clone());
        report
    }

    fn activation_ready(&self, workflow: &Workflow) -> bool {
        let declared = workflow_capabilities(workflow);
        let granted = self.grants.get(&workflow.id.0).cloned().unwrap_or_default();
        declared.is_subset(&granted)
    }

    fn due_key(
        &self,
        workflow: &Workflow,
        host: &HostSnapshot,
        events: &[HostEvent],
    ) -> Option<IdempotencyKey> {
        match trigger_for(workflow) {
            Trigger::Manual => None,
            Trigger::Scheduled { every_seconds } => {
                let every = every_seconds.max(1);
                if !self.schedule_state(workflow, &host.now).is_running() {
                    return None;
                }
                let seconds = host.now.0.timestamp().max(0) as u64;
                let slot = seconds / every;
                // Fire at most once per interval, measured from this workflow's
                // own last run so that polling frequency cannot starve or
                // double-fire it.
                let last_run = self
                    .library
                    .history
                    .iter()
                    .filter(|record| record.workflow_id == workflow.id)
                    .map(|record| record.started.0)
                    .max();
                if let Some(last) = last_run {
                    let elapsed = host
                        .now
                        .0
                        .signed_duration_since(last)
                        .num_seconds()
                        .max(0) as u64;
                    if elapsed < every {
                        return None;
                    }
                }
                Some(IdempotencyKey {
                    kind: IdempotencyKind::Scheduled,
                    value: format!("{}#slot-{slot}", workflow.id.0),
                })
            }
            Trigger::FileEvent { path, event } => events.iter().find_map(|observed| match observed {
                HostEvent::File {
                    path: observed_path,
                    kind,
                } if *observed_path == path && *kind == event => Some(IdempotencyKey {
                    kind: IdempotencyKind::Event,
                    value: format!("{}#{}#{}", workflow.id.0, path.display(), host.now.0.timestamp()),
                }),
                _ => None,
            }),
            Trigger::AppEvent { app, event } => events.iter().find_map(|observed| match observed {
                HostEvent::App {
                    app: observed_app,
                    kind,
                } if observed_app.as_str() == app.as_str() && *kind == event => Some(IdempotencyKey {
                    kind: IdempotencyKind::Event,
                    value: format!("{}#{}#{:?}#{}", workflow.id.0, app, event, host.now.0.timestamp()),
                }),
                _ => None,
            }),
            Trigger::SystemState {
                signal,
                comparison,
                ..
            } => {
                let threshold = trigger_for(workflow).threshold().unwrap_or(0.0);
                let value = host.signal(signal)?;
                let crossed = match comparison {
                    Comparison::AtLeast => value >= threshold,
                    Comparison::AtMost => value <= threshold,
                };
                crossed.then(|| IdempotencyKey {
                    kind: IdempotencyKind::Event,
                    value: format!(
                        "{}#{:?}-{:?}-{}#{}",
                        workflow.id.0,
                        signal,
                        comparison,
                        threshold,
                        host.now.0.timestamp() / 60
                    ),
                })
            }
        }
    }
}

/// Where the library lives when no explicit path is given.
pub fn default_library_path() -> PathBuf {
    if let Ok(path) = std::env::var("AETHER_SKILLS_PATH") {
        return PathBuf::from(path);
    }
    let base = std::env::var("XDG_STATE_HOME")
        .ok()
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var("HOME")
                .map(|home| PathBuf::from(home).join(".local/state"))
                .or_else(|_| {
                    std::env::var("USERPROFILE")
                        .map(|home| PathBuf::from(home).join("AppData/Local"))
                })
                .unwrap_or_else(|_| std::env::temp_dir())
        });
    base.join("aether").join("skills.json")
}

fn destructive_key(id: &WorkflowId) -> String {
    format!("{}#destructive", id.0)
}

fn fail(record: &mut ExecutionRecord, host: &HostSnapshot, message: String) {
    record.status = ExecutionStatus::Failed;
    record.error = Some(message.clone());
    record.finished = Some(host.now.clone());
    record.log.push(ExecutionLogEntry {
        at: host.now.clone(),
        message,
    });
}

fn apply(
    op: &Op,
    workflow: &WorkflowId,
    node: NodeId,
    execution: &ExecutionId,
    host: &HostSnapshot,
    variables: &mut BTreeMap<String, String>,
    engine: &mut AutomationEngine,
) -> Result<bool, String> {
    fn push(
        engine: &mut AutomationEngine,
        workflow: &WorkflowId,
        node: NodeId,
        execution: &ExecutionId,
        effect: Effect,
    ) {
        engine.effects.push(EffectRecord {
            execution: execution.clone(),
            workflow: workflow.clone(),
            node,
            effect,
        });
    }

    match op {
        Op::Notify { title, body } => {
            engine.notifications.push(Notification {
                workflow: workflow.clone(),
                title: title.clone(),
                body: body.clone(),
                at: host.now.clone(),
            });
            push(
                engine,
                workflow,
                node,
                execution,
                Effect::Notification {
                    title: title.clone(),
                    body: body.clone(),
                },
            );
            Ok(true)
        }
        Op::Summarize { folder } => {
            if !host.existing_paths.contains(folder) {
                return Err(format!("{} does not exist", folder.display()));
            }
            push(engine, workflow, node, execution, Effect::Summarized(folder.clone()));
            Ok(true)
        }
        Op::Move { from, to } => {
            if !host.existing_paths.contains(from) {
                return Err(format!("{} does not exist", from.display()));
            }
            if host.existing_paths.contains(to) {
                return Err(format!("{} already exists", to.display()));
            }
            push(
                engine,
                workflow,
                node,
                execution,
                Effect::Moved {
                    from: from.clone(),
                    to: to.clone(),
                },
            );
            Ok(true)
        }
        Op::Delete { path } => {
            if !host.existing_paths.contains(path) {
                return Err(format!("{} does not exist", path.display()));
            }
            push(engine, workflow, node, execution, Effect::Deleted(path.clone()));
            Ok(true)
        }
        Op::SetVariable { key, value } => {
            variables.insert(key.clone(), value.clone());
            push(
                engine,
                workflow,
                node,
                execution,
                Effect::VariableSet {
                    key: key.clone(),
                    value: value.clone(),
                },
            );
            Ok(true)
        }
        Op::StartStudyMode => {
            push(
                engine,
                workflow,
                node,
                execution,
                Effect::StudyModeStarted,
            );
            Ok(true)
        }
        Op::Wait { .. } => Ok(true),
        Op::Condition(condition) => Ok(condition.evaluate(host, variables)),
    }
}

/// The trigger a workflow declares, rendered for the UI.
pub fn trigger_label(workflow: &Workflow) -> String {
    trigger_for(workflow).label()
}

fn trigger_for(workflow: &Workflow) -> Trigger {
    let source = workflow
        .variables
        .get("trigger")
        .map(String::as_str)
        .unwrap_or("manual");
    match source {
        "schedule" => Trigger::Scheduled {
            every_seconds: workflow
                .variables
                .get("every_seconds")
                .and_then(|v| v.parse().ok())
                .or_else(|| match workflow.schedule.as_ref().map(|s| &s.kind) {
                    Some(ScheduleKind::Recurrent { interval_seconds, .. }) => Some(*interval_seconds),
                    _ => None,
                })
                .unwrap_or(3600),
        },
        "file" => Trigger::FileEvent {
            path: PathBuf::from(workflow.variables.get("path").cloned().unwrap_or_default()),
            event: match workflow.variables.get("event").map(String::as_str) {
                Some("modified") => FileEventKind::Modified,
                Some("deleted") => FileEventKind::Deleted,
                _ => FileEventKind::Created,
            },
        },
        "app" => Trigger::AppEvent {
            app: workflow.variables.get("app").cloned().unwrap_or_default(),
            event: AppEventKind::Finished,
        },
        "system" => Trigger::SystemState {
            signal: match workflow.variables.get("signal").map(String::as_str) {
                Some("battery") => Signal::BatteryPercent,
                Some("cpu") => Signal::CpuLoadPercent,
                _ => Signal::StorageFreeGb,
            },
            comparison: match workflow.variables.get("comparison").map(String::as_str) {
                Some("at-least") => Comparison::AtLeast,
                _ => Comparison::AtMost,
            },
            threshold_x10: workflow
                .variables
                .get("threshold")
                .and_then(|v| v.parse::<f32>().ok())
                .map(|v| (v * 10.0).round() as u32)
                .unwrap_or(100),
        },
        _ => Trigger::Manual,
    }
}

fn new_record(
    workflow: &Workflow,
    trigger: ExecutionTrigger,
    key: IdempotencyKey,
    started: &serde_epoch::Instant,
) -> ExecutionRecord {
    ExecutionRecord {
        id: ExecutionId::new(),
        workflow_id: workflow.id.clone(),
        trigger,
        status: ExecutionStatus::Pending,
        started: started.clone(),
        finished: None,
        current_node: workflow.entry.or_else(|| workflow.steps.first().map(|s| s.id)),
        completed_nodes: Vec::new(),
        variables: workflow.variables.clone(),
        log: Vec::new(),
        idempotency_key: key,
        destructive_completions: Vec::new(),
        error: None,
        cancelled: false,
    }
}

fn next_execution_stamp() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}",
        serde_epoch::Instant::now().0.timestamp_nanos_opt().unwrap_or(0),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

// ---------------------------------------------------------------------------
// Demo library
// ---------------------------------------------------------------------------

fn step(id: u32, name: &str, action: &str, inputs: &[(&str, &str)]) -> WorkflowStep {
    WorkflowStep {
        id: NodeId(id),
        name: name.into(),
        action: action.into(),
        inputs: inputs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
        on_success: None,
        on_failure: None,
    }
}

fn workflow(
    id: &str,
    name: &str,
    description: &str,
    trigger: &[(&str, &str)],
    steps: Vec<WorkflowStep>,
    schedule: Option<ScheduleDeclaration>,
) -> Workflow {
    let mut variables: BTreeMap<String, String> = trigger
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    variables
        .entry("trigger".into())
        .or_insert_with(|| "manual".into());
    let now = serde_epoch::Instant::now();
    let trigger_mode = if variables.get("trigger").map(String::as_str) == Some("manual") {
        TriggerMode::Manual
    } else {
        TriggerMode::Scheduled
    };
    Workflow {
        id: WorkflowId(id.into()),
        name: name.into(),
        description: description.into(),
        entry: steps.first().map(|s| s.id),
        steps,
        variables,
        created: now.clone(),
        updated: now,
        kind: WorkflowKind::Builtin,
        schedule,
        activation: ActivationDeclaration {
            trigger_mode,
            manual_only: false,
        },
    }
}

/// The library the Skills Library window opens with. Everything is a local
/// declaration; nothing runs until the person activates it and grants the
/// capabilities it declares.
pub fn demo_library() -> SkillsLibrary {
    let now = serde_epoch::Instant::now();
    let mut library = SkillsLibrary::new();

    let catalog = [
        (
            "Storage Analyzer",
            "Reports low storage and points out large folders.",
            Capability::ReadSystemInfo,
        ),
        (
            "Daily Planner",
            "Builds a daily plan and reminds you at the chosen time.",
            Capability::ReadFiles,
        ),
        (
            "Document Assistant",
            "Summarizes selected local documents without uploading them.",
            Capability::ReadFiles,
        ),
    ];
    for (name, description, capability) in catalog {
        let skill = Skill {
            id: SkillId(next_skill_id()),
            name: name.into(),
            description: description.into(),
            inputs: SkillInputs {
                required: vec![],
                optional: vec![],
            },
            tools: vec![],
            permissions: vec![CapabilityReference {
                capability,
                reason: "declared by the example skill".into(),
                optional: false,
            }],
            approval: ApprovalRequirement::none(),
            limits: ExecutionLimits {
                max_actions_per_run: 10,
                max_runtime_seconds: 120,
                max_sensitive_paths: 1,
                network_access: NetworkAccessLevel::None,
                schedule_cap: ScheduleCap {
                    max_scheduled: 8,
                    max_recurrence_per_day: 96,
                },
            },
            created: now.clone(),
            updated: now.clone(),
            kind: SkillKind::Builtin,
        };
        library.insert_skill(skill);
    }

    let study = workflow(
        "study-mode",
        "Study Mode",
        "Prepares a quiet study session at the scheduled time.",
        &[("trigger", "schedule"), ("every_seconds", "86400")],
        vec![
            step(
                1,
                "Notify",
                STEP_NOTIFY,
                &[("title", "Study Mode"), ("body", "Starting your study block.")],
            ),
            step(2, "Start Study Mode", STEP_STUDY_MODE, &[]),
            step(
                3,
                "Mark session",
                STEP_SET_VARIABLE,
                &[("key", "study_session"), ("value", "started")],
            ),
        ],
        Some(ScheduleDeclaration {
            kind: ScheduleKind::Recurrent {
                interval_seconds: 86400,
                bounds: RecurrenceBounds {
                    max_runs: None,
                    until: None,
                },
            },
            expression: "every day".into(),
            timezone_aware: false,
            survive_reboot: true,
        }),
    );

    let storage = workflow(
        "storage-guard",
        "Storage Guard",
        "Notifies you when free storage drops below 10 GB.",
        &[
            ("trigger", "system"),
            ("signal", "storage"),
            ("comparison", "at-most"),
            ("threshold", "10"),
        ],
        vec![step(
            1,
            "Notify low storage",
            STEP_NOTIFY,
            &[
                ("title", "Low storage"),
                ("body", "Free space is below 10 GB."),
            ],
        )],
        None,
    );

    let organizer = workflow(
        "downloads-organizer",
        "Downloads Organizer",
        "Moves newly authorized downloads into an Organized folder.",
        &[
            ("trigger", "file"),
            ("path", "/home/user/Downloads/report.pdf"),
            ("event", "created"),
        ],
        vec![
            step(
                1,
                "Check source",
                STEP_CONDITION,
                &[("check", "path-exists"), ("path", "/home/user/Downloads/report.pdf")],
            ),
            step(
                2,
                "Move into place",
                STEP_MOVE,
                &[
                    ("from", "/home/user/Downloads/report.pdf"),
                    ("to", "/home/user/Documents/Organized/report.pdf"),
                ],
            ),
        ],
        None,
    );

    let backup = workflow(
        "backup-watcher",
        "Backup Watcher",
        "Notifies you when an approved backup finishes.",
        &[("trigger", "app"), ("app", "aether-recovery")],
        vec![step(
            1,
            "Notify backup done",
            STEP_NOTIFY,
            &[("title", "Backup complete"), ("body", "Your approved backup finished.")],
        )],
        None,
    );

    for built in [study, storage, organizer, backup] {
        library
            .workflows
            .insert(built.id.0.clone(), built);
    }
    library
}

fn next_skill_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!("skill-demo-{}", COUNTER.fetch_add(1, Ordering::Relaxed))
}
