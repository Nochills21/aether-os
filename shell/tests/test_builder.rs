//! Image builder tests: reproducible artifacts, secret refusal, specification
//! validation, the verification gate, build-host recording, signature trust,
//! channels, rollouts, deployment and recovery.

use aether_shell::builder::*;
use aether_shell::organization::{self, App, AppSource, AppState, Mode, Role, SavedOrganization};

fn demo() -> Builder {
    demo_builder()
}

fn spec() -> ImageSpec {
    demo().spec
}

#[test]
fn digest_is_reproducible_and_sensitive() {
    let spec = spec();
    assert_eq!(spec.digest(), spec.digest());
    assert_eq!(spec.digest().len(), 16);
    assert!(spec.digest().chars().all(|c| c.is_ascii_hexdigit()));
    let mut changed = spec.clone();
    changed.branding.accent = "#5a9ac9".into();
    assert_ne!(changed.digest(), spec.digest());
    let mut reordered = spec.clone();
    reordered.default_apps.reverse();
    assert_ne!(reordered.digest(), spec.digest(), "application order is part of the image identity");
}

#[test]
fn credentials_are_refused_without_echoing_them() {
    let mut spec = spec();
    spec.login_message = "Ask IT for password=Northside1".into();
    let found = embedded_secrets(&spec);
    assert!(found.iter().any(|issue| issue.contains("login message")));
    assert!(found.iter().all(|issue| !issue.contains("Northside1")));
    let mut key = spec.clone();
    key.default_settings.insert("bootstrap".into(), "-----BEGIN PRIVATE KEY-----".into());
    assert!(embedded_secrets(&key).iter().any(|issue| issue.contains("credential")));
    assert!(embedded_secrets(&demo().spec).is_empty());
}

#[test]
fn an_embedded_enrollment_token_is_refused() {
    let builder = demo();
    let mut spec = builder.spec.clone();
    spec.enrollment.token_stored = true;
    let issues = image_issues(&spec, &builder.apps, &builder.policies, &builder.channels, now());
    assert!(issues.iter().any(|issue| issue.contains("token")));
    let mut expiry = spec.clone();
    expiry.enrollment.token_stored = false;
    expiry.enrollment.token_ttl_minutes = 2880;
    assert!(image_issues(&expiry, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("24 hours")));
}

#[test]
fn package_and_edition_validation_is_explicit() {
    let builder = demo();
    let mut unknown = builder.spec.clone();
    unknown.default_apps.push("ghost-app".into());
    assert!(image_issues(&unknown, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("ghost-app")));
    let mut enterprise_only = builder.spec.clone();
    enterprise_only.default_apps.push("vpn-client".into());
    assert!(image_issues(&enterprise_only, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("School Edition")));
    let mut no_policy = builder.spec.clone();
    no_policy.policy_ids.clear();
    assert!(image_issues(&no_policy, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("no organization policy")));
    let mut bad_dns = builder.spec.clone();
    bad_dns.network.dns = "not-an-ip".into();
    assert!(image_issues(&bad_dns, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("DNS")));
}

#[test]
fn an_unsigned_policy_blocks_the_image() {
    let builder = demo();
    let mut spec = builder.spec.clone();
    spec.policy_ids.push("old-allowlist".into());
    let issues = image_issues(&spec, &builder.apps, &builder.policies, &builder.channels, now());
    assert!(issues.iter().any(|issue| issue.contains("not signed")));
}

#[test]
fn engine_checks_leave_boot_and_install_to_the_build_host() {
    let builder = demo();
    let checks = engine_checks(&builder.spec, &builder.apps, &builder.policies, &builder.channels, now());
    assert_eq!(checks.len(), CheckCategory::ALL.len());
    for category in CheckCategory::ALL {
        let check = checks.iter().find(|check| check.category == category).unwrap();
        if category.requires_build_host() {
            assert_eq!(check.state, CheckState::NotRun, "{} must not be claimed", category.label());
        } else {
            assert_eq!(check.state, CheckState::Passed, "{} should pass on the demo spec", category.label());
        }
    }
}

#[test]
fn the_release_gate_blocks_unverified_unsigned_artifacts() {
    let builder = demo();
    let build = builder.builds.iter().find(|build| build.version == "1.4.0").unwrap();
    let gate = release_gate(build);
    assert!(!gate.deployable);
    assert!(gate.blockers.iter().any(|blocker| blocker.contains("Bootability")));
    assert!(gate.blockers.iter().any(|blocker| blocker.contains("Installation")));
    assert_eq!(build.state(), BuildState::Blocked);

    let published = builder.builds.iter().find(|build| build.version == "1.3.0").unwrap();
    assert!(release_gate(published).deployable);
    assert_eq!(published.state(), BuildState::Published);

    let beta = builder.builds.iter().find(|build| build.version == "1.5.0-beta").unwrap();
    assert!(!release_gate(beta).deployable, "a failed security check must block the image");
    assert!(beta.checks.iter().any(|check| check.category == CheckCategory::Security && check.state == CheckState::Failed));
}

#[test]
fn a_signature_must_be_verified_and_never_claimed_by_the_console() {
    let mut builder = demo();
    let id = "SCHOOL-1.4.0-r7".to_string();
    builder.request_host_verification(id.clone());
    builder.approve();
    let build = builder.builds.iter().find(|build| build.id == id).unwrap().clone();
    assert!(release_gate(&build).deployable);
    assert!(build.checks.iter().filter(|check| check.source == CheckSource::BuildHost).count() == 2);
    assert!(build.note.contains("recorded"));

    let mut unverified = build.clone();
    unverified.signature.as_mut().unwrap().verified_by = None;
    assert!(!release_gate(&unverified).deployable);

    let mut unsigned = build;
    unsigned.signature = None;
    assert!(!release_gate(&unsigned).deployable);
}

#[test]
fn generation_requires_approval_and_is_audited() {
    let mut builder = demo();
    let before = builder.builds.len();
    builder.request_generation();
    assert!(builder.pending.is_some());
    assert_eq!(builder.builds.len(), before);
    builder.cancel();
    assert_eq!(builder.builds.len(), before, "a cancelled generation produces nothing");
    builder.request_generation();
    builder.approve();
    assert_eq!(builder.builds.len(), before + 1);
    let build = builder.builds.last().unwrap();
    assert_eq!(build.state(), BuildState::Blocked);
    assert_eq!(build.digest, builder.spec.digest());
    assert_eq!(builder.audit[0].action, "Image build generated");
    assert!(builder.audit[0].detail.contains("checks passed"));
}

#[test]
fn build_host_results_need_a_configured_host() {
    let mut builder = demo();
    let id = "SCHOOL-1.5.0-beta-r8".to_string();
    builder.build_host = None;
    builder.request_host_verification(id.clone());
    assert!(builder.pending.is_none());
    assert!(builder.notice.is_some());
    builder.build_host = Some("build.northside.example".into());
    builder.request_host_verification(id);
    assert!(builder.pending.is_some());
}

#[test]
fn only_the_owner_may_record_a_signature() {
    let mut admin = demo();
    admin.actor_role = Role::Administrator;
    admin.request_signature("SCHOOL-1.5.0-beta-r8".into());
    assert!(admin.pending.is_none(), "administrators run the image, they do not hold the signing key");

    let mut owner = demo();
    owner.request_signature("SCHOOL-1.5.0-beta-r8".into());
    assert!(owner.pending.is_some());
    owner.approve();
    assert_eq!(owner.audit[0].action, "Artifact signature recorded");
}

#[test]
fn publisher_requires_a_deployable_build_and_channel_approval() {
    let mut builder = demo();
    builder.request_publish("SCHOOL-1.4.0-r7".into());
    assert!(builder.pending.is_none(), "a blocked build cannot be published");

    builder.request_host_verification("SCHOOL-1.4.0-r7".into());
    builder.approve();
    builder.request_publish("SCHOOL-1.4.0-r7".into());
    assert!(builder.pending.is_some(), "the testing channel already approved 1.4.0");
    builder.approve();
    let testing = builder.channels.iter().find(|channel| channel.name == "testing").unwrap();
    assert_eq!(testing.version, "1.4.0");
    assert_eq!(testing.rollout, 10);
    assert!(builder.builds.iter().find(|build| build.id == "SCHOOL-1.4.0-r7").unwrap().published_at.is_some());
}

#[test]
fn staged_rollout_steps_once_and_stops_at_one_hundred() {
    assert_eq!(next_rollout(0), 10);
    assert_eq!(next_rollout(10), 50);
    assert_eq!(next_rollout(50), 100);
    assert_eq!(next_rollout(100), 100);

    let mut builder = demo();
    builder.request_host_verification("SCHOOL-1.4.0-r7".into());
    builder.approve();
    builder.request_publish("SCHOOL-1.4.0-r7".into());
    builder.approve();
    builder.request_rollout("testing".into());
    builder.approve();
    assert_eq!(builder.channels.iter().find(|channel| channel.name == "testing").unwrap().rollout, 50);
    builder.request_rollout("testing".into());
    builder.approve();
    assert_eq!(builder.channels.iter().find(|channel| channel.name == "testing").unwrap().rollout, 100);
    builder.request_rollout("testing".into());
    assert!(builder.pending.is_none(), "a finished rollout is not advanced");
}

#[test]
fn rollback_restores_the_previous_version_and_clears_approval() {
    let mut builder = demo();
    assert_eq!(builder.selected_channel().map(|channel| channel.name.clone()), Some("stable".into()));
    builder.request_rollback("stable".into());
    assert!(builder.pending.is_some());
    builder.approve();
    let stable = builder.channels.iter().find(|channel| channel.name == "stable").unwrap();
    assert_eq!(stable.version, "1.2.0");
    assert!(stable.approval.is_none());
    assert_eq!(builder.audit[0].action, "Channel rolled back");
    builder.request_publish("SCHOOL-1.3.0-r5".into());
    assert!(builder.pending.is_none(), "after a rollback the version must be approved again");
}

#[test]
fn a_frozen_channel_refuses_publication() {
    let mut builder = demo();
    builder.toggle_channel_frozen("stable");
    assert!(builder.channels.iter().find(|channel| channel.name == "stable").unwrap().frozen);
    builder.request_publish("SCHOOL-1.3.0-r5".into());
    assert!(builder.pending.is_none());
    assert!(builder.notice.is_some());
}

#[test]
fn deployment_queues_and_is_never_simulated() {
    let mut builder = demo();
    builder.request_deploy("SCHOOL-1.4.0-r7".into(), Method::Usb, 1);
    assert!(builder.pending.is_none(), "a blocked image cannot be deployed");

    builder.request_deploy("SCHOOL-1.3.0-r5".into(), Method::Network, 5);
    assert!(builder.pending.is_some());
    builder.approve();
    let job = builder.jobs.last().unwrap();
    assert_eq!(job.stage, Stage::Queued);
    assert_eq!(job.progress, 0);
    assert_eq!(job.devices, 210);
    assert_eq!(builder.audit[0].action, "Deployment queued");

    let id = job.id;
    builder.record_progress(id, Stage::Installing, 60, None);
    assert_eq!(builder.jobs.iter().find(|job| job.id == id).unwrap().stage, Stage::Installing);
    assert_eq!(builder.jobs.iter().find(|job| job.id == id).unwrap().progress, 60);
}

#[test]
fn pxe_needs_a_hardware_profile_with_network_boot() {
    let mut builder = demo();
    assert!(builder.pxe_supported());
    builder.request_deploy("SCHOOL-1.3.0-r5".into(), Method::Pxe, 5);
    assert!(builder.pending.is_some());
    builder.cancel();

    for hardware in builder.spec.hardware.iter_mut() {
        hardware.network_boot = false;
    }
    builder.request_deploy("SCHOOL-1.3.0-r5".into(), Method::Pxe, 5);
    assert!(builder.pending.is_none());
    assert!(builder.notice.is_some());
}

#[test]
fn retry_only_accepts_a_failed_job_and_keeps_device_data() {
    let mut builder = demo();
    builder.request_retry(1);
    assert!(builder.pending.is_none(), "a complete job is not retried");
    builder.request_retry(2);
    assert!(builder.pending.is_some());
    builder.approve();
    let job = builder.jobs.iter().find(|job| job.id == 2).unwrap();
    assert_eq!(job.stage, Stage::Queued);
    assert!(job.recovery.as_deref().unwrap_or("").contains("device data"));
    assert_eq!(builder.audit[0].action, "Deployment retry queued");
}

#[test]
fn profiles_supply_edition_defaults() {
    let mut builder = demo();
    builder.apply_profile(Edition::Enterprise);
    assert_eq!(builder.edition, Edition::Enterprise);
    assert_eq!(builder.spec.edition, Edition::Enterprise);
    assert!(builder.spec.default_apps.contains(&"vpn-client".to_string()));
    assert!(builder.spec.policy_ids.contains(&"vpn-required".to_string()));
    assert_eq!(builder.audit[0].action, "Deployment profile applied");

    let mut unprivileged = demo();
    unprivileged.actor_role = Role::ItSupport;
    unprivileged.apply_profile(Edition::Enterprise);
    assert_eq!(unprivileged.edition, Edition::School, "IT support may not change the image");
}

#[test]
fn builder_permissions_are_least_privilege() {
    assert!(may(Role::Owner, BuildPermission::Sign));
    assert!(!may(Role::Administrator, BuildPermission::Sign));
    assert!(may(Role::Administrator, BuildPermission::Deploy));
    assert!(may(Role::ItSupport, BuildPermission::Verify));
    assert!(!may(Role::ItSupport, BuildPermission::Generate));
    assert!(!may(Role::Teacher, BuildPermission::EditImage));
    assert!(!may(Role::Student, BuildPermission::Deploy));
}

#[test]
fn version_bumps_ignore_prerelease_suffixes() {
    let builder = demo();
    assert_eq!(builder.next_version(), "1.5.1");
}

#[test]
fn audit_log_is_bounded() {
    let mut builder = demo();
    for index in 0..AUDIT_LIMIT + 10 {
        builder.audit("Test", &format!("target {index}"), "succeeded", "test");
    }
    assert_eq!(builder.audit.len(), AUDIT_LIMIT);
}

#[test]
fn state_round_trips_through_disk() {
    let dir = std::env::temp_dir().join(format!("aether-builder-test-{}", std::process::id()));
    let path = dir.join("image.json");
    let builder = demo();
    let saved = SavedBuilder {
        edition: Edition::School,
        spec: builder.spec.clone(),
        builds: builder.builds.clone(),
        channels: builder.channels.clone(),
        groups: builder.groups.clone(),
        apps: builder.apps.clone(),
        policies: builder.policies.clone(),
        build_host: builder.build_host.clone(),
        actor_name: "Dana Whitfield".into(),
        actor_role: Role::Owner,
        ..SavedBuilder::default()
    };
    save_to(&path, &saved).unwrap();
    let loaded = load_from(&path);
    assert_eq!(loaded.spec.digest(), builder.spec.digest());
    assert_eq!(loaded.builds.len(), builder.builds.len());
    assert_eq!(loaded.channels.len(), builder.channels.len());
    assert_eq!(loaded.build_host.as_deref(), Some("build.northside.example"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn builder_imports_the_organization_catalog() {
    let mut builder = demo();
    let mut org = aether_shell::organization::demo_organization();
    org.branding.org_name = "Riverside Institute".into();
    let expected_apps = org.apps.len();
    let expected_groups = org.groups.len();
    let expected_verified = org.policies.iter().filter(|policy| policy.usable(now()).is_ok()).count();

    let summary = builder.import_organization(&org).expect("an owner may import the console catalog");
    assert!(summary.contains("Riverside Institute"));
    assert_eq!(builder.apps.len(), expected_apps);
    assert_eq!(builder.groups.len(), expected_groups);
    assert_eq!(builder.spec.branding.org_name, "Riverside Institute");
    assert_eq!(builder.spec.policy_ids.len(), expected_verified);
    assert!(builder.spec.policy_ids.iter().all(|id| {
        builder.policies.iter().any(|policy| &policy.id == id && policy.usable(now()).is_ok())
    }));
    assert!(builder
        .spec
        .default_apps
        .iter()
        .all(|id| builder.apps.iter().any(|app| &app.id == id && app.state == aether_shell::organization::AppState::Approved)));
    assert!(builder.audit.iter().any(|entry| entry.action == "Imported organization catalog"));

    let mut support = demo();
    support.actor_role = Role::ItSupport;
    assert!(support.import_organization(&org).is_err(), "IT support may not edit an image");
}

#[test]
fn builder_reads_the_console_catalog_and_refreshes_before_building() {
    fn app(id: &str, name: &str) -> App {
        App {
            id: id.into(),
            name: name.into(),
            version: "1.0".into(),
            category: "Utilities".into(),
            source: AppSource::Internal,
            state: AppState::Approved,
            size_mb: 12,
            modes: vec![Mode::School],
            required: false,
        }
    }

    let dir = std::env::temp_dir().join(format!("aether-builder-catalog-{}", std::process::id()));
    let path = dir.join("console.json");
    let mut console = SavedOrganization::default();
    console.mode = Mode::School;
    console.branding.org_name = "Riverside Institute".into();
    console.branding.accent = "#5a9ac9".into();
    console.apps = vec![app("alpha", "Alpha"), app("beta", "Beta")];
    organization::save_to(&path, &console).unwrap();

    let mut builder = demo();
    let summary = builder.link_catalog(path.clone()).expect("the owner may link the console catalog");
    assert!(summary.contains("2 applications"));
    assert_eq!(builder.apps.len(), 2);
    assert_eq!(builder.spec.branding.org_name, "Riverside Institute");
    let digest = builder.catalog.as_ref().expect("the catalog is linked").digest.clone();
    assert_eq!(digest.len(), 16);

    // A console edit is picked up before the build, so the image cannot carry a
    // catalog the organization has already replaced.
    console.apps.push(app("gamma", "Gamma"));
    organization::save_to(&path, &console).unwrap();
    builder.request_generation();
    assert!(builder.pending.is_some(), "generation uses the refreshed console");
    assert_eq!(builder.apps.len(), 3);
    assert_ne!(builder.catalog.as_ref().unwrap().digest, digest);

    // An unreadable console fails closed: no build is produced and the last
    // catalog is kept for inspection.
    std::fs::write(&path, "{ not json").unwrap();
    builder.pending = None;
    let builds = builder.builds.len();
    builder.request_generation();
    assert!(builder.pending.is_none());
    assert_eq!(builder.builds.len(), builds);
    assert!(builder.catalog_stale);
    assert!(builder.notice.as_deref().unwrap_or_default().contains("not valid JSON"));
    assert_eq!(builder.apps.len(), 3);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_demo_save_never_overwrites_console_state() {
    let mut builder = demo_builder();
    builder.demo = true;
    builder.toggle_app("scratch");
    assert!(!builder.spec.default_apps.contains(&"scratch".to_string()));
    assert!(builder.last_change.contains("Application removed"));
}
