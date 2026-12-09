//! Aether AI Skills — data model and harness entrypoints.
//!
//! This module carries the Skill / Workflow / Execution / Store types and the
//! Capability Broker contract. Skills never get ambient authority: every skill
//! declares the capabilities it wants, the limits it runs under, and whether a
//! human has to approve it before anything destructive happens.
//!
//! The data model is intentionally serializable: the whole library round-trips
//! through JSON on disk, so the shell can reload scheduled work after a reboot.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

pub use crate::security::security as security;

pub mod automation;
pub mod serde_epoch;
mod support;

pub use support::self_test;

// ---------------------------------------------------------------------------
// Identifiers
// ---------------------------------------------------------------------------

/// Monotonic-per-process, time-seeded identifier. The counter keeps two ids
/// generated in the same nanosecond distinct; the stamp keeps ids from separate
/// runs distinct.
fn next_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{prefix}-{stamp:x}-{n:x}")
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SkillId(pub String);

impl SkillId {
    pub fn new() -> Self {
        SkillId(next_id("skill"))
    }
}

impl Default for SkillId {
    fn default() -> Self {
        SkillId::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct WorkflowId(pub String);

impl WorkflowId {
    pub fn new() -> Self {
        WorkflowId(next_id("workflow"))
    }
}

impl Default for WorkflowId {
    fn default() -> Self {
        WorkflowId::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ExecutionId(pub String);

impl ExecutionId {
    pub fn new() -> Self {
        ExecutionId(next_id("execution"))
    }
}

impl Default for ExecutionId {
    fn default() -> Self {
        ExecutionId::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u32);

// ---------------------------------------------------------------------------
// Capabilities and approval
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Capability {
    ReadFiles,
    WriteFiles,
    DeleteFiles,
    ReadSystemInfo,
    RunCommands,
    NetworkAccess,
    Clipboard,
    ControlApplications,
}

impl Capability {
    pub fn key(self) -> &'static str {
        match self {
            Capability::ReadFiles => "read-files",
            Capability::WriteFiles => "write-files",
            Capability::DeleteFiles => "delete-files",
            Capability::ReadSystemInfo => "read-system-info",
            Capability::RunCommands => "run-commands",
            Capability::NetworkAccess => "network-access",
            Capability::Clipboard => "clipboard",
            Capability::ControlApplications => "control-applications",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityReference {
    pub capability: Capability,
    pub reason: String,
    pub optional: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalKind {
    None,
    Explicit,
    PerRun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequirement {
    pub requires_explicit_approval: bool,
    pub approval_kind: ApprovalKind,
    pub prompt_injection_guard: bool,
}

impl ApprovalRequirement {
    pub fn none() -> Self {
        ApprovalRequirement {
            requires_explicit_approval: false,
            approval_kind: ApprovalKind::None,
            prompt_injection_guard: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Limits
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkAccessLevel {
    None,
    Restricted,
    Unrestricted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleCap {
    pub max_scheduled: u32,
    pub max_recurrence_per_day: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionLimits {
    pub max_actions_per_run: u32,
    pub max_runtime_seconds: u64,
    pub max_sensitive_paths: u32,
    pub network_access: NetworkAccessLevel,
    pub schedule_cap: ScheduleCap,
}

// ---------------------------------------------------------------------------
// Skills
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillKind {
    Custom,
    Builtin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInputs {
    pub required: Vec<String>,
    pub optional: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolReference {
    pub name: String,
    pub description: String,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    pub description: String,
    pub inputs: SkillInputs,
    pub tools: Vec<ToolReference>,
    pub permissions: Vec<CapabilityReference>,
    pub approval: ApprovalRequirement,
    pub limits: ExecutionLimits,
    pub created: serde_epoch::Instant,
    pub updated: serde_epoch::Instant,
    pub kind: SkillKind,
}

// ---------------------------------------------------------------------------
// Workflows and schedules
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurrenceBounds {
    pub max_runs: Option<u32>,
    pub until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScheduleKind {
    Once {
        at: serde_epoch::Instant,
    },
    Recurrent {
        interval_seconds: u64,
        bounds: RecurrenceBounds,
    },
}

/// A schedule declaration carried by a workflow or stored on its own.
///
/// `WorkflowSchedule` is the historical name for this record and is kept as an
/// alias so existing callers keep compiling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleDeclaration {
    pub kind: ScheduleKind,
    pub expression: String,
    pub timezone_aware: bool,
    pub survive_reboot: bool,
}

pub type WorkflowSchedule = ScheduleDeclaration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkflowKind {
    Custom,
    Builtin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerMode {
    Manual,
    Scheduled,
    Event,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivationDeclaration {
    pub trigger_mode: TriggerMode,
    pub manual_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowStep {
    pub id: NodeId,
    pub name: String,
    pub action: String,
    pub inputs: BTreeMap<String, String>,
    /// Step to jump to when this step succeeds, or when a condition is true.
    pub on_success: Option<NodeId>,
    /// Step to jump to when this step fails, or when a condition is false.
    pub on_failure: Option<NodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workflow {
    pub id: WorkflowId,
    pub name: String,
    pub description: String,
    pub steps: Vec<WorkflowStep>,
    pub variables: BTreeMap<String, String>,
    pub entry: Option<NodeId>,
    pub created: serde_epoch::Instant,
    pub updated: serde_epoch::Instant,
    pub kind: WorkflowKind,
    pub schedule: Option<ScheduleDeclaration>,
    pub activation: ActivationDeclaration,
}

// ---------------------------------------------------------------------------
// Executions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionTrigger {
    Manual,
    Scheduled,
    Event,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IdempotencyKind {
    Manual,
    Scheduled,
    Event,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdempotencyKey {
    pub kind: IdempotencyKind,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionLogEntry {
    pub at: serde_epoch::Instant,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionRecord {
    pub id: ExecutionId,
    pub workflow_id: WorkflowId,
    pub trigger: ExecutionTrigger,
    pub status: ExecutionStatus,
    pub started: serde_epoch::Instant,
    pub finished: Option<serde_epoch::Instant>,
    pub current_node: Option<NodeId>,
    pub completed_nodes: Vec<NodeId>,
    pub variables: BTreeMap<String, String>,
    pub log: Vec<ExecutionLogEntry>,
    pub idempotency_key: IdempotencyKey,
    pub destructive_completions: Vec<NodeId>,
    pub error: Option<String>,
    pub cancelled: bool,
}

impl ExecutionRecord {
    /// Queue an execution of `skill_id` over `nodes`. A fresh record is
    /// `Pending` and holds no completed nodes yet.
    pub fn new(skill_id: SkillId, nodes: Vec<NodeId>) -> Self {
        ExecutionRecord {
            id: ExecutionId::new(),
            workflow_id: WorkflowId(format!("skill:{}", skill_id.0)),
            trigger: ExecutionTrigger::Manual,
            status: ExecutionStatus::Pending,
            started: serde_epoch::Instant::now(),
            finished: None,
            current_node: nodes.first().copied(),
            completed_nodes: Vec::new(),
            variables: BTreeMap::new(),
            log: Vec::new(),
            idempotency_key: IdempotencyKey {
                kind: IdempotencyKind::Manual,
                value: skill_id.0.clone(),
            },
            destructive_completions: Vec::new(),
            error: None,
            cancelled: false,
        }
    }

    /// Cancel a run. The completed prefix is preserved so resuming a workflow
    /// never repeats a step that already finished.
    pub fn cancel(&mut self) {
        if matches!(self.status, ExecutionStatus::Pending | ExecutionStatus::Running) {
            self.status = ExecutionStatus::Cancelled;
            self.cancelled = true;
            self.finished = Some(serde_epoch::Instant::now());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingRun {
    pub workflow_id: WorkflowId,
    pub due: serde_epoch::Instant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRecord {
    pub scope: String,
    pub granted: bool,
    pub requested_at: serde_epoch::Instant,
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsLibrary {
    pub skills: BTreeMap<String, Skill>,
    pub workflows: BTreeMap<String, Workflow>,
    pub history: Vec<ExecutionRecord>,
    pub pending_scheduled: Vec<PendingRun>,
    pub approvals: BTreeMap<String, ApprovalRecord>,
}

impl SkillsLibrary {
    pub fn new() -> Self {
        SkillsLibrary {
            skills: BTreeMap::new(),
            workflows: BTreeMap::new(),
            history: Vec::new(),
            pending_scheduled: Vec::new(),
            approvals: BTreeMap::new(),
        }
    }

    pub fn skills_count(&self) -> usize {
        self.skills.len()
    }

    pub fn insert_skill(&mut self, skill: Skill) {
        self.skills.insert(skill.id.0.clone(), skill);
    }

    pub fn skill(&self, id: &str) -> Option<&Skill> {
        self.skills.get(id)
    }

    pub fn push_history(&mut self, record: ExecutionRecord) {
        self.history.push(record);
    }
}

impl Default for SkillsLibrary {
    fn default() -> Self {
        SkillsLibrary::new()
    }
}

pub trait LoadSave {
    fn save(&self, path: &Path) -> io::Result<()>;
    fn load(path: &Path) -> io::Result<Self>
    where
        Self: Sized;
}

impl LoadSave for SkillsLibrary {
    fn save(&self, path: &Path) -> io::Result<()> {
        let file = std::fs::File::create(path)?;
        serde_json::to_writer_pretty(file, self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        Ok(())
    }

    fn load(path: &Path) -> io::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        serde_json::from_str(&content).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }
}

// ---------------------------------------------------------------------------
// Example catalogue
// ---------------------------------------------------------------------------

/// `(name, description, primary capability)` for the skills shipped with the
/// shell as examples. These are declarations only; nothing runs until a user
/// approves a skill.
pub const EXAMPLE_SKILLS: &[(&str, &str, &str)] = &[
    (
        "Storage Analyzer",
        "Analyzes storage usage and reports low storage.",
        "read-files",
    ),
    (
        "System Diagnostics",
        "Collects local system diagnostics for review.",
        "read-system-info",
    ),
    (
        "Cleanup Planner",
        "Proposes files that are safe to remove and waits for approval.",
        "read-files",
    ),
];
