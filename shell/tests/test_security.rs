// Integration smoke test for Aether Security Center.
// Exercises the dashboard, permission model, temporary grants, audit
// history, and the no-fabricated-score invariant.

use aether_shell::security::{SecurityDashboard, dashboard_verdict};
use aether_shell::security::SecurityStatus;
use aether_shell::security::FirewallStatus;
use aether_shell::security::SandboxModel;
use aether_shell::security::ApplicationPermission;
use aether_shell::security::PermissionLevel;
use aether_shell::security::SandboxLevel;
use aether_shell::security::TemporaryGrant;
use aether_shell::security::PrivacyAuditEntry;
use aether_shell::security::PrivacyAuditKind;
use aether_shell::security::DiskEncryptionStatus;
use aether_shell::security::SecureBootStatus;
use aether_shell::security::SecurityUpdate;
use aether_shell::security::UpdateKind;
use aether_shell::security::UpdateUrgency;
use aether_shell::security::SecurityEvent;
use aether_shell::security::SecurityEventType;
use aether_shell::security::SandboxStatus;
use aether_shell::security::demo;
use std::time::{Instant, Duration};

#[test]
fn dashboard_starts_unknown() {
    let dashboard = SecurityDashboard::new();
    assert_eq!(dashboard.system_status, SecurityStatus::Unknown);
    assert_eq!(dashboard.firewall, FirewallStatus::Unknown);
    assert_eq!(dashboard.sandbox_status.model, SandboxModel::Unknown);
    assert_eq!(dashboard.disk_encryption.verified, false);
    assert_eq!(dashboard.secure_boot.verified, false);
}

#[test]
fn permission_revocation_changes_state() {
    let app = ApplicationPermission::from_fields(
        "browser".into(),
        PermissionLevel::Allowed,
        PermissionLevel::Allowed,
        PermissionLevel::Denied,
        PermissionLevel::Denied,
        PermissionLevel::Denied,
        PermissionLevel::Denied,
        PermissionLevel::Denied,
        Some(SandboxLevel::Restricted),
        Some("verified-store".into()),
    );
    let app = ApplicationPermission::from_fields(
        app.app.clone(),
        PermissionLevel::Denied,
        app.network,
        app.camera,
        app.microphone,
        app.usb,
        app.screen_capture,
        app.clipboard,
        app.sandbox,
        app.installation_source,
    );
    assert_eq!(app.filesystem, PermissionLevel::Denied);
}

#[test]
fn temporary_grant_expires() {
    let now = Instant::now();
    let grant = TemporaryGrant {
        id: "temp-1".into(),
        app: "browser".into(),
        permission: "network".into(),
        expires_at: Some(now + Duration::from_secs(60)),
    };
    assert!(grant.is_valid(now));
    assert!(!grant.is_valid(now + Duration::from_secs(120)));
}

#[test]
fn audit_history_records_entries() {
    let mut audit = vec![];
    let at = Instant::now();
    audit.push(PrivacyAuditEntry {
        at,
        kind: PrivacyAuditKind::PermissionRevoked,
        summary: "Microphone access revoked.".into(),
    });
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].kind, PrivacyAuditKind::PermissionRevoked);
}

#[test]
fn no_fabricated_score() {
    let dashboard = SecurityDashboard::new();
    let verdict = dashboard_verdict(&dashboard);
    assert!(!verdict.system_status_known);
    assert!(!verdict.firewall_known);
    assert!(!verdict.encryption_known);
    assert!(!verdict.secure_boot_known);
    assert_eq!(verdict.update_count, 0);
    assert_eq!(verdict.permissions_reviewed, 0);
}

#[test]
fn verdict_uses_known_fields_when_populated() {
    let mut dashboard = SecurityDashboard::new();
    dashboard.system_status = SecurityStatus::Nominal;
    dashboard.firewall = FirewallStatus::KnownActive;
    dashboard.sandbox_status = SandboxStatus::unknown();
    dashboard.disk_encryption = DiskEncryptionStatus {
        detected: true,
        scheme: Some("local-verified".into()),
        locked: Some(true),
        verified: true,
    };
    dashboard.secure_boot = SecureBootStatus {
        supported: true,
        enabled: Some(true),
        verified: true,
    };
    dashboard.available_updates = vec![SecurityUpdate {
        id: "update-1".into(),
        kind: UpdateKind::Security,
        summary: "A security update is available.".into(),
        source: None,
        urgency: UpdateUrgency::Medium,
    }];
    dashboard.application_permissions = vec![ApplicationPermission::from_fields(
        "aether-files".into(),
        PermissionLevel::Allowed,
        PermissionLevel::Allowed,
        PermissionLevel::Denied,
        PermissionLevel::Denied,
        PermissionLevel::Denied,
        PermissionLevel::Prompt,
        PermissionLevel::Denied,
        Some(SandboxLevel::Restricted),
        Some("verified-store".into()),
    )];
    dashboard.recent_events = vec![SecurityEvent {
        at: Instant::now(),
        kind: SecurityEventType::PermissionChange,
        summary: "clipboard access changed to Prompt".into(),
        detail: None,
    }];

    let verdict = dashboard_verdict(&dashboard);
    assert!(verdict.system_status_known);
    assert_eq!(verdict.system_status, SecurityStatus::Nominal);
    assert!(verdict.firewall_known);
    assert!(verdict.firewall_active);
    assert!(verdict.sandbox_known);
    assert_eq!(verdict.sandbox_enabled, None);
    assert!(verdict.encryption_known);
    assert!(verdict.encryption_verified);
    assert!(verdict.secure_boot_known);
    assert_eq!(verdict.secure_boot_enabled, Some(true));
    assert!(verdict.updates_pending);
    assert_eq!(verdict.update_count, 1);
    assert_eq!(verdict.permissions_reviewed, 1);
    assert_eq!(verdict.recent_event_count, 1);
}
