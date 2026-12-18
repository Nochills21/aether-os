//! Scripted backends and the `--test-store` harness.
//!
//! This lives in a child module so it can reach the engine's private state
//! without widening the public API. Nothing here is used by the running store;
//! the captures and the test harness opt in explicitly.

use super::*;

/// A scripted Flatpak that fills the Store for screenshots. It answers exactly
/// like the real client and is only installed by the capture path.
pub fn demo_store() -> Store {
    let runner = ScriptRunner::new();
    runner.add("flatpak --version", 0, "Flatpak 1.15.6\n");
    runner.add(
        "flatpak list --app",
        0,
        "org.libreoffice.LibreOffice\tLibreOffice\t24.2.5\tstable\tflathub\t380.2 MB\n\
         org.mozilla.firefox\tFirefox\t128.0\tstable\tflathub\t95.0 MB\n\
         org.gnome.Calculator\tCalculator\t46.0\tstable\tflathub\t2.1 MB\n",
    );
    runner.add(
        "flatpak remote-ls --updates",
        0,
        "org.mozilla.firefox\tFirefox\t129.0\tstable\tflathub\t96.4 MB\n",
    );
    runner.add("flatpak remotes", 0, "flathub\thttps://dl.flathub.org/repo/\tsystem\n");
    runner.add(
        "flatpak info --show-permissions",
        0,
        "[Context]\nshared=network;ipc;\nsockets=wayland;!fallback-x11;\nfilesystems=home;\n\n[Session Bus Policy]\norg.freedesktop.Notifications=talk\n",
    );
    runner.add(
        "flatpak info org.libreoffice",
        0,
        "ID: org.libreoffice.LibreOffice\nVersion: 24.2.5\nOrigin: flathub\nRuntime: org.freedesktop.Platform/x86_64/24.08\nSdk: org.freedesktop.Sdk/x86_64/24.08\nInstalled size: 380.2 MB\nSubject: The LibreOffice productivity suite\n",
    );
    runner.add(
        "flatpak remote-info",
        0,
        "Download size: 320.4 MB\nInstalled size: 380.2 MB\nRuntime: org.freedesktop.Platform/x86_64/24.08\nSdk: org.freedesktop.Sdk/x86_64/24.08\nSubject: The LibreOffice productivity suite\n",
    );
    runner.add(
        "flatpak search",
        0,
        "org.gimp.GIMP\tGIMP\tImage editing and composition\t2.10.38\tstable\tflathub\n\
         org.blender.Blender\tBlender\t3D modelling and rendering\t4.2.1\tstable\tflathub\n",
    );
    runner.add_stream(
        "flatpak install -y --noninteractive flathub org.blender.Blender",
        0,
        &[
            "Looking for matches...",
            "Downloading 4.1 MB / 210.0 MB (2%)",
            "Downloading 88.0 MB / 210.0 MB (42%)",
            "Installing 1/2 org.freedesktop.Platform",
        ],
        350,
    );
    let mut store = Store::new(Arc::new(runner));
    store.history.clear();
    store.history_path = std::env::temp_dir().join("aether-store-demo-history.tsv");
    store
}

fn pump(store: &mut Store, millis: u64) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(millis) {
        store.poll();
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn pump_until(store: &mut Store, cond: impl Fn(&Store) -> bool, millis: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(millis) {
        store.poll();
        if cond(store) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    cond(store)
}

struct Checker {
    passed: usize,
    failed: usize,
}

impl Checker {
    fn check(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        if ok {
            self.passed += 1;
            println!("PASS  store :: {name}");
        } else {
            self.failed += 1;
            println!("FAIL  store :: {name} ({})", detail.into());
        }
    }
}

/// `--test-store`: exercises the real state machine against a scripted package
/// manager. Returns a process exit code.
pub fn self_test() -> i32 {
    let history = std::env::temp_dir().join(format!("aether-store-test-{}.tsv", std::process::id()));
    let _ = std::fs::remove_file(&history);
    std::env::set_var("AETHER_STORE_HISTORY", &history);
    let mut checks = Checker { passed: 0, failed: 0 };

    // 1. Unknown backend: the Store still opens, but never mutates packages.
    {
        let mut bare = Store::new(Arc::new(ScriptRunner::new()));
        checks.check("no backend detected", bare.backend == Backend::None, bare.backend.label());
        checks.check("no backend reported", !bare.available(), "reported available");
        checks.check("catalog still has editorial entries", bare.catalog.len() >= 8, format!("{}", bare.catalog.len()));
        checks.check("install refused without backend", !bare.install("org.gimp.GIMP"), "install accepted");
        bare.close_detail();
    }

    // 2. Populated Flatpak.
    let runner = ScriptRunner::new();
    runner.add("flatpak --version", 0, "Flatpak 1.15.6\n");
    runner.add(
        "flatpak list --app",
        0,
        "org.libreoffice.LibreOffice\tLibreOffice\t24.2.5\tstable\tflathub\t380.2 MB\n\
         org.mozilla.firefox\tFirefox\t128.0\tstable\tflathub\t95.0 MB\n",
    );
    runner.add(
        "flatpak remote-ls --updates",
        0,
        "org.mozilla.firefox\tFirefox\t129.0\tstable\tflathub\t96.4 MB\n",
    );
    runner.add("flatpak remotes", 0, "flathub\thttps://dl.flathub.org/repo/\tsystem\n");
    runner.add(
        "flatpak info --show-permissions",
        0,
        "[Context]\nshared=network;\nsockets=wayland;!fallback-x11;\nfilesystems=home;host-os;\n\n[Session Bus Policy]\norg.freedesktop.Notifications=talk\n",
    );
    runner.add(
        "flatpak info org.libreoffice",
        0,
        "Version: 24.2.5\nOrigin: flathub\nRuntime: org.freedesktop.Platform/x86_64/24.08\nSdk: org.freedesktop.Sdk/x86_64/24.08\nInstalled size: 380.2 MB\nSubject: The LibreOffice productivity suite\n",
    );
    runner.add(
        "flatpak remote-info",
        0,
        "Download size: 320.4 MB\nRuntime: org.freedesktop.Platform/x86_64/24.08\nSdk: org.freedesktop.Sdk/x86_64/24.08\n",
    );
    runner.add_stream(
        "flatpak install -y --noninteractive flathub org.gnome.Builder",
        0,
        &["Downloading 1.0 MB / 40.0 MB (2%)", "Downloading 20.0 MB / 40.0 MB (50%)", "Installing 1/2"],
        30,
    );
    runner.add("flatpak install -y --noninteractive flathub org.kde.krita", 1, "");
    runner.add_stream(
        "flatpak install -y --noninteractive flathub org.blender.Blender",
        0,
        &["Downloading 2.0 MB / 210.0 MB (1%)", "Downloading 84.0 MB / 210.0 MB (40%)"],
        300,
    );
    runner.add("flatpak update -y org.mozilla.firefox", 0, "");
    runner.add("flatpak uninstall -y org.libreoffice.LibreOffice", 0, "");
    let _ = std::fs::remove_file(&history);
    let mut store = Store::new(Arc::new(runner));

    checks.check("flatpak backend detected", store.backend == Backend::Flatpak, store.backend.label());
    checks.check("backend version recorded", store.backend_note.contains("1.15"), store.backend_note.clone());
    pump_until(&mut store, |s| s.loaded, 2_000);
    checks.check("installed list parsed", store.installed.len() == 2, format!("{}", store.installed.len()));
    checks.check("update list parsed", store.updates.len() == 1, format!("{}", store.updates.len()));
    let office = store.package("org.libreoffice.LibreOffice").cloned();
    checks.check("installed flag merged into catalog", office.as_ref().is_some_and(|p| p.installed), "not installed");
    checks.check(
        "installed version shown",
        office.as_ref().is_some_and(|p| p.installed_version.as_deref() == Some("24.2.5")),
        format!("{:?}", office.map(|p| p.installed_version)),
    );
    checks.check("update badge for Firefox", store.has_update("org.mozilla.firefox"), "no badge");
    checks.check("remote listed", store.remotes.iter().any(|r| r.name == "flathub"), "flathub missing");
    checks.check("featured catalog intact", store.catalog.len() >= 14, format!("{}", store.catalog.len()));

    // 3. Permissions and detail from the backend.
    let mut detail = Detail::default();
    parse_permissions(
        "[Context]\nshared=network;\nsockets=wayland;!fallback-x11;\nfilesystems=home;host-os;\n\n[Session Bus Policy]\nx=talk\n",
        &mut detail,
    );
    checks.check("network permission parsed", detail.network, "network false");
    checks.check(
        "filesystem permission parsed",
        detail.filesystem.iter().any(|f| f.contains("Home")),
        format!("{:?}", detail.filesystem),
    );
    checks.check("broad access warns", !detail.notes.is_empty(), "no warning");
    checks.check("camera detected only when granted", !detail.camera, "camera true");
    checks.check("percent parsed", percent_from_line("Downloading 42%") == Some(0.42), "bad percent");
    checks.check("percent absent", percent_from_line("Installing 1/2").is_none(), "false percent");
    checks.check("size parsed", parse_size("380.2 MB") == Some(398_668_595), format!("{:?}", parse_size("380.2 MB")));

    store.open("org.libreoffice.LibreOffice");
    pump_until(&mut store, |s| s.detail.as_ref().is_some_and(|d| d.version == "24.2.5"), 2_000);
    let loaded_detail = store.detail.clone().unwrap_or_default();
    checks.check("detail version from backend", loaded_detail.version == "24.2.5", loaded_detail.version.clone());
    checks.check("detail runtime parsed", loaded_detail.runtime.is_some(), "no runtime");
    checks.check("detail dependency listed", !loaded_detail.dependencies.is_empty(), "empty");
    checks.check("detail download size", loaded_detail.download_size.is_some(), "none");
    checks.check("detail permissions populated", !loaded_detail.permissions.is_empty(), "empty");
    checks.check("detail sandbox status", loaded_detail.sandbox.contains("Sandboxed"), loaded_detail.sandbox.clone());

    // 4. Successful install, progress and history.
    let before_ops = store.operations();
    checks.check("install accepted", store.install("org.gnome.Builder"), "refused");
    let progressed = pump_until(&mut store, |s| s.job.as_ref().is_some_and(|j| j.progress > 0.0), 2_000);
    checks.check("download progress reported", progressed, "no progress");
    let done = pump_until(&mut store, |s| s.job.as_ref().is_some_and(|j| j.finished()), 3_000);
    checks.check("install finished", done, "still running");
    checks.check(
        "install succeeded",
        store.job.as_ref().is_some_and(|j| j.status == JobStatus::Done),
        format!("{:?}", store.job.as_ref().map(|j| j.status.clone())),
    );
    checks.check("history recorded install", store.history.first().is_some_and(|h| h.ok && h.action == "install"), "missing");
    checks.check("operation counter advanced", store.operations() > before_ops, "unchanged");
    pump(&mut store, 150);

    // 5. Failed install: the Store reports it and never marks the app installed.
    checks.check("failed install accepted", store.install("org.kde.krita"), "refused");
    let failed_done = pump_until(&mut store, |s| s.job.as_ref().is_some_and(|j| j.finished()), 2_000);
    checks.check("failure observed", failed_done, "no finish");
    checks.check(
        "failure reported",
        store.job.as_ref().is_some_and(|j| matches!(j.status, JobStatus::Failed(_))),
        format!("{:?}", store.job.as_ref().map(|j| j.status.clone())),
    );
    checks.check("failure in history", store.history.first().is_some_and(|h| !h.ok), "no entry");
    checks.check("failed app not installed", store.package("org.kde.krita").is_some_and(|p| !p.installed), "marked installed");
    store.clear_job();

    // 6. Interrupted download: cancel stops the worker and records no success.
    checks.check("cancel install accepted", store.install("org.blender.Blender"), "refused");
    pump(&mut store, 80);
    store.cancel_job();
    let stopped = pump_until(&mut store, |s| s.job.as_ref().is_some_and(|j| j.finished()), 3_000);
    checks.check("cancelled job stops", stopped, "still running");
    checks.check(
        "cancelled state",
        store.job.as_ref().is_some_and(|j| matches!(j.status, JobStatus::Cancelled | JobStatus::Failed(_))),
        format!("{:?}", store.job.as_ref().map(|j| j.status.clone())),
    );
    checks.check("cancelled not recorded as success", store.history.first().is_some_and(|h| !h.ok), "success recorded");
    store.clear_job();

    // 7. Update and remove paths.
    checks.check("update accepted", store.update("org.mozilla.firefox"), "refused");
    pump_until(&mut store, |s| s.job.as_ref().is_some_and(|j| j.finished()), 2_000);
    checks.check(
        "update succeeded",
        store.job.as_ref().is_some_and(|j| j.status == JobStatus::Done),
        format!("{:?}", store.job.as_ref().map(|j| j.status.clone())),
    );
    store.clear_job();
    checks.check("remove accepted", store.remove("org.libreoffice.LibreOffice"), "refused");
    pump_until(&mut store, |s| s.job.as_ref().is_some_and(|j| j.finished()), 2_000);
    checks.check(
        "remove succeeded",
        store.job.as_ref().is_some_and(|j| j.status == JobStatus::Done),
        format!("{:?}", store.job.as_ref().map(|j| j.status.clone())),
    );

    // 8. Offline: the backend answers for --version but every query fails.
    {
        let runner = ScriptRunner::new();
        runner.add("flatpak --version", 0, "Flatpak 1.15.6\n");
        let mut offline = Store::new(Arc::new(runner));
        pump(&mut offline, 250);
        checks.check("offline backend still detected", offline.backend == Backend::Flatpak, "backend lost");
        checks.check("offline has no installed packages", offline.installed.is_empty(), "phantom packages");
        checks.check("offline catalog remains usable", offline.filtered().len() >= 8, "catalog empty");
    }

    // 9. Suggestion for Aether AI, without installing anything.
    let suggestion = store.suggest("edit images and photos");
    checks.check("assistant finds a catalog match", suggestion.is_some(), "no suggestion");
    checks.check(
        "suggestion installs nothing",
        store.package(&suggestion.clone().map(|s| s.0).unwrap_or_default()).is_some_and(|p| !p.installed),
        "installed by suggestion",
    );

    // 10. APT parsers: policy, show and search output from recorded formats.
    {
        let policy = parse_apt_policy(
            "hello:\n  Installed: 2.10-5\n  Candidate: 2.10-6\n  Version table:\n     2.10-6 500\n        500 https://deb.debian.org/debian trixie/main amd64 Packages\n        100 /var/lib/dpkg/status\n",
        );
        checks.check("apt policy installed parsed", policy.installed.as_deref() == Some("2.10-5"), format!("{:?}", policy.installed));
        checks.check("apt policy candidate parsed", policy.candidate.as_deref() == Some("2.10-6"), format!("{:?}", policy.candidate));
        checks.check(
            "apt policy repository parsed",
            policy.repository.as_deref().is_some_and(|r| r.contains("deb.debian.org") && r.contains("trixie")),
            format!("{:?}", policy.repository),
        );
        checks.check(
            "apt policy repository url parsed",
            policy.repository_url.as_deref() == Some("https://deb.debian.org/debian"),
            format!("{:?}", policy.repository_url),
        );
        checks.check("apt policy priority parsed", policy.priority.as_deref() == Some("500"), format!("{:?}", policy.priority));

        let show = parse_apt_show(
            "Package: hello\nVersion: 2.10-6\nInstalled-Size: 281\nMaintainer: Santiago Vila <sanvila@debian.org>\nDepends: libc6 (>= 2.34)\nDescription: example package based on GNU hello\n The GNU hello program produces a familiar, friendly greeting.\n .\n It is easy to use.\nHomepage: https://www.gnu.org/software/hello/\n",
        );
        checks.check("apt show maintainer parsed", show.maintainer.as_deref().is_some_and(|m| m.contains("Santiago Vila")), format!("{:?}", show.maintainer));
        checks.check("apt show installed size parsed", show.installed_size_kb == Some(281), format!("{:?}", show.installed_size_kb));
        checks.check("apt show summary parsed", show.summary == "example package based on GNU hello", show.summary.clone());
        checks.check("apt show description parsed", show.description.contains("familiar, friendly greeting"), show.description.clone());
        checks.check("apt show depends parsed", show.depends.iter().any(|d| d.starts_with("libc6")), format!("{:?}", show.depends));

        let rows = parse_apt_search("hello - example package based on GNU hello\ncowsay - configurable talking cow\n");
        checks.check("apt search rows parsed", rows.len() == 2, format!("{}", rows.len()));
        checks.check("apt search summary parsed", rows[0].summary == "example package based on GNU hello", rows[0].summary.clone());
        checks.check("apt search keeps real origin", rows[0].origin == "apt", rows[0].origin.clone());

        let lock = vec!["E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 123 (apt-get)".to_string()];
        checks.check("lock failure explained", classify_failure(100, &lock).contains("busy"), classify_failure(100, &lock));
        let offline_line = vec!["Temporary failure resolving 'deb.debian.org'".to_string()];
        checks.check("offline failure explained", classify_failure(100, &offline_line).contains("No network connection"), classify_failure(100, &offline_line));
        let auth_line = vec!["Error executing command as another user: Request dismissed".to_string()];
        checks.check("pkexec refusal explained", classify_failure(126, &auth_line).contains("Authentication"), classify_failure(126, &auth_line));
        let missing = vec!["E: Unable to locate package ghost".to_string()];
        checks.check("missing package explained", classify_failure(100, &missing).contains("not found"), classify_failure(100, &missing));
        let broken = vec!["dpkg was interrupted, you must manually run 'dpkg --configure -a'".to_string()];
        checks.check("interrupted dpkg explained", classify_failure(100, &broken).contains("interrupted"), classify_failure(100, &broken));
        checks.check("apt need bytes parsed", apt_need_bytes("Need to get 1,234 kB of archives.") == Some(1234 * 1024), format!("{:?}", apt_need_bytes("Need to get 1,234 kB of archives.")));
        checks.check(
            "apt get bytes parsed",
            apt_get_bytes("Get:1 https://deb.debian.org/debian trixie/main amd64 hello amd64 2.10-6 [56.8 kB]").is_some(),
            "none",
        );
        checks.check("wrong id rejected", !valid_package_id("--help") && !valid_package_id("foo;rm") && valid_package_id("libc6") && valid_package_id("g++"), "validator wrong");
        checks.check("wrong search rejected", !valid_search_query("-o x") && !valid_search_query("a -b") && valid_search_query("web browser"), "validator wrong");
    }

    // 11. APT backend: detection, search, detail and privileged mutations.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("apt-get --version", 0, "apt 3.0.3 (amd64)\n");
        runner.add(
            "dpkg-query -W",
            0,
            "hello\t2.10-5\t281\nbash\t5.2-1\t2000\n",
        );
        runner.add(
            "apt list --upgradable",
            0,
            "Listing...\nhello/trixie 2.10-6 amd64 [upgradable from: 2.10-5]\n",
        );
        runner.add("pkexec --version", 0, "pkexec version 127\n");
        runner.add(
            "apt-cache policy hello",
            0,
            "hello:\n  Installed: 2.10-5\n  Candidate: 2.10-6\n  Version table:\n     2.10-6 500\n        500 https://deb.debian.org/debian trixie/main amd64 Packages\n        100 /var/lib/dpkg/status\n",
        );
        runner.add(
            "apt-cache show hello",
            0,
            "Package: hello\nVersion: 2.10-6\nInstalled-Size: 281\nMaintainer: Santiago Vila <sanvila@debian.org>\nDepends: libc6 (>= 2.34)\nDescription: example package based on GNU hello\n The GNU hello program produces a familiar, friendly greeting.\n",
        );
        runner.add("apt-cache depends hello", 0, "hello\n  Depends: libc6\n");
        runner.add(
            "apt-cache search --names-only web",
            0,
            "cowsay - configurable talking cow\nwebserver - tiny web server\n",
        );
        runner.add(
            "apt-cache search --names-only locked",
            0,
            "locked - package behind a busy lock\n",
        );
        runner.add(
            "apt-cache search --names-only offline",
            0,
            "offlinepkg - package that needs the network\n",
        );
        runner.add(
            "apt-cache search --names-only auth",
            0,
            "authpkg - package that needs authentication\n",
        );
        runner.add(
            "apt-cache search --names-only ghost",
            0,
            "ghostpkg - package that is not in the archive\n",
        );
        runner.add_stream(
            "apt-get -y install cowsay",
            0,
            &[
                "Reading package lists...",
                "Need to get 100 kB of archives.",
                "Get:1 https://deb.debian.org/debian trixie/main amd64 cowsay all 3.7+dfsg-6 [50.0 kB]",
                "Get:2 https://deb.debian.org/debian trixie/main amd64 cowsay-data all 3.7+dfsg-6 [50.0 kB]",
                "Unpacking cowsay (3.7+dfsg-6) ...",
                "Setting up cowsay (3.7+dfsg-6) ...",
            ],
            20,
        );
        runner.add("apt-get -y remove hello", 0, "");
        runner.add_stream(
            "apt-get -y install locked",
            100,
            &[
                "E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 123 (apt-get)",
                "E: Unable to acquire the dpkg frontend lock (/var/lib/dpkg/lock-frontend), is another process using it?",
            ],
            0,
        );
        runner.add_stream(
            "apt-get -y install offlinepkg",
            100,
            &[
                "Err:1 https://deb.debian.org/debian trixie/main amd64 offlinepkg",
                "  Temporary failure resolving 'deb.debian.org'",
                "E: Failed to fetch https://deb.debian.org/debian/pool/main/o/offlinepkg",
            ],
            0,
        );
        runner.add_stream(
            "apt-get -y install authpkg",
            126,
            &["Error executing command as another user: Request dismissed"],
            0,
        );
        runner.add_stream(
            "apt-get -y install ghostpkg",
            100,
            &["E: Unable to locate package ghostpkg"],
            0,
        );
        let _ = std::fs::remove_file(&history);
        let mut apt = Store::new(runner.clone());
        checks.check("apt backend detected", apt.backend == Backend::Apt, apt.backend.label());
        pump_until(&mut apt, |s| s.loaded && !s.loading && s.rx.is_none(), 5_000);
        checks.check("apt installed list parsed", apt.installed.len() == 2, format!("{}", apt.installed.len()));
        checks.check("apt update list parsed", apt.updates.len() == 1 && apt.updates[0].version == "2.10-6", format!("{}", apt.updates.len()));
        checks.check("apt update badge", apt.has_update("hello"), "no badge");

        // Search through apt-cache and merge into the catalog.
        checks.check("apt search accepted", apt.request_search("web"), "refused");
        let searched = pump_until(&mut apt, |s| s.package("cowsay").is_some(), 5_000);
        checks.check("apt search result in catalog", searched, "missing");
        checks.check("apt search keeps editorial entries", apt.package("org.gimp.GIMP").is_some(), "catalog lost");
        checks.check("second search accepted", apt.request_search("locked"), "refused");
        pump_until(&mut apt, |s| s.package("locked").is_some() && s.package("cowsay").is_none(), 5_000);
        checks.check("old search results replaced", apt.package("cowsay").is_none() && apt.package("locked").is_some(), "stale results");
        checks.check("third search accepted", apt.request_search("web"), "refused");
        pump_until(&mut apt, |s| s.package("cowsay").is_some() && s.package("locked").is_none(), 5_000);
        checks.check("search results come back", apt.package("cowsay").is_some(), "missing cowsay");

        // Detail from apt-cache policy and show.
        apt.open("hello");
        pump_until(&mut apt, |s| s.detail.as_ref().is_some_and(|d| d.source.contains("apt-cache")), 5_000);
        let detail = apt.detail.clone().unwrap_or_default();
        checks.check("apt detail candidate version", detail.version == "2.10-6", detail.version.clone());
        checks.check("apt detail repository origin", detail.origin.contains("deb.debian.org") && detail.origin.contains("trixie"), detail.origin.clone());
        checks.check("apt detail repository url", detail.repository.as_deref() == Some("https://deb.debian.org/debian"), format!("{:?}", detail.repository));
        checks.check("apt detail signature state", detail.trusted && detail.signature.contains("Signed APT repository"), detail.signature.clone());
        checks.check("apt detail installed size", detail.installed_size.as_deref() == Some("281 KB"), format!("{:?}", detail.installed_size));
        checks.check("apt detail publisher from maintainer", detail.publisher.as_deref().is_some_and(|p| p.contains("Santiago Vila")), format!("{:?}", detail.publisher));
        checks.check("apt detail depends", detail.dependencies.iter().any(|d| d.starts_with("libc6")), format!("{:?}", detail.dependencies));

        // Install through the privileged path, with real byte progress.
        let calls_before = runner.calls().len();
        checks.check("apt install accepted", apt.install("cowsay"), "refused");
        let progressed = pump_until(&mut apt, |s| s.job.as_ref().is_some_and(|j| j.progress > 0.0), 5_000);
        checks.check("apt download progress reported", progressed, "no progress");
        pump_until(&mut apt, |s| s.job.as_ref().is_some_and(|j| j.finished()), 5_000);
        checks.check("apt install finished", apt.job.as_ref().is_some_and(|j| j.status == JobStatus::Done), format!("{:?}", apt.job.as_ref().map(|j| j.status.clone())));
        let calls = runner.calls();
        let install_call = calls.iter().skip(calls_before).find(|c| c.contains("apt-get -y install cowsay"));
        checks.check("apt install used fixed argv", install_call.is_some(), format!("{:?}", &calls[calls_before..]));
        if privilege_mode(runner.as_ref()) == Privilege::Pkexec {
            checks.check("apt install asked polkit via pkexec", install_call.is_some_and(|c| c.starts_with("pkexec apt-get -y install cowsay")), format!("{:?}", install_call));
        }
        checks.check("no shell was started", !calls.iter().any(|c| c.contains("sh -c") || c.starts_with("sh ")), format!("{:?}", calls.iter().filter(|c| c.contains("sh")).collect::<Vec<_>>()));
        apt.clear_job();
        pump_until(&mut apt, |s| !s.loading && s.rx.is_none(), 5_000);

        // Remove through the same fixed argument list.
        checks.check("apt remove accepted", apt.remove("hello"), "refused");
        pump_until(&mut apt, |s| s.job.as_ref().is_some_and(|j| j.finished()), 5_000);
        checks.check("apt remove finished", apt.job.as_ref().is_some_and(|j| j.status == JobStatus::Done), format!("{:?}", apt.job.as_ref().map(|j| j.status.clone())));
        apt.clear_job();
        pump_until(&mut apt, |s| !s.loading && s.rx.is_none(), 5_000);

        // Lock, offline, refused authentication and missing package messages.
        for (query, pkg, needle, label) in [
            ("locked", "locked", "busy", "lock"),
            ("offline", "offlinepkg", "No network connection", "offline"),
            ("auth", "authpkg", "Authentication was cancelled or refused", "auth"),
            ("ghost", "ghostpkg", "not found", "missing"),
        ] {
            checks.check(&format!("apt search {label} package"), apt.request_search(query), "refused");
            pump_until(&mut apt, |s| s.package(pkg).is_some(), 5_000);
            checks.check(&format!("apt {label} install accepted"), apt.install(pkg), "refused");
            pump_until(&mut apt, |s| s.job.as_ref().is_some_and(|j| j.finished()), 5_000);
            let message = match apt.job.as_ref().map(|j| j.status.clone()) {
                Some(JobStatus::Failed(message)) => message,
                other => format!("{other:?}"),
            };
            checks.check(&format!("apt {label} failure explained"), message.contains(needle), message.clone());
            checks.check(&format!("apt {label} failure recorded"), apt.history.first().is_some_and(|h| !h.ok), "no entry");
            pump_until(&mut apt, |s| !s.loading && s.rx.is_none(), 5_000);
            apt.clear_job();
        }

        // Wrong ids never reach the package manager.
        let calls_before = runner.calls().len();
        checks.check("apt wrong id option refused", !apt.install("--help"), "accepted");
        checks.check("apt wrong id shell text refused", !apt.install("cowsay;rm -rf /"), "accepted");
        checks.check("apt wrong id remove refused", !apt.remove("-y"), "accepted");
        checks.check("apt wrong id started no process", runner.calls().len() == calls_before, "process started");
        checks.check("apt wrong id sets error", apt.last_error.is_some(), "no error");
    }

    // 12. APT without pkexec on a non-root host: refused before any process.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("apt-get --version", 0, "apt 3.0.3 (amd64)\n");
        runner.add("dpkg-query -W", 0, "");
        runner.add("apt list --upgradable", 0, "Listing...\n");
        runner.add("apt-cache search --names-only cowsay", 0, "cowsay - configurable talking cow\n");
        let mode = privilege_mode(runner.as_ref());
        let mut apt = Store::new(runner.clone());
        pump_until(&mut apt, |s| s.loaded && !s.loading && s.rx.is_none(), 5_000);
        apt.request_search("cowsay");
        pump_until(&mut apt, |s| s.package("cowsay").is_some(), 5_000);
        if mode == Privilege::None {
            checks.check("apt install accepted without pkexec", apt.install("cowsay"), "refused");
            pump_until(&mut apt, |s| s.job.as_ref().is_some_and(|j| j.finished()), 5_000);
            let message = match apt.job.as_ref().map(|j| j.status.clone()) {
                Some(JobStatus::Failed(message)) => message,
                other => format!("{other:?}"),
            };
            checks.check("apt missing pkexec explained", message.contains("pkexec is missing"), message);
        } else {
            checks.check("privileged host runs apt directly or through pkexec", matches!(mode, Privilege::Root | Privilege::Pkexec), "unexpected privilege mode");
            checks.check("apt install reaches runner on privileged host", apt.install("cowsay"), "refused");
            pump_until(&mut apt, |s| s.job.as_ref().is_some_and(|j| j.finished()), 5_000);
            checks.check("apt install without script fails cleanly", apt.job.as_ref().is_some_and(|j| matches!(j.status, JobStatus::Failed(_))), format!("{:?}", apt.job.as_ref().map(|j| j.status.clone())));
        }
    }

    let _ = std::fs::remove_file(&history);
    println!("\nstore self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}
