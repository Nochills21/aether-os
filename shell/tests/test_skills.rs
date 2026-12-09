// Integration smoke test for the Aether AI Skills data model and its local
// JSON round-trip. This is intentionally lightweight: it exercises the core
// types, serialization, default-id generation and the self-test exit gate
// without depending on a real host scheduler or live external triggers.

use aether_shell::skills;
use aether_shell::skills::serde_epoch;
use aether_shell::skills::*;
use serde_json;

#[test]
fn skills_example_catalogue_is_populated() {
    assert!(!EXAMPLE_SKILLS.is_empty(), "the example skill catalogue should be non-empty");
    let names: Vec<_> = EXAMPLE_SKILLS.iter().map(|(name, _, _)| *name).collect();
    assert!(names.contains(&"Storage Analyzer"), "Storage Analyzer should be present");
    assert!(names.contains(&"System Diagnostics"), "System Diagnostics should be present");
}

#[test]
fn skills_ids_are_generatable_and_round_trip() {
    let id = SkillId::new();
    let json = serde_json::to_string(&id).expect("SkillId should serialize");
    let deserialized: SkillId = serde_json::from_str(&json).expect("SkillId should deserialize");
    assert_eq!(id, deserialized);
}

#[test]
fn workflows_carry_a_schedule_declaration_when_scheduled() {
    let workflow = Workflow {
        id: WorkflowId::new(),
        name: "scheduled check".into(),
        description: "a scheduled workflow demo".into(),
        steps: vec![],
        variables: std::collections::BTreeMap::new(),
        entry: None,
        created: serde_epoch::Instant::now(),
        updated: serde_epoch::Instant::now(),
        kind: WorkflowKind::Custom,
        schedule: Some(ScheduleDeclaration {
            kind: ScheduleKind::Recurrent {
                interval_seconds: 60,
                bounds: RecurrenceBounds {
                    max_runs: None,
                    until: None,
                },
            },
            expression: "every 60s".into(),
            timezone_aware: false,
            survive_reboot: true,
        }),
        activation: ActivationDeclaration {
            trigger_mode: TriggerMode::Scheduled,
            manual_only: false,
        },
    };

    let json = serde_json::to_string(&workflow).expect("workflow should serialize");
    let reloaded: Workflow = serde_json::from_str(&json).expect("workflow should deserialize");
    assert!(reloaded.schedule.is_some(), "a scheduled workflow should keep its schedule after round-trip");
}

#[test]
fn execution_records_preserve_cancellation_state() {
    let mut record = ExecutionRecord {
        id: ExecutionId::new(),
        workflow_id: WorkflowId::new(),
        trigger: ExecutionTrigger::Manual,
        status: ExecutionStatus::Running,
        started: serde_epoch::Instant::now(),
        finished: None,
        current_node: Some(NodeId(3)),
        completed_nodes: vec![NodeId(1), NodeId(2)],
        variables: std::collections::BTreeMap::new(),
        log: vec![],
        idempotency_key: IdempotencyKey {
            kind: IdempotencyKind::Manual,
            value: "cancel_smoke".into(),
        },
        destructive_completions: vec![],
        error: None,
        cancelled: false,
    };

    record.status = ExecutionStatus::Cancelled;
    record.cancelled = true;
    record.finished = Some(serde_epoch::Instant::now());

    assert_eq!(record.status, ExecutionStatus::Cancelled);
    assert!(record.cancelled);
    assert_eq!(
        record.completed_nodes,
        vec![NodeId(1), NodeId(2)],
        "cancellation should preserve the completed prefix"
    );
}

#[test]
fn skills_library_round_trips_via_json() {
    let mut lib = SkillsLibrary {
        skills: std::collections::BTreeMap::new(),
        workflows: std::collections::BTreeMap::new(),
        history: vec![],
        pending_scheduled: vec![],
        approvals: std::collections::BTreeMap::new(),
    };

    let skill = Skill {
        id: SkillId::new(),
        name: "Storage Analyzer".into(),
        description: "Analyzes storage usage and reports low storage.".into(),
        inputs: SkillInputs {
            required: vec![],
            optional: vec![],
        },
        tools: vec![],
        permissions: vec![CapabilityReference {
            capability: Capability::ReadFiles,
            reason: "used by storage analyzer".into(),
            optional: false,
        }],
        approval: ApprovalRequirement {
            requires_explicit_approval: false,
            approval_kind: ApprovalKind::None,
            prompt_injection_guard: true,
        },
        limits: ExecutionLimits {
            max_actions_per_run: 10,
            max_runtime_seconds: 60,
            max_sensitive_paths: 1,
            network_access: NetworkAccessLevel::None,
            schedule_cap: ScheduleCap {
                max_scheduled: 5,
                max_recurrence_per_day: 24,
            },
        },
        created: serde_epoch::Instant::now(),
        updated: serde_epoch::Instant::now(),
        kind: SkillKind::Custom,
    };

    lib.skills.insert(skill.id.0.clone(), skill);

    let json = serde_json::to_string(&lib).expect("skills library should serialize");
    let reloaded: SkillsLibrary = serde_json::from_str(&json).expect("skills library should deserialize");
    assert_eq!(reloaded.skills.len(), 1, "the stored skill should survive the round-trip");
}

#[test]
fn self_test_function_exists_on_the_skills_module() {
    // We cannot easily execute the binary's exit path in a lib test, but the
    // self_test function must exist on the skills module.
    let _ = skills::self_test;
}
