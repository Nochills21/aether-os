//! Organization management tests: enrollment, identity roles, policy trust and
//! expiry, the offline cache, BYOD data separation, remote action authorization,
//! exam mode, branding, AI capability enforcement and persistence.

use aether_shell::management;
use aether_shell::organization::*;
use ed25519_dalek::{Signer, SigningKey};

fn school() -> Organization {
    demo_organization()
}

fn lab_id(org: &Organization) -> u32 {
    org.devices.iter().find(|device| device.name == "Lab-07").map(|device| device.id).unwrap()
}

fn byod_id(org: &Organization) -> u32 {
    org.devices.iter().find(|device| device.ownership == Ownership::Byod).map(|device| device.id).unwrap()
}

#[test]
fn policy_signatures_are_verified_with_ed25519() {
    let signing = SigningKey::from_bytes(&[9u8; 32]);
    let public = hex::encode(signing.verifying_key().to_bytes());
    let mut org = school();
    org.policies[0].signature_verified_by = None;
    let signature = signing.sign(&management::canonical_policy_payload(&org.policies[0]));
    org.policies[0].signature = Some(hex::encode(signature.to_bytes()));
    let id = org.policies[0].id.clone();

    org.verify_policy_signature(&id, &public).expect("a correctly signed envelope must verify");
    let verified = org.policies.iter().find(|policy| policy.id == id).unwrap();
    assert_eq!(verified.trust(), Trust::Verified);
    assert_eq!(verified.signature_verified_by.as_deref(), Some(management::VERIFIED_BY));
    assert!(org.audit.iter().any(|entry| entry.action == "Policy signature verified"));

    // A policy changed after signing must stop verifying, even with the right
    // key, and a different key must not be accepted for a good signature.
    let mut altered = verified.clone();
    altered.signature_verified_by = None;
    altered.rules.insert("security.test".into(), "changed".into());
    assert!(management::verify_policy(&altered, &public).is_err());
    let other = SigningKey::from_bytes(&[3u8; 32]);
    assert!(management::verify_policy(verified, &hex::encode(other.verifying_key().to_bytes())).is_err());
}

#[test]
fn enrollment_codes_are_single_use() {
    let mut org = school();
    org.request_enrollment(1);
    org.approve();
    let code = org.enrollment.last().unwrap().code.clone();
    assert!(org.redeem(&code, "New lab", "NS-1").is_ok());
    assert!(org.redeem(&code, "Second", "NS-2").is_err(), "a one-use code must not enroll twice");
}

#[test]
fn enrollment_code_expiry_and_remote_code_are_enforced() {
    let mut org = school();
    let mut stale = EnrollmentCode { code: "SCHOOL-7777".into(), mode: Mode::School, group: 1, expires_at: now() - 1, max_uses: 1, uses: 0 };
    assert!(stale.usable(now()).is_err());
    org.enrollment.push(stale.clone());
    assert!(org.redeem("SCHOOL-7777", "Stale", "X").is_err());
    let mut fresh = stale;
    fresh.code = "SCHOOL-7778".into();
    fresh.expires_at = now() + 60;
    org.enrollment.push(fresh);
    assert!(org.redeem("SCHOOL-7778", "Fresh", "Y").is_ok());
}

#[test]
fn enrollment_cannot_cross_modes() {
    let mut org = school();
    org.enrollment.push(EnrollmentCode { code: "ENTERPRISE-9".into(), mode: Mode::Enterprise, group: 1, expires_at: now() + 60, max_uses: 1, uses: 0 });
    assert!(org.redeem("ENTERPRISE-9", "Wrong mode", "Z").is_err());
}

#[test]
fn policy_signature_must_be_verified() {
    let org = school();
    let baseline = org.policies.iter().find(|policy| policy.id == "classroom-baseline").unwrap().clone();
    let mut unsigned = baseline.clone();
    unsigned.signature = None;
    assert!(unsigned.usable(now()).is_err());
    assert_eq!(unsigned.trust(), Trust::Unverified);
    let mut unverified = baseline.clone();
    unverified.signature_verified_by = None;
    assert!(unverified.usable(now()).is_err(), "the console must refuse a signature nobody verified");
    assert!(baseline.usable(now()).is_ok());
}

#[test]
fn revoked_and_expired_policies_are_not_applied() {
    let org = school();
    let lab = org.devices.iter().find(|device| device.name == "Lab-07").unwrap();
    let effective = effective_policy(&org.policies, lab, now());
    assert!(effective.rejected.iter().any(|(id, _)| id == "old-allowlist"));
    assert!(!effective.applied.contains(&"old-allowlist".to_string()));
    assert_eq!(effective.rules.get("student-app-allowlist").map(String::as_str), Some("firefox-esr,libreoffice,scratch"), "the revoked older revision must not overwrite the current one");
}

#[test]
fn effective_policy_merges_by_revision() {
    let org = school();
    let teacher = org.devices.iter().find(|device| device.name == "Teacher-Laptop-04").unwrap();
    let effective = effective_policy(&org.policies, teacher, now());
    assert!(effective.applied.contains(&"staff-apps".to_string()));
    assert_eq!(effective.rules.get("ai.allow-network").map(String::as_str), Some("false"), "the higher revision wins");
    assert!(!effective.applied.contains(&"student-browsing".to_string()), "a policy for another group must not apply");
}

#[test]
fn roles_are_least_privilege() {
    assert!(Role::Student.permissions().is_empty());
    assert!(Role::Teacher.has(Permission::AuthorizeExam));
    assert!(!Role::Teacher.has(Permission::WipeDevice));
    assert!(!Role::ItSupport.has(Permission::ManagePolicies));
    assert!(Role::ItSupport.has(Permission::RemoteAssist));
    assert!(Role::Owner.has(Permission::ManageOrganization));
    assert!(!Role::Administrator.has(Permission::ManageOrganization));
}

#[test]
fn expired_and_suspended_accounts_cannot_act() {
    let mut org = school();
    let id = lab_id(&org);
    let mut principals = org.principals.clone();
    principals.push(Principal { id: 91, name: "Temp admin".into(), role: Role::Administrator, groups: vec![], state: AccountState::Active, temporary_until: Some(now() - 1), shared: false });
    assert!(authorize(&principals, &org.devices, 91, id, RemoteAction::Lock, None, now()).is_err());
    principals[1].state = AccountState::Revoked;
    assert!(authorize(&principals, &org.devices, 2, id, RemoteAction::Lock, None, now()).is_err());
    org.actor = 6;
    assert!(!org.can(Permission::ManageDevices));
}

#[test]
fn personal_data_is_never_erased_by_a_byod_action() {
    let org = school();
    let id = byod_id(&org);
    assert!(authorize(&org.principals, &org.devices, 1, id, RemoteAction::WipeDevice, None, now()).is_err());
    assert!(authorize(&org.principals, &org.devices, 1, id, RemoteAction::RemoveOrgData, None, now()).is_ok());
    let workspace = authorize(&org.principals, &org.devices, 1, id, RemoteAction::WipeCompanyData, None, now());
    assert!(workspace.is_ok(), "only the managed workspace may be erased on a personal device");
    assert!(workspace.unwrap().detail.contains("Personal files"));
}

#[test]
fn organization_devices_can_be_erased_and_data_removal_is_refused() {
    let org = school();
    let id = lab_id(&org);
    assert!(authorize(&org.principals, &org.devices, 1, id, RemoteAction::RemoveOrgData, None, now()).is_err());
    assert!(authorize(&org.principals, &org.devices, 1, id, RemoteAction::WipeDevice, None, now()).is_ok());
}

#[test]
fn location_requires_a_recorded_lawful_basis() {
    let org = school();
    let id = lab_id(&org);
    assert!(authorize(&org.principals, &org.devices, 1, id, RemoteAction::Locate, None, now()).is_err());
    assert!(authorize(&org.principals, &org.devices, 1, id, RemoteAction::Locate, Some("  "), now()).is_err());
    let allowed = authorize(&org.principals, &org.devices, 1, id, RemoteAction::Locate, Some("police report 118"), now()).unwrap();
    assert!(allowed.detail.contains("police report 118"));
}

#[test]
fn exam_mode_needs_a_teacher_in_school_mode() {
    let mut org = school();
    org.actor = 4;
    org.request_exam(1, 45);
    assert!(org.pending.is_some());
    org.approve();
    assert!(org.exam_active());
    org.end_exam();
    assert!(!org.exam_active());

    let mut student = school();
    student.actor = 6;
    student.request_exam(1, 45);
    assert!(student.pending.is_none(), "a student may not authorize an exam");

    let mut enterprise = school();
    enterprise.mode = Mode::Enterprise;
    enterprise.request_exam(1, 45);
    assert!(enterprise.pending.is_none(), "exam mode is a school control");
}

#[test]
fn offline_cache_never_drops_security() {
    let fresh = Offline { last_sync: now() - 60, applied_rev: 12, expires_at: now() + 3600, revoked_rev: None };
    assert_eq!(offline_decision(&fresh, now()), OfflineDecision::EnforceAll);
    let stale = Offline { expires_at: now() - 3600, ..fresh.clone() };
    assert_eq!(offline_decision(&stale, now()), OfflineDecision::EnforceSecurityOnly);
    let mut rules = std::collections::BTreeMap::new();
    rules.insert("https-only".to_string(), "true".to_string());
    rules.insert("browsing.age-band".to_string(), "under-13".to_string());
    let kept = security_rules(&rules);
    assert_eq!(kept.len(), 1);
    assert!(kept.contains_key("https-only"));
}

#[test]
fn recovered_revocation_blocks_a_disconnected_device() {
    let offline = Offline { last_sync: now(), applied_rev: 12, expires_at: now() + 3600, revoked_rev: Some(12) };
    assert!(matches!(offline_decision(&offline, now()), OfflineDecision::Block(_)));
    let ancient = Offline { expires_at: now() - CACHE_TTL - 1, revoked_rev: None, ..offline };
    assert!(matches!(offline_decision(&ancient, now()), OfflineDecision::Block(_)));
}

#[test]
fn branding_cannot_break_aether_flow() {
    let mut branding = Branding { org_name: "Northside".into(), accent: "#c98a5a".into(), wallpaper: String::new(), logo: String::new() };
    assert!(branding_issues(&branding).is_empty());
    branding.accent = "#1b1d22".into();
    assert!(branding_issues(&branding).iter().any(|issue| issue.contains("surface")));
    branding.accent = "orange".into();
    assert!(branding_issues(&branding).iter().any(|issue| issue.contains("hex")));
}

#[test]
fn identity_provider_configuration_is_validated_but_not_claimed_tested() {
    let org = school();
    assert!(org.idp.tested_at.is_none());
    let mut idp = org.idp.clone();
    idp.issuer = "http://id.example".into();
    assert!(idp_issues(&idp).iter().any(|issue| issue.contains("https")));
    idp.issuer = "https://id.example".into();
    idp.domains.clear();
    assert!(idp_issues(&idp).iter().any(|issue| issue.contains("domain")));
    idp.domains.push("example".into());
    assert!(idp_issues(&idp).iter().any(|issue| issue.contains("not a domain name")));
}

#[test]
fn ai_capabilities_follow_the_capability_broker() {
    use aether_shell::skills::Capability;
    let empty = std::collections::BTreeMap::new();
    assert!(capability_allowed(Mode::School, &empty, Capability::NetworkAccess).is_err());
    assert!(capability_allowed(Mode::School, &empty, Capability::ReadSystemInfo).is_ok());
    assert!(capability_allowed(Mode::School, &empty, Capability::Clipboard).is_err());
    assert!(capability_allowed(Mode::Personal, &empty, Capability::NetworkAccess).is_ok());
    let granted = std::collections::BTreeMap::from([("ai.allow-files".to_string(), "true".to_string())]);
    assert!(capability_allowed(Mode::School, &granted, Capability::ReadFiles).is_ok());
    assert!(capability_allowed(Mode::School, &empty, Capability::DeleteFiles).unwrap_err().contains("ai.allow-files"));
}

#[test]
fn approval_is_required_and_audited() {
    let mut org = school();
    org.selected_device = Some(lab_id(&org));
    org.request_action(RemoteAction::Lock, None);
    assert!(org.pending.is_some());
    assert!(!org.devices.iter().find(|device| device.id == lab_id(&org)).unwrap().locked);
    org.approve();
    assert!(org.devices.iter().find(|device| device.id == lab_id(&org)).unwrap().locked);
    assert_eq!(org.audit[0].action, "Lock device");
    assert_eq!(org.audit[0].actor, "Dana Whitfield");
    let before = org.audit.len();
    org.request_action(RemoteAction::WipeDevice, None);
    org.cancel();
    assert_eq!(org.audit.len(), before, "a cancelled action is not an action");
}

#[test]
fn a_revoked_device_recovers_only_by_enrolling_again() {
    let mut org = school();
    let id = lab_id(&org);
    org.selected_device = Some(id);
    org.request_action(RemoteAction::RevokeAccess, None);
    org.approve();
    let device = org.devices.iter().find(|device| device.id == id).unwrap();
    assert_eq!(device.policy_rev, 0, "a revoked device holds no applied policy");
    assert!(device.locked);
    assert_eq!(org.audit[0].action, "Revoke access");

    org.request_enrollment(1);
    org.approve();
    let code = org.enrollment.last().unwrap().code.clone();
    let recovered = org.redeem(&code, "Lab-07 repaired", "NS-LAB-0714").unwrap();
    assert_ne!(recovered, id);
    assert_eq!(org.devices.iter().find(|device| device.id == recovered).unwrap().policy_rev, 0);
}

#[test]
fn audit_log_is_bounded() {
    let mut org = school();
    for index in 0..AUDIT_LIMIT + 10 {
        org.audit("Test", &format!("t{index}"), "succeeded", "test");
    }
    assert_eq!(org.audit.len(), AUDIT_LIMIT);
}

#[test]
fn unknown_device_facts_are_at_risk_not_compliant() {
    let org = school();
    let terminal = org.devices.iter().find(|device| device.name == "Library-Terminal-2").unwrap();
    let (state, reasons) = terminal.compliance(now());
    assert_eq!(state, Compliance::AtRisk);
    assert!(reasons.iter().any(|reason| reason.contains("not reported")));
    let lab = org.devices.iter().find(|device| device.name == "Lab-07").unwrap();
    assert_eq!(lab.compliance(now()).0, Compliance::Compliant);
}

#[test]
fn app_deployment_requires_approval_and_mode() {
    let mut org = school();
    org.request_deploy("game-client".into(), 1);
    assert!(org.pending.is_none(), "an entry under review cannot deploy");
    org.request_deploy("vpn-client".into(), 1);
    assert!(org.pending.is_none(), "an enterprise-only app cannot deploy in a school");
    org.request_deploy("scratch".into(), 1);
    assert!(org.pending.is_some());
    org.approve();
    assert_eq!(org.audit[0].action, "Application deployed");
}

#[test]
fn deployment_recommendation_reports_its_trade_off() {
    let on_prem = recommend_deployment(&DeploymentFacts { seats: 1400, sites: 3, offline_hours: 12, requires_residency: true, has_it_staff: true });
    assert_eq!(on_prem.0, Deployment::OnPremises);
    assert!(!on_prem.1.is_empty());
    let hosted = recommend_deployment(&DeploymentFacts { seats: 40, sites: 1, offline_hours: 4, requires_residency: false, has_it_staff: false });
    assert_eq!(hosted.0, Deployment::Hosted);
    let self_hosted = recommend_deployment(&DeploymentFacts { seats: 900, sites: 4, offline_hours: 8, requires_residency: true, has_it_staff: false });
    assert_eq!(self_hosted.0, Deployment::SelfHosted);
}

#[test]
fn state_round_trips_through_disk() {
    let dir = std::env::temp_dir().join(format!("aether-org-test-{}", std::process::id()));
    let path = dir.join("console.json");
    let org = school();
    let saved = SavedOrganization {
        mode: Mode::School,
        devices: org.devices.clone(),
        principals: org.principals.clone(),
        policies: org.policies.clone(),
        ..SavedOrganization::default()
    };
    save_to(&path, &saved).unwrap();
    let loaded = load_from(&path);
    assert_eq!(loaded.mode, Mode::School);
    assert_eq!(loaded.devices.len(), org.devices.len());
    assert_eq!(loaded.policies.len(), org.policies.len());
    let _ = std::fs::remove_dir_all(&dir);
}
