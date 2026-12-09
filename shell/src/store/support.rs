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

    let _ = std::fs::remove_file(&history);
    println!("\nstore self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}
