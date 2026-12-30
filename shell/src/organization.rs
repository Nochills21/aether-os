//! Aether Organization: the management engine behind the administration
//! console.
//!
//! It owns organization modes, enrollment codes, principals and roles, groups,
//! devices, signed policy envelopes with revisions and expiry, the offline
//! policy cache, remote actions with authorization and audit, application
//! catalogs, update rings, identity provider configuration and branding checks.
//!
//! What this module does **not** do: it has no network client, so it never
//! claims to have contacted a management server; it does not verify policy
//! signatures cryptographically (that is the management client's job, and a
//! policy whose signature is not marked verified is refused); and it cannot see
//! a device's real encryption or secure-boot state, so unknown facts are shown
//! as unknown and treated as at-risk rather than compliant.
//!
//! Organization restrictions on Aether AI are expressed as denials of the
//! existing Capability Broker capabilities; there is no second permission
//! system.

use aether_shell::skills::Capability;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

mod support;

#[allow(unused_imports)]
pub use support::{demo_organization, self_test};

/// Branding validation resolves the administrator's colour strings, so it lives
/// in `branding.rs` with the preset accents and stays available through this
/// module for callers that already import organization primitives.
pub use crate::branding::branding_issues;
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub const AUDIT_LIMIT: usize = 500;
/// A policy cache older than this is stale: security rules still apply, but new
/// changes wait for the server.
pub const CACHE_TTL: u64 = 72 * 3600;

// ---------------------------------------------------------------------------
// Modes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Personal,
    School,
    Enterprise,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Personal, Mode::School, Mode::Enterprise];

    pub fn label(self) -> &'static str {
        match self {
            Mode::Personal => "Personal",
            Mode::School => "School",
            Mode::Enterprise => "Enterprise",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Mode::Personal => "personal",
            Mode::School => "school",
            Mode::Enterprise => "enterprise",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Mode::Personal => "Unmanaged. No organization, no enrollment, no administrator.",
            Mode::School => "Classrooms, student and teacher profiles, allowlists and exam mode.",
            Mode::Enterprise => "Departments, compliance, managed workspaces and BYOD separation.",
        }
    }

    pub fn managed(self) -> bool {
        self != Mode::Personal
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Overview,
    Devices,
    People,
    Policies,
    Apps,
    Audit,
}

impl Section {
    pub const ALL: [Section; 6] = [Section::Overview, Section::Devices, Section::People, Section::Policies, Section::Apps, Section::Audit];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Devices => "Devices",
            Section::People => "People",
            Section::Policies => "Policies",
            Section::Apps => "Applications",
            Section::Audit => "Audit",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            Section::Overview => "What this organization manages, how it is deployed and what is out of date.",
            Section::Devices => "Inventory, compliance, enrollment and the actions an administrator may take.",
            Section::People => "Accounts, roles, groups, shared computers and identity providers.",
            Section::Policies => "Signed policy revisions, offline cache state and exam authorization.",
            Section::Apps => "Catalog, deployment scope and update rings.",
            Section::Audit => "Every consequential action, its actor, its target and its outcome.",
        }
    }
}

// ---------------------------------------------------------------------------
// Permissions and roles
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    ManageOrganization,
    ManageIdentity,
    ManageDevices,
    EnrollDevices,
    ManageUsers,
    ManagePolicies,
    DeployApps,
    ManageUpdates,
    ViewCompliance,
    ViewAudit,
    RemoteAssist,
    LockDevice,
    LocateDevice,
    RevokeAccess,
    RemoveOrgData,
    WipeDevice,
    AuthorizeExam,
}

impl Permission {
    pub const ALL: [Permission; 17] = [
        Permission::ManageOrganization,
        Permission::ManageIdentity,
        Permission::ManageDevices,
        Permission::EnrollDevices,
        Permission::ManageUsers,
        Permission::ManagePolicies,
        Permission::DeployApps,
        Permission::ManageUpdates,
        Permission::ViewCompliance,
        Permission::ViewAudit,
        Permission::RemoteAssist,
        Permission::LockDevice,
        Permission::LocateDevice,
        Permission::RevokeAccess,
        Permission::RemoveOrgData,
        Permission::WipeDevice,
        Permission::AuthorizeExam,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Permission::ManageOrganization => "Manage organization",
            Permission::ManageIdentity => "Manage identity providers",
            Permission::ManageDevices => "Manage devices",
            Permission::EnrollDevices => "Enroll devices",
            Permission::ManageUsers => "Manage accounts",
            Permission::ManagePolicies => "Manage policies",
            Permission::DeployApps => "Deploy applications",
            Permission::ManageUpdates => "Manage updates",
            Permission::ViewCompliance => "View compliance",
            Permission::ViewAudit => "View audit log",
            Permission::RemoteAssist => "Remote assistance",
            Permission::LockDevice => "Lock device",
            Permission::LocateDevice => "Locate device",
            Permission::RevokeAccess => "Revoke access",
            Permission::RemoveOrgData => "Remove organization data",
            Permission::WipeDevice => "Erase device",
            Permission::AuthorizeExam => "Authorize exam mode",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Administrator,
    ItSupport,
    Teacher,
    Manager,
    #[default]
    Employee,
    Student,
    Shared,
}

impl Role {
    pub const ALL: [Role; 8] = [Role::Owner, Role::Administrator, Role::ItSupport, Role::Teacher, Role::Manager, Role::Employee, Role::Student, Role::Shared];

    pub fn label(self) -> &'static str {
        match self {
            Role::Owner => "Owner",
            Role::Administrator => "Administrator",
            Role::ItSupport => "IT support",
            Role::Teacher => "Teacher",
            Role::Manager => "Manager",
            Role::Employee => "Employee",
            Role::Student => "Student",
            Role::Shared => "Shared computer",
        }
    }

    /// Least privilege by construction: each role lists exactly what it may do.
    pub fn permissions(self) -> &'static [Permission] {
        match self {
            Role::Owner => &Permission::ALL,
            Role::Administrator => &[
                Permission::ManageIdentity,
                Permission::ManageDevices,
                Permission::EnrollDevices,
                Permission::ManageUsers,
                Permission::ManagePolicies,
                Permission::DeployApps,
                Permission::ManageUpdates,
                Permission::ViewCompliance,
                Permission::ViewAudit,
                Permission::RemoteAssist,
                Permission::LockDevice,
                Permission::LocateDevice,
                Permission::RevokeAccess,
                Permission::RemoveOrgData,
                Permission::WipeDevice,
                Permission::AuthorizeExam,
            ],
            Role::ItSupport => &[
                Permission::ManageDevices,
                Permission::ViewCompliance,
                Permission::ViewAudit,
                Permission::RemoteAssist,
                Permission::LockDevice,
            ],
            Role::Teacher => &[Permission::AuthorizeExam, Permission::DeployApps, Permission::ViewCompliance],
            Role::Manager => &[Permission::ViewCompliance, Permission::ViewAudit, Permission::DeployApps],
            Role::Employee | Role::Student | Role::Shared => &[],
        }
    }

    pub fn has(self, permission: Permission) -> bool {
        self.permissions().contains(&permission)
    }

    pub fn administrator(self) -> bool {
        matches!(self, Role::Owner | Role::Administrator)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccountState {
    #[default]
    Active,
    Suspended,
    Revoked,
}

impl AccountState {
    pub fn label(self) -> &'static str {
        match self {
            AccountState::Active => "Active",
            AccountState::Suspended => "Suspended",
            AccountState::Revoked => "Revoked",
        }
    }

    pub fn usable(self) -> bool {
        self == AccountState::Active
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Principal {
    pub id: u32,
    pub name: String,
    pub role: Role,
    pub groups: Vec<u32>,
    pub state: AccountState,
    pub temporary_until: Option<u64>,
    pub shared: bool,
}

impl Principal {
    pub fn expired(&self, at: u64) -> bool {
        self.temporary_until.map(|until| until <= at).unwrap_or(false)
    }

    pub fn kind_label(&self) -> &'static str {
        if self.shared {
            "Shared"
        } else if self.temporary_until.is_some() {
            "Temporary"
        } else {
            "Standard"
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GroupKind {
    #[default]
    Department,
    Classroom,
    Site,
}

impl GroupKind {
    pub fn label(self) -> &'static str {
        match self {
            GroupKind::Department => "Department",
            GroupKind::Classroom => "Classroom",
            GroupKind::Site => "Site",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Group {
    pub id: u32,
    pub name: String,
    pub kind: GroupKind,
    pub members: Vec<u32>,
    pub policies: Vec<String>,
}

// ---------------------------------------------------------------------------
// Devices
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Ownership {
    #[default]
    Organization,
    Byod,
}

impl Ownership {
    pub fn label(self) -> &'static str {
        match self {
            Ownership::Organization => "Organization-owned",
            Ownership::Byod => "Personal (BYOD)",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Compliance {
    Compliant,
    AtRisk,
    Noncompliant,
}

impl Compliance {
    pub fn label(self) -> &'static str {
        match self {
            Compliance::Compliant => "Compliant",
            Compliance::AtRisk => "At risk",
            Compliance::Noncompliant => "Non-compliant",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Device {
    pub id: u32,
    pub name: String,
    pub serial: String,
    pub mode: Mode,
    pub group: u32,
    pub site: String,
    pub ownership: Ownership,
    pub os_version: String,
    pub encrypted: Option<bool>,
    pub secure_boot: Option<bool>,
    pub last_seen: u64,
    pub enrolled_at: u64,
    pub policy_rev: u32,
    pub locked: bool,
    /// A separate, organization-controlled workspace on a personal device.
    pub byod_workspace: bool,
}

impl Device {
    pub fn compliance(&self, at: u64) -> (Compliance, Vec<String>) {
        let mut reasons = Vec::new();
        let mut noncompliant = false;
        match self.encrypted {
            Some(true) => {}
            Some(false) => {
                noncompliant = true;
                reasons.push("Disk encryption is off".to_string());
            }
            None => reasons.push("Disk encryption not reported".to_string()),
        }
        match self.secure_boot {
            Some(true) => {}
            Some(false) => {
                noncompliant = true;
                reasons.push("Secure Boot is off".to_string());
            }
            None => reasons.push("Secure Boot not reported".to_string()),
        }
        if at.saturating_sub(self.last_seen) > 7 * 86400 {
            reasons.push("Has not checked in for over seven days".to_string());
        }
        if self.policy_rev == 0 {
            reasons.push("No policy revision applied".to_string());
        }
        if self.locked {
            reasons.push("Locked by an administrator".to_string());
        }
        let state = if noncompliant {
            Compliance::Noncompliant
        } else if reasons.is_empty() {
            Compliance::Compliant
        } else {
            Compliance::AtRisk
        };
        (state, reasons)
    }
}

// ---------------------------------------------------------------------------
// Policies, signatures and the offline cache
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    #[default]
    Unverified,
    Verified,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Policy {
    pub id: String,
    pub name: String,
    pub mode: Mode,
    pub revision: u32,
    pub rules: BTreeMap<String, String>,
    /// Empty targets mean every device in the organization.
    pub targets: Vec<u32>,
    pub expires_at: u64,
    pub revoked: bool,
    pub key_id: String,
    pub signature: Option<String>,
    /// Set only in memory after this process verifies the signature against
    /// the pinned management key. Never deserialize trust from the local
    /// console file: that file is user-editable and is not an attestation.
    #[serde(skip)]
    pub signature_verified_by: Option<String>,
}

impl Policy {
    pub fn applies_to(&self, device: &Device) -> bool {
        self.mode == device.mode && (self.targets.is_empty() || self.targets.contains(&device.group))
    }

    pub fn trust(&self) -> Trust {
        if self.signature.is_some() && self.signature_verified_by.is_some() {
            Trust::Verified
        } else {
            Trust::Unverified
        }
    }

    /// A policy may change a device only if it is signed, the management client
    /// marked the signature verified, it is not revoked and it has not expired.
    pub fn usable(&self, at: u64) -> Result<(), String> {
        if self.revoked {
            return Err("Policy revision was revoked by the organization.".into());
        }
        if self.signature.is_none() {
            return Err("Policy is unsigned; it is not applied.".into());
        }
        if self.signature_verified_by.is_none() {
            return Err("Policy signature has not been verified by the management client.".into());
        }
        if self.expires_at != 0 && self.expires_at <= at {
            return Err("Policy revision expired and cannot be applied.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effective {
    pub rules: BTreeMap<String, String>,
    pub applied: Vec<String>,
    pub rejected: Vec<(String, String)>,
}

/// Merge every policy that targets the device, lowest revision first, and record
/// exactly which revisions were applied and why the others were not.
pub fn effective_policy(policies: &[Policy], device: &Device, at: u64) -> Effective {
    let mut applied: Vec<&Policy> = Vec::new();
    let mut effective = Effective::default();
    for policy in policies.iter().filter(|policy| policy.applies_to(device)) {
        match policy.usable(at) {
            Ok(()) => applied.push(policy),
            Err(reason) => effective.rejected.push((policy.id.clone(), reason)),
        }
    }
    applied.sort_by_key(|policy| policy.revision);
    for policy in applied {
        for (key, value) in &policy.rules {
            effective.rules.insert(key.clone(), value.clone());
        }
        effective.applied.push(policy.id.clone());
    }
    effective
}

/// Rules that must survive a stale cache: dropping them would silently weaken
/// security, which the offline design forbids.
pub const SECURITY_RULES: [&str; 5] = [
    "require-disk-encryption",
    "require-secure-boot",
    "https-only",
    "block-unsigned-apps",
    "session-lock-minutes",
];

pub fn security_rules(rules: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    rules
        .iter()
        .filter(|(key, _)| SECURITY_RULES.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Offline {
    pub last_sync: u64,
    pub applied_rev: u32,
    pub expires_at: u64,
    pub revoked_rev: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CacheHealth {
    Fresh,
    Stale,
    Expired,
    Revoked,
}

impl CacheHealth {
    pub fn label(self) -> &'static str {
        match self {
            CacheHealth::Fresh => "Fresh",
            CacheHealth::Stale => "Stale",
            CacheHealth::Expired => "Expired",
            CacheHealth::Revoked => "Revoked",
        }
    }
}

pub fn cache_health(offline: &Offline, at: u64) -> CacheHealth {
    if let Some(rev) = offline.revoked_rev {
        if rev >= offline.applied_rev && offline.applied_rev != 0 {
            return CacheHealth::Revoked;
        }
    }
    if offline.expires_at > at {
        CacheHealth::Fresh
    } else if at.saturating_sub(offline.expires_at) < CACHE_TTL {
        CacheHealth::Stale
    } else {
        CacheHealth::Expired
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OfflineDecision {
    /// The cache is current; all rules apply.
    EnforceAll,
    /// The cache is stale: security rules remain, changes wait for the server.
    EnforceSecurityOnly,
    /// A revocation arrived or the cache is too old to trust at all.
    Block(String),
}

/// Never silently relax security because the server is unreachable. A stale
/// cache keeps every security rule and defers everything else; an expired or
/// revoked cache refuses managed access until the device reconnects.
pub fn offline_decision(offline: &Offline, at: u64) -> OfflineDecision {
    match cache_health(offline, at) {
        CacheHealth::Fresh => OfflineDecision::EnforceAll,
        CacheHealth::Stale => OfflineDecision::EnforceSecurityOnly,
        CacheHealth::Expired => OfflineDecision::Block("Policy cache expired. Managed access waits for the server; security rules remain enforced.".into()),
        CacheHealth::Revoked => OfflineDecision::Block("The organization revoked this device's policy while it was offline.".into()),
    }
}

// ---------------------------------------------------------------------------
// Remote actions and authorization
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RemoteAction {
    Lock,
    Locate,
    RevokeAccess,
    RemoveOrgData,
    WipeCompanyData,
    WipeDevice,
    Assist,
    Enroll,
}

impl RemoteAction {
    pub const DEVICE_ACTIONS: [RemoteAction; 6] = [
        RemoteAction::Lock,
        RemoteAction::Locate,
        RemoteAction::RevokeAccess,
        RemoteAction::RemoveOrgData,
        RemoteAction::WipeCompanyData,
        RemoteAction::WipeDevice,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RemoteAction::Lock => "Lock device",
            RemoteAction::Locate => "Locate device",
            RemoteAction::RevokeAccess => "Revoke access",
            RemoteAction::RemoveOrgData => "Remove organization data",
            RemoteAction::WipeCompanyData => "Erase managed workspace",
            RemoteAction::WipeDevice => "Erase entire device",
            RemoteAction::Assist => "Start remote assistance",
            RemoteAction::Enroll => "Enroll device",
        }
    }

    pub fn permission(self) -> Permission {
        match self {
            RemoteAction::Lock => Permission::LockDevice,
            RemoteAction::Locate => Permission::LocateDevice,
            RemoteAction::RevokeAccess => Permission::RevokeAccess,
            RemoteAction::RemoveOrgData => Permission::RemoveOrgData,
            RemoteAction::WipeCompanyData => Permission::RemoveOrgData,
            RemoteAction::WipeDevice => Permission::WipeDevice,
            RemoteAction::Assist => Permission::RemoteAssist,
            RemoteAction::Enroll => Permission::EnrollDevices,
        }
    }

    pub fn requires_basis(self) -> bool {
        self == RemoteAction::Locate
    }

    pub fn erases_personal(self) -> bool {
        self == RemoteAction::WipeDevice
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Authorized {
    pub action: RemoteAction,
    pub device: u32,
    pub actor: u32,
    pub actor_name: String,
    pub detail: String,
    pub basis: Option<String>,
}

/// Check everything before an administrator action runs: the actor exists and is
/// active, the role carries the permission, the device belongs to this
/// organization, personal data is never erased by a BYOD action, and a location
/// request carries a recorded lawful basis.
pub fn authorize(
    principals: &[Principal],
    devices: &[Device],
    actor: u32,
    device_id: u32,
    action: RemoteAction,
    basis: Option<&str>,
    at: u64,
) -> Result<Authorized, String> {
    let actor_principal = principals.iter().find(|principal| principal.id == actor).ok_or("Unknown administrator account.")?;
    if !actor_principal.state.usable() {
        return Err(format!("{} is {}.", actor_principal.name, actor_principal.state.label().to_lowercase()));
    }
    if actor_principal.expired(at) {
        return Err(format!("{} is a temporary account and has expired.", actor_principal.name));
    }
    if !actor_principal.role.has(action.permission()) {
        return Err(format!("{} may not {}.", actor_principal.role.label(), action.label().to_lowercase()));
    }
    let device = devices.iter().find(|device| device.id == device_id).ok_or("Unknown device.")?;
    if device.mode == Mode::Personal {
        return Err("The device is not managed by an organization.".into());
    }

    let detail = match action {
        RemoteAction::WipeDevice if device.ownership == Ownership::Byod => {
            return Err("Refused: this is a personal device. Erasing it would destroy personal data; remove organization data instead.".into());
        }
        RemoteAction::WipeCompanyData if device.ownership == Ownership::Organization => {
            return Err("This device has no separate personal workspace; use the organization wipe, which is audited.".into());
        }
        RemoteAction::RemoveOrgData if device.ownership == Ownership::Organization => {
            return Err("Organization-owned devices are reset with a full erase, not a data-only removal.".into());
        }
        RemoteAction::RemoveOrgData | RemoteAction::WipeCompanyData => {
            "Removes the managed workspace and the organization account only. Personal files, photos and personal applications stay untouched.".to_string()
        }
        RemoteAction::WipeDevice => {
            "Erases the whole organization-owned device and its encryption keys. Personal backups are not touched.".to_string()
        }
        RemoteAction::Locate => {
            let basis = basis.map(str::trim).unwrap_or("");
            if basis.is_empty() {
                return Err("Location requires a recorded lawful basis (for example a police report or a signed policy).".into());
            }
            format!("Location is requested only while the recorded basis is on file: {basis}.")
        }
        RemoteAction::RevokeAccess => "Signs the device out of organization services and revokes its enrollment token.".into(),
        RemoteAction::Lock => "Locks the managed session; the device keeps its organization data.".into(),
        RemoteAction::Assist => "Starts an assistance session the user on the device can see and end at any time.".into(),
        RemoteAction::Enroll => "Adds the device to the organization inventory.".into(),
    };

    Ok(Authorized {
        action,
        device: device_id,
        actor,
        actor_name: actor_principal.name.clone(),
        detail,
        basis: basis.map(str::to_string),
    })
}

// ---------------------------------------------------------------------------
// Enrollment
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct EnrollmentCode {
    pub code: String,
    pub mode: Mode,
    pub group: u32,
    pub expires_at: u64,
    pub max_uses: u32,
    pub uses: u32,
}

impl EnrollmentCode {
    pub fn remaining(&self) -> u32 {
        self.max_uses.saturating_sub(self.uses)
    }

    pub fn usable(&self, at: u64) -> Result<(), String> {
        if self.expires_at <= at {
            return Err("Enrollment code expired.".into());
        }
        if self.remaining() == 0 {
            return Err("Enrollment code has no uses left.".into());
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Applications and updates
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppState {
    #[default]
    Approved,
    PendingReview,
    Blocked,
}

impl AppState {
    pub fn label(self) -> &'static str {
        match self {
            AppState::Approved => "Approved",
            AppState::PendingReview => "Pending review",
            AppState::Blocked => "Blocked",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppSource {
    #[default]
    Distribution,
    Flatpak,
    Internal,
}

impl AppSource {
    pub fn label(self) -> &'static str {
        match self {
            AppSource::Distribution => "Distribution package",
            AppSource::Flatpak => "Flatpak",
            AppSource::Internal => "Internal build",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: String,
    pub source: AppSource,
    pub state: AppState,
    pub size_mb: u32,
    pub modes: Vec<Mode>,
    pub required: bool,
}

impl App {
    pub fn in_mode(&self, mode: Mode) -> bool {
        self.modes.contains(&mode)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct UpdateRing {
    pub name: String,
    pub delay_days: u32,
    pub channel: String,
    pub automatic: bool,
}

// ---------------------------------------------------------------------------
// Identity, branding and deployment
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IdpKind {
    #[default]
    Oidc,
    Saml,
    Ldap,
}

impl IdpKind {
    pub fn label(self) -> &'static str {
        match self {
            IdpKind::Oidc => "OIDC",
            IdpKind::Saml => "SAML 2.0",
            IdpKind::Ldap => "LDAP / Active Directory",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct IdentityProvider {
    pub kind: IdpKind,
    pub issuer: String,
    pub client_id: String,
    pub domains: Vec<String>,
    pub group_claim: String,
    /// True only when someone has actually signed in through it and the result
    /// is recorded; configuration alone does not set this.
    pub tested_at: Option<u64>,
}

/// Structural validation only. A passing provider is "configured", never
/// "working": that needs a real sign-in, which this console cannot perform.
pub fn idp_issues(idp: &IdentityProvider) -> Vec<String> {
    let mut issues = Vec::new();
    if !idp.issuer.starts_with("https://") {
        issues.push("Issuer must be an https URL.".into());
    }
    if idp.client_id.trim().is_empty() {
        issues.push("Client or application ID is missing.".into());
    }
    if idp.domains.is_empty() {
        issues.push("No email domain is claimed, so no account can be matched.".into());
    }
    for domain in &idp.domains {
        if !domain.contains('.') || domain.contains(' ') {
            issues.push(format!("Domain \"{domain}\" is not a domain name."));
        }
    }
    if idp.group_claim.trim().is_empty() {
        issues.push("A group claim is required to map departments and classrooms.".into());
    }
    issues
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Branding {
    pub org_name: String,
    pub accent: String,
    pub wallpaper: String,
    pub logo: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Deployment {
    #[default]
    OnPremises,
    SelfHosted,
    Hosted,
}

impl Deployment {
    pub const ALL: [Deployment; 3] = [Deployment::OnPremises, Deployment::SelfHosted, Deployment::Hosted];

    pub fn label(self) -> &'static str {
        match self {
            Deployment::OnPremises => "On-premises",
            Deployment::SelfHosted => "Self-hosted",
            Deployment::Hosted => "Hosted",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Deployment::OnPremises => "Server hardware in the organization's own building; full control, highest operational load.",
            Deployment::SelfHosted => "The same server role on the organization's cloud account; control with less hardware.",
            Deployment::Hosted => "Aether runs the server; fastest to start, least control over data location.",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeploymentFacts {
    pub seats: u32,
    pub sites: u32,
    pub offline_hours: u32,
    pub requires_residency: bool,
    pub has_it_staff: bool,
}

/// A recommendation, not a measurement. It reports the trade-off it used.
pub fn recommend_deployment(facts: &DeploymentFacts) -> (Deployment, String) {
    if facts.requires_residency && facts.has_it_staff {
        (Deployment::OnPremises, "Data residency and in-house staff make on-premises the least compromised choice.".into())
    } else if facts.requires_residency {
        (Deployment::SelfHosted, "Residency is required, but without a server team a self-hosted instance in the organization's cloud account is more realistic than owning hardware.".into())
    } else if facts.seats <= 250 && facts.sites <= 3 {
        (Deployment::Hosted, "A small fleet without residency constraints gets the least operational load from a hosted server.".into())
    } else {
        (Deployment::SelfHosted, "Above a few hundred seats, the organization usually wants its own tenant; self-hosting keeps control without owning hardware.".into())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Server {
    pub deployment: Deployment,
    pub url: String,
    pub tls_pinned: bool,
    pub reachable: bool,
}

/// The management transport is not implemented in this build. These checks
/// describe what a real connection must satisfy; the UI must not show a
/// successful sync.
pub fn server_issues(server: &Server) -> Vec<String> {
    let mut issues = Vec::new();
    if !server.url.starts_with("https://") {
        issues.push("Management traffic must use HTTPS.".into());
    }
    if !server.tls_pinned {
        issues.push("The server certificate is not pinned.".into());
    }
    if !server.reachable {
        issues.push("No management transport is implemented in this build; the console reads the local policy cache only.".into());
    }
    issues
}

// ---------------------------------------------------------------------------
// Aether AI through the Capability Broker
// ---------------------------------------------------------------------------

pub fn capability_rule(capability: Capability) -> &'static str {
    match capability {
        Capability::NetworkAccess => "ai.allow-network",
        Capability::ReadFiles | Capability::WriteFiles | Capability::DeleteFiles => "ai.allow-files",
        Capability::RunCommands | Capability::ControlApplications => "ai.allow-automation",
        Capability::Clipboard => "ai.allow-clipboard",
        Capability::ReadSystemInfo => "ai.allow-system-info",
    }
}

/// Default organization answer for one broker capability, before policy rules.
pub fn capability_default(mode: Mode, capability: Capability) -> bool {
    match mode {
        Mode::Personal => true,
        Mode::School => capability == Capability::ReadSystemInfo,
        Mode::Enterprise => matches!(capability, Capability::ReadSystemInfo | Capability::Clipboard),
    }
}

/// The organization's answer, as consumed by the Capability Broker. Denial is
/// explicit so the AI surface can show why something is unavailable.
pub fn capability_allowed(
    mode: Mode,
    rules: &BTreeMap<String, String>,
    capability: Capability,
) -> Result<(), String> {
    let key = capability_rule(capability);
    let allowed = match rules.get(key) {
        Some(value) => value == "true",
        None => capability_default(mode, capability),
    };
    if allowed {
        Ok(())
    } else {
        Err(format!(
            "The organization's policy does not grant \"{key}\" to Aether AI."
        ))
    }
}

// ---------------------------------------------------------------------------
// Persistence
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SavedOrganization {
    pub mode: Mode,
    pub branding: Branding,
    pub server: Server,
    pub offline: Offline,
    pub principals: Vec<Principal>,
    pub groups: Vec<Group>,
    pub devices: Vec<Device>,
    pub policies: Vec<Policy>,
    pub apps: Vec<App>,
    pub rings: Vec<UpdateRing>,
    pub idp: IdentityProvider,
    pub enrollment: Vec<EnrollmentCode>,
    pub audit: Vec<AuditEntry>,
    pub actor: u32,
    pub exam: Option<ExamSession>,
}

pub fn config_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("AETHER_ORGANIZATION_CONFIG") {
        if !explicit.is_empty() {
            return PathBuf::from(explicit);
        }
    }
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| {
        std::env::var("HOME").map(|home| PathBuf::from(home).join(".config")).unwrap_or_else(|_| PathBuf::from(".config"))
    });
    base.join("aether/organization/console.json")
}

pub fn save_to(path: &Path, saved: &SavedOrganization) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(saved).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load_from(path: &Path) -> SavedOrganization {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<SavedOrganization>(&text).ok())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Audit
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct AuditEntry {
    pub at: u64,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub outcome: String,
    pub detail: String,
}

// ---------------------------------------------------------------------------
// Exam mode
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct ExamSession {
    pub group: u32,
    pub authorized_by: u32,
    pub started_at: u64,
    pub ends_at: u64,
    pub window: String,
}

// ---------------------------------------------------------------------------
// Console state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum PendingAction {
    Remote { device: u32, action: RemoteAction, basis: Option<String> },
    RevokeAccount { principal: u32 },
    RevokePolicy { policy: String },
    Enrollment { group: u32 },
    Exam { group: u32, minutes: u32 },
    Deploy { app: String, group: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub title: String,
    pub body: String,
    pub detail: String,
    pub action: PendingAction,
}

pub struct Organization {
    pub section: Section,
    pub mode: Mode,
    pub branding: Branding,
    pub server: Server,
    pub offline: Offline,
    pub principals: Vec<Principal>,
    pub groups: Vec<Group>,
    pub devices: Vec<Device>,
    pub policies: Vec<Policy>,
    pub apps: Vec<App>,
    pub rings: Vec<UpdateRing>,
    pub idp: IdentityProvider,
    pub enrollment: Vec<EnrollmentCode>,
    pub audit: Vec<AuditEntry>,
    pub actor: u32,
    pub exam: Option<ExamSession>,
    pub selected_device: Option<u32>,
    pub selected_principal: Option<u32>,
    pub selected_policy: Option<String>,
    pub pending: Option<Pending>,
    pub notice: Option<String>,
    pub last_change: String,
    pub inventory_filter: String,
    pub demo: bool,
    pub loaded: bool,
    saved: SavedOrganization,
    config_path: PathBuf,
}

impl Organization {
    pub fn new() -> Self {
        let config_path = config_path();
        let saved = load_from(&config_path);
        Self::from_saved(saved, config_path, false)
    }

    pub(crate) fn from_saved(saved: SavedOrganization, config_path: PathBuf, demo: bool) -> Self {
        let selected_device = saved.devices.first().map(|device| device.id);
        let selected_principal = saved.principals.first().map(|principal| principal.id);
        let selected_policy = saved.policies.first().map(|policy| policy.id.clone());
        Self {
            section: Section::Overview,
            mode: saved.mode,
            branding: saved.branding.clone(),
            server: saved.server.clone(),
            offline: saved.offline.clone(),
            principals: saved.principals.clone(),
            groups: saved.groups.clone(),
            devices: saved.devices.clone(),
            policies: saved.policies.clone(),
            apps: saved.apps.clone(),
            rings: saved.rings.clone(),
            idp: saved.idp.clone(),
            enrollment: saved.enrollment.clone(),
            audit: saved.audit.clone(),
            actor: if saved.actor == 0 { 1 } else { saved.actor },
            exam: saved.exam.clone(),
            selected_device,
            selected_principal,
            selected_policy,
            pending: None,
            notice: None,
            last_change: String::new(),
            inventory_filter: String::new(),
            demo,
            loaded: demo,
            saved,
            config_path,
        }
    }

    pub fn begin(&mut self) {
        self.loaded = true;
    }

    pub fn actor(&self) -> Option<&Principal> {
        self.principals.iter().find(|principal| principal.id == self.actor)
    }

    pub fn actor_name(&self) -> String {
        self.actor().map(|principal| principal.name.clone()).unwrap_or_else(|| "unknown administrator".into())
    }

    pub fn can(&self, permission: Permission) -> bool {
        self.actor().map(|principal| principal.state.usable() && !principal.expired(now()) && principal.role.has(permission)).unwrap_or(false)
    }

    pub fn selected_device(&self) -> Option<&Device> {
        self.selected_device.and_then(|id| self.devices.iter().find(|device| device.id == id))
    }

    pub fn selected_principal(&self) -> Option<&Principal> {
        self.selected_principal.and_then(|id| self.principals.iter().find(|principal| principal.id == id))
    }

    pub fn selected_policy(&self) -> Option<&Policy> {
        self.selected_policy
            .as_ref()
            .and_then(|id| self.policies.iter().find(|policy| &policy.id == id))
            .or_else(|| self.policies.first())
    }

    pub fn group_name(&self, id: u32) -> &str {
        self.groups.iter().find(|group| group.id == id).map(|group| group.name.as_str()).unwrap_or("ungrouped")
    }

    pub fn principal_name(&self, id: u32) -> &str {
        self.principals.iter().find(|principal| principal.id == id).map(|principal| principal.name.as_str()).unwrap_or("unknown")
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        let total = self.devices.len();
        let at = now();
        let compliant = self.devices.iter().filter(|device| device.compliance(at).0 == Compliance::Compliant).count();
        (total, compliant, total.saturating_sub(compliant))
    }

    pub fn filtered_devices(&self) -> Vec<&Device> {
        let needle = self.inventory_filter.trim().to_lowercase();
        self.devices
            .iter()
            .filter(|device| {
                needle.is_empty()
                    || device.name.to_lowercase().contains(&needle)
                    || device.site.to_lowercase().contains(&needle)
                    || device.ownership.label().to_lowercase().contains(&needle)
                    || self.group_name(device.group).to_lowercase().contains(&needle)
            })
            .collect()
    }

    pub fn effective_for_selected(&self) -> Option<Effective> {
        self.selected_device().map(|device| effective_policy(&self.policies, device, now()))
    }

    pub fn rules_for_actor(&self) -> BTreeMap<String, String> {
        self.policies
            .iter()
            .filter(|policy| policy.usable(now()).is_ok() && policy.mode == self.mode && policy.targets.is_empty())
            .fold(BTreeMap::new(), |mut rules, policy| {
                for (key, value) in &policy.rules {
                    rules.insert(key.clone(), value.clone());
                }
                rules
            })
    }

    /// The Capability Broker's organization check.
    pub fn ai_allowed(&self, capability: Capability) -> Result<(), String> {
        capability_allowed(self.mode, &self.rules_for_actor(), capability)
    }

    pub fn audit(&mut self, action: &str, target: &str, outcome: &str, detail: &str) {
        let actor = self.actor_name();
        self.audit.insert(
            0,
            AuditEntry { at: now(), actor, action: action.into(), target: target.into(), outcome: outcome.into(), detail: detail.into() },
        );
        self.audit.truncate(AUDIT_LIMIT);
    }

    // -- settings ----------------------------------------------------------

    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.audit("Organization mode changed", mode.label(), "succeeded", "Applies to new enrollments; existing device records keep their mode.");
        self.last_change = format!("{} mode selected.", mode.label());
        self.save();
    }

    pub fn set_actor(&mut self, id: u32) {
        if self.principals.iter().any(|principal| principal.id == id) {
            self.actor = id;
        }
    }

    pub fn set_branding(&mut self, branding: Branding) {
        let issues = branding_issues(&branding);
        if issues.is_empty() {
            self.branding = branding;
            self.last_change = "Branding applied; Aether Flow tokens are unchanged.".into();
        } else {
            self.notice = Some(issues.join(" "));
        }
        self.save();
    }

    // -- enrollment --------------------------------------------------------

    pub fn request_enrollment(&mut self, group: u32) {
        if !self.can(Permission::EnrollDevices) {
            self.notice = Some("This account may not enroll devices.".into());
            return;
        }
        self.pending = Some(Pending {
            title: "Issue an enrollment code?".into(),
            body: format!("A single-use, 24-hour code for {}. Anyone with it can enroll one device into that group.", self.group_name(group)),
            detail: format!("mode={} group={} ttl=24h uses=1", self.mode.key(), group),
            action: PendingAction::Enrollment { group },
        });
    }

    fn issue_enrollment(&mut self, group: u32) {
        let code = format!("{}-{:04}", self.mode.key().to_uppercase(), 1000 + self.enrollment.len() as u32 * 7 + group);
        self.enrollment.retain(|entry| entry.usable(now()).is_ok());
        self.enrollment.push(EnrollmentCode {
            code: code.clone(),
            mode: self.mode,
            group,
            expires_at: now() + 86400,
            max_uses: 1,
            uses: 0,
        });
        let group_name = self.group_name(group).to_string();
        self.audit("Enrollment code issued", &group_name, "succeeded", &format!("Code {code}, one use, 24 hours."));
        self.last_change = format!("Enrollment code {code} is ready.");
        self.save();
    }

    /// Redeem against the stored codes. Used by the tests and by a device-side
    /// enrollment client; the console itself only issues.
    pub fn redeem(&mut self, code: &str, device_name: &str, serial: &str) -> Result<u32, String> {
        let at = now();
        let entry = self
            .enrollment
            .iter_mut()
            .find(|entry| entry.code.eq_ignore_ascii_case(code.trim()))
            .ok_or("Enrollment code is not known to this organization.")?;
        entry.usable(at)?;
        if entry.mode != self.mode {
            return Err("Enrollment code belongs to a different organization mode.".into());
        }
        let group = entry.group;
        entry.uses += 1;
        let group_name = self.group_name(group).to_string();
        let id = self.devices.iter().map(|device| device.id).max().unwrap_or(0) + 1;
        self.devices.push(Device {
            id,
            name: device_name.to_string(),
            serial: serial.to_string(),
            mode: self.mode,
            group,
            site: "Unassigned".into(),
            ownership: Ownership::Organization,
            os_version: "AetherOS".into(),
            encrypted: None,
            secure_boot: None,
            last_seen: at,
            enrolled_at: at,
            policy_rev: 0,
            locked: false,
            byod_workspace: false,
        });
        self.audit("Device enrolled", device_name, "succeeded", &format!("Serial {serial}; group {group_name}."));
        self.selected_device = Some(id);
        self.save();
        Ok(id)
    }

    // -- remote actions ----------------------------------------------------

    pub fn request_action(&mut self, action: RemoteAction, basis: Option<String>) {
        let Some(device) = self.selected_device().cloned() else {
            self.notice = Some("Select a device first.".into());
            return;
        };
        match authorize(&self.principals, &self.devices, self.actor, device.id, action, basis.as_deref(), now()) {
            Ok(authorized) => {
                self.pending = Some(Pending {
                    title: format!("{} {}?", action.label(), device.name),
                    body: authorized.detail.clone(),
                    detail: format!("actor={} device={} ownership={}", authorized.actor_name, device.name, device.ownership.label()),
                    action: PendingAction::Remote { device: device.id, action, basis: basis.map(|basis| basis.trim().to_string()) },
                });
            }
            Err(reason) => self.notice = Some(reason),
        }
    }

    fn execute_remote(&mut self, device_id: u32, action: RemoteAction, basis: Option<String>) {
        let authorized = match authorize(&self.principals, &self.devices, self.actor, device_id, action, basis.as_deref(), now()) {
            Ok(authorized) => authorized,
            Err(reason) => {
                self.notice = Some(reason);
                return;
            }
        };
        let mut device_name = String::new();
        let device = self.devices.iter_mut().find(|device| device.id == device_id);
        let Some(device) = device else { return };
        device_name.push_str(&device.name);
        let outcome = match action {
            RemoteAction::Lock => {
                device.locked = true;
                "Device locked.".to_string()
            }
            RemoteAction::RevokeAccess => {
                device.policy_rev = 0;
                device.locked = true;
                "Access revoked; the device must enroll again.".to_string()
            }
            RemoteAction::WipeDevice => {
                device.byod_workspace = false;
                "Full erase queued; the record is kept for audit.".to_string()
            }
            RemoteAction::RemoveOrgData | RemoteAction::WipeCompanyData => {
                device.byod_workspace = false;
                "Managed workspace removed; personal data untouched.".to_string()
            }
            RemoteAction::Locate => "Location request recorded; it is only acted on with the basis on file.".to_string(),
            RemoteAction::Assist => "Assistance session offered; the person on the device can decline or end it.".to_string(),
            RemoteAction::Enroll => "Device enrolled.".to_string(),
        };
        self.audit(action.label(), &device_name, "succeeded", &format!("{} {}", authorized.detail, outcome));
        self.last_change = format!("{}: {}", action.label(), outcome);
        self.save();
    }

    // -- accounts, policies, apps -----------------------------------------

    pub fn request_revoke_account(&mut self, principal: u32) {
        if !self.can(Permission::ManageUsers) {
            self.notice = Some("This account may not revoke accounts.".into());
            return;
        }
        let name = self.principal_name(principal).to_string();
        self.pending = Some(Pending {
            title: format!("Revoke {name}?"),
            body: "The account loses access immediately. Organization data is kept for audit; personal files are untouched.".into(),
            detail: format!("principal={principal} role={}", self.principals.iter().find(|p| p.id == principal).map(|p| p.role.label()).unwrap_or("unknown")),
            action: PendingAction::RevokeAccount { principal },
        });
    }

    fn revoke_account(&mut self, principal: u32) {
        if let Some(entry) = self.principals.iter_mut().find(|entry| entry.id == principal) {
            entry.state = AccountState::Revoked;
            let name = entry.name.clone();
            self.audit("Account revoked", &name, "succeeded", "Sessions and organization tokens are invalidated.");
            self.last_change = format!("{name} revoked.");
            self.save();
        }
    }

    pub fn request_revoke_policy(&mut self, policy: String) {
        if !self.can(Permission::ManagePolicies) {
            self.notice = Some("This account may not revoke policies.".into());
            return;
        }
        self.pending = Some(Pending {
            title: "Revoke this policy revision?".into(),
            body: "Devices refuse a revoked revision and wait for a signed replacement. Cached rules from it are not applied.".into(),
            detail: format!("policy={policy}"),
            action: PendingAction::RevokePolicy { policy },
        });
    }

    fn revoke_policy(&mut self, policy: String) {
        if let Some(entry) = self.policies.iter_mut().find(|entry| entry.id == policy) {
            entry.revoked = true;
            let name = entry.name.clone();
            self.audit("Policy revoked", &name, "succeeded", "Devices will refuse this revision until a signed replacement arrives.");
            self.last_change = format!("{name} revoked.");
            self.save();
        }
    }

    /// Verify a policy's Ed25519 signature against the pinned management key
    /// and only then record that this client verified it. This is the trust
    /// boundary: the console itself still does not invent a verification, and a
    /// policy that fails, is revoked or has expired gains no trust.
    pub fn verify_policy_signature(&mut self, policy: &str, public_key: &str) -> Result<(), String> {
        if !self.can(Permission::ManagePolicies) {
            return Err("This account may not verify policies.".into());
        }
        let at = now();
        let entry = self
            .policies
            .iter()
            .find(|entry| entry.id == policy)
            .cloned()
            .ok_or_else(|| format!("Policy {policy} was not found."))?;
        if entry.revoked {
            return Err("Policy revision was revoked by the organization.".into());
        }
        if entry.expires_at != 0 && entry.expires_at <= at {
            return Err("Policy revision expired; an expired signature is not verified.".into());
        }
        crate::management::verify_policy(&entry, public_key)?;
        let name = entry.name.clone();
        let revision = entry.revision;
        let key_id = entry.key_id.clone();
        let fingerprint = crate::management::key_fingerprint(public_key);
        if let Some(stored) = self.policies.iter_mut().find(|entry| entry.id == policy) {
            stored.signature_verified_by = Some(crate::management::VERIFIED_BY.into());
        }
        self.audit(
            "Policy signature verified",
            &name,
            "succeeded",
            &format!("Ed25519 signature for revision {revision} (key {key_id}, pinned {fingerprint}) matched the envelope."),
        );
        self.last_change = format!("{name} signature verified.");
        self.save();
        Ok(())
    }

    pub fn request_exam(&mut self, group: u32, minutes: u32) {
        if self.mode != Mode::School {
            self.notice = Some("Exam mode exists only in School mode.".into());
            return;
        }
        if !self.can(Permission::AuthorizeExam) {
            self.notice = Some("Only a teacher or administrator may authorize exam mode.".into());
            return;
        }
        self.pending = Some(Pending {
            title: "Start exam mode?".into(),
            body: "Students in this classroom see a visible banner and may not open unapproved applications or leave the allowed sites. The session ends automatically; every start and end is audited.".into(),
            detail: format!("group={} minutes={minutes} authorized_by={}", self.group_name(group), self.actor_name()),
            action: PendingAction::Exam { group, minutes },
        });
    }

    fn start_exam(&mut self, group: u32, minutes: u32) {
        let started = now();
        self.exam = Some(ExamSession {
            group,
            authorized_by: self.actor,
            started_at: started,
            ends_at: started + minutes as u64 * 60,
            window: self.group_name(group).to_string(),
        });
        let group_name = self.group_name(group).to_string();
        self.audit("Exam mode started", &group_name, "succeeded", &format!("Visible to students; ends in {minutes} minutes."));
        self.last_change = format!("Exam mode started for {}.", self.group_name(group));
        self.save();
    }

    pub fn end_exam(&mut self) {
        if self.exam.take().is_some() {
            self.audit("Exam mode ended", "classroom", "succeeded", "Restrictions lifted; the session is closed.");
            self.last_change = "Exam mode ended.".into();
            self.save();
        }
    }

    pub fn request_deploy(&mut self, app: String, group: u32) {
        if !self.can(Permission::DeployApps) {
            self.notice = Some("This account may not deploy applications.".into());
            return;
        }
        let Some(entry) = self.apps.iter().find(|entry| entry.id == app).cloned() else { return };
        if entry.state != AppState::Approved {
            self.notice = Some(format!("{} is {}; it cannot be deployed.", entry.name, entry.state.label().to_lowercase()));
            return;
        }
        if !entry.in_mode(self.mode) {
            self.notice = Some(format!("{} is not approved for {} mode.", entry.name, self.mode.label()));
            return;
        }
        self.pending = Some(Pending {
            title: format!("Deploy {}?", entry.name),
            body: format!("{}. Installs through the organization catalog on devices in {}.", entry.source.label(), self.group_name(group)),
            detail: format!("app={} version={} group={}", entry.id, entry.version, group),
            action: PendingAction::Deploy { app, group },
        });
    }

    fn deploy(&mut self, app: String, group: u32) {
        let name = self.apps.iter().find(|entry| entry.id == app).map(|entry| entry.name.clone()).unwrap_or_else(|| app.clone());
        self.audit("Application deployed", &name, "succeeded", &format!("Target group {}; signed catalog entry.", self.group_name(group)));
        self.last_change = format!("{name} queued for {}.", self.group_name(group));
        self.save();
    }

    pub fn approve(&mut self) {
        let Some(pending) = self.pending.take() else { return };
        match pending.action {
            PendingAction::Remote { device, action, basis } => self.execute_remote(device, action, basis),
            PendingAction::RevokeAccount { principal } => self.revoke_account(principal),
            PendingAction::RevokePolicy { policy } => self.revoke_policy(policy),
            PendingAction::Enrollment { group } => self.issue_enrollment(group),
            PendingAction::Exam { group, minutes } => self.start_exam(group, minutes),
            PendingAction::Deploy { app, group } => self.deploy(app, group),
        }
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn save(&mut self) {
        // Sample data is never written over a real console state.
        if self.demo {
            return;
        }
        self.saved = SavedOrganization {
            mode: self.mode,
            branding: self.branding.clone(),
            server: self.server.clone(),
            offline: self.offline.clone(),
            principals: self.principals.clone(),
            groups: self.groups.clone(),
            devices: self.devices.clone(),
            policies: self.policies.clone(),
            apps: self.apps.clone(),
            rings: self.rings.clone(),
            idp: self.idp.clone(),
            enrollment: self.enrollment.clone(),
            audit: self.audit.clone(),
            actor: self.actor,
            exam: self.exam.clone(),
        };
        if let Err(error) = save_to(&self.config_path, &self.saved) {
            self.notice = Some(format!("Organization state was not saved: {error}"));
        }
    }

    pub fn status_line(&self) -> String {
        if !self.mode.managed() {
            "Personal mode · unmanaged".into()
        } else {
            format!("{} mode · {} devices · cache {}", self.mode.label(), self.devices.len(), cache_health(&self.offline, now()).label())
        }
    }

    pub fn exam_active(&self) -> bool {
        self.exam.as_ref().map(|exam| exam.ends_at > now()).unwrap_or(false)
    }

    pub fn compliance_report(&self) -> Vec<(u32, String, String, String, String)> {
        self.devices
            .iter()
            .map(|device| {
                let (state, reasons) = device.compliance(now());
                (
                    device.id,
                    device.name.clone(),
                    self.group_name(device.group).to_string(),
                    state.label().to_string(),
                    reasons.join(" · "),
                )
            })
            .collect()
    }
}

impl Default for Organization {
    fn default() -> Self {
        Self::new()
    }
}
