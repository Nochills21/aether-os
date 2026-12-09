#[path = "security_support.rs"]
mod security_support;

/// Harness entrypoint for `--test-security`. Panics with the first failing
/// check; returns 0 only when every invariant holds.
pub fn self_test() -> i32 {
    security_support::demo_accessibility();
    security_support::checks();
    0
}

pub mod security {

//! Aether Security Center — local security and privacy management for AetherOS.
//!
//! This module is a transparency layer over the host security surface. It reports
//! what the shell can verify locally and clearly marks everything else as
//! unknown/unsupported rather than inventing numbers or claiming protection that
//! has not been verified. It does not fabricate a numerical security score and it
//! never claims a locked-down state it has not measured.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Instant, Duration};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityDashboard {
    pub updated: Instant,
    pub system_status: SecurityStatus,
    pub firewall: FirewallStatus,
    pub application_permissions: Vec<ApplicationPermission>,
    pub sandbox_status: SandboxStatus,
    pub disk_encryption: DiskEncryptionStatus,
    pub secure_boot: SecureBootStatus,
    pub available_updates: Vec<SecurityUpdate>,
    pub recent_events: Vec<SecurityEvent>,
    pub failed_authentication: Option<FailedAuthSummary>,
}

impl SecurityDashboard {
    pub fn new() -> Self {
        SecurityDashboard {
            updated: Instant::now(),
            system_status: SecurityStatus::Unknown,
            firewall: FirewallStatus::Unknown,
            application_permissions: vec![],
            sandbox_status: SandboxStatus::unknown(),
            disk_encryption: DiskEncryptionStatus::unknown(),
            secure_boot: SecureBootStatus::unknown(),
            available_updates: vec![],
            recent_events: vec![],
            failed_authentication: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityStatus {
    Unknown,
    Nominal,
    Attention,
    Compromised,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirewallStatus {
    Unknown,
    Active,
    Inactive,
    NotSupported,
    KnownActive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationPermission {
    pub app: String,
    pub filesystem: PermissionLevel,
    pub network: PermissionLevel,
    pub camera: PermissionLevel,
    pub microphone: PermissionLevel,
    pub usb: PermissionLevel,
    pub screen_capture: PermissionLevel,
    pub clipboard: PermissionLevel,
    pub sandbox: Option<SandboxLevel>,
    pub installation_source: Option<String>,
}

impl ApplicationPermission {
    pub fn from_fields(
        app: String,
        filesystem: PermissionLevel,
        network: PermissionLevel,
        camera: PermissionLevel,
        microphone: PermissionLevel,
        usb: PermissionLevel,
        screen_capture: PermissionLevel,
        clipboard: PermissionLevel,
        sandbox: Option<SandboxLevel>,
        installation_source: Option<String>,
    ) -> Self {
        ApplicationPermission {
            app,
            filesystem,
            network,
            camera,
            microphone,
            usb,
            screen_capture,
            clipboard,
            sandbox,
            installation_source,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionLevel {
    Unknown,
    Denied,
    Allowed,
    Prompt,
    Temporary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxLevel {
    None,
    Restricted,
    Isolated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxStatus {
    pub model: SandboxModel,
    pub enabled: Option<bool>,
    pub managed_apps: Vec<String>,
}

impl SandboxStatus {
    #[allow(dead_code)]
    pub fn unknown() -> Self {
        SandboxStatus {
            model: SandboxModel::Unknown,
            enabled: None,
            managed_apps: vec![],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxModel {
    Unknown,
    Native,
    UserNamespace,
    Capability,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskEncryptionStatus {
    pub detected: bool,
    pub scheme: Option<String>,
    pub locked: Option<bool>,
    pub verified: bool,
}

impl DiskEncryptionStatus {
    pub fn unknown() -> Self {
        DiskEncryptionStatus {
            detected: false,
            scheme: None,
            locked: None,
            verified: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecureBootStatus {
    pub supported: bool,
    pub enabled: Option<bool>,
    pub verified: bool,
}

impl SecureBootStatus {
    pub fn unknown() -> Self {
        SecureBootStatus {
            supported: false,
            enabled: None,
            verified: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityUpdate {
    pub id: String,
    pub kind: UpdateKind,
    pub summary: String,
    pub source: Option<String>,
    pub urgency: UpdateUrgency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateKind {
    Security,
    Firmware,
    Application,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateUrgency {
    Unknown,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityEvent {
    pub at: Instant,
    pub kind: SecurityEventType,
    pub summary: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityEventType {
    PermissionChange,
    FirewallChange,
    SandboxChange,
    UpdateAvailable,
    UpdateApplied,
    AuthenticationFailure,
    BlockedAction,
    AuditNote,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedAuthSummary {
    pub attempts: u32,
    pub recent: Vec<FailedAuthEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedAuthEvent {
    pub at: Instant,
    pub provider: Option<String>,
    pub note: Option<String>,
}

// ---------------------------------------------------------------------------
// Application security panel
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationSecurityPanel {
    pub app: String,
    pub permissions: ApplicationPermission,
    pub remarks: Vec<String>,
}

// ---------------------------------------------------------------------------
// Firewall panel
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirewallPanel {
    pub status: FirewallStatus,
    pub inbound_rules: Vec<Rule>,
    pub outbound_rules: Vec<Rule>,
    pub activity: Vec<FirewallActivity>,
    pub temporary_grants: Vec<TemporaryGrant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub direction: RuleDirection,
    pub app: Option<String>,
    pub action: RuleAction,
    pub description: String,
    pub temporary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleDirection {
    Inbound,
    Outbound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleAction {
    Allow,
    Deny,
    Prompt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirewallActivity {
    pub at: Instant,
    pub direction: RuleDirection,
    pub app: Option<String>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemporaryGrant {
    pub id: String,
    pub app: String,
    pub permission: String,
    pub expires_at: Option<Instant>,
}

impl TemporaryGrant {
    pub fn is_valid(&self, now: Instant) -> bool {
        match self.expires_at {
            Some(exp) if now >= exp => false,
            _ => true,
        }
    }

    pub fn expired(&self, now: Instant) -> bool {
        matches!(self.expires_at, Some(exp) if now >= exp)
    }
}

// ---------------------------------------------------------------------------
// Privacy panel
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyPanel {
    pub microphone: DevicePermission,
    pub camera: DevicePermission,
    pub location: DevicePermission,
    pub application_activity: ApplicationActivityStatus,
    pub ai_data_access: AIDataAccess,
    pub local_data: LocalDataStatus,
    pub telemetry: TelemetryStatus,
    pub audit_history: Vec<PrivacyAuditEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePermission {
    pub allowed: bool,
    pub apps: Vec<DevicePermissionApp>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePermissionApp {
    pub app: String,
    pub allowed: bool,
    pub temporary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationActivityStatus {
    pub tracked: bool,
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AIDataAccess {
    pub exclusions: Vec<String>,
    pub shared_with_ai: Vec<String>,
    pub local_only: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalDataStatus {
    pub stores: Vec<LocalDataStore>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalDataStore {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryStatus {
    pub enabled: bool,
    pub scope: TelemetryScope,
    pub retention: TelemetryRetention,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetryScope {
    Minimal,
    Standard,
    Extended,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetryRetention {
    Session,
    Daily,
    Weekly,
    Indefinite,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyAuditEntry {
    pub at: Instant,
    pub kind: PrivacyAuditKind,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrivacyAuditKind {
    PermissionGranted,
    PermissionRevoked,
    DataAccessDenied,
    TempGrantExpired,
    AppUninstalled,
    TelemetryChanged,
}

// ---------------------------------------------------------------------------
// Security notifications
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityNotification {
    pub id: String,
    pub kind: SecurityNotificationKind,
    pub title: String,
    pub body: String,
    pub urgency: NotificationUrgency,
    pub action: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityNotificationKind {
    SuspiciousBehavior,
    OutdatedSoftware,
    UnexpectedPermission,
    FailedSecurityOperation,
    PermissionRevoked,
    TemporaryGrantExpired,
    UpdateRecommendations,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationUrgency {
    Low,
    Medium,
    High,
}

// ---------------------------------------------------------------------------
// Aether AI integration — advisory only
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityReview {
    pub dashboard: Arc<SecurityDashboard>,
    pub recommendations: Vec<Recommendation>,
    pub explained_events: Vec<ExplainedEvent>,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recommendation {
    pub id: String,
    pub area: String,
    pub summary: String,
    pub requires_action: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplainedEvent {
    pub event: SecurityEvent,
    pub explanation: String,
}

impl SecurityReview {
    /// Build an advisory review from what the dashboard actually reports. It
    /// never invents a score or a verdict; unknown fields stay in `limitations`.
    pub fn from_dashboard(dashboard: Arc<SecurityDashboard>) -> Self {
        let mut recommendations = Vec::new();

        if !dashboard.available_updates.is_empty() {
            recommendations.push(Recommendation {
                id: "updates".into(),
                area: "updates".into(),
                summary: format!(
                    "{} security update(s) are available; review and install them.",
                    dashboard.available_updates.len()
                ),
                requires_action: true,
            });
        }

        for (index, event) in dashboard.recent_events.iter().enumerate() {
            recommendations.push(Recommendation {
                id: format!("event-{index}"),
                area: "events".into(),
                summary: format!("Review recent security event: {} (advisory).", event.summary),
                requires_action: false,
            });
        }

        if recommendations.is_empty() {
            recommendations.push(Recommendation {
                id: "no-action".into(),
                area: "general".into(),
                summary: "No verified issues found; this review is advisory only.".into(),
                requires_action: false,
            });
        }

        let mut limitations = vec![
            "This review reflects only checks the shell can verify locally.".to_string(),
            "It does not assign a numerical security score.".to_string(),
        ];
        if matches!(dashboard.system_status, SecurityStatus::Unknown) {
            limitations.push("System security status is unknown on this host.".to_string());
        }
        if matches!(dashboard.firewall, FirewallStatus::Unknown) {
            limitations.push("Firewall state has not been verified.".to_string());
        }
        if !dashboard.disk_encryption.verified {
            limitations.push("Disk encryption has not been verified.".to_string());
        }
        if !dashboard.secure_boot.verified {
            limitations.push("Secure boot has not been verified.".to_string());
        }

        let explained_events = dashboard
            .recent_events
            .iter()
            .map(|event| ExplainedEvent {
                event: event.clone(),
                explanation: format!("{:?}: {}", event.kind, event.summary),
            })
            .collect();

        SecurityReview {
            dashboard,
            recommendations,
            explained_events,
            limitations,
        }
    }
}

// ---------------------------------------------------------------------------
// Local sandbox / permission model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSecurityContext {
    pub app_id: String,
    pub permitted_paths: Vec<PathBuf>,
    pub blocked_paths: Vec<PathBuf>,
    pub network_allowed: bool,
    pub camera_allowed: bool,
    pub microphone_allowed: bool,
    pub usb_allowed: bool,
    pub screen_capture_allowed: bool,
    pub clipboard_allowed: bool,
    pub sandbox_active: bool,
}

// ---------------------------------------------------------------------------
// Host adapter contract
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostAdapter {
    Unknown,
    None,
    Nftables,
    Syslog,
    Audit,
}

impl HostAdapter {
    pub fn nftables() -> Self {
        HostAdapter::Nftables
    }
    pub fn syslog() -> Self {
        HostAdapter::Syslog
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityPolicy {
    pub notify_suspicious: bool,
    pub notify_outdated: bool,
    pub notify_unexpected_permissions: bool,
    pub notify_security_operations: bool,
    pub suppress_repeated: Duration,
}

impl Default for SecurityPolicy {
    fn default() -> Self {
        SecurityPolicy {
            notify_suspicious: true,
            notify_outdated: true,
            notify_unexpected_permissions: true,
            notify_security_operations: false,
            suppress_repeated: Duration::from_secs(300),
        }
    }
}

// ---------------------------------------------------------------------------
// Reporting helpers — never invent a score
// ---------------------------------------------------------------------------

pub fn dashboard_verdict(dashboard: &SecurityDashboard) -> DashboardVerdict {
    let mut verdict = DashboardVerdict::new();
    verdict.set_system_status(&dashboard.system_status);
    verdict.set_firewall(&dashboard.firewall);
    verdict.set_sandbox(&dashboard.sandbox_status);
    verdict.set_disk_encryption(&dashboard.disk_encryption);
    verdict.set_secure_boot(&dashboard.secure_boot);
    verdict.set_updates(dashboard.available_updates.len(), !dashboard.available_updates.is_empty());
    verdict.set_permissions(dashboard.application_permissions.len());
    verdict.set_events(dashboard.recent_events.len());
    verdict
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashboardVerdict {
    pub system_status_known: bool,
    pub system_status: SecurityStatus,
    pub firewall_known: bool,
    pub firewall_active: bool,
    pub sandbox_known: bool,
    pub sandbox_enabled: Option<bool>,
    pub encryption_known: bool,
    pub encryption_verified: bool,
    pub secure_boot_known: bool,
    pub secure_boot_enabled: Option<bool>,
    pub updates_pending: bool,
    pub update_count: usize,
    pub permissions_reviewed: usize,
    pub recent_event_count: usize,
}

impl DashboardVerdict {
    pub fn new() -> Self {
        DashboardVerdict {
            system_status_known: false,
            system_status: SecurityStatus::Unknown,
            firewall_known: false,
            firewall_active: false,
            sandbox_known: false,
            sandbox_enabled: None,
            encryption_known: false,
            encryption_verified: false,
            secure_boot_known: false,
            secure_boot_enabled: None,
            updates_pending: false,
            update_count: 0,
            permissions_reviewed: 0,
            recent_event_count: 0,
        }
    }

    fn set_system_status(&mut self, status: &SecurityStatus) {
        // Unknown stays unknown; the verdict never claims a measured state.
        self.system_status_known = !matches!(status, SecurityStatus::Unknown);
        self.system_status = status.clone();
    }

    fn set_firewall(&mut self, status: &FirewallStatus) {
        self.firewall_known = !matches!(status, FirewallStatus::Unknown);
        self.firewall_active = matches!(status, FirewallStatus::Active | FirewallStatus::KnownActive);
    }

    fn set_sandbox(&mut self, sandbox: &SandboxStatus) {
        self.sandbox_known = true;
        self.sandbox_enabled = sandbox.enabled;
    }

    fn set_disk_encryption(&mut self, encryption: &DiskEncryptionStatus) {
        self.encryption_known = encryption.detected || encryption.verified;
        self.encryption_verified = encryption.verified;
    }

    fn set_secure_boot(&mut self, secure_boot: &SecureBootStatus) {
        self.secure_boot_known = secure_boot.supported || secure_boot.verified;
        self.secure_boot_enabled = secure_boot.enabled;
    }

    fn set_updates(&mut self, count: usize, pending: bool) {
        self.update_count = count;
        self.updates_pending = pending;
    }

    fn set_permissions(&mut self, count: usize) {
        self.permissions_reviewed = count;
    }

    fn set_events(&mut self, count: usize) {
        self.recent_event_count = count;
    }
}

// ---------------------------------------------------------------------------
// Demo harness helpers
// ---------------------------------------------------------------------------

#[cfg(not(target_os = "unknown"))]
pub mod demo {
    use super::*;
    use std::path::PathBuf;
    use std::time::Instant;

    pub fn example_dashboard() -> SecurityDashboard {
        let mut dashboard = SecurityDashboard::new();
        dashboard.system_status = SecurityStatus::Nominal;
        dashboard.firewall = FirewallStatus::KnownActive;
        dashboard.sandbox_status = SandboxStatus {
            model: SandboxModel::Native,
            enabled: Some(true),
            managed_apps: vec!["aether-shell".into()],
        };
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
            summary: "aether-files clipboard access changed to Prompt".into(),
            detail: None,
        }];
        dashboard.available_updates = vec![SecurityUpdate {
            id: "update-1".into(),
            kind: UpdateKind::Security,
            summary: "A security update is available.".into(),
            source: None,
            urgency: UpdateUrgency::Medium,
        }];
        dashboard
    }

    pub fn example_firewall_panel() -> FirewallPanel {
        FirewallPanel {
            status: FirewallStatus::KnownActive,
            inbound_rules: vec![Rule {
                id: "rule-inbound-1".into(),
                direction: RuleDirection::Inbound,
                app: None,
                action: RuleAction::Deny,
                description: "Default deny inbound.".into(),
                temporary: false,
            }],
            outbound_rules: vec![Rule {
                id: "rule-outbound-1".into(),
                direction: RuleDirection::Outbound,
                app: Some("aether-files".into()),
                action: RuleAction::Allow,
                description: "Verified app outbound access.".into(),
                temporary: false,
            }],
            activity: vec![FirewallActivity {
                at: Instant::now(),
                direction: RuleDirection::Outbound,
                app: Some("aether-files".into()),
                summary: "Outbound request observed.".into(),
            }],
            temporary_grants: vec![],
        }
    }

    pub fn example_privacy_panel() -> PrivacyPanel {
        PrivacyPanel {
            microphone: DevicePermission {
                allowed: false,
                apps: vec![DevicePermissionApp {
                    app: "aether-assistant".into(),
                    allowed: false,
                    temporary: false,
                }],
            },
            camera: DevicePermission {
                allowed: false,
                apps: vec![],
            },
            location: DevicePermission {
                allowed: false,
                apps: vec![],
            },
            application_activity: ApplicationActivityStatus {
                tracked: false,
                apps: vec![],
            },
            ai_data_access: AIDataAccess {
                exclusions: vec!["private_docs".into()],
                shared_with_ai: vec![],
                local_only: vec!["local_notes".into()],
            },
            local_data: LocalDataStatus {
                stores: vec![LocalDataStore {
                    name: "local notes".into(),
                    path: PathBuf::from("/tmp/local-notes"),
                    size_bytes: 0,
                }],
            },
            telemetry: TelemetryStatus {
                enabled: false,
                scope: TelemetryScope::Minimal,
                retention: TelemetryRetention::Session,
            },
            audit_history: vec![PrivacyAuditEntry {
                at: Instant::now(),
                kind: PrivacyAuditKind::PermissionRevoked,
                summary: "Microphone access revoked for aether-assistant.".into(),
            }],
        }
    }
}

}

pub use security::*;
