//! Demo organization fixture and the executable self-test.
//!
//! The fixture is sample data for the console's captures and for tests; it is
//! never presented as a real organization. The self-test exercises the engine
//! directly and touches only a temporary directory, never the user's saved
//! console state.

use super::*;
use aether_shell::skills::Capability;

/// Northside Academy, a two-site school district: sample data.
pub fn demo_organization() -> Organization {
    let at = now();
    let saved = SavedOrganization {
        mode: Mode::School,
        branding: Branding {
            org_name: "Northside Academy".into(),
            accent: crate::branding::DEFAULT_ACCENT.into(),
            wallpaper: "/usr/share/aether/wallpapers/northside.jpg".into(),
            logo: String::new(),
        },
        server: Server {
            deployment: Deployment::OnPremises,
            url: "https://manage.northside.example".into(),
            tls_pinned: true,
            reachable: false,
        },
        offline: Offline { last_sync: at - 3600, applied_rev: 12, expires_at: at + 5 * 86400, revoked_rev: Some(9) },
        principals: vec![
            Principal { id: 1, name: "Dana Whitfield".into(), role: Role::Owner, groups: vec![4], state: AccountState::Active, temporary_until: None, shared: false },
            Principal { id: 2, name: "Marco Reyes".into(), role: Role::Administrator, groups: vec![4], state: AccountState::Active, temporary_until: None, shared: false },
            Principal { id: 3, name: "Priya Anand".into(), role: Role::ItSupport, groups: vec![4], state: AccountState::Active, temporary_until: None, shared: false },
            Principal { id: 4, name: "Tomas Lind".into(), role: Role::Teacher, groups: vec![1, 3], state: AccountState::Active, temporary_until: None, shared: false },
            Principal { id: 5, name: "Hannah Cole".into(), role: Role::Teacher, groups: vec![2, 3], state: AccountState::Active, temporary_until: None, shared: false },
            Principal { id: 6, name: "Jules Okafor".into(), role: Role::Student, groups: vec![1], state: AccountState::Active, temporary_until: None, shared: false },
            Principal { id: 7, name: "Amina Haddad".into(), role: Role::Student, groups: vec![2], state: AccountState::Active, temporary_until: None, shared: false },
            Principal { id: 8, name: "Library shared account".into(), role: Role::Shared, groups: vec![5], state: AccountState::Active, temporary_until: Some(at + 6 * 3600), shared: true },
            Principal { id: 9, name: "Exam invigilator (temporary)".into(), role: Role::Teacher, groups: vec![2], state: AccountState::Active, temporary_until: Some(at + 8 * 3600), shared: false },
        ],
        groups: vec![
            Group { id: 1, name: "Classroom 7B".into(), kind: GroupKind::Classroom, members: vec![4, 6], policies: vec!["classroom-baseline".into(), "student-browsing".into()] },
            Group { id: 2, name: "Classroom 8A".into(), kind: GroupKind::Classroom, members: vec![5, 7], policies: vec!["classroom-baseline".into(), "student-browsing".into()] },
            Group { id: 3, name: "Science department".into(), kind: GroupKind::Department, members: vec![4, 5], policies: vec!["staff-apps".into()] },
            Group { id: 4, name: "IT department".into(), kind: GroupKind::Department, members: vec![1, 2, 3], policies: vec!["staff-apps".into()] },
            Group { id: 5, name: "North site".into(), kind: GroupKind::Site, members: vec![8], policies: vec!["classroom-baseline".into()] },
        ],
        devices: vec![
            Device { id: 1, name: "Lab-07".into(), serial: "NS-LAB-0714".into(), mode: Mode::School, group: 1, site: "North".into(), ownership: Ownership::Organization, os_version: "AetherOS 1.0".into(), encrypted: Some(true), secure_boot: Some(true), last_seen: at - 600, enrolled_at: at - 40 * 86400, policy_rev: 12, locked: false, byod_workspace: false },
            Device { id: 2, name: "Lab-08".into(), serial: "NS-LAB-0811".into(), mode: Mode::School, group: 2, site: "North".into(), ownership: Ownership::Organization, os_version: "AetherOS 1.0".into(), encrypted: Some(true), secure_boot: Some(false), last_seen: at - 900, enrolled_at: at - 40 * 86400, policy_rev: 12, locked: false, byod_workspace: false },
            Device { id: 3, name: "Teacher-Laptop-04".into(), serial: "NS-TCH-0421".into(), mode: Mode::School, group: 3, site: "South".into(), ownership: Ownership::Organization, os_version: "AetherOS 1.0".into(), encrypted: Some(true), secure_boot: Some(true), last_seen: at - 300, enrolled_at: at - 120 * 86400, policy_rev: 12, locked: false, byod_workspace: false },
            Device { id: 4, name: "Amina's laptop".into(), serial: "BYOD-88213".into(), mode: Mode::School, group: 2, site: "Home".into(), ownership: Ownership::Byod, os_version: "AetherOS 1.0".into(), encrypted: Some(true), secure_boot: None, last_seen: at - 9 * 86400, enrolled_at: at - 20 * 86400, policy_rev: 10, locked: false, byod_workspace: true },
            Device { id: 5, name: "Library-Terminal-2".into(), serial: "NS-LIB-0207".into(), mode: Mode::School, group: 5, site: "North".into(), ownership: Ownership::Organization, os_version: "AetherOS 1.0".into(), encrypted: None, secure_boot: Some(true), last_seen: at - 1800, enrolled_at: at - 8 * 86400, policy_rev: 12, locked: false, byod_workspace: false },
        ],
        policies: vec![
            Policy {
                id: "classroom-baseline".into(),
                name: "Classroom baseline".into(),
                mode: Mode::School,
                revision: 12,
                rules: BTreeMap::from([
                    ("require-disk-encryption".into(), "true".into()),
                    ("require-secure-boot".into(), "true".into()),
                    ("https-only".into(), "true".into()),
                    ("session-lock-minutes".into(), "10".into()),
                    ("block-unsigned-apps".into(), "true".into()),
                    ("ai.allow-network".into(), "false".into()),
                    ("ai.allow-files".into(), "false".into()),
                    ("ai.allow-automation".into(), "false".into()),
                    ("ai.allow-clipboard".into(), "false".into()),
                ]),
                targets: vec![],
                expires_at: at + 5 * 86400,
                revoked: false,
                key_id: "northside-2026".into(),
                signature: Some("c2lnbmF0dXJl".into()),
                signature_verified_by: Some("aether-org-server".into()),
            },
            Policy {
                id: "student-browsing".into(),
                name: "Age-appropriate browsing".into(),
                mode: Mode::School,
                revision: 7,
                rules: BTreeMap::from([
                    ("https-only".into(), "true".into()),
                    ("browsing.age-band".into(), "under-13".into()),
                    ("browsing.tracking-protection".into(), "strict".into()),
                    ("student-app-allowlist".into(), "firefox-esr,libreoffice,scratch".into()),
                ]),
                targets: vec![1, 2],
                expires_at: at + 30 * 86400,
                revoked: false,
                key_id: "northside-2026".into(),
                signature: Some("c2lnbmF0dXJl".into()),
                signature_verified_by: Some("aether-org-server".into()),
            },
            Policy {
                id: "exam-restrictions".into(),
                name: "Assessment restrictions".into(),
                mode: Mode::School,
                revision: 3,
                rules: BTreeMap::from([
                    ("exam.allow-apps".into(), "exam-writer,calculator".into()),
                    ("exam.block-network".into(), "true".into()),
                    ("exam.visible-banner".into(), "true".into()),
                ]),
                targets: vec![1, 2],
                expires_at: at + 90 * 86400,
                revoked: false,
                key_id: "northside-2026".into(),
                signature: Some("c2lnbmF0dXJl".into()),
                signature_verified_by: Some("aether-org-server".into()),
            },
            Policy {
                id: "staff-apps".into(),
                name: "Staff application set".into(),
                mode: Mode::School,
                revision: 5,
                rules: BTreeMap::from([
                    ("update-ring".into(), "staff".into()),
                    ("vpn.required".into(), "false".into()),
                    ("network.wifi-profile".into(), "northside-staff".into()),
                    ("cert.install".into(), "northside-root-ca".into()),
                    ("ai.allow-network".into(), "true".into()),
                ]),
                targets: vec![3, 4],
                expires_at: at + 30 * 86400,
                revoked: false,
                key_id: "northside-2026".into(),
                signature: Some("c2lnbmF0dXJl".into()),
                signature_verified_by: Some("aether-org-server".into()),
            },
            Policy {
                id: "byod-workspace".into(),
                name: "BYOD managed workspace".into(),
                mode: Mode::School,
                revision: 4,
                rules: BTreeMap::from([
                    ("byod.workspace".into(), "separate".into()),
                    ("byod.remove-on-exit".into(), "true".into()),
                    ("session-lock-minutes".into(), "5".into()),
                ]),
                targets: vec![2],
                expires_at: at + 20 * 86400,
                revoked: false,
                key_id: "northside-2026".into(),
                signature: Some("c2lnbmF0dXJl".into()),
                signature_verified_by: Some("aether-org-server".into()),
            },
            Policy {
                id: "old-allowlist".into(),
                name: "Legacy allowlist".into(),
                mode: Mode::School,
                revision: 9,
                rules: BTreeMap::from([("student-app-allowlist".into(), "firefox-esr".into())]),
                targets: vec![1],
                expires_at: at + 4 * 86400,
                revoked: true,
                key_id: "northside-2025".into(),
                signature: Some("b2xk".into()),
                signature_verified_by: Some("aether-org-server".into()),
            },
        ],
        apps: vec![
            App { id: "firefox-esr".into(), name: "Zen-Lite".into(), version: "1.4".into(), category: "Browser".into(), source: AppSource::Internal, state: AppState::Approved, size_mb: 96, modes: vec![Mode::School, Mode::Enterprise], required: true },
            App { id: "libreoffice".into(), name: "LibreOffice".into(), version: "25.2".into(), category: "Office".into(), source: AppSource::Flatpak, state: AppState::Approved, size_mb: 340, modes: vec![Mode::School, Mode::Enterprise], required: true },
            App { id: "scratch".into(), name: "Scratch Desktop".into(), version: "3.30".into(), category: "Education".into(), source: AppSource::Flatpak, state: AppState::Approved, size_mb: 210, modes: vec![Mode::School], required: false },
            App { id: "exam-writer".into(), name: "Exam Writer".into(), version: "2.0".into(), category: "Assessment".into(), source: AppSource::Internal, state: AppState::Approved, size_mb: 42, modes: vec![Mode::School], required: false },
            App { id: "calculator".into(), name: "Calculator".into(), version: "1.1".into(), category: "Utilities".into(), source: AppSource::Distribution, state: AppState::Approved, size_mb: 3, modes: vec![Mode::School, Mode::Enterprise], required: true },
            App { id: "game-client".into(), name: "Realtime game client".into(), version: "0.9".into(), category: "Games".into(), source: AppSource::Flatpak, state: AppState::PendingReview, size_mb: 1200, modes: vec![Mode::School], required: false },
            App { id: "vpn-client".into(), name: "Campus VPN".into(), version: "4.2".into(), category: "Network".into(), source: AppSource::Internal, state: AppState::Approved, size_mb: 18, modes: vec![Mode::Enterprise], required: false },
        ],
        rings: vec![
            UpdateRing { name: "Pilot".into(), delay_days: 0, channel: "stable".into(), automatic: false },
            UpdateRing { name: "Classroom".into(), delay_days: 7, channel: "stable".into(), automatic: true },
            UpdateRing { name: "Staff".into(), delay_days: 3, channel: "stable".into(), automatic: true },
        ],
        idp: IdentityProvider {
            kind: IdpKind::Oidc,
            issuer: "https://id.northside.example".into(),
            client_id: "aether-org".into(),
            domains: vec!["northside.example".into()],
            group_claim: "groups".into(),
            tested_at: None,
        },
        enrollment: vec![EnrollmentCode { code: "SCHOOL-1042".into(), mode: Mode::School, group: 1, expires_at: at + 86400, max_uses: 1, uses: 0 }],
        audit: vec![
            AuditEntry { at: at - 240, actor: "Dana Whitfield".into(), action: "Policy published".into(), target: "Classroom baseline".into(), outcome: "succeeded".into(), detail: "Revision 12 signed by northside-2026; 5-day expiry.".into() },
            AuditEntry { at: at - 900, actor: "Priya Anand".into(), action: "Lock device".into(), target: "Lab-08".into(), outcome: "succeeded".into(), detail: "Reported lost from Classroom 8A.".into() },
            AuditEntry { at: at - 3600, actor: "Dana Whitfield".into(), action: "Policy revoked".into(), target: "Legacy allowlist".into(), outcome: "succeeded".into(), detail: "Replaced by student-browsing revision 7.".into() },
            AuditEntry { at: at - 7200, actor: "Marco Reyes".into(), action: "Account revoked".into(), target: "Exam invigilator (temporary)".into(), outcome: "succeeded".into(), detail: "Temporary account expired and was closed.".to_string() },
            AuditEntry { at: at - 86400, actor: "Dana Whitfield".into(), action: "Enrollment code issued".into(), target: "Classroom 7B".into(), outcome: "succeeded".into(), detail: "Code SCHOOL-1042, one use, 24 hours.".to_string() },
            AuditEntry { at: at - 90000, actor: "Marco Reyes".into(), action: "Device enrolled".into(), target: "Amina's laptop".into(), outcome: "succeeded".into(), detail: "BYOD with a separate managed workspace.".to_string() },
        ],
        actor: 1,
        exam: None,
    };
    Organization::from_saved(saved, config_path(), true)
}

// ---------------------------------------------------------------------------
// Self-test
// ---------------------------------------------------------------------------

pub fn self_test() -> i32 {
    let mut checks = 0u32;
    let mut failures = 0u32;
    macro_rules! check {
        ($name:expr, $cond:expr) => {{
            checks += 1;
            if $cond {
                println!("pass  {}", $name);
            } else {
                failures += 1;
                println!("FAIL  {}", $name);
            }
        }};
    }

    // Fixture and least privilege.
    let mut org = demo_organization();
    check!("demo fixture is School mode", org.mode == Mode::School);
    check!("fixture actor is the owner", org.actor().map(|p| p.role) == Some(Role::Owner));
    check!("fixture branding validates", branding_issues(&org.branding).is_empty());
    check!("fixture has five devices", org.devices.len() == 5);
    check!("fixture has nine principals", org.principals.len() == 9);
    check!("fixture has five groups", org.groups.len() == 5);
    check!(
        "students hold no administrative permission",
        Role::Student.permissions().is_empty()
            && Permission::ALL.iter().all(|permission| !Role::Student.has(*permission))
    );
    check!("teachers may authorize exam mode", Role::Teacher.has(Permission::AuthorizeExam));
    check!("teachers may not wipe devices", !Role::Teacher.has(Permission::WipeDevice));
    check!("IT support may not change policies", !Role::ItSupport.has(Permission::ManagePolicies));
    check!("IT support may lock devices", Role::ItSupport.has(Permission::LockDevice));
    check!("only owners change the organization", Role::Owner.has(Permission::ManageOrganization) && !Role::Administrator.has(Permission::ManageOrganization));
    check!("shared accounts carry no permissions", Role::Shared.permissions().is_empty());

    // Account state and expiry.
    let expired = Principal { id: 90, name: "Temp".into(), role: Role::Teacher, groups: vec![], state: AccountState::Active, temporary_until: Some(now() - 1), shared: false };
    check!("temporary account expiry is detected", expired.expired(now()));
    let mut principals = org.principals.clone();
    principals.push(expired);
    check!(
        "expired temporary account cannot act",
        authorize(&principals, &org.devices, 90, 1, RemoteAction::Lock, None, now()).is_err()
    );
    let mut suspended = org.principals.clone();
    suspended[1].state = AccountState::Suspended;
    check!(
        "suspended administrator cannot act",
        authorize(&suspended, &org.devices, 2, 1, RemoteAction::Lock, None, now()).is_err()
    );
    check!(
        "student cannot lock a classroom machine",
        authorize(&org.principals, &org.devices, 6, 1, RemoteAction::Lock, None, now()).is_err()
    );

    // Remote actions and BYOD separation.
    check!(
        "wiping a personal device is refused",
        authorize(&org.principals, &org.devices, 1, 4, RemoteAction::WipeDevice, None, now()).is_err()
    );
    check!(
        "organization data can be removed from a personal device",
        authorize(&org.principals, &org.devices, 1, 4, RemoteAction::RemoveOrgData, None, now()).is_ok()
    );
    check!(
        "a personal device has no separate workspace to erase",
        authorize(&org.principals, &org.devices, 1, 3, RemoteAction::WipeCompanyData, None, now()).is_err()
    );
    check!(
        "data-only removal is refused on an organization device",
        authorize(&org.principals, &org.devices, 1, 1, RemoteAction::RemoveOrgData, None, now()).is_err()
    );
    check!(
        "organization-owned device may be erased by the owner",
        authorize(&org.principals, &org.devices, 1, 1, RemoteAction::WipeDevice, None, now()).is_ok()
    );
    check!(
        "location without a lawful basis is refused",
        authorize(&org.principals, &org.devices, 1, 1, RemoteAction::Locate, None, now()).is_err()
    );
    check!(
        "location with a recorded basis is allowed",
        authorize(&org.principals, &org.devices, 1, 1, RemoteAction::Locate, Some("police report 2026-118"), now()).is_ok()
    );
    check!(
        "a personal mode device cannot be managed",
        {
            let mut devices = org.devices.clone();
            devices[0].mode = Mode::Personal;
            authorize(&org.principals, &devices, 1, 1, RemoteAction::Lock, None, now()).is_err()
        }
    );

    // Audit.
    org.selected_device = Some(1);
    org.request_action(RemoteAction::Lock, None);
    check!("a lock request waits for approval", org.pending.is_some() && !org.devices[0].locked);
    org.approve();
    check!("approval locks the device", org.devices[0].locked);
    check!("the lock is audited", org.audit[0].action == "Lock device" && org.audit[0].target == "Lab-07");
    check!("the audit records the actor", org.audit[0].actor == "Dana Whitfield");
    let before = org.audit.len();
    org.request_action(RemoteAction::WipeDevice, None);
    org.cancel();
    check!("a cancelled action writes no audit entry", org.audit.len() == before);
    org.audit.truncate(2);
    for index in 0..AUDIT_LIMIT + 5 {
        org.audit("Test action", &format!("target {index}"), "succeeded", "self-test");
    }
    check!("audit log is capped", org.audit.len() == AUDIT_LIMIT);

    // Enrollment.
    let mut org = demo_organization();
    org.actor = 6;
    org.request_enrollment(1);
    check!("students may not issue enrollment codes", org.pending.is_none() && org.notice.is_some());
    org.actor = 1;
    org.request_enrollment(1);
    check!("an administrator can request an enrollment code", org.pending.is_some());
    let before = org.enrollment.len();
    org.approve();
    check!("the enrollment code is issued", org.enrollment.len() == before + 1);
    let code = org.enrollment.last().map(|entry| entry.code.clone()).unwrap_or_default();
    check!("the new code carries the School mode", org.enrollment.last().map(|entry| entry.mode) == Some(Mode::School));
    check!("the new code has one use", org.enrollment.last().map(|entry| entry.remaining()) == Some(1));
    let devices = org.devices.len();
    check!("a code enrolls one device", org.redeem(&code, "New-Lab", "NS-NEW-1").is_ok() && org.devices.len() == devices + 1);
    check!("a used code cannot be redeemed again", org.redeem(&code, "New-Lab-2", "NS-NEW-2").is_err());
    check!("an unknown code is refused", org.redeem("SCHOOL-0000", "X", "Y").is_err());
    let mut stale = EnrollmentCode { code: "SCHOOL-9999".into(), mode: Mode::School, group: 1, expires_at: now() - 1, max_uses: 1, uses: 0 };
    check!("an expired code is refused", stale.usable(now()).is_err());
    stale.expires_at = now() + 100;
    check!("a fresh code is usable", stale.usable(now()).is_ok());
    let mut foreign = EnrollmentCode { code: "ENTERPRISE-1".into(), mode: Mode::Enterprise, group: 1, expires_at: now() + 100, max_uses: 1, uses: 0 };
    org.enrollment.push(foreign.clone());
    check!("a code from another mode cannot enroll", org.redeem("ENTERPRISE-1", "X", "Y").is_err());
    foreign.uses = 1;
    check!("an exhausted code is refused", foreign.usable(now()).is_err());

    // Policy trust, revisions and expiry.
    let org = demo_organization();
    let baseline = org.policies.iter().find(|policy| policy.id == "classroom-baseline").unwrap();
    check!("a signed and verified policy is usable", baseline.usable(now()).is_ok());
    let mut unsigned = baseline.clone();
    unsigned.signature = None;
    check!("an unsigned policy is refused", unsigned.usable(now()).is_err());
    let mut unverified = baseline.clone();
    unverified.signature_verified_by = None;
    check!("an unverified signature is refused", unverified.usable(now()).is_err());
    let mut expired = baseline.clone();
    expired.expires_at = now() - 1;
    check!("an expired policy is refused", expired.usable(now()).is_err());
    check!("the revoked fixture policy is refused", org.policies.iter().find(|policy| policy.id == "old-allowlist").unwrap().usable(now()).is_err());
    check!("policy trust reports verified", baseline.trust() == Trust::Verified);
    check!("an unsigned policy reports unverified", unsigned.trust() == Trust::Unverified);
    let serialized_policy = serde_json::to_value(baseline).unwrap_or(serde_json::Value::Null);
    check!(
        "verification attestation is not persisted in the user-editable console file",
        serialized_policy.get("signature_verified_by").is_none()
    );
    let mut forged_policy = serialized_policy;
    if let Some(fields) = forged_policy.as_object_mut() {
        fields.insert(
            "signature_verified_by".into(),
            serde_json::Value::String("aether-org-server".into()),
        );
    }
    let reloaded_policy = serde_json::from_value::<Policy>(forged_policy).ok();
    check!(
        "a forged local verification marker is ignored on reload",
        reloaded_policy.is_some_and(|policy| policy.trust() == Trust::Unverified)
    );

    let lab = org.devices.iter().find(|device| device.id == 1).unwrap();
    let effective = effective_policy(&org.policies, lab, now());
    check!("effective policy applies the baseline", effective.rules.get("require-disk-encryption").map(String::as_str) == Some("true"));
    check!("effective policy applies the classroom allowlist", effective.rules.get("student-app-allowlist").map(String::as_str) == Some("firefox-esr,libreoffice,scratch"));
    check!("a higher revision wins a shared key", effective.rules.get("session-lock-minutes").map(String::as_str) == Some("10"));
    check!("the revoked revision is rejected, not applied", effective.rejected.iter().any(|(id, _)| id == "old-allowlist"));
    check!("the rejected revision is not in the applied list", !effective.applied.contains(&"old-allowlist".to_string()));
    check!("policies targeting another classroom do not apply", !effective.applied.contains(&"staff-apps".to_string()));
    let teacher = org.devices.iter().find(|device| device.id == 3).unwrap();
    let teacher_rules = effective_policy(&org.policies, teacher, now());
    check!("staff policy applies to a teacher laptop", teacher_rules.applied.contains(&"staff-apps".to_string()));

    // Offline cache.
    let fresh = Offline { last_sync: now() - 60, applied_rev: 12, expires_at: now() + 3600, revoked_rev: None };
    check!("a fresh cache enforces everything", offline_decision(&fresh, now()) == OfflineDecision::EnforceAll);
    let stale = Offline { expires_at: now() - 3600, ..fresh.clone() };
    check!("a stale cache defers changes", offline_decision(&stale, now()) == OfflineDecision::EnforceSecurityOnly);
    check!("a stale cache still counts as stale", cache_health(&stale, now()) == CacheHealth::Stale);
    let ancient = Offline { expires_at: now() - CACHE_TTL - 60, ..fresh.clone() };
    check!("an expired cache blocks managed access", matches!(offline_decision(&ancient, now()), OfflineDecision::Block(_)));
    let revoked = Offline { applied_rev: 12, revoked_rev: Some(12), ..fresh.clone() };
    check!("a revoked revision blocks managed access", matches!(offline_decision(&revoked, now()), OfflineDecision::Block(_)));
    let kept = security_rules(&effective.rules);
    check!("security rules survive a stale cache", kept.contains_key("require-disk-encryption") && kept.contains_key("https-only"));
    check!("non-security rules are deferred, not dropped from the cache", kept.len() == SECURITY_RULES.len() && effective.rules.len() > kept.len());

    // Compliance.
    let (state, reasons) = lab.compliance(now());
    check!("a clean device is compliant", state == Compliance::Compliant && reasons.is_empty());
    let (state, reasons) = org.devices.iter().find(|device| device.id == 2).unwrap().compliance(now());
    check!("secure boot off is non-compliant", state == Compliance::Noncompliant && reasons.iter().any(|reason| reason.contains("Secure Boot")));
    let (state, reasons) = org.devices.iter().find(|device| device.id == 5).unwrap().compliance(now());
    check!("unreported encryption is at risk, never compliant", state == Compliance::AtRisk && reasons.iter().any(|reason| reason.contains("not reported")));
    let (state, _) = org.devices.iter().find(|device| device.id == 4).unwrap().compliance(now());
    check!("a device offline for days is at risk", state == Compliance::AtRisk);

    // Exam mode.
    let mut org = demo_organization();
    org.actor = 4;
    org.request_exam(1, 45);
    check!("a teacher can authorize exam mode", org.pending.is_some());
    org.approve();
    check!("exam mode starts after approval", org.exam_active());
    check!("exam mode is attributed to the teacher", org.exam.as_ref().map(|exam| exam.authorized_by) == Some(4));
    check!("exam mode is audited", org.audit[0].action == "Exam mode started");
    org.end_exam();
    check!("exam mode ends on request", !org.exam_active() && org.exam.is_none());
    org.actor = 6;
    org.request_exam(1, 30);
    check!("a student cannot start exam mode", org.pending.is_none());
    let mut enterprise = demo_organization();
    enterprise.mode = Mode::Enterprise;
    enterprise.actor = 1;
    enterprise.request_exam(1, 30);
    check!("exam mode is refused outside School mode", enterprise.pending.is_none());

    // Identity, branding, deployment, server, AI.
    let mut idp = org.idp.clone();
    check!("the fixture identity provider is structurally valid", idp_issues(&idp).is_empty());
    check!("configuration alone is not a tested sign-in", idp.tested_at.is_none());
    idp.issuer = "http://id.northside.example".into();
    check!("an insecure issuer is flagged", idp_issues(&idp).iter().any(|issue| issue.contains("https")));
    idp.issuer = "https://id.northside.example".into();
    idp.domains.clear();
    check!("a provider without a domain is flagged", idp_issues(&idp).iter().any(|issue| issue.contains("domain")));

    let mut branding = org.branding.clone();
    check!("the fixture accent is accepted", branding_issues(&branding).is_empty());
    branding.accent = crate::branding::LOW_CONTRAST_ACCENT.into();
    check!("an accent that disappears into the surface is refused", branding_issues(&branding).iter().any(|issue| issue.contains("surface")));
    branding.accent = crate::branding::DEFAULT_ACCENT.into();
    let before = org.branding.accent.clone();
    org.set_branding(Branding { accent: "not-a-colour".into(), ..branding.clone() });
    check!("invalid branding is not applied", org.branding.accent == before && org.notice.is_some());
    org.set_branding(branding.clone());
    check!("valid branding is applied", org.branding.accent == crate::branding::DEFAULT_ACCENT);

    let facts = DeploymentFacts { seats: 1400, sites: 3, offline_hours: 12, requires_residency: true, has_it_staff: true };
    check!("residency with staff recommends on-premises", recommend_deployment(&facts).0 == Deployment::OnPremises);
    let facts = DeploymentFacts { seats: 40, sites: 1, offline_hours: 4, requires_residency: false, has_it_staff: false };
    check!("a small fleet recommends hosted", recommend_deployment(&facts).0 == Deployment::Hosted);
    let facts = DeploymentFacts { seats: 900, sites: 4, offline_hours: 8, requires_residency: true, has_it_staff: false };
    check!("residency without staff recommends self-hosting", recommend_deployment(&facts).0 == Deployment::SelfHosted);

    let mut server = org.server.clone();
    check!("fixture management URL is HTTPS", server_issues(&server).iter().all(|issue| !issue.contains("HTTPS")));
    server.url = "http://manage.northside.example".into();
    check!("plain HTTP management is flagged", server_issues(&server).iter().any(|issue| issue.contains("HTTPS")));
    server.url = "https://manage.northside.example".into();
    server.tls_pinned = false;
    check!("unpinned management TLS is flagged", server_issues(&server).iter().any(|issue| issue.contains("pinned")));
    check!("no transport is claimed", server_issues(&server).iter().any(|issue| issue.contains("management transport")));

    check!("School mode denies AI network access", capability_allowed(Mode::School, &BTreeMap::new(), Capability::NetworkAccess).is_err());
    check!("School mode allows system information", capability_allowed(Mode::School, &BTreeMap::new(), Capability::ReadSystemInfo).is_ok());
    check!("School mode denies AI file access", capability_allowed(Mode::School, &BTreeMap::new(), Capability::ReadFiles).is_err());
    check!("School mode denies AI automation", capability_allowed(Mode::School, &BTreeMap::new(), Capability::RunCommands).is_err());
    check!("School mode denies the AI clipboard", capability_allowed(Mode::School, &BTreeMap::new(), Capability::Clipboard).is_err());
    check!("Personal mode permits local AI capabilities", capability_allowed(Mode::Personal, &BTreeMap::new(), Capability::NetworkAccess).is_ok());
    check!(
        "a policy rule can grant a capability",
        capability_allowed(Mode::School, &BTreeMap::from([("ai.allow-network".to_string(), "true".to_string())]), Capability::NetworkAccess).is_ok()
    );
    check!(
        "a policy denial names the rule",
        capability_allowed(Mode::School, &BTreeMap::new(), Capability::NetworkAccess)
            .unwrap_err()
            .contains("ai.allow-network")
    );
    check!("the console's own AI check follows its policies", org.ai_allowed(Capability::NetworkAccess).is_err());
    check!("capabilities map onto distinct rules", capability_rule(Capability::ReadFiles) == "ai.allow-files" && capability_rule(Capability::RunCommands) == "ai.allow-automation");

    // Applications.
    let mut org = demo_organization();
    org.actor = 1;
    org.request_deploy("game-client".into(), 1);
    check!("an application under review cannot be deployed", org.pending.is_none());
    org.request_deploy("vpn-client".into(), 1);
    check!("an application outside the mode cannot be deployed", org.pending.is_none());
    org.request_deploy("scratch".into(), 1);
    check!("an approved application can be requested", org.pending.is_some());
    org.approve();
    check!("the deployment is audited", org.audit[0].action == "Application deployed");
    org.actor = 6;
    org.request_deploy("scratch".into(), 1);
    check!("a student cannot deploy applications", org.pending.is_none());

    // Persistence round-trip in a temporary directory.
    let dir = std::env::temp_dir().join(format!("aether-org-selftest-{}", std::process::id()));
    let path = dir.join("console.json");
    let mut saved = SavedOrganization::default();
    saved.mode = Mode::Enterprise;
    saved.devices = org.devices.clone();
    saved.principals = org.principals.clone();
    let written = save_to(&path, &saved).is_ok();
    let loaded = load_from(&path);
    check!("organization state saves and loads", written && loaded.mode == Mode::Enterprise && loaded.devices.len() == org.devices.len());
    let _ = std::fs::remove_dir_all(&dir);

    // Counts and labels used by the console.
    let org = demo_organization();
    let (total, compliant, attention) = org.counts();
    check!("counts add up", total == 5 && compliant + attention == total);
    check!("the status line names the mode", org.status_line().contains("School mode"));
    check!("the compliance report covers every device", org.compliance_report().len() == org.devices.len());
    check!("group names resolve", org.group_name(1) == "Classroom 7B" && org.group_name(99) == "ungrouped");
    check!("the console can enforce the broker for the actor", org.ai_allowed(Capability::ReadSystemInfo).is_ok());

    println!("\n{checks} checks, {failures} failures");
    if failures == 0 {
        0
    } else {
        1
    }
}
