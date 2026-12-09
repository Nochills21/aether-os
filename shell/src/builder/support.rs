//! Demo image builder fixture and the executable self-test.
//!
//! Northside Academy's sample image program: a published stable image, a
//! version waiting for build-host verification, a beta with a real failed
//! check, three channels and two recorded deployment jobs. Every number here
//! is sample data, and every recorded result names where it came from.

use super::*;
use crate::organization::{Branding, Mode, Policy};

fn school_policies() -> Vec<Policy> {
    crate::organization::demo_organization().policies
}

fn enterprise_policies(at: u64) -> Vec<Policy> {
    let mut baseline = Policy {
        id: "enterprise-baseline".into(),
        name: "Enterprise baseline".into(),
        mode: Mode::Enterprise,
        revision: 4,
        rules: BTreeMap::from([
            ("require-disk-encryption".into(), "true".into()),
            ("require-secure-boot".into(), "true".into()),
            ("https-only".into(), "true".into()),
            ("session-lock-minutes".into(), "5".into()),
            ("block-unsigned-apps".into(), "true".into()),
            ("ai.allow-network".into(), "false".into()),
            ("ai.allow-files".into(), "false".into()),
            ("ai.allow-automation".into(), "false".into()),
        ]),
        targets: Vec::new(),
        expires_at: at + 20 * 86400,
        revoked: false,
        key_id: "northside-enterprise-2026".into(),
        signature: Some("c2lnbmF0dXJl".into()),
        signature_verified_by: Some("aether-org-server".into()),
    };
    let mut departments = baseline.clone();
    departments.id = "department-apps".into();
    departments.name = "Department application set".into();
    departments.revision = 2;
    departments.rules = BTreeMap::from([
        ("update-ring".into(), "staff".into()),
        ("browsing.tracking-protection".into(), "strict".into()),
    ]);
    let mut vpn = baseline.clone();
    vpn.id = "vpn-required".into();
    vpn.name = "VPN and certificates".into();
    vpn.revision = 3;
    vpn.rules = BTreeMap::from([
        ("vpn.required".into(), "true".into()),
        ("vpn.profile".into(), "northside-corp".into()),
        ("cert.install".into(), "northside-root-ca".into()),
        ("network.wifi-profile".into(), "northside-staff".into()),
    ]);
    baseline.revision = 9;
    vec![baseline, departments, vpn]
}

fn school_spec() -> ImageSpec {
    let mut spec = ImageSpec::for_edition(Edition::School);
    spec.branding = Branding {
        org_name: "Northside Academy".into(),
        accent: crate::branding::DEFAULT_ACCENT.into(),
        wallpaper: "/usr/share/aether/wallpapers/northside.jpg".into(),
        logo: "/usr/share/aether/branding/northside-mark.png".into(),
    };
    spec.login_title = "Northside Academy".into();
    spec.login_message = "Sign in with your school account. This computer is managed by Northside Academy.".into();
    spec.network.management_url = "https://manage.northside.example".into();
    spec.network.wifi_profile = "northside-staff".into();
    spec.network.certificate = "northside-root-ca".into();
    spec.default_apps = vec!["firefox-esr".into(), "libreoffice".into(), "scratch".into(), "exam-writer".into(), "calculator".into()];
    spec.store_catalog = vec![
        "firefox-esr".into(),
        "libreoffice".into(),
        "scratch".into(),
        "exam-writer".into(),
        "calculator".into(),
        "vpn-client".into(),
    ];
    spec.policy_ids = vec!["classroom-baseline".into(), "student-browsing".into(), "exam-restrictions".into()];
    spec.bundles = vec!["Classroom essentials".into()];
    spec.packages = vec!["aether-shell".into(), "aether-org-client".into(), "aether-recovery".into(), "aether-classroom".into()];
    spec.hardware = vec![
        HardwareProfile { name: "Standard x86-64 laptop".into(), min_ram_gb: 8, min_disk_gb: 128, uefi: true, network_boot: true },
        HardwareProfile { name: "Classroom all-in-one".into(), min_ram_gb: 4, min_disk_gb: 64, uefi: true, network_boot: true },
        HardwareProfile { name: "Legacy BIOS lab unit".into(), min_ram_gb: 4, min_disk_gb: 32, uefi: false, network_boot: false },
    ];
    spec.enrollment = EnrollmentWorkflow { workflow: "code".into(), token_ttl_minutes: 30, token_stored: false, require_device_identity: true };
    spec
}

/// The demo builder. Sample data for the console, captures and tests.
pub fn demo_builder() -> Builder {
    let at = now();
    let org = crate::organization::demo_organization();
    let apps = org.apps.clone();
    let mut policies = school_policies();
    policies.extend(enterprise_policies(at));

    let channels = vec![
        Channel {
            name: STABLE.into(),
            kind: ChannelKind::Stable,
            version: "1.3.0".into(),
            rollout: 100,
            staged: false,
            frozen: false,
            approval: Some(Approval { version: "1.3.0".into(), by: "Dana Whitfield".into(), at: at - 12 * 86400 }),
            history: vec!["1.2.0".into()],
            last_published: at - 10 * 86400,
            rollback_to: Some("1.2.0".into()),
        },
        Channel {
            name: TESTING.into(),
            kind: ChannelKind::Testing,
            version: "1.3.0".into(),
            rollout: 25,
            staged: true,
            frozen: false,
            approval: Some(Approval { version: "1.4.0".into(), by: "Marco Reyes".into(), at: at - 2 * 86400 }),
            history: Vec::new(),
            last_published: at - 2 * 86400,
            rollback_to: None,
        },
        Channel {
            name: "Northside pilot".into(),
            kind: ChannelKind::Organization,
            version: "1.4.0".into(),
            rollout: 5,
            staged: true,
            frozen: false,
            approval: Some(Approval { version: "1.4.0".into(), by: "Priya Anand".into(), at: at - 86400 }),
            history: Vec::new(),
            last_published: at - 86400,
            rollback_to: None,
        },
    ];

    let spec = school_spec();
    let build_at = |version: &str, id: &str, created: u64, host: bool, signature: bool| -> Build {
        let mut build = Build {
            id: id.into(),
            version: version.into(),
            edition: Edition::School,
            created_at: created,
            digest: spec.digest(),
            artifact: format!("aether-school-{version}.iso"),
            size_mb: spec.estimated_mb(&apps),
            signature: None,
            checks: engine_checks(&spec, &apps, &policies, &channels, at),
            channel: STABLE.into(),
            targets: vec![5],
            published_at: None,
            rolled_back: false,
            note: String::new(),
        };
        if host {
            for check in build.checks.iter_mut().filter(|check| check.category.requires_build_host()) {
                check.state = CheckState::Passed;
                check.source = CheckSource::BuildHost;
                check.detail = format!("{} passed on build.northside.example; recorded, not run by this console.", check.category.label());
            }
            build.note = "Boot and installation results recorded from build.northside.example.".into();
        }
        if signature {
            build.signature = Some(Signature {
                key_id: "school-image-2026".into(),
                value: format!("signed:{}", build.digest),
                verified_by: Some("build.northside.example".into()),
                signed_at: created + 3600,
            });
        }
        build
    };

    let mut stable = build_at("1.3.0", "SCHOOL-1.3.0-r5", at - 12 * 86400, true, true);
    stable.published_at = Some(at - 10 * 86400);

    let mut pending = build_at("1.4.0", "SCHOOL-1.4.0-r7", at - 2 * 86400, false, true);
    pending.channel = TESTING.into();
    pending.note = "Waiting for boot and installation results from the build host.".into();

    let mut beta_spec = spec.clone();
    beta_spec.security.session_lock_minutes = 0;
    let mut beta = build_at("1.5.0-beta", "SCHOOL-1.5.0-beta-r8", at - 6 * 3600, true, true);
    beta.digest = beta_spec.digest();
    beta.checks = engine_checks(&beta_spec, &apps, &policies, &channels, at);
    for check in beta.checks.iter_mut().filter(|check| check.category.requires_build_host()) {
        check.state = CheckState::Passed;
        check.source = CheckSource::BuildHost;
        check.detail = "Passed on build.northside.example; recorded, not run by this console.".into();
    }
    beta.note = "Beta: the session lock is disabled, so the release gate refuses it.".into();

    let builds = vec![stable, pending, beta];

    let jobs = vec![
        Job {
            id: 1,
            build: "SCHOOL-1.3.0-r5".into(),
            version: "1.3.0".into(),
            method: Method::Network,
            group: 5,
            group_name: "North site".into(),
            devices: 210,
            unattended: true,
            staged: false,
            stage: Stage::Complete,
            progress: 100,
            errors: Vec::new(),
            recovery: None,
            updated_at: at - 9 * 86400,
        },
        Job {
            id: 2,
            build: "SCHOOL-1.4.0-r7".into(),
            version: "1.4.0".into(),
            method: Method::Usb,
            group: 3,
            group_name: "Science department".into(),
            devices: 34,
            unattended: true,
            staged: true,
            stage: Stage::Failed,
            progress: 45,
            errors: vec!["Installer could not reach the management endpoint at 10.18.4.9 (timeout).".into()],
            recovery: None,
            updated_at: at - 5 * 3600,
        },
    ];

    let groups = vec![
        BuildGroup { id: 1, name: "Classroom 7B".into(), devices: 96 },
        BuildGroup { id: 2, name: "Classroom 8A".into(), devices: 92 },
        BuildGroup { id: 3, name: "Science department".into(), devices: 34 },
        BuildGroup { id: 4, name: "IT department".into(), devices: 12 },
        BuildGroup { id: 5, name: "North site".into(), devices: 210 },
    ];

    let audit = vec![
        AuditEntry {
            at: at - 11 * 86400,
            actor: "Dana Whitfield".into(),
            action: "Channel version approved".into(),
            target: "stable 1.3.0".into(),
            outcome: "succeeded".into(),
            detail: "1.3.0 approved; publishing is still gated by verification.".into(),
        },
        AuditEntry {
            at: at - 2 * 86400,
            actor: "Marco Reyes".into(),
            action: "Channel version approved".into(),
            target: "testing 1.4.0".into(),
            outcome: "succeeded".into(),
            detail: "1.4.0 approved for the testing ring; not yet published.".into(),
        },
        AuditEntry {
            at: at - 9 * 86400,
            actor: "Deployment service".into(),
            action: "Deployment progress recorded".into(),
            target: "job 1".into(),
            outcome: "succeeded".into(),
            detail: "Complete at 100% by the deployment service.".into(),
        },
        AuditEntry {
            at: at - 5 * 3600,
            actor: "Deployment service".into(),
            action: "Deployment progress recorded".into(),
            target: "job 2".into(),
            outcome: "succeeded".into(),
            detail: "Failed at 45%: management endpoint timeout.".into(),
        },
    ];

    let catalog = Some(CatalogRef {
        organization: org.branding.org_name.clone(),
        mode: org.mode.label().into(),
        digest: catalog_digest(&org),
        path: None,
        imported_at: at,
        apps: apps.len() as u32,
        policies: policies.len() as u32,
        applied_policies: policies.iter().filter(|policy| policy.usable(at).is_ok()).count() as u32,
        groups: groups.len() as u32,
    });
    let saved = SavedBuilder {
        edition: Edition::School,
        spec: spec.clone(),
        builds,
        channels,
        jobs,
        groups,
        apps: apps.clone(),
        policies: policies.clone(),
        build_host: Some("build.northside.example".into()),
        actor_name: "Dana Whitfield".into(),
        actor_role: Role::Owner,
        audit,
        catalog,
    };
    let mut builder = Builder::from_saved(saved, PathBuf::from("demo"), true);
    builder.demo = true;
    builder.loaded = true;
    builder.selected_build = Some("SCHOOL-1.4.0-r7".into());
    builder.selected_channel = Some(STABLE.into());
    builder.selected_job = Some(2);
    builder
}

/// Executes the engine directly. Writes only to a temporary directory.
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

    // Profiles and editions.
    let school = profile(Edition::School);
    let enterprise = profile(Edition::Enterprise);
    let custom = profile(Edition::Custom);
    check!("school profile includes exam mode policies", school.policies.iter().any(|id| id == "exam-restrictions"));
    check!("enterprise profile includes VPN policy", enterprise.policies.iter().any(|id| id == "vpn-required"));
    check!("custom profile starts minimal", custom.apps.len() < school.apps.len());
    check!("profile edition matches", school.edition == Edition::School && enterprise.edition == Edition::Enterprise);
    check!("only enterprise refuses exam mode", !Edition::Enterprise.allows_exam() && Edition::School.allows_exam());

    // Digest reproducibility.
    let spec = school_spec();
    check!("digest is stable across evaluations", spec.digest() == spec.digest());
    check!("digest is sixteen hex characters", spec.digest().len() == 16 && spec.digest().chars().all(|c| c.is_ascii_hexdigit()));
    let mut changed = spec.clone();
    changed.branding.accent = crate::branding::COOL_ACCENT.into();
    check!("a branding change changes the digest", changed.digest() != spec.digest());
    let mut reordered = spec.clone();
    reordered.default_apps.reverse();
    check!("application order is part of the identity", reordered.digest() != spec.digest());

    // Secret refusal.
    let mut secret = spec.clone();
    secret.login_message = "Ask IT for the password=Northside1".into();
    let found = embedded_secrets(&secret);
    check!("credential-like login text is refused", found.iter().any(|issue| issue.contains("login message")));
    check!("the refused value is never echoed", found.iter().all(|issue| !issue.contains("Northside1")));
    let mut key = spec.clone();
    key.default_settings.insert("bootstrap".into(), "-----BEGIN PRIVATE KEY-----".into());
    check!("an embedded private key is refused", embedded_secrets(&key).iter().any(|issue| issue.contains("credential")));
    check!("a clean specification has no secret finding", embedded_secrets(&spec).is_empty());
    let mut token = spec.clone();
    token.enrollment.token_stored = true;
    check!("an embedded enrollment token is refused", image_issues(&token, &demo_builder().apps, &demo_builder().policies, &demo_builder().channels, now()).iter().any(|issue| issue.contains("token")));

    // Validation.
    let builder = demo_builder();
    let clean = image_issues(&spec, &builder.apps, &builder.policies, &builder.channels, now());
    check!("the demo specification validates", clean.is_empty());
    let mut unknown = spec.clone();
    unknown.default_apps.push("ghost-app".into());
    check!("an unknown application is refused", image_issues(&unknown, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("ghost-app")));
    let mut enterprise_app = spec.clone();
    enterprise_app.default_apps.push("vpn-client".into());
    check!("an application from another edition is refused", image_issues(&enterprise_app, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("School Edition")));
    let mut bad_language = spec.clone();
    bad_language.language.clear();
    check!("an empty language is refused", image_issues(&bad_language, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("language")));
    let mut bad_dns = spec.clone();
    bad_dns.network.dns = "not-an-ip".into();
    check!("a malformed DNS server is refused", image_issues(&bad_dns, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("DNS")));
    let mut unsigned_policy = spec.clone();
    unsigned_policy.policy_ids.push("old-allowlist".into());
    check!("a revoked or unsigned policy blocks the image", image_issues(&unsigned_policy, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("not signed")));
    let mut no_policy = spec.clone();
    no_policy.policy_ids.clear();
    check!("an image with no policy is refused", image_issues(&no_policy, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("no organization policy")));
    let mut duplicate_shortcut = spec.clone();
    duplicate_shortcut.shortcuts.insert("Terminal".into(), "Super+L".into());
    check!("a duplicate shortcut is refused", image_issues(&duplicate_shortcut, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("share the shortcut")));
    let mut bad_hardware = spec.clone();
    bad_hardware.hardware[0].min_ram_gb = 1;
    check!("an impossible hardware profile is refused", image_issues(&bad_hardware, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("less than 2 GB")));
    let mut unknown_channel = spec.clone();
    unknown_channel.update_channel = "nightly".into();
    check!("an unknown update channel is refused", image_issues(&unknown_channel, &builder.apps, &builder.policies, &builder.channels, now()).iter().any(|issue| issue.contains("nightly")));

    // Checks and the release gate.
    let checks_list = engine_checks(&spec, &builder.apps, &builder.policies, &builder.channels, now());
    check!("every required category is checked", checks_list.len() == CheckCategory::ALL.len());
    check!("bootability needs a build host", checks_list.iter().find(|check| check.category == CheckCategory::Boot).map(|check| check.state) == Some(CheckState::NotRun));
    check!("installation needs a build host", checks_list.iter().find(|check| check.category == CheckCategory::Install).map(|check| check.state) == Some(CheckState::NotRun));
    check!("engine checks pass on a valid specification", checks_list.iter().filter(|check| check.category != CheckCategory::Boot && check.category != CheckCategory::Install).all(|check| check.state == CheckState::Passed));

    let mut build = Build {
        id: "T-1".into(),
        version: "1.0.0".into(),
        edition: Edition::School,
        created_at: now(),
        digest: spec.digest(),
        artifact: "aether-school-1.0.0.iso".into(),
        size_mb: spec.estimated_mb(&builder.apps),
        signature: None,
        checks: checks_list.clone(),
        channel: STABLE.into(),
        targets: vec![1],
        published_at: None,
        rolled_back: false,
        note: String::new(),
    };
    let gate = release_gate(&build);
    check!("an unsigned, unrun build is not deployable", !gate.deployable);
    check!("the gate names bootability", gate.blockers.iter().any(|blocker| blocker.contains("Bootability")));
    check!("the gate names the missing signature", gate.blockers.iter().any(|blocker| blocker.contains("not signed")));
    check!("a blocked build reports Blocked", build.state() == BuildState::Blocked);
    for check in build.checks.iter_mut().filter(|check| check.category.requires_build_host()) {
        check.state = CheckState::Passed;
        check.source = CheckSource::BuildHost;
    }
    check!("boot and installation alone do not make it deployable", !release_gate(&build).deployable);
    build.signature = Some(Signature { key_id: "school-image-2026".into(), value: "signed".into(), verified_by: Some("build.northside.example".into()), signed_at: now() });
    check!("a fully verified build is deployable", release_gate(&build).deployable);
    check!("a verified build reports Ready", build.state() == BuildState::Ready);
    let mut unverified_signature = build.clone();
    unverified_signature.signature.as_mut().unwrap().verified_by = None;
    check!("an unverified signature blocks deployment", !release_gate(&unverified_signature).deployable);
    let mut failed = build.clone();
    failed.checks[2].state = CheckState::Failed;
    failed.checks[2].detail = "A package is missing.".into();
    check!("one failed check blocks deployment", !release_gate(&failed).deployable);
    check!("the failed check is quoted", release_gate(&failed).blockers.iter().any(|blocker| blocker.contains("A package is missing")));
    check!("reproducibility compares the specification", build.reproducible(&spec));
    let mut other = spec.clone();
    other.branding.accent = crate::branding::COOL_ACCENT.into();
    check!("a changed specification is not reproducible", !build.reproducible(&other));

    // Permissions.
    check!("owners may sign", may(Role::Owner, BuildPermission::Sign));
    check!("administrators may not sign", !may(Role::Administrator, BuildPermission::Sign));
    check!("administrators may deploy", may(Role::Administrator, BuildPermission::Deploy));
    check!("IT support may record verification", may(Role::ItSupport, BuildPermission::Verify));
    check!("IT support may not generate builds", !may(Role::ItSupport, BuildPermission::Generate));
    check!("teachers hold no builder permission", !may(Role::Teacher, BuildPermission::EditImage));

    // Editions in the engine.
    let mut enterprise_builder = demo_builder();
    enterprise_builder.apply_profile(Edition::Enterprise);
    check!("applying a profile changes the edition", enterprise_builder.edition == Edition::Enterprise && enterprise_builder.spec.edition == Edition::Enterprise);
    check!("the enterprise profile selects its applications", enterprise_builder.spec.default_apps.contains(&"vpn-client".to_string()));
    check!("the enterprise profile selects its policies", enterprise_builder.spec.policy_ids.contains(&"vpn-required".to_string()));
    check!("the profile change is audited", enterprise_builder.audit[0].action == "Deployment profile applied");

    // Generation, host recording and signing.
    let mut builder = demo_builder();
    check!("fixture is School edition", builder.edition == Edition::School);
    check!("fixture has three builds", builder.builds.len() == 3);
    check!("fixture has three channels", builder.channels.len() == 3);
    check!("fixture has two deployment jobs", builder.jobs.len() == 2);
    check!("the published build is deployable", builder.builds.iter().find(|build| build.version == "1.3.0").map(|build| build.state()) == Some(BuildState::Published));
    check!("the pending build is blocked", builder.builds.iter().find(|build| build.version == "1.4.0").map(|build| build.state()) == Some(BuildState::Blocked));
    check!("the beta build is blocked by a real failure", builder.builds.iter().find(|build| build.version == "1.5.0-beta").map(|build| build.checks.iter().any(|check| check.state == CheckState::Failed)) == Some(true));
    check!("the next version bumps the patch", builder.next_version() == "1.5.1");

    let before = builder.builds.len();
    builder.request_generation();
    check!("generation waits for approval", builder.pending.is_some() && builder.builds.len() == before);
    builder.approve();
    check!("approval adds the build", builder.builds.len() == before + 1);
    check!("the new build is blocked before verification", builder.builds.last().map(|build| build.state()) == Some(BuildState::Blocked));
    check!("the build carries a digest", builder.builds.last().map(|build| build.digest.len()) == Some(16));
    check!("generation is audited", builder.audit[0].action == "Image build generated");
    let generated = builder.builds.last().map(|build| build.id.clone()).unwrap_or_default();

    builder.request_host_verification(generated.clone());
    check!("recording build-host results waits for approval", builder.pending.is_some());
    builder.approve();
    let generated_build = builder.builds.iter().find(|build| build.id == generated).cloned().unwrap();
    check!("recorded results pass bootability", generated_build.checks.iter().find(|check| check.category == CheckCategory::Boot).map(|check| check.state) == Some(CheckState::Passed));
    check!("recorded results are attributed to the build host", generated_build.checks.iter().filter(|check| check.source == CheckSource::BuildHost).count() == 2);
    check!("recording is audited as recorded", builder.audit[0].action == "Build-host verification recorded");
    check!("an unsigned build is still blocked", generated_build.state() == BuildState::Blocked);
    builder.request_signature(generated.clone());
    builder.approve();
    check!("signing makes it deployable", builder.builds.iter().find(|build| build.id == generated).map(|build| build.state()) == Some(BuildState::Ready));
    check!("the signature names its verifier", builder.builds.iter().find(|build| build.id == generated).and_then(|build| build.signature.clone()).and_then(|signature| signature.verified_by).is_some());
    check!("the signature is audited", builder.audit[0].action == "Artifact signature recorded");

    let mut no_host = demo_builder();
    no_host.build_host = None;
    let id = no_host.builds[2].id.clone();
    no_host.request_host_verification(id.clone());
    check!("without a build host nothing is recorded", no_host.pending.is_none() && no_host.notice.is_some());
    no_host.request_signature(id);
    check!("without a signing host nothing is signed", no_host.pending.is_none());

    let mut support_role = demo_builder();
    support_role.actor_role = Role::ItSupport;
    support_role.request_host_verification(support_role.builds[2].id.clone());
    check!("IT support may record verification", support_role.pending.is_some());
    support_role.cancel();
    support_role.request_generation();
    check!("IT support may not generate", support_role.pending.is_none() && support_role.notice.is_some());

    // Channels: approval, publish, rollout, rollback.
    let mut channels = demo_builder();
    let stable_blocked = channels.builds.iter().find(|build| build.version == "1.4.0").map(|build| build.id.clone()).unwrap_or_default();
    channels.request_publish(stable_blocked);
    check!("a blocked image cannot be published", channels.pending.is_none() && channels.notice.is_some());

    channels.request_approval(TESTING.into(), "SCHOOL-1.4.0-r7".into());
    check!("approval waits for confirmation", channels.pending.is_some());
    channels.approve();
    check!("approval is recorded against the version", channels.channels.iter().find(|channel| channel.name == TESTING).and_then(|channel| channel.approved_version()) == Some("1.4.0"));
    channels.request_publish("SCHOOL-1.4.0-r7".into());
    check!("publishing an unverified image is refused", channels.pending.is_none());

    let ready = {
        let mut entry = demo_builder();
        let id = entry.builds[1].id.clone();
        entry.request_host_verification(id.clone());
        entry.approve();
        id
    };
    let mut published = demo_builder();
    let id = ready;
    published.request_host_verification(id.clone());
    published.approve();
    published.request_approval(TESTING.into(), id.clone());
    published.approve();
    published.request_publish(id.clone());
    check!("a verified, approved image can be published", published.pending.is_some());
    published.approve();
    let testing = published.channels.iter().find(|channel| channel.name == TESTING).cloned().unwrap();
    check!("publishing moves the channel version", testing.version == "1.4.0");
    check!("a staged channel starts at ten percent", testing.staged && testing.rollout == 10);
    check!("the build is marked published", published.builds.iter().find(|build| build.id == id).map(|build| build.published_at.is_some()) == Some(true));
    check!("publishing is audited", published.audit[0].action == "Image published to channel");

    published.request_rollout(TESTING.into());
    check!("a rollout step waits for confirmation", published.pending.is_some());
    published.approve();
    check!("the rollout steps to fifty percent", published.channels.iter().find(|channel| channel.name == TESTING).map(|channel| channel.rollout) == Some(50));
    published.request_rollout(TESTING.into());
    published.approve();
    check!("the rollout reaches one hundred percent", published.channels.iter().find(|channel| channel.name == TESTING).map(|channel| channel.rollout) == Some(100));
    published.request_rollout(TESTING.into());
    check!("a finished rollout is not stepped past one hundred", published.pending.is_none());
    check!("rollout steps are audited", published.audit[0].action == "Channel rollout raised");

    published.request_rollback(TESTING.into());
    check!("rollback waits for confirmation", published.pending.is_some());
    published.approve();
    check!("rollback returns to the previous version", published.channels.iter().find(|channel| channel.name == TESTING).map(|channel| channel.version.clone()) == Some("1.3.0".to_string()));
    check!("rollback is audited", published.audit[0].action == "Channel rolled back");
    published.request_publish(id);
    check!("a rolled-back channel needs approval again", published.pending.is_none());

    let mut frozen = demo_builder();
    frozen.toggle_channel_frozen(STABLE);
    check!("a channel can be frozen", frozen.channels.iter().find(|channel| channel.name == STABLE).map(|channel| channel.frozen) == Some(true));
    frozen.request_publish("SCHOOL-1.3.0-r5".into());
    check!("a frozen channel refuses publishing", frozen.pending.is_none());

    // Deployment.
    let mut deploy = demo_builder();
    deploy.request_deploy("SCHOOL-1.4.0-r7".into(), Method::Usb, 1);
    check!("a blocked image cannot be deployed", deploy.pending.is_none() && deploy.notice.is_some());
    deploy.request_deploy("SCHOOL-1.3.0-r5".into(), Method::Pxe, 5);
    check!("PXE is offered when the hardware supports network boot", deploy.pending.is_some());
    deploy.cancel();
    let mut no_pxe = demo_builder();
    for hardware in no_pxe.spec.hardware.iter_mut() {
        hardware.network_boot = false;
    }
    no_pxe.request_deploy("SCHOOL-1.3.0-r5".into(), Method::Pxe, 5);
    check!("PXE is refused without network boot", no_pxe.pending.is_none() && no_pxe.notice.is_some());
    deploy.request_deploy("SCHOOL-1.3.0-r5".into(), Method::Network, 5);
    check!("a deployable image can be queued", deploy.pending.is_some());
    deploy.approve();
    check!("the job is queued, not simulated", deploy.jobs.last().map(|job| job.stage) == Some(Stage::Queued) && deploy.jobs.last().map(|job| job.progress) == Some(0));
    check!("the job targets the group's device count", deploy.jobs.last().map(|job| job.devices) == Some(210));
    check!("the deployment is audited", deploy.audit[0].action == "Deployment queued");
    let job = deploy.jobs.last().map(|job| job.id).unwrap();
    deploy.record_progress(job, Stage::Installing, 60, None);
    check!("progress comes only from a recorded result", deploy.jobs.iter().find(|entry| entry.id == job).map(|entry| entry.stage) == Some(Stage::Installing));
    deploy.record_progress(job, Stage::Failed, 60, Some("Networking lost after install.".into()));
    deploy.request_retry(job);
    check!("retry waits for confirmation", deploy.pending.is_some());
    deploy.approve();
    check!("retry queues the job without erasing data", deploy.jobs.iter().find(|entry| entry.id == job).map(|entry| entry.stage) == Some(Stage::Queued));
    check!("retry records the recovery path", deploy.jobs.iter().find(|entry| entry.id == job).and_then(|entry| entry.recovery.clone()).is_some());
    check!("retry is audited", deploy.audit[0].action == "Deployment retry queued");

    let mut deploy_role = demo_builder();
    deploy_role.actor_role = Role::Teacher;
    deploy_role.request_deploy("SCHOOL-1.3.0-r5".into(), Method::Usb, 1);
    check!("teachers may not deploy images", deploy_role.pending.is_none());

    // PXE capability follows the hardware profiles.
    let mut pxe = demo_builder();
    for hardware in pxe.spec.hardware.iter_mut() {
        hardware.network_boot = false;
    }
    check!("PXE is unsupported without network boot", !pxe.pxe_supported());
    check!("PXE profiles are counted", demo_builder().pxe_profiles() == 2);

    // Auditing and persistence.
    let mut audit = demo_builder();
    for index in 0..AUDIT_LIMIT + 5 {
        audit.audit("Test action", &format!("target {index}"), "succeeded", "self-test");
    }
    check!("the audit log is capped", audit.audit.len() == AUDIT_LIMIT);

    let dir = std::env::temp_dir().join(format!("aether-builder-selftest-{}", std::process::id()));
    let path = dir.join("image.json");
    let saved = SavedBuilder {
        edition: Edition::School,
        spec: spec.clone(),
        builds: demo_builder().builds,
        channels: demo_builder().channels,
        groups: demo_builder().groups,
        apps: demo_builder().apps,
        policies: demo_builder().policies,
        build_host: Some("build.northside.example".into()),
        actor_name: "Dana Whitfield".into(),
        actor_role: Role::Owner,
        ..SavedBuilder::default()
    };
    let written = save_to(&path, &saved).is_ok();
    let loaded = load_from(&path);
    check!("builder state saves and loads", written && loaded.spec.branding.org_name == "Northside Academy" && loaded.builds.len() == 3);
    let _ = std::fs::remove_dir_all(&dir);

    // Console-facing summaries.
    let demo = demo_builder();
    check!("the status line names the edition", demo.status_line().contains("School Edition"));
    check!("one fixture build is deployable", demo.deployable_builds().iter().filter(|build| build.gate().deployable).count() == 1);
    check!("the demo selects the pending build", demo.selected_build().map(|build| build.version.clone()) == Some("1.4.0".to_string()));
    check!("the demo selects the failed job", demo.selected_job().map(|job| job.stage) == Some(Stage::Failed));
    check!("group names resolve", demo.group_name(5) == "North site" && demo.group_name(99) == "ungrouped");
    check!("group device counts resolve", demo.group_devices(5) == 210 && demo.group_devices(99) == 0);

    println!("\n{checks} checks, {failures} failures");
    if failures == 0 {
        0
    } else {
        1
    }
}
