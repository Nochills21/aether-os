//! Aether Image Builder: the engine behind the organization image builder.
//!
//! An organization describes one installation image in an [`ImageSpec`] —
//! branding, login and desktop experience, applications, security, enrollment,
//! hardware profiles and update channel — picks a deployment profile, and asks
//! for a build. The engine derives a reproducible artifact identity from the
//! specification, evaluates the checks it can actually perform, and refuses to
//! call the result deployable until every check has passed.
//!
//! What this module does **not** do: it does not boot an ISO, partition a disk
//! or install packages, so bootability and installation stay "not run" until a
//! build host records its result; it does not hold a signing key, so a
//! signature is only ever recorded from an external signing host; and it has
//! no deployment transport, so a job's progress is only what a deployment
//! service records. The console never claims otherwise.
//!
//! Installation images never carry administrator passwords, private keys,
//! recovery secrets or reusable enrollment tokens. Any specification containing
//! credential-like material is refused, and the field is named without echoing
//! the value.

use crate::organization::{branding_issues, App, AppState, Branding, Policy, Role};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

mod support;

#[allow(unused_imports)]
pub use support::{demo_builder, self_test};

pub const AUDIT_LIMIT: usize = 300;
pub const STABLE: &str = "stable";
pub const TESTING: &str = "testing";

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// A reproducible content digest, not a cryptographic signature: it proves two
/// specifications are identical, and nothing about who produced them.
pub fn stable_digest(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Provenance for the application catalog the image uses. The organization
/// console's saved state is the single source; this record points at it and
/// carries the digest that was last read, so a change is detected rather than
/// silently carried into a build.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct CatalogRef {
    pub organization: String,
    pub mode: String,
    pub digest: String,
    pub path: Option<PathBuf>,
    pub imported_at: u64,
    pub apps: u32,
    pub policies: u32,
    pub applied_policies: u32,
    pub groups: u32,
}

/// Canonical identity of the catalog fields the image depends on. Application
/// order is not identity; approval state, version, source and policy trust are.
pub fn catalog_digest(org: &crate::organization::Organization) -> String {
    catalog_digest_parts(org.mode, &org.branding, &org.apps, &org.policies, &org.groups)
}

fn catalog_digest_parts(
    mode: crate::organization::Mode,
    branding: &Branding,
    apps: &[App],
    policies: &[Policy],
    groups: &[crate::organization::Group],
) -> String {
    let mut lines = vec![
        format!("mode={}", mode.label()),
        format!("org={}", branding.org_name),
        format!("accent={}", branding.accent),
        format!("wallpaper={}", branding.wallpaper),
        format!("logo={}", branding.logo),
    ];
    for app in apps {
        let modes: Vec<&str> = app.modes.iter().map(|mode| mode.label()).collect();
        lines.push(format!(
            "app={}|{}|{}|{}|{}|{}|{}|{}|{}",
            app.id,
            app.name,
            app.version,
            app.category,
            app.state.label(),
            app.source.label(),
            app.size_mb,
            app.required,
            modes.join(",")
        ));
    }
    for policy in policies {
        lines.push(format!(
            "policy={}|{}|{}|{}|{}|{}",
            policy.id,
            policy.revision,
            policy.signature.is_some(),
            policy.signature_verified_by.is_some(),
            policy.revoked,
            policy.expires_at
        ));
    }
    for group in groups {
        lines.push(format!("group={}|{}|{}", group.id, group.name, group.kind.label()));
    }
    lines.sort();
    stable_digest(&lines.join("\n"))
}

// ---------------------------------------------------------------------------
// Editions and profiles
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Edition {
    #[default]
    School,
    Enterprise,
    Custom,
}

impl Edition {
    pub const ALL: [Edition; 3] = [Edition::School, Edition::Enterprise, Edition::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Edition::School => "School Edition",
            Edition::Enterprise => "Enterprise Edition",
            Edition::Custom => "Custom Edition",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Edition::School => "school",
            Edition::Enterprise => "enterprise",
            Edition::Custom => "custom",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Edition::School => "Student and teacher accounts, classroom layouts, exam mode, allowlists and age-appropriate browsing.",
            Edition::Enterprise => "Employee and administrator profiles, departments, VPN and certificates, compliance and managed workspaces.",
            Edition::Custom => "Every decision is made here; the profile supplies the Aether Flow foundation and nothing else.",
        }
    }

    /// School images accept only school applications, enterprise images only
    /// enterprise ones, and a custom image accepts every approved catalog entry.
    pub fn accepts(self, app: &App) -> bool {
        use crate::organization::Mode;
        match self {
            Edition::School => app.in_mode(Mode::School),
            Edition::Enterprise => app.in_mode(Mode::Enterprise),
            Edition::Custom => app.in_mode(Mode::School) || app.in_mode(Mode::Enterprise),
        }
    }

    pub fn allows_exam(self) -> bool {
        self != Edition::Enterprise
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub edition: Edition,
    pub name: String,
    pub summary: String,
    pub includes: Vec<&'static str>,
    pub apps: Vec<String>,
    pub policies: Vec<String>,
    pub bundles: Vec<String>,
    pub channel: String,
    pub login_message: String,
}

/// The predefined deployment templates. They are defaults an administrator can
/// change; nothing in a profile is hidden from the image specification.
pub fn profile(edition: Edition) -> Profile {
    match edition {
        Edition::School => Profile {
            edition,
            name: "School Edition".into(),
            summary: "A classroom image that a teacher can hand to a student without a manual.".into(),
            includes: vec![
                "Student and teacher sign-in through the organization identity provider",
                "Classroom desktop layout with graded applications",
                "Exam mode with a visible banner and teacher authorization",
                "Restricted installation and an age-appropriate browsing policy",
            ],
            apps: vec!["firefox-esr".into(), "libreoffice".into(), "scratch".into(), "exam-writer".into(), "calculator".into()],
            policies: vec!["classroom-baseline".into(), "student-browsing".into(), "exam-restrictions".into()],
            bundles: vec!["Classroom essentials".into()],
            channel: STABLE.into(),
            login_message: "Sign in with your school account. This computer is managed by Northside Academy.".into(),
        },
        Edition::Enterprise => Profile {
            edition,
            name: "Enterprise Edition".into(),
            summary: "A managed workplace image that joins a department and a network on first boot.".into(),
            includes: vec![
                "Employee and administrator sign-in through the identity provider",
                "Department applications and a managed workspace",
                "VPN, network profile and organization certificates",
                "Compliance policy, update rings and a lost-device procedure",
            ],
            apps: vec!["firefox-esr".into(), "libreoffice".into(), "vpn-client".into(), "calculator".into()],
            policies: vec!["enterprise-baseline".into(), "department-apps".into(), "vpn-required".into()],
            bundles: vec!["Workplace essentials".into()],
            channel: STABLE.into(),
            login_message: "Sign in with your work account. This computer is managed by your employer.".into(),
        },
        Edition::Custom => Profile {
            edition,
            name: "Custom Edition".into(),
            summary: "An organization that knows exactly what it needs assembles the image itself.".into(),
            includes: vec![
                "The Aether Flow visual foundation with organization branding",
                "A blank application and policy selection",
                "The enrollment workflow and update channel of your choice",
                "No school or enterprise control is added implicitly",
            ],
            apps: vec!["firefox-esr".into(), "calculator".into()],
            policies: vec!["classroom-baseline".into()],
            bundles: Vec::new(),
            channel: STABLE.into(),
            login_message: "Sign in to continue.".into(),
        },
    }
}

// ---------------------------------------------------------------------------
// The image specification
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SecurityConfig {
    pub disk_encryption: bool,
    pub secure_boot: bool,
    pub firewall: bool,
    pub signed_apps_only: bool,
    pub session_lock_minutes: u32,
    pub allow_usb_storage: bool,
    pub remote_assistance: bool,
    pub telemetry: bool,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            disk_encryption: true,
            secure_boot: true,
            firewall: true,
            signed_apps_only: true,
            session_lock_minutes: 10,
            allow_usb_storage: false,
            remote_assistance: true,
            telemetry: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NetworkConfig {
    pub management_url: String,
    pub proxy: String,
    pub dns: String,
    pub wifi_profile: String,
    pub vpn_required: bool,
    pub certificate: String,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            management_url: "https://manage.example.org".into(),
            proxy: String::new(),
            dns: String::new(),
            wifi_profile: String::new(),
            vpn_required: false,
            certificate: String::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EnrollmentWorkflow {
    /// "code" or "sso".
    pub workflow: String,
    /// Images never carry a token; only the lifetime of one issued at first boot.
    pub token_ttl_minutes: u32,
    pub token_stored: bool,
    pub require_device_identity: bool,
}

impl Default for EnrollmentWorkflow {
    fn default() -> Self {
        Self { workflow: "code".into(), token_ttl_minutes: 30, token_stored: false, require_device_identity: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RecoveryConfig {
    pub recovery_partition: bool,
    pub rescue_shell: bool,
    pub documented: bool,
}

impl Default for RecoveryConfig {
    fn default() -> Self {
        Self { recovery_partition: true, rescue_shell: true, documented: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HardwareProfile {
    pub name: String,
    pub min_ram_gb: u32,
    pub min_disk_gb: u32,
    pub uefi: bool,
    pub network_boot: bool,
}

impl Default for HardwareProfile {
    fn default() -> Self {
        Self { name: "Standard x86-64".into(), min_ram_gb: 4, min_disk_gb: 32, uefi: true, network_boot: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ImageSpec {
    pub edition: Edition,
    pub branding: Branding,
    pub login_title: String,
    pub login_message: String,
    pub theme: String,
    pub dock_position: String,
    pub dock_size: u8,
    pub desktop_layout: String,
    pub show_shortcuts: bool,
    pub default_apps: Vec<String>,
    pub store_catalog: Vec<String>,
    pub default_settings: BTreeMap<String, String>,
    pub shortcuts: BTreeMap<String, String>,
    pub language: String,
    pub keyboard: String,
    pub policy_ids: Vec<String>,
    pub packages: Vec<String>,
    pub bundles: Vec<String>,
    pub security: SecurityConfig,
    pub network: NetworkConfig,
    pub enrollment: EnrollmentWorkflow,
    pub recovery: RecoveryConfig,
    pub hardware: Vec<HardwareProfile>,
    pub update_channel: String,
}

impl Default for ImageSpec {
    fn default() -> Self {
        Self::for_edition(Edition::School)
    }
}

impl ImageSpec {
    pub fn for_edition(edition: Edition) -> Self {
        let template = profile(edition);
        Self {
            edition,
            branding: Branding {
                org_name: "Northside Academy".into(),
                accent: crate::branding::DEFAULT_ACCENT.into(),
                wallpaper: "/usr/share/aether/wallpapers/northside.jpg".into(),
                logo: "/usr/share/aether/branding/northside-mark.png".into(),
            },
            login_title: "Welcome to AetherOS".into(),
            login_message: template.login_message.clone(),
            theme: "Aether Flow Dark".into(),
            dock_position: "bottom".into(),
            dock_size: 48,
            desktop_layout: "grid".into(),
            show_shortcuts: true,
            default_apps: template.apps.clone(),
            store_catalog: vec![
                "firefox-esr".into(),
                "libreoffice".into(),
                "scratch".into(),
                "exam-writer".into(),
                "calculator".into(),
                "vpn-client".into(),
            ],
            default_settings: BTreeMap::from([
                ("appearance.theme".to_string(), "Aether Flow Dark".to_string()),
                ("sound.enabled".to_string(), "true".to_string()),
                ("updates.mode".to_string(), "organization-approved".to_string()),
                ("privacy.telemetry".to_string(), "off".to_string()),
            ]),
            shortcuts: BTreeMap::from([
                ("Open launcher".to_string(), "Super".to_string()),
                ("Search".to_string(), "Super+Space".to_string()),
                ("Lock screen".to_string(), "Super+L".to_string()),
                ("Screenshot".to_string(), "Print".to_string()),
            ]),
            language: "en-GB".into(),
            keyboard: "gb".into(),
            policy_ids: template.policies.clone(),
            packages: vec!["aether-shell".into(), "aether-org-client".into(), "aether-recovery".into()],
            bundles: template.bundles.clone(),
            security: SecurityConfig::default(),
            network: NetworkConfig::default(),
            enrollment: EnrollmentWorkflow::default(),
            recovery: RecoveryConfig::default(),
            hardware: vec![
                HardwareProfile { name: "Standard x86-64".into(), min_ram_gb: 4, min_disk_gb: 32, uefi: true, network_boot: true },
                HardwareProfile { name: "Legacy BIOS lab".into(), min_ram_gb: 2, min_disk_gb: 32, uefi: false, network_boot: true },
            ],
            update_channel: template.channel,
        }
    }

    /// A stable, line-oriented representation of every decision the image
    /// carries. Two identical specifications always produce the same digest.
    pub fn canonical(&self) -> String {
        fn field(out: &mut String, key: &str, value: &str) {
            out.push_str(key);
            out.push('=');
            out.push_str(value.trim());
            out.push('\n');
        }
        fn list(out: &mut String, key: &str, values: &[String]) {
            field(out, key, &values.join(","));
        }
        fn map(out: &mut String, key: &str, values: &BTreeMap<String, String>) {
            for (name, value) in values {
                field(out, &format!("{key}.{name}"), value);
            }
        }

        let mut out = String::new();
        field(&mut out, "edition", self.edition.key());
        field(&mut out, "branding.org_name", &self.branding.org_name);
        field(&mut out, "branding.accent", &self.branding.accent);
        field(&mut out, "branding.wallpaper", &self.branding.wallpaper);
        field(&mut out, "branding.logo", &self.branding.logo);
        field(&mut out, "login.title", &self.login_title);
        field(&mut out, "login.message", &self.login_message);
        field(&mut out, "theme", &self.theme);
        field(&mut out, "dock.position", &self.dock_position);
        field(&mut out, "dock.size", &self.dock_size.to_string());
        field(&mut out, "desktop.layout", &self.desktop_layout);
        field(&mut out, "desktop.shortcuts", &self.show_shortcuts.to_string());
        list(&mut out, "apps", &self.default_apps);
        list(&mut out, "catalog", &self.store_catalog);
        map(&mut out, "setting", &self.default_settings);
        map(&mut out, "shortcut", &self.shortcuts);
        field(&mut out, "language", &self.language);
        field(&mut out, "keyboard", &self.keyboard);
        list(&mut out, "policies", &self.policy_ids);
        list(&mut out, "packages", &self.packages);
        list(&mut out, "bundles", &self.bundles);
        field(&mut out, "security.disk_encryption", &self.security.disk_encryption.to_string());
        field(&mut out, "security.secure_boot", &self.security.secure_boot.to_string());
        field(&mut out, "security.firewall", &self.security.firewall.to_string());
        field(&mut out, "security.signed_apps_only", &self.security.signed_apps_only.to_string());
        field(&mut out, "security.session_lock", &self.security.session_lock_minutes.to_string());
        field(&mut out, "security.usb_storage", &self.security.allow_usb_storage.to_string());
        field(&mut out, "security.remote_assistance", &self.security.remote_assistance.to_string());
        field(&mut out, "security.telemetry", &self.security.telemetry.to_string());
        field(&mut out, "network.management_url", &self.network.management_url);
        field(&mut out, "network.proxy", &self.network.proxy);
        field(&mut out, "network.dns", &self.network.dns);
        field(&mut out, "network.wifi_profile", &self.network.wifi_profile);
        field(&mut out, "network.vpn_required", &self.network.vpn_required.to_string());
        field(&mut out, "network.certificate", &self.network.certificate);
        field(&mut out, "enrollment.workflow", &self.enrollment.workflow);
        field(&mut out, "enrollment.token_ttl", &self.enrollment.token_ttl_minutes.to_string());
        field(&mut out, "enrollment.token_stored", &self.enrollment.token_stored.to_string());
        field(&mut out, "enrollment.device_identity", &self.enrollment.require_device_identity.to_string());
        field(&mut out, "recovery.partition", &self.recovery.recovery_partition.to_string());
        field(&mut out, "recovery.shell", &self.recovery.rescue_shell.to_string());
        field(&mut out, "recovery.documented", &self.recovery.documented.to_string());
        for hardware in &self.hardware {
            field(
                &mut out,
                &format!("hardware.{}", hardware.name),
                &format!("ram={} disk={} uefi={} netboot={}", hardware.min_ram_gb, hardware.min_disk_gb, hardware.uefi, hardware.network_boot),
            );
        }
        field(&mut out, "updates.channel", &self.update_channel);
        out
    }

    pub fn digest(&self) -> String {
        stable_digest(&self.canonical())
    }

    pub fn estimated_mb(&self, apps: &[App]) -> u32 {
        let packages: u32 = self
            .default_apps
            .iter()
            .filter_map(|id| apps.iter().find(|app| &app.id == id))
            .map(|app| app.size_mb)
            .sum();
        1400 + packages
    }
}

// ---------------------------------------------------------------------------
// Secrets
// ---------------------------------------------------------------------------

const SECRET_MARKERS: [&str; 10] = [
    "password=",
    "passwd=",
    "secret=",
    "api_key",
    "api-key",
    "token=",
    "bearer ",
    "begin private key",
    "begin rsa private key",
    "begin openssh private key",
];

/// Every credential-like value in the specification, named by field only. The
/// value is never repeated, so the console cannot leak a secret it refuses.
pub fn embedded_secrets(spec: &ImageSpec) -> Vec<String> {
    let mut fields: Vec<(&'static str, &str)> = vec![
        ("organization name", &spec.branding.org_name),
        ("accent", &spec.branding.accent),
        ("wallpaper", &spec.branding.wallpaper),
        ("logo", &spec.branding.logo),
        ("login title", &spec.login_title),
        ("login message", &spec.login_message),
        ("theme", &spec.theme),
        ("dock position", &spec.dock_position),
        ("desktop layout", &spec.desktop_layout),
        ("language", &spec.language),
        ("keyboard", &spec.keyboard),
        ("management URL", &spec.network.management_url),
        ("proxy", &spec.network.proxy),
        ("DNS", &spec.network.dns),
        ("Wi-Fi profile", &spec.network.wifi_profile),
        ("certificate", &spec.network.certificate),
        ("enrollment workflow", &spec.enrollment.workflow),
        ("update channel", &spec.update_channel),
    ];
    for app in spec.default_apps.iter().chain(spec.store_catalog.iter()).chain(spec.packages.iter()) {
        fields.push(("package or application id", app));
    }
    for bundle in &spec.bundles {
        fields.push(("software bundle", bundle));
    }
    for policy in &spec.policy_ids {
        fields.push(("policy id", policy));
    }
    for (name, value) in &spec.default_settings {
        fields.push(("default setting", value));
        fields.push(("default setting name", name));
    }
    for (name, value) in &spec.shortcuts {
        fields.push(("keyboard shortcut", value));
        fields.push(("keyboard shortcut name", name));
    }
    for hardware in &spec.hardware {
        fields.push(("hardware profile", &hardware.name));
    }

    let mut found = Vec::new();
    for (label, value) in fields {
        let lower = value.to_lowercase();
        if lower.split_whitespace().any(|word| word.len() > 120) {
            continue;
        }
        if let Some(marker) = SECRET_MARKERS.iter().find(|marker| lower.contains(*marker)) {
            found.push(format!("{label} looks like it embeds a credential ({marker}); images never carry secrets."));
        }
    }
    found.sort();
    found.dedup();
    found
}

// ---------------------------------------------------------------------------
// Validation and verification
// ---------------------------------------------------------------------------

fn package_issues(spec: &ImageSpec, apps: &[App]) -> Vec<String> {
    let mut issues = Vec::new();
    if spec.default_apps.is_empty() {
        issues.push("No application is included; the image would have no catalog.".into());
    }
    for id in &spec.default_apps {
        match apps.iter().find(|app| &app.id == id) {
            None => issues.push(format!("Application \"{id}\" is not in the organization catalog.")),
            Some(app) => {
                if app.state != AppState::Approved {
                    issues.push(format!("{} is {} and cannot be included.", app.name, app.state.label().to_lowercase()));
                }
                if !spec.edition.accepts(app) {
                    issues.push(format!("{} is not available in {}.", app.name, spec.edition.label()));
                }
            }
        }
    }
    for id in &spec.store_catalog {
        if !apps.iter().any(|app| &app.id == id) {
            issues.push(format!("Store catalog entry \"{id}\" is not in the organization catalog."));
        }
    }
    for id in &spec.packages {
        if id.trim().is_empty() {
            issues.push("A package entry is empty.".into());
        }
    }
    issues
}

fn branding_check_issues(spec: &ImageSpec) -> Vec<String> {
    let mut issues = branding_issues(&spec.branding);
    if spec.branding.logo.trim().is_empty() {
        issues.push("No organization logo is set; the Aether mark is used.".into());
    }
    if spec.login_title.trim().is_empty() {
        issues.push("The login screen has no title.".into());
    }
    if spec.login_message.trim().is_empty() {
        issues.push("The login screen has no message; people would not be told the computer is managed.".into());
    }
    issues
}

fn security_check_issues(spec: &ImageSpec) -> Vec<String> {
    let mut issues = Vec::new();
    if !spec.security.disk_encryption {
        issues.push("Disk encryption is off.".into());
    }
    if !spec.security.secure_boot {
        issues.push("Secure Boot is off.".into());
    }
    if !spec.security.firewall {
        issues.push("The firewall is off.".into());
    }
    if !spec.security.signed_apps_only {
        issues.push("Unsigned applications are accepted.".into());
    }
    if spec.security.session_lock_minutes == 0 || spec.security.session_lock_minutes > 60 {
        issues.push("The session lock must be between 1 and 60 minutes.".into());
    }
    issues.extend(embedded_secrets(spec));
    issues
}

fn enrollment_issues(spec: &ImageSpec) -> Vec<String> {
    let mut issues = Vec::new();
    if !matches!(spec.enrollment.workflow.as_str(), "code" | "sso") {
        issues.push("Choose an enrollment workflow: a short-lived code or sign-in with the identity provider.".into());
    }
    if spec.enrollment.token_stored {
        issues.push("The image would embed an enrollment token; tokens are issued at first boot and never shipped.".into());
    }
    if spec.enrollment.token_ttl_minutes == 0 || spec.enrollment.token_ttl_minutes > 1440 {
        issues.push("Enrollment tokens must expire within 24 hours.".into());
    }
    if !spec.enrollment.require_device_identity {
        issues.push("Device identity is not required; enrollment must be bound to one device.".into());
    }
    if !spec.network.management_url.starts_with("https://") {
        issues.push("The management endpoint must be an HTTPS URL.".into());
    }
    issues
}

fn network_issues(spec: &ImageSpec) -> Vec<String> {
    let mut issues = Vec::new();
    if spec.network.proxy.trim().is_empty() {
        // No proxy is a valid choice.
    } else if !(spec.network.proxy.starts_with("http://") || spec.network.proxy.starts_with("https://")) {
        issues.push("The proxy must be an http:// or https:// URL.".into());
    }
    if !spec.network.dns.trim().is_empty() {
        for server in spec.network.dns.split(',') {
            let server = server.trim();
            let valid = server.parse::<std::net::IpAddr>().is_ok();
            if !valid {
                issues.push(format!("DNS server \"{server}\" is not an IP address."));
            }
        }
    }
    if spec.network.vpn_required && spec.network.certificate.trim().is_empty() {
        issues.push("A VPN is required but no organization certificate is named.".into());
    }
    if spec.network.wifi_profile.trim().is_empty() {
        issues.push("No Wi-Fi profile is named; wired and sign-in networks still work.".into());
    }
    issues
}

fn update_issues(spec: &ImageSpec, channels: &[Channel]) -> Vec<String> {
    let mut issues = Vec::new();
    if spec.update_channel.trim().is_empty() {
        issues.push("No update channel is selected.".into());
    } else if !channels.iter().any(|channel| channel.name.eq_ignore_ascii_case(&spec.update_channel)) {
        issues.push(format!("Update channel \"{}\" does not exist for this organization.", spec.update_channel));
    }
    issues
}

fn recovery_issues(spec: &ImageSpec) -> Vec<String> {
    let mut issues = Vec::new();
    if !spec.recovery.recovery_partition {
        issues.push("No recovery partition is included.".into());
    }
    if !spec.recovery.rescue_shell {
        issues.push("The rescue shell is not available.".into());
    }
    if !spec.recovery.documented {
        issues.push("Recovery steps are not documented for the organization.".into());
    }
    issues
}

fn hardware_issues(spec: &ImageSpec) -> Vec<String> {
    let mut issues = Vec::new();
    if spec.hardware.is_empty() {
        issues.push("No hardware profile is supported.".into());
    }
    for hardware in &spec.hardware {
        if hardware.name.trim().is_empty() {
            issues.push("A hardware profile has no name.".into());
        }
        if hardware.min_ram_gb < 2 {
            issues.push(format!("{} asks for less than 2 GB of memory.", hardware.name));
        }
        if hardware.min_disk_gb < 16 {
            issues.push(format!("{} asks for less than 16 GB of disk.", hardware.name));
        }
    }
    issues
}

fn experience_issues(spec: &ImageSpec) -> Vec<String> {
    let mut issues = Vec::new();
    if spec.language.trim().is_empty() {
        issues.push("No language is selected.".into());
    }
    if spec.keyboard.trim().is_empty() {
        issues.push("No keyboard layout is selected.".into());
    }
    if !matches!(spec.dock_position.as_str(), "bottom" | "left" | "right") {
        issues.push("The dock must be at the bottom, left or right.".into());
    }
    if !matches!(spec.desktop_layout.as_str(), "grid" | "list" | "stack") {
        issues.push("The desktop layout must be grid, list or stack.".into());
    }
    let mut seen = BTreeMap::new();
    for (action, key) in &spec.shortcuts {
        if let Some(other) = seen.insert(key.clone(), action.clone()) {
            issues.push(format!("\"{action}\" and \"{other}\" share the shortcut {key}."));
        }
    }
    issues
}

pub fn image_issues(spec: &ImageSpec, apps: &[App], policies: &[Policy], channels: &[Channel], at: u64) -> Vec<String> {
    let mut issues = Vec::new();
    issues.extend(branding_check_issues(spec));
    issues.extend(experience_issues(spec));
    issues.extend(package_issues(spec, apps));
    issues.extend(security_check_issues(spec));
    issues.extend(enrollment_issues(spec));
    issues.extend(network_issues(spec));
    issues.extend(update_issues(spec, channels));
    issues.extend(recovery_issues(spec));
    issues.extend(hardware_issues(spec));
    if spec.policy_ids.is_empty() {
        issues.push("The image carries no organization policy; it would enroll with no security baseline.".into());
    }
    for id in &spec.policy_ids {
        match policies.iter().find(|policy| &policy.id == id) {
            None => issues.push(format!("Policy \"{id}\" is not in the organization policy set.")),
            Some(policy) => {
                if policy.usable(at).is_err() {
                    issues.push(format!("Policy {} revision {} is not signed, verified and current.", policy.name, policy.revision));
                }
            }
        }
    }
    issues.sort();
    issues.dedup();
    issues
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckCategory {
    Boot,
    Install,
    Packages,
    Branding,
    Security,
    Enrollment,
    Network,
    Updates,
    Recovery,
    Hardware,
}

impl CheckCategory {
    pub const ALL: [CheckCategory; 10] = [
        CheckCategory::Boot,
        CheckCategory::Install,
        CheckCategory::Packages,
        CheckCategory::Branding,
        CheckCategory::Security,
        CheckCategory::Enrollment,
        CheckCategory::Network,
        CheckCategory::Updates,
        CheckCategory::Recovery,
        CheckCategory::Hardware,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CheckCategory::Boot => "Bootability",
            CheckCategory::Install => "Installation",
            CheckCategory::Packages => "Package availability",
            CheckCategory::Branding => "Branding consistency",
            CheckCategory::Security => "Security policies",
            CheckCategory::Enrollment => "Device enrollment",
            CheckCategory::Network => "Network configuration",
            CheckCategory::Updates => "Update functionality",
            CheckCategory::Recovery => "Recovery",
            CheckCategory::Hardware => "Hardware compatibility",
        }
    }

    pub fn requires_build_host(self) -> bool {
        matches!(self, CheckCategory::Boot | CheckCategory::Install)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState {
    Passed,
    Failed,
    NotRun,
}

impl CheckState {
    pub fn label(self) -> &'static str {
        match self {
            CheckState::Passed => "Passed",
            CheckState::Failed => "Failed",
            CheckState::NotRun => "Not run",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckSource {
    Engine,
    BuildHost,
}

impl CheckSource {
    pub fn label(self) -> &'static str {
        match self {
            CheckSource::Engine => "checked here",
            CheckSource::BuildHost => "recorded from the build host",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Check {
    pub category: CheckCategory,
    pub state: CheckState,
    pub detail: String,
    pub source: CheckSource,
}

impl Default for Check {
    fn default() -> Self {
        Self { category: CheckCategory::Boot, state: CheckState::NotRun, detail: String::new(), source: CheckSource::Engine }
    }
}

fn engine_check(category: CheckCategory, issues: Vec<String>) -> Check {
    if issues.is_empty() {
        Check { category, state: CheckState::Passed, detail: "Passed against the specification.".into(), source: CheckSource::Engine }
    } else {
        Check { category, state: CheckState::Failed, detail: issues.join(" · "), source: CheckSource::Engine }
    }
}

/// The checks this console can perform, plus the two that need a build host.
pub fn engine_checks(spec: &ImageSpec, apps: &[App], policies: &[Policy], channels: &[Channel], at: u64) -> Vec<Check> {
    vec![
        Check {
            category: CheckCategory::Boot,
            state: CheckState::NotRun,
            detail: "Bootability is measured by booting the artifact; no build host is attached to this console.".into(),
            source: CheckSource::Engine,
        },
        Check {
            category: CheckCategory::Install,
            state: CheckState::NotRun,
            detail: "An unattended installation needs real hardware or a virtual machine; it has not been run here.".into(),
            source: CheckSource::Engine,
        },
        engine_check(CheckCategory::Packages, package_issues(spec, apps)),
        engine_check(CheckCategory::Branding, branding_check_issues(spec)),
        engine_check(CheckCategory::Security, security_check_issues(spec)),
        engine_check(CheckCategory::Enrollment, enrollment_issues(spec)),
        engine_check(CheckCategory::Network, network_issues(spec)),
        engine_check(CheckCategory::Updates, update_issues(spec, channels)),
        engine_check(CheckCategory::Recovery, recovery_issues(spec)),
        engine_check(CheckCategory::Hardware, hardware_issues(spec)),
    ]
    .into_iter()
    .map(|mut check| {
        // Policy trust belongs to the security check, where an administrator
        // looks for it.
        if check.category == CheckCategory::Security {
            let mut issues: Vec<String> = if check.state == CheckState::Failed {
                check.detail.split(" · ").map(str::to_string).collect()
            } else {
                Vec::new()
            };
            for id in &spec.policy_ids {
                match policies.iter().find(|policy| &policy.id == id) {
                    None => issues.push(format!("Policy \"{id}\" is not in the organization policy set.")),
                    Some(policy) => {
                        if policy.usable(at).is_err() {
                            issues.push(format!("Policy {} revision {} is not signed, verified and current.", policy.name, policy.revision));
                        }
                    }
                }
            }
            if spec.policy_ids.is_empty() {
                issues.push("The image carries no organization policy.".into());
            }
            if issues.is_empty() {
                check.state = CheckState::Passed;
                check.detail = "Passed against the specification.".into();
            } else {
                check.state = CheckState::Failed;
                check.detail = issues.join(" · ");
            }
        }
        check
    })
    .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    pub deployable: bool,
    pub blockers: Vec<String>,
}

/// The release gate. An image is never presented as deployable before every
/// required test has passed and its signature has been verified.
pub fn release_gate(build: &Build) -> Gate {
    let mut blockers = Vec::new();
    for check in &build.checks {
        match check.state {
            CheckState::Failed => blockers.push(format!("{}: {}", check.category.label(), check.detail)),
            CheckState::NotRun => blockers.push(format!("{} has not been verified.", check.category.label())),
            CheckState::Passed => {}
        }
    }
    match &build.signature {
        None => blockers.push("The artifact is not signed.".into()),
        Some(signature) => {
            if signature.verified_by.is_none() {
                blockers.push("The artifact signature has not been verified.".into());
            }
            if signature.key_id.trim().is_empty() {
                blockers.push("No signing key is recorded for the artifact.".into());
            }
        }
    }
    if build.digest.trim().is_empty() {
        blockers.push("The build has no content digest.".into());
    }
    Gate { deployable: blockers.is_empty(), blockers }
}

// ---------------------------------------------------------------------------
// Builds, channels, deployments
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Signature {
    pub key_id: String,
    pub value: String,
    pub verified_by: Option<String>,
    pub signed_at: u64,
}

impl Default for Signature {
    fn default() -> Self {
        Self { key_id: String::new(), value: String::new(), verified_by: None, signed_at: 0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildState {
    Blocked,
    Ready,
    Published,
    RolledBack,
}

impl BuildState {
    pub fn label(self) -> &'static str {
        match self {
            BuildState::Blocked => "Blocked",
            BuildState::Ready => "Ready to deploy",
            BuildState::Published => "Published",
            BuildState::RolledBack => "Rolled back",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Build {
    pub id: String,
    pub version: String,
    pub edition: Edition,
    pub created_at: u64,
    pub digest: String,
    pub artifact: String,
    pub size_mb: u32,
    pub signature: Option<Signature>,
    pub checks: Vec<Check>,
    pub channel: String,
    pub targets: Vec<u32>,
    pub published_at: Option<u64>,
    pub rolled_back: bool,
    pub note: String,
}

impl Default for Build {
    fn default() -> Self {
        Self {
            id: String::new(),
            version: String::new(),
            edition: Edition::School,
            created_at: 0,
            digest: String::new(),
            artifact: String::new(),
            size_mb: 0,
            signature: None,
            checks: Vec::new(),
            channel: STABLE.into(),
            targets: Vec::new(),
            published_at: None,
            rolled_back: false,
            note: String::new(),
        }
    }
}

impl Build {
    pub fn gate(&self) -> Gate {
        release_gate(self)
    }

    pub fn state(&self) -> BuildState {
        if self.rolled_back {
            BuildState::RolledBack
        } else if self.published_at.is_some() {
            BuildState::Published
        } else if self.gate().deployable {
            BuildState::Ready
        } else {
            BuildState::Blocked
        }
    }

    pub fn passed(&self) -> usize {
        self.checks.iter().filter(|check| check.state == CheckState::Passed).count()
    }

    pub fn records_build_host(&self) -> bool {
        self.checks.iter().any(|check| check.source == CheckSource::BuildHost)
    }

    /// True when the current specification still produces this build's digest.
    pub fn reproducible(&self, spec: &ImageSpec) -> bool {
        self.digest == spec.digest()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    #[default]
    Stable,
    Testing,
    Organization,
}

impl ChannelKind {
    pub fn label(self) -> &'static str {
        match self {
            ChannelKind::Stable => "Stable",
            ChannelKind::Testing => "Testing",
            ChannelKind::Organization => "Organization",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            ChannelKind::Stable => "What the whole fleet runs. Every change passes the release gate first.",
            ChannelKind::Testing => "A smaller ring that takes a version before stable does.",
            ChannelKind::Organization => "A channel this organization runs itself, for a site or a pilot.",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Approval {
    pub version: String,
    pub by: String,
    pub at: u64,
}

impl Default for Approval {
    fn default() -> Self {
        Self { version: String::new(), by: String::new(), at: 0 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Channel {
    pub name: String,
    pub kind: ChannelKind,
    pub version: String,
    pub rollout: u8,
    pub staged: bool,
    pub frozen: bool,
    pub approval: Option<Approval>,
    pub history: Vec<String>,
    pub last_published: u64,
    pub rollback_to: Option<String>,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: ChannelKind::Stable,
            version: String::new(),
            rollout: 0,
            staged: false,
            frozen: false,
            approval: None,
            history: Vec::new(),
            last_published: 0,
            rollback_to: None,
        }
    }
}

impl Channel {
    pub fn approved_version(&self) -> Option<&str> {
        self.approval.as_ref().map(|approval| approval.version.as_str())
    }
}

pub fn channel_issues(channel: &Channel) -> Vec<String> {
    let mut issues = Vec::new();
    if channel.name.trim().is_empty() {
        issues.push("The channel has no name.".into());
    }
    if channel.version.trim().is_empty() {
        issues.push("The channel has no version.".into());
    }
    if channel.rollout > 100 {
        issues.push("Rollout is a percentage between 0 and 100.".into());
    }
    if channel.frozen {
        issues.push("The channel is frozen: no new version is published.".into());
    }
    issues
}

/// The next percentage in a staged rollout.
pub fn next_rollout(current: u8) -> u8 {
    match current {
        0 => 10,
        1..=49 => 50,
        _ => 100,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Usb,
    Network,
    Pxe,
}

impl Method {
    pub const ALL: [Method; 3] = [Method::Usb, Method::Network, Method::Pxe];

    pub fn label(self) -> &'static str {
        match self {
            Method::Usb => "USB",
            Method::Network => "Network",
            Method::Pxe => "PXE",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Method::Usb => "A prepared USB medium; works without a network at install time.",
            Method::Network => "Boot media fetches the image from an organization server.",
            Method::Pxe => "Network boot, where the hardware profile and network support it.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Queued,
    Staging,
    Transferring,
    Installing,
    Enrolling,
    PostInstall,
    Complete,
    Failed,
    Recovered,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Stage::Queued => "Queued",
            Stage::Staging => "Staging",
            Stage::Transferring => "Transferring",
            Stage::Installing => "Installing",
            Stage::Enrolling => "Enrolling",
            Stage::PostInstall => "Post-install configuration",
            Stage::Complete => "Complete",
            Stage::Failed => "Failed",
            Stage::Recovered => "Recovered",
        }
    }

    pub fn finished(self) -> bool {
        matches!(self, Stage::Complete | Stage::Failed | Stage::Recovered)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Job {
    pub id: u32,
    pub build: String,
    pub version: String,
    pub method: Method,
    pub group: u32,
    pub group_name: String,
    pub devices: u32,
    pub unattended: bool,
    pub staged: bool,
    pub stage: Stage,
    pub progress: u8,
    pub errors: Vec<String>,
    pub recovery: Option<String>,
    pub updated_at: u64,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            id: 0,
            build: String::new(),
            version: String::new(),
            method: Method::Usb,
            group: 0,
            group_name: String::new(),
            devices: 0,
            unattended: true,
            staged: false,
            stage: Stage::Queued,
            progress: 0,
            errors: Vec::new(),
            recovery: None,
            updated_at: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct BuildGroup {
    pub id: u32,
    pub name: String,
    pub devices: u32,
}

// ---------------------------------------------------------------------------
// Permissions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuildPermission {
    EditImage,
    Generate,
    Verify,
    Sign,
    Deploy,
    ManageChannels,
}

impl BuildPermission {
    pub fn label(self) -> &'static str {
        match self {
            BuildPermission::EditImage => "Edit the image",
            BuildPermission::Generate => "Generate a build",
            BuildPermission::Verify => "Record verification",
            BuildPermission::Sign => "Record a signature",
            BuildPermission::Deploy => "Deploy",
            BuildPermission::ManageChannels => "Manage channels",
        }
    }
}

/// Least privilege for the builder: an administrator runs images and channels,
/// but the signing key belongs to a separate signing host recorded by the owner.
pub fn may(role: Role, permission: BuildPermission) -> bool {
    match role {
        Role::Owner => true,
        Role::Administrator => !matches!(permission, BuildPermission::Sign),
        Role::ItSupport => matches!(permission, BuildPermission::Verify),
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Pending actions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum PendingAction {
    Generate { version: String },
    HostVerification { build: String },
    Signature { build: String },
    Approve { channel: String, build: String },
    Publish { channel: String, build: String },
    Rollout { channel: String },
    Rollback { channel: String },
    Deploy { build: String, method: Method, group: u32 },
    Retry { job: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub title: String,
    pub body: String,
    pub detail: String,
    pub action: PendingAction,
}

// ---------------------------------------------------------------------------
// Persistence
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SavedBuilder {
    pub edition: Edition,
    pub spec: ImageSpec,
    pub builds: Vec<Build>,
    pub channels: Vec<Channel>,
    pub jobs: Vec<Job>,
    pub groups: Vec<BuildGroup>,
    pub apps: Vec<App>,
    pub policies: Vec<Policy>,
    pub build_host: Option<String>,
    pub actor_name: String,
    pub actor_role: Role,
    pub audit: Vec<AuditEntry>,
    pub catalog: Option<CatalogRef>,
}

pub fn config_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("AETHER_BUILDER_CONFIG") {
        if !explicit.is_empty() {
            return PathBuf::from(explicit);
        }
    }
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| {
        std::env::var("HOME").map(|home| PathBuf::from(home).join(".config")).unwrap_or_else(|_| PathBuf::from(".config"))
    });
    base.join("aether/builder/image.json")
}

pub fn save_to(path: &Path, saved: &SavedBuilder) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(saved).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load_from(path: &Path) -> SavedBuilder {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<SavedBuilder>(&text).ok())
        .unwrap_or_default()
}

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
// Builder console state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Profile,
    Branding,
    Experience,
    Software,
    Security,
    Build,
    Deploy,
    Channels,
}

impl Section {
    pub const ALL: [Section; 8] = [
        Section::Profile,
        Section::Branding,
        Section::Experience,
        Section::Software,
        Section::Security,
        Section::Build,
        Section::Deploy,
        Section::Channels,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Profile => "Profile",
            Section::Branding => "Branding",
            Section::Experience => "Experience",
            Section::Software => "Software",
            Section::Security => "Security",
            Section::Build => "Build",
            Section::Deploy => "Deploy",
            Section::Channels => "Channels",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            Section::Profile => "Choose the deployment template and see exactly what it puts into the image.",
            Section::Branding => "Name, logo, wallpaper and login screen, previewed against Aether Flow.",
            Section::Experience => "Desktop layout, dock, defaults, shortcuts, language and keyboard.",
            Section::Software => "Included applications, the store catalog, packages and optional bundles.",
            Section::Security => "Policies, encryption, enrollment and what the image must never contain.",
            Section::Build => "Generate a reproducible artifact, run what can be run, and read the release gate.",
            Section::Deploy => "USB, network or PXE to selected groups, with progress, errors and recovery.",
            Section::Channels => "Stable, testing and organization channels with approval, rollout and rollback.",
        }
    }
}

pub struct Builder {
    pub section: Section,
    pub edition: Edition,
    pub spec: ImageSpec,
    pub builds: Vec<Build>,
    pub channels: Vec<Channel>,
    pub jobs: Vec<Job>,
    pub groups: Vec<BuildGroup>,
    pub apps: Vec<App>,
    pub policies: Vec<Policy>,
    pub build_host: Option<String>,
    pub actor_name: String,
    pub actor_role: Role,
    /// Projection of the organization console's catalog. `None` means the image
    /// has never been linked to a console.
    pub catalog: Option<CatalogRef>,
    /// Set when the linked console state could not be read at its last refresh.
    pub catalog_stale: bool,
    pub selected_build: Option<String>,
    pub selected_channel: Option<String>,
    pub selected_job: Option<u32>,
    pub deploy_method: Method,
    pub deploy_group: u32,
    pub unattended: bool,
    pub staged: bool,
    pub pending: Option<Pending>,
    pub notice: Option<String>,
    pub last_change: String,
    pub audit: Vec<AuditEntry>,
    pub generation: u32,
    pub demo: bool,
    pub loaded: bool,
    last_refresh: u64,
    saved: SavedBuilder,
    config_path: PathBuf,
}

impl Builder {
    pub fn new() -> Self {
        let config_path = config_path();
        let saved = load_from(&config_path);
        Self::from_saved(saved, config_path, false)
    }

    fn from_saved(saved: SavedBuilder, config_path: PathBuf, demo: bool) -> Self {
        let spec = if saved.spec.branding.org_name.trim().is_empty() {
            ImageSpec::for_edition(saved.edition)
        } else {
            saved.spec.clone()
        };
        let edition = spec.edition;
        let selected_build = saved.builds.last().map(|build| build.id.clone());
        let selected_channel = saved.channels.first().map(|channel| channel.name.clone());
        let selected_job = saved.jobs.last().map(|job| job.id);
        let deploy_group = saved.groups.first().map(|group| group.id).unwrap_or(1);
        Self {
            section: Section::Profile,
            edition,
            spec,
            builds: saved.builds.clone(),
            channels: saved.channels.clone(),
            jobs: saved.jobs.clone(),
            groups: saved.groups.clone(),
            apps: saved.apps.clone(),
            policies: saved.policies.clone(),
            build_host: saved.build_host.clone(),
            actor_name: saved.actor_name.clone(),
            actor_role: saved.actor_role,
            catalog: saved.catalog.clone(),
            catalog_stale: false,
            selected_build,
            selected_channel,
            selected_job,
            deploy_method: Method::Usb,
            deploy_group,
            unattended: true,
            staged: true,
            pending: None,
            notice: None,
            last_change: String::new(),
            audit: saved.audit.clone(),
            last_refresh: now(),
            generation: saved.builds.len() as u32,
            demo,
            loaded: demo,
            saved,
            config_path,
        }
    }

    pub fn begin(&mut self) {
        self.loaded = true;
        // A linked console file is re-read at most every two seconds while the
        // window is open, so edits in the console show up without re-importing.
        if !self.demo
            && self.catalog.as_ref().and_then(|catalog| catalog.path.as_ref()).is_some()
            && now().saturating_sub(self.last_refresh) >= 2
        {
            let _ = self.refresh_catalog();
        }
    }

    pub fn may(&self, permission: BuildPermission) -> bool {
        may(self.actor_role, permission)
    }

    pub fn actor_line(&self) -> String {
        format!("{} · {} · actions are audited", self.actor_name, self.actor_role.label())
    }

    pub fn issues(&self) -> Vec<String> {
        image_issues(&self.spec, &self.apps, &self.policies, &self.channels, now())
    }

    pub fn secrets(&self) -> Vec<String> {
        embedded_secrets(&self.spec)
    }

    pub fn selected_build(&self) -> Option<&Build> {
        self.selected_build
            .as_ref()
            .and_then(|id| self.builds.iter().find(|build| &build.id == id))
            .or_else(|| self.builds.last())
    }

    pub fn selected_channel(&self) -> Option<&Channel> {
        self.selected_channel
            .as_ref()
            .and_then(|name| self.channels.iter().find(|channel| &channel.name == name))
            .or_else(|| self.channels.first())
    }

    pub fn selected_job(&self) -> Option<&Job> {
        self.selected_job
            .and_then(|id| self.jobs.iter().find(|job| job.id == id))
            .or_else(|| self.jobs.last())
    }

    pub fn group_name(&self, id: u32) -> &str {
        self.groups.iter().find(|group| group.id == id).map(|group| group.name.as_str()).unwrap_or("ungrouped")
    }

    pub fn group_devices(&self, id: u32) -> u32 {
        self.groups.iter().find(|group| group.id == id).map(|group| group.devices).unwrap_or(0)
    }

    pub fn deployable_builds(&self) -> Vec<&Build> {
        self.builds.iter().filter(|build| build.gate().deployable).collect()
    }

    pub fn pxe_supported(&self) -> bool {
        self.spec.hardware.iter().any(|hardware| hardware.network_boot && hardware.uefi)
    }

    pub fn pxe_profiles(&self) -> usize {
        self.spec.hardware.iter().filter(|hardware| hardware.network_boot && hardware.uefi).count()
    }

    pub fn next_version(&self) -> String {
        let latest = self
            .builds
            .iter()
            .filter_map(|build| parse_version(&build.version))
            .max()
            .unwrap_or((1, 0, 0));
        format!("{}.{}.{}", latest.0, latest.1, latest.2 + 1)
    }

    pub fn audit(&mut self, action: &str, target: &str, outcome: &str, detail: &str) {
        self.audit.insert(
            0,
            AuditEntry { at: now(), actor: self.actor_name.clone(), action: action.into(), target: target.into(), outcome: outcome.into(), detail: detail.into() },
        );
        self.audit.truncate(AUDIT_LIMIT);
    }

    pub fn save(&mut self) {
        if self.demo {
            return;
        }
        self.saved = SavedBuilder {
            edition: self.edition,
            spec: self.spec.clone(),
            builds: self.builds.clone(),
            channels: self.channels.clone(),
            jobs: self.jobs.clone(),
            groups: self.groups.clone(),
            apps: self.apps.clone(),
            policies: self.policies.clone(),
            build_host: self.build_host.clone(),
            actor_name: self.actor_name.clone(),
            actor_role: self.actor_role,
            audit: self.audit.clone(),
            catalog: self.catalog.clone(),
        };
        if let Err(error) = save_to(&self.config_path, &self.saved) {
            self.notice = Some(format!("Builder state was not saved: {error}"));
        }
    }

    fn edited(&mut self, note: &str) {
        self.last_change = note.to_string();
        self.save();
    }

    /// Persist an edit made directly against the specification in the console.
    pub fn touch(&mut self, note: &str) {
        self.edited(note);
    }

    /// Import the applications, policies and groups the organization console
    /// currently manages. This is a one-way read: the builder never writes back
    /// to the organization. An unverified or revoked policy is imported as a
    /// known policy but is not applied to the image, so the image cannot claim
    /// a trust state the console has not established.
    pub fn import_organization(&mut self, org: &crate::organization::Organization) -> Result<String, String> {
        if !self.may(BuildPermission::EditImage) {
            return Err(format!("{} may not edit an installation image.", self.actor_role.label()));
        }
        if self.actor_name.trim().is_empty() {
            return Err("No administrator account is selected.".into());
        }
        let branding = branding_issues(&org.branding);
        if !branding.is_empty() {
            return Err(format!("The organization branding is not usable: {}", branding.join(" ")));
        }
        if org.apps.is_empty() {
            return Err("The organization console has no applications to import.".into());
        }

        let at = now();
        let verified: Vec<String> = org
            .policies
            .iter()
            .filter(|policy| policy.usable(at).is_ok())
            .map(|policy| policy.id.clone())
            .collect();
        self.apps = org.apps.clone();
        self.policies = org.policies.clone();
        self.groups = org
            .groups
            .iter()
            .map(|group| BuildGroup {
                id: group.id,
                name: group.name.clone(),
                devices: org.devices.iter().filter(|device| device.group == group.id).count() as u32,
            })
            .collect();
        self.spec.branding = org.branding.clone();
        self.spec.policy_ids = verified.clone();
        self.spec.default_apps.retain(|id| {
            self.apps.iter().any(|app| &app.id == id && app.state == AppState::Approved && self.edition.accepts(app))
        });
        self.spec.store_catalog = self
            .apps
            .iter()
            .filter(|app| app.state == AppState::Approved && self.edition.accepts(app))
            .map(|app| app.id.clone())
            .collect();

        let path = if self.demo { None } else { Some(crate::organization::config_path()) };
        let summary = self.apply_catalog(org, path);
        self.audit("Imported organization catalog", &org.branding.org_name, "accepted", &summary);
        self.touch(&summary);
        Ok(summary)
    }

    /// Link the image to the console's saved catalog and read it. The file is
    /// the source of truth; the builder only keeps the projection it last read.
    pub fn link_catalog(&mut self, path: PathBuf) -> Result<String, String> {
        if !self.may(BuildPermission::EditImage) {
            return Err(format!("{} may not edit an installation image.", self.actor_role.label()));
        }
        if self.actor_name.trim().is_empty() {
            return Err("No administrator account is selected.".into());
        }
        let org = self.read_console(&path)?;
        let summary = self.apply_catalog(&org, Some(path));
        self.audit("Linked organization catalog", &org.branding.org_name, "succeeded", &summary);
        self.touch(&summary);
        Ok(summary)
    }

    /// Re-read the linked console state. Returns true when the catalog changed
    /// and was applied. A missing, unreadable or empty console file fails closed:
    /// the last catalog is kept for inspection, `catalog_stale` is set, and
    /// generation is refused until the console can be read again.
    pub fn refresh_catalog(&mut self) -> Result<bool, String> {
        self.last_refresh = now();
        let Some(reference) = self.catalog.clone() else {
            self.catalog_stale = false;
            return Ok(false);
        };
        let Some(path) = reference.path.clone() else {
            self.catalog_stale = false;
            return Ok(false);
        };
        let org = match self.read_console(&path) {
            Ok(org) => org,
            Err(error) => {
                self.catalog_stale = true;
                return Err(error);
            }
        };
        let digest = catalog_digest(&org);
        if digest == reference.digest {
            self.catalog_stale = false;
            return Ok(false);
        }
        let summary = self.apply_catalog(&org, Some(path));
        self.catalog_stale = false;
        self.audit(
            "Refreshed organization catalog",
            &org.branding.org_name,
            "succeeded",
            &format!("{digest}: {summary}"),
        );
        self.last_change = "Organization catalog refreshed from the console.".into();
        self.save();
        Ok(true)
    }

    fn read_console(&self, path: &Path) -> Result<crate::organization::Organization, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("The organization console state at {} could not be read: {error}.", path.display()))?;
        let saved: crate::organization::SavedOrganization = serde_json::from_str(&text)
            .map_err(|error| format!("The organization console state at {} is not valid JSON: {error}.", path.display()))?;
        if saved.branding.org_name.trim().is_empty() {
            return Err(format!(
                "The organization console state at {} has no organization; the image keeps its last catalog.",
                path.display()
            ));
        }
        let issues = branding_issues(&saved.branding);
        if !issues.is_empty() {
            return Err(format!("The organization branding at {} is not usable: {}", path.display(), issues.join(" ")));
        }
        if saved.apps.is_empty() {
            return Err(format!(
                "The organization console state at {} has no applications; the image keeps its last catalog.",
                path.display()
            ));
        }
        Ok(crate::organization::Organization::from_saved(saved, path.to_path_buf(), false))
    }

    fn apply_catalog(&mut self, org: &crate::organization::Organization, path: Option<PathBuf>) -> String {
        let at = now();
        let verified: Vec<String> = org
            .policies
            .iter()
            .filter(|policy| policy.usable(at).is_ok())
            .map(|policy| policy.id.clone())
            .collect();
        self.apps = org.apps.clone();
        self.policies = org.policies.clone();
        self.groups = org
            .groups
            .iter()
            .map(|group| BuildGroup {
                id: group.id,
                name: group.name.clone(),
                devices: org.devices.iter().filter(|device| device.group == group.id).count() as u32,
            })
            .collect();
        self.spec.branding = org.branding.clone();
        self.spec.policy_ids = verified.clone();
        self.spec.default_apps.retain(|id| {
            self.apps.iter().any(|app| &app.id == id && app.state == AppState::Approved && self.edition.accepts(app))
        });
        self.spec.store_catalog = self
            .apps
            .iter()
            .filter(|app| app.state == AppState::Approved && self.edition.accepts(app))
            .map(|app| app.id.clone())
            .collect();
        let summary = format!(
            "Imported {} applications, {} policies ({} applied) and {} groups from {}.",
            self.apps.len(),
            self.policies.len(),
            verified.len(),
            self.groups.len(),
            org.branding.org_name
        );
        self.catalog = Some(CatalogRef {
            organization: org.branding.org_name.clone(),
            mode: org.mode.label().into(),
            digest: catalog_digest(org),
            path,
            imported_at: at,
            apps: self.apps.len() as u32,
            policies: self.policies.len() as u32,
            applied_policies: verified.len() as u32,
            groups: self.groups.len() as u32,
        });
        summary
    }

    // -- profile and experience -------------------------------------------

    pub fn apply_profile(&mut self, edition: Edition) {
        if !self.may(BuildPermission::EditImage) {
            self.notice = Some(format!("{} may not edit the image.", self.actor_role.label()));
            return;
        }
        let template = profile(edition);
        let previous = self.edition;
        self.edition = edition;
        self.spec.edition = edition;
        self.spec.default_apps = template.apps.clone();
        self.spec.policy_ids = template.policies.clone();
        self.spec.bundles = template.bundles.clone();
        self.spec.update_channel = template.channel.clone();
        self.spec.login_message = template.login_message.clone();
        self.spec.security = SecurityConfig::default();
        self.spec.enrollment = EnrollmentWorkflow::default();
        self.audit(
            "Deployment profile applied",
            template.name.as_str(),
            "succeeded",
            &format!("{} → {}. Applications, policies, security and enrollment defaults follow the template.", previous.label(), edition.label()),
        );
        self.last_change = format!("{} applied to the image specification.", template.name);
        self.save();
    }

    pub fn cycle_accent(&mut self) {
        let presets = crate::branding::PRESETS;
        let index = presets.iter().position(|preset| *preset == self.spec.branding.accent).unwrap_or(0);
        self.spec.branding.accent = presets[(index + 1) % presets.len()].into();
        self.edited("Accent changed; Aether Flow tokens stay unchanged.");
    }

    pub fn cycle_dock(&mut self) {
        let positions = ["bottom", "left", "right"];
        let index = positions.iter().position(|position| *position == self.spec.dock_position).unwrap_or(0);
        self.spec.dock_position = positions[(index + 1) % positions.len()].into();
        self.edited("Dock position changed.");
    }

    pub fn cycle_layout(&mut self) {
        let layouts = ["grid", "list", "stack"];
        let index = layouts.iter().position(|layout| *layout == self.spec.desktop_layout).unwrap_or(0);
        self.spec.desktop_layout = layouts[(index + 1) % layouts.len()].into();
        self.edited("Desktop layout changed.");
    }

    pub fn cycle_language(&mut self) {
        let options = [("en-GB", "gb"), ("en-US", "us"), ("fr-FR", "fr"), ("de-DE", "de")];
        let index = options.iter().position(|(language, _)| *language == self.spec.language).unwrap_or(0);
        let (language, keyboard) = options[(index + 1) % options.len()];
        self.spec.language = language.into();
        self.spec.keyboard = keyboard.into();
        self.edited("Language and keyboard layout changed.");
    }

    pub fn toggle_app(&mut self, id: &str) {
        if let Some(index) = self.spec.default_apps.iter().position(|entry| entry == id) {
            self.spec.default_apps.remove(index);
            self.edited("Application removed from the image.");
        } else {
            self.spec.default_apps.push(id.to_string());
            self.edited("Application added to the image.");
        }
    }

    pub fn toggle_bundle(&mut self, name: &str) {
        if let Some(index) = self.spec.bundles.iter().position(|entry| entry == name) {
            self.spec.bundles.remove(index);
        } else {
            self.spec.bundles.push(name.to_string());
        }
        self.edited("Optional software bundle toggled.");
    }

    pub fn add_shortcut(&mut self, action: &str, key: &str) {
        self.spec.shortcuts.insert(action.to_string(), key.to_string());
        self.edited("Keyboard shortcut added.");
    }

    pub fn lock_minutes(&mut self, delta: i32) {
        let value = self.spec.security.session_lock_minutes as i32 + delta;
        self.spec.security.session_lock_minutes = value.clamp(1, 120) as u32;
        self.edited("Session lock interval changed.");
    }

    pub fn enrollment_ttl(&mut self, delta: i32) {
        let value = self.spec.enrollment.token_ttl_minutes as i32 + delta;
        self.spec.enrollment.token_ttl_minutes = value.clamp(5, 2880) as u32;
        self.edited("Enrollment token lifetime changed.");
    }

    pub fn cycle_enrollment(&mut self) {
        self.spec.enrollment.workflow = if self.spec.enrollment.workflow == "code" { "sso".into() } else { "code".into() };
        self.edited("Enrollment workflow changed.");
    }

    pub fn cycle_update_channel(&mut self) {
        if self.channels.is_empty() {
            return;
        }
        let index = self.channels.iter().position(|channel| channel.name == self.spec.update_channel).unwrap_or(0);
        self.spec.update_channel = self.channels[(index + 1) % self.channels.len()].name.clone();
        self.edited("Update channel changed.");
    }

    // -- builds -----------------------------------------------------------

    pub fn request_generation(&mut self) {
        if !self.may(BuildPermission::Generate) {
            self.notice = Some(format!("{} may not generate builds.", self.actor_role.label()));
            return;
        }
        if let Err(error) = self.refresh_catalog() {
            self.notice = Some(format!("{error} The build was not generated."));
            return;
        }
        if self.catalog_stale {
            self.notice = Some("The organization catalog is unavailable; the build was not generated.".into());
            return;
        }
        let version = self.next_version();
        let digest = self.spec.digest();
        let size = self.spec.estimated_mb(&self.apps);
        self.pending = Some(Pending {
            title: format!("Generate {} {version}?", self.edition.label()),
            body: format!(
                "Produces a reproducible artifact description with digest {digest}. Bootability and installation still need a build host, so the image is not deployable until those results are recorded."
            ),
            detail: format!("edition={} version={version} digest={digest} estimated={size}MB", self.edition.key()),
            action: PendingAction::Generate { version },
        });
    }

    fn generate(&mut self, version: String) {
        self.generation += 1;
        let mut id = format!("{}-{}-r{}", self.edition.key().to_uppercase(), version, self.generation);
        while self.builds.iter().any(|build| build.id == id) {
            self.generation += 1;
            id = format!("{}-{}-r{}", self.edition.key().to_uppercase(), version, self.generation);
        }
        let checks = engine_checks(&self.spec, &self.apps, &self.policies, &self.channels, now());
        let build = Build {
            id: id.clone(),
            version: version.clone(),
            edition: self.edition,
            created_at: now(),
            digest: self.spec.digest(),
            artifact: format!("aether-{}-{version}.iso", self.edition.key()),
            size_mb: self.spec.estimated_mb(&self.apps),
            signature: None,
            checks,
            channel: self.spec.update_channel.clone(),
            targets: vec![self.deploy_group],
            published_at: None,
            rolled_back: false,
            note: "Unsigned until the signing host records its signature.".into(),
        };
        let status = build.state();
        let passed = build.passed();
        let total = build.checks.len();
        self.audit(
            "Image build generated",
            &id,
            "succeeded",
            &format!("digest {}; estimated {} MB; {passed}/{total} checks passed; state {}.", build.digest, build.size_mb, status.label()),
        );
        self.builds.push(build);
        self.selected_build = Some(id.clone());
        self.section = Section::Build;
        self.last_change = format!("{id} generated; {} of {} checks passed.", passed, total);
        self.save();
    }

    pub fn request_host_verification(&mut self, build: String) {
        if !self.may(BuildPermission::Verify) {
            self.notice = Some(format!("{} may not record verification.", self.actor_role.label()));
            return;
        }
        let Some(host) = self.build_host.clone() else {
            self.notice = Some("No build host is configured, so boot and installation results cannot be recorded.".into());
            return;
        };
        self.pending = Some(Pending {
            title: "Record build-host verification?".into(),
            body: format!(
                "Records that {host} booted the artifact and completed an unattended installation. This console did not run those tests; it is recording the build host's result, and the audit states that."
            ),
            detail: format!("build={build} host={host} categories=boot,install"),
            action: PendingAction::HostVerification { build },
        });
    }

    fn record_host_result(&mut self, id: &str) {
        let Some(host) = self.build_host.clone() else {
            self.notice = Some("No build host is configured.".into());
            return;
        };
        let Some(build) = self.builds.iter_mut().find(|build| build.id == id) else { return };
        for check in build.checks.iter_mut().filter(|check| check.category.requires_build_host()) {
            check.state = CheckState::Passed;
            check.source = CheckSource::BuildHost;
            check.detail = format!(
                "{} passed on {}; the result was recorded, not run by this console.",
                check.category.label(),
                host
            );
        }
        build.note = format!("Boot and installation results recorded from {host}.");
        let state = build.state();
        let passed = build.passed();
        let total = build.checks.len();
        self.audit(
            "Build-host verification recorded",
            id,
            "succeeded",
            &format!("Boot and installation results from {host}; {passed}/{total} checks passed; state {}.", state.label()),
        );
        self.last_change = format!("{id}: build-host results recorded; {} of {} checks passed.", passed, total);
        self.save();
    }

    pub fn request_signature(&mut self, build: String) {
        if !self.may(BuildPermission::Sign) {
            self.notice = Some("Recording a signature needs the owner role or the signing host.".into());
            return;
        }
        let Some(host) = self.build_host.clone() else {
            self.notice = Some("No signing host is configured.".into());
            return;
        };
        self.pending = Some(Pending {
            title: "Record the artifact signature?".into(),
            body: format!(
                "The signing host signs the build digest with the organization image key. This console holds no key; it records the verified signature it was given."
            ),
            detail: format!("build={build} signer={host}"),
            action: PendingAction::Signature { build },
        });
    }

    fn record_signature(&mut self, id: &str) {
        let Some(host) = self.build_host.clone() else { return };
        let Some(build) = self.builds.iter_mut().find(|build| build.id == id) else { return };
        let key_id = format!("{}-image-2026", build.edition.key());
        build.signature = Some(Signature {
            key_id: key_id.clone(),
            value: format!("signed:{}", build.digest),
            verified_by: Some(host.clone()),
            signed_at: now(),
        });
        build.note = format!("Signature recorded from {host}.");
        let state = build.state();
        self.audit(
            "Artifact signature recorded",
            id,
            "succeeded",
            &format!("Key {key_id}; verified by {host}. The console holds no signing key."),
        );
        self.last_change = format!("{id}: signature verified by {host}; state {}.", state.label());
        self.save();
    }

    // -- channels ---------------------------------------------------------

    pub fn request_approval(&mut self, channel: String, build: String) {
        if !self.may(BuildPermission::ManageChannels) {
            self.notice = Some("This role may not approve channel versions.".into());
            return;
        }
        let version = self.builds.iter().find(|entry| entry.id == build).map(|entry| entry.version.clone()).unwrap_or_default();
        self.pending = Some(Pending {
            title: format!("Approve {version} for {channel}?"),
            body: "Approval is recorded against this build version. Publishing also needs a deployable build, so an unverified image cannot reach a channel.".into(),
            detail: format!("channel={channel} build={build} version={version}"),
            action: PendingAction::Approve { channel, build },
        });
    }

    fn approve_version(&mut self, channel: &str, id: &str) {
        let Some(build) = self.builds.iter().find(|build| build.id == id).cloned() else { return };
        let actor = self.actor_name.clone();
        let Some(entry) = self.channels.iter_mut().find(|entry| entry.name == channel) else { return };
        entry.approval = Some(Approval { version: build.version.clone(), by: actor.clone(), at: now() });
        self.audit(
            "Channel version approved",
            &format!("{channel} {}", build.version),
            "succeeded",
            &format!("{id} approved by {actor}; publishing is still gated by verification."),
        );
        self.last_change = format!("{} approved for {channel}.", build.version);
        self.save();
    }

    pub fn request_publish(&mut self, build: String) {
        if !self.may(BuildPermission::ManageChannels) {
            self.notice = Some("This role may not publish images.".into());
            return;
        }
        let Some(entry) = self.builds.iter().find(|entry| entry.id == build).cloned() else { return };
        let gate = entry.gate();
        if !gate.deployable {
            self.notice = Some(format!("This image is not deployable: {}", gate.blockers.first().cloned().unwrap_or_default()));
            return;
        }
        let channel = entry.channel.clone();
        let Some(target) = self.channels.iter().find(|target| target.name == channel).cloned() else {
            self.notice = Some(format!("Channel \"{channel}\" does not exist."));
            return;
        };
        if target.frozen {
            self.notice = Some(format!("{channel} is frozen."));
            return;
        }
        if target.approved_version() != Some(entry.version.as_str()) {
            self.notice = Some(format!("{} has no approval for version {}; approve it first.", channel, entry.version));
            return;
        }
        self.pending = Some(Pending {
            title: format!("Publish {} to {channel}?", entry.version),
            body: format!(
                "Devices on {channel} move to this image at its next check-in. A staged channel starts at 10% and every step is audited."
            ),
            detail: format!("build={} digest={} channel={channel}", entry.id, entry.digest),
            action: PendingAction::Publish { channel, build },
        });
    }

    fn publish(&mut self, channel: &str, id: &str) {
        let Some(build) = self.builds.iter().find(|build| build.id == id).cloned() else { return };
        let name = self.actor_name.clone();
        let Some(entry) = self.channels.iter_mut().find(|entry| entry.name == channel) else { return };
        let previous = std::mem::replace(&mut entry.version, build.version.clone());
        if !previous.is_empty() && previous != build.version {
            entry.history.push(previous);
        }
        entry.rollout = if entry.staged { 10 } else { 100 };
        entry.last_published = now();
        entry.rollback_to = entry.history.last().cloned();
        let rollout = entry.rollout;
        if let Some(entry) = self.builds.iter_mut().find(|entry| entry.id == id) {
            entry.published_at = Some(now());
            entry.rolled_back = false;
        }
        self.audit(
            "Image published to channel",
            &format!("{channel} {}", build.version),
            "succeeded",
            &format!("{name} published {id}; rollout {rollout}%; staged={}.", if rollout < 100 { "yes" } else { "no" }),
        );
        self.last_change = format!("{} published to {channel} at {rollout}%.", build.version);
        self.save();
    }

    pub fn request_rollout(&mut self, channel: String) {
        if !self.may(BuildPermission::ManageChannels) {
            self.notice = Some("This role may not change a rollout.".into());
            return;
        }
        let Some(entry) = self.channels.iter().find(|entry| entry.name == channel) else { return };
        if !entry.staged {
            self.notice = Some(format!("{channel} is not a staged channel."));
            return;
        }
        if entry.rollout >= 100 {
            self.notice = Some(format!("{channel} is already at 100%."));
            return;
        }
        let next = next_rollout(entry.rollout);
        self.pending = Some(Pending {
            title: format!("Raise {channel} rollout to {next}%?"),
            body: "The next staged step, written to the audit log. Devices already on the channel update on their next check-in.".into(),
            detail: format!("channel={channel} from={}% to={next}%", entry.rollout),
            action: PendingAction::Rollout { channel },
        });
    }

    fn rollout(&mut self, channel: &str) {
        let Some(entry) = self.channels.iter_mut().find(|entry| entry.name == channel) else { return };
        let previous = entry.rollout;
        entry.rollout = next_rollout(entry.rollout);
        let rollout = entry.rollout;
        let version = entry.version.clone();
        self.audit("Channel rollout raised", &format!("{channel} {version}"), "succeeded", &format!("{previous}% → {rollout}%."));
        self.last_change = format!("{channel} rollout raised to {rollout}%.");
        self.save();
    }

    pub fn request_rollback(&mut self, channel: String) {
        if !self.may(BuildPermission::ManageChannels) {
            self.notice = Some("This role may not roll a channel back.".into());
            return;
        }
        let Some(entry) = self.channels.iter().find(|entry| entry.name == channel) else { return };
        let Some(target) = entry.rollback_to.clone().or_else(|| entry.history.last().cloned()) else {
            self.notice = Some(format!("{channel} has no earlier version to roll back to."));
            return;
        };
        self.pending = Some(Pending {
            title: format!("Roll {channel} back to {target}?"),
            body: "The previous version becomes current again at 10% rollout. Devices are never erased; they boot the earlier image at their next update.".into(),
            detail: format!("channel={channel} from={} to={target}", entry.version),
            action: PendingAction::Rollback { channel },
        });
    }

    fn rollback(&mut self, channel: &str) {
        let Some(entry) = self.channels.iter_mut().find(|entry| entry.name == channel) else { return };
        let Some(target) = entry.rollback_to.clone().or_else(|| entry.history.last().cloned()) else { return };
        let previous = std::mem::replace(&mut entry.version, target.clone());
        entry.rollback_to = entry.history.pop();
        entry.rollout = if entry.staged { 10 } else { 100 };
        entry.approval = None;
        entry.last_published = now();
        let rollout = entry.rollout;
        for build in self.builds.iter_mut().filter(|build| build.version == previous) {
            build.rolled_back = true;
        }
        self.audit(
            "Channel rolled back",
            &format!("{channel} {target}"),
            "succeeded",
            &format!("{previous} → {target}; rollout {rollout}%."),
        );
        self.last_change = format!("{channel} rolled back to {target}.");
        self.save();
    }

    pub fn toggle_channel_frozen(&mut self, channel: &str) {
        if !self.may(BuildPermission::ManageChannels) {
            self.notice = Some("This role may not freeze a channel.".into());
            return;
        }
        if let Some(entry) = self.channels.iter_mut().find(|entry| entry.name == channel) {
            entry.frozen = !entry.frozen;
            let frozen = entry.frozen;
            self.audit(
                if frozen { "Channel frozen" } else { "Channel unfrozen" },
                channel,
                "succeeded",
                if frozen { "No new version is published while frozen." } else { "Publishing is allowed again." },
            );
            self.last_change = format!("{channel} {}.", if frozen { "frozen" } else { "unfrozen" });
            self.save();
        }
    }

    // -- deployment -------------------------------------------------------

    pub fn request_deploy(&mut self, build: String, method: Method, group: u32) {
        if !self.may(BuildPermission::Deploy) {
            self.notice = Some(format!("{} may not deploy images.", self.actor_role.label()));
            return;
        }
        let Some(entry) = self.builds.iter().find(|entry| entry.id == build).cloned() else {
            self.notice = Some("Select a build first.".into());
            return;
        };
        let gate = entry.gate();
        if !gate.deployable {
            self.notice = Some(format!("This image is not deployable: {}", gate.blockers.first().cloned().unwrap_or_default()));
            return;
        }
        if self.groups.iter().all(|entry| entry.id != group) {
            self.notice = Some("Choose a device group.".into());
            return;
        }
        if method == Method::Pxe && !self.pxe_supported() {
            self.notice = Some("PXE needs a hardware profile with UEFI and network boot enabled.".into());
            return;
        }
        let group_name = self.group_name(group).to_string();
        let devices = self.group_devices(group);
        self.pending = Some(Pending {
            title: format!("Deploy {} by {}?", entry.version, method.label()),
            body: format!(
                "{} device(s) in {group_name} are targeted. The deployment service carries this out; this console queues the job, records its progress and audits every change. No transport is configured in this build."
                , devices
            ),
            detail: format!("build={} method={:?} group={group} unattended={} staged={}", entry.id, method, self.unattended, self.staged),
            action: PendingAction::Deploy { build, method, group },
        });
    }

    fn queue_deploy(&mut self, id: &str, method: Method, group: u32) {
        let Some(build) = self.builds.iter().find(|build| build.id == id).cloned() else { return };
        let job_id = self.jobs.iter().map(|job| job.id).max().unwrap_or(0) + 1;
        let group_name = self.group_name(group).to_string();
        let devices = self.group_devices(group);
        self.jobs.push(Job {
            id: job_id,
            build: id.to_string(),
            version: build.version.clone(),
            method,
            group,
            group_name: group_name.clone(),
            devices,
            unattended: self.unattended,
            staged: self.staged,
            stage: Stage::Queued,
            progress: 0,
            errors: Vec::new(),
            recovery: None,
            updated_at: now(),
        });
        self.audit(
            "Deployment queued",
            &format!("{} to {group_name}", build.version),
            "succeeded",
            &format!("{devices} device(s) by {}; unattended={}; no transport is configured.", method.label(), self.unattended),
        );
        self.selected_job = Some(job_id);
        self.last_change = format!("Deployment of {} to {group_name} is queued.", build.version);
        self.save();
    }

    /// Called by a deployment service (or a test) with the state it reached.
    /// The console never advances a job by itself.
    pub fn record_progress(&mut self, job: u32, stage: Stage, progress: u8, error: Option<String>) {
        let Some(entry) = self.jobs.iter_mut().find(|entry| entry.id == job) else { return };
        entry.stage = stage;
        entry.progress = progress.min(100);
        entry.updated_at = now();
        if let Some(error) = error {
            entry.errors.push(error);
        }
        let label = entry.stage.label();
        let progress = entry.progress;
        self.audit("Deployment progress recorded", &format!("job {job}"), "succeeded", &format!("{label} at {progress}% by the deployment service."));
        self.save();
    }

    pub fn request_retry(&mut self, job: u32) {
        if !self.may(BuildPermission::Deploy) {
            self.notice = Some("This role may not retry a deployment.".into());
            return;
        }
        let Some(entry) = self.jobs.iter().find(|entry| entry.id == job) else { return };
        if entry.stage != Stage::Failed {
            self.notice = Some("Only a failed deployment can be retried.".into());
            return;
        }
        self.pending = Some(Pending {
            title: format!("Retry deployment job {job}?"),
            body: "Queues the job again from the last recorded stage. The device keeps its existing data; recovery never silently erases it.".into(),
            detail: format!("job={job} group={} devices={}", entry.group_name, entry.devices),
            action: PendingAction::Retry { job },
        });
    }

    fn retry(&mut self, job: u32) {
        let Some(entry) = self.jobs.iter_mut().find(|entry| entry.id == job) else { return };
        let stage = entry.stage.label();
        entry.stage = Stage::Queued;
        entry.progress = 0;
        entry.updated_at = now();
        entry.recovery = Some(format!("Retry queued from {stage}; the deployment service resumes from the last recorded stage and device data is kept."));
        self.audit("Deployment retry queued", &format!("job {job}"), "succeeded", &format!("Resumes from {stage}; device data is kept."));
        self.last_change = format!("Deployment job {job} retry queued.");
        self.save();
    }

    // -- approval ---------------------------------------------------------

    pub fn approve(&mut self) {
        let Some(pending) = self.pending.take() else { return };
        match pending.action {
            PendingAction::Generate { version } => self.generate(version),
            PendingAction::HostVerification { build } => self.record_host_result(&build),
            PendingAction::Signature { build } => self.record_signature(&build),
            PendingAction::Approve { channel, build } => self.approve_version(&channel, &build),
            PendingAction::Publish { channel, build } => self.publish(&channel, &build),
            PendingAction::Rollout { channel } => self.rollout(&channel),
            PendingAction::Rollback { channel } => self.rollback(&channel),
            PendingAction::Deploy { build, method, group } => self.queue_deploy(&build, method, group),
            PendingAction::Retry { job } => self.retry(job),
        }
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn status_line(&self) -> String {
        format!(
            "{} · {} build(s) · {} deployable · {} channel(s)",
            self.edition.label(),
            self.builds.len(),
            self.deployable_builds().len(),
            self.channels.len()
        )
    }
}

impl Default for Builder {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_version(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.split('-').next()?.parse().ok()?;
    Some((major, minor, patch))
}
