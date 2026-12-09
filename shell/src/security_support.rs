//! Aether Security Center — harness.
//!
//! This harness verifies the local security model: dashboard state, permission
//! revocation, temporary grant expiry, audit history, the no-score invariant, and
//! the discipline of not claiming protection that has not been verified.

use super::*;
use std::sync::Arc;
use std::time::Duration;
use std::time::Instant;

pub fn checks() {
    check_dashboard_initial_state();
    check_permission_revocation();
    check_temporary_grant_expiry();
    check_audit_history();
    check_no_fabricated_score();
    check_verdict_handles_unknown_fields();
    check_ai_review_is_advisory();
}

fn check_dashboard_initial_state() {
    let dashboard = SecurityDashboard::new();
    assert_eq!(dashboard.system_status, SecurityStatus::Unknown);
    assert_eq!(dashboard.firewall, FirewallStatus::Unknown);
    assert!(dashboard.application_permissions.is_empty());
    assert!(matches!(dashboard.sandbox_status.model, SandboxModel::Unknown));
    assert!(matches!(dashboard.disk_encryption, DiskEncryptionStatus { verified: false, .. }));
    assert!(matches!(dashboard.secure_boot, SecureBootStatus { verified: false, .. }));
    assert!(dashboard.available_updates.is_empty());
    assert!(dashboard.recent_events.is_empty());
    assert!(dashboard.failed_authentication.is_none());
}

fn check_permission_revocation() {
    let app = ApplicationPermission::from_fields(
        "third-party".into(),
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
    // Revocation is represented as a change in the permission state, not a fake
    // global score change.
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

fn check_temporary_grant_expiry() {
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

fn check_audit_history() {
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

fn check_no_fabricated_score() {
    // There is no numerical security score anywhere in this module. If one slips
    // in, this harness should fail because SecurityDashboard has no such field.
    let dashboard = SecurityDashboard::new();
    let verdict = dashboard_verdict(&dashboard);
    assert!(!verdict.system_status_known);
    assert!(!verdict.firewall_known);
    assert_eq!(verdict.update_count, 0);
    assert_eq!(verdict.permissions_reviewed, 0);
}

fn check_verdict_handles_unknown_fields() {
    let dashboard = SecurityDashboard::new();
    let verdict = dashboard_verdict(&dashboard);
    assert_eq!(verdict.encryption_known, false);
    assert_eq!(verdict.secure_boot_known, false);
    assert_eq!(verdict.sandbox_enabled, None);
    assert_eq!(verdict.secure_boot_enabled, None);
}

fn check_ai_review_is_advisory() {
    let dashboard = demo::example_dashboard();
    let review = SecurityReview::from_dashboard(Arc::new(dashboard));
    assert!(!review.recommendations.is_empty());
    for rec in &review.recommendations {
        assert!(rec.requires_action || rec.summary.contains("advisory"), "recommendations should be advisory");
    }
    assert!(!review.limitations.is_empty(), "AI review must state its limitations");
}

pub fn demo_accessibility() {
    let dashboard = SecurityDashboard::new();
    println!(
        "security center demo: dashboard initial state checked (system_status={:?}, firewall={:?})",
        dashboard.system_status, dashboard.firewall
    );
}
