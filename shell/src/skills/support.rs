//! Aether AI Skills — harness and self-test helper.
//!
//! Provides a minimal deterministic harness for the skills data model and a
//! `self_test()` entrypoint that returns an `i32` exit code so the shell can
//! gate a `--test-skills` style check without needing the binary to reach a
//! full UI state.

use super::*;

pub fn self_test() -> i32 {
    let mut failures = 0i32;

    if check_id_generation().is_err() {
        failures += 1;
    }
    if check_workflow_schedule_round_trip().is_err() {
        failures += 1;
    }
    if check_execution_cancellation_state().is_err() {
        failures += 1;
    }
    if check_library_json_round_trip().is_err() {
        failures += 1;
    }
    if check_ser_de_epoch_instant().is_err() {
        failures += 1;
    }

    failures
}

fn check_id_generation() -> Result<(), String> {
    let a = SkillId::new();
    let b = SkillId::new();
    if a.0.is_empty() {
        return Err("SkillId should not be empty".into());
    }
    if a == b {
        return Err("SkillId should be unique per call".into());
    }
    Ok(())
}

fn check_workflow_schedule_round_trip() -> Result<(), String> {
    let schedule = WorkflowSchedule {
        kind: ScheduleKind::Recurrent {
            interval_seconds: 60,
            bounds: RecurrenceBounds {
                max_runs: Some(10),
                until: None::<String>,
            },
        },
        expression: "every 60s".into(),
        timezone_aware: false,
        survive_reboot: true,
    };
    let json = serde_json::to_string(&schedule).map_err(|e| e.to_string())?;
    let parsed: WorkflowSchedule = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    if parsed != schedule {
        return Err("WorkflowSchedule round-trip failed".into());
    }
    Ok(())
}

fn check_execution_cancellation_state() -> Result<(), String> {
    let mut record = ExecutionRecord::new(SkillId::new(), vec![NodeId(1), NodeId(2)]);
    if record.status != ExecutionStatus::Pending {
        return Err("new ExecutionRecord should be Pending".into());
    }
    record.completed_nodes.push(NodeId(1));
    record.cancel();
    if record.status != ExecutionStatus::Cancelled || !record.cancelled {
        return Err("cancel should mark the record Cancelled".into());
    }
    if record.completed_nodes != vec![NodeId(1)] {
        return Err("cancel should preserve the completed prefix".into());
    }
    Ok(())
}

fn check_library_json_round_trip() -> Result<(), String> {
    let mut library = SkillsLibrary::new();
    library.insert_skill(example_skill());
    let mut tmp = std::env::temp_dir();
    tmp.push("aether-skills-library.json");
    let path = tmp.as_path();
    library
        .save(path)
        .map_err(|e| format!("library save failed: {e}"))?;
    let loaded = SkillsLibrary::load(path).map_err(|e| format!("library load failed: {e}"))?;
    if loaded != library {
        return Err("library round-trip mismatch".into());
    }
    if loaded.skills_count() != 1 {
        return Err("library round-trip lost the stored skill".into());
    }
    Ok(())
}

fn check_ser_de_epoch_instant() -> Result<(), String> {
    let instant = serde_epoch::Instant::now();
    let json = serde_json::to_string(&instant).map_err(|e| e.to_string())?;
    let parsed: serde_epoch::Instant = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    if parsed.duration_since_epoch() != instant.duration_since_epoch() {
        return Err("EpochInstant round-trip failed".into());
    }
    Ok(())
}

fn example_skill() -> Skill {
    let now = serde_epoch::Instant::now();
    Skill {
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
            reason: "storage analysis needs to measure local files".into(),
            optional: false,
        }],
        approval: ApprovalRequirement::none(),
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
        created: now.clone(),
        updated: now,
        kind: SkillKind::Custom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_generation_is_nonempty() {
        let id = SkillId::new();
        assert!(!id.0.is_empty());
    }

    #[test]
    fn workflow_schedule_round_trip() {
        let schedule = WorkflowSchedule {
            kind: ScheduleKind::Recurrent {
                interval_seconds: 60,
                bounds: RecurrenceBounds {
                    max_runs: Some(10),
                    until: None::<String>,
                },
            },
            expression: "every 60s".into(),
            timezone_aware: false,
            survive_reboot: true,
        };
        let json = serde_json::to_string(&schedule).unwrap();
        let parsed: WorkflowSchedule = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.expression, schedule.expression);
    }

    #[test]
    fn new_execution_is_pending() {
        let record = ExecutionRecord::new(SkillId::new(), vec![]);
        assert_eq!(record.status, ExecutionStatus::Pending);
    }

    #[test]
    fn library_json_round_trip() {
        let library = SkillsLibrary::new();
        let mut tmp = std::env::temp_dir();
        tmp.push("aether-skills-library.json");
        let path = tmp.as_path();
        library.save(path).unwrap();
        let loaded = SkillsLibrary::load(path).unwrap();
        assert_eq!(loaded.skills_count(), library.skills_count());
    }

    #[test]
    fn ser_de_epoch_instant() {
        let instant = serde_epoch::Instant::now();
        let json = serde_json::to_string(&instant).unwrap();
        let parsed: serde_epoch::Instant = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.duration_since_epoch(), instant.duration_since_epoch());
    }
}
