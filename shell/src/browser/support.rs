//! Scripted runner, demo state and the Zen-Lite self-test.
//!
//! The runner is the same shape as the one the rest of the shell uses, so
//! Aether's external-browser state and policy are exercised with no Gecko or network.

use super::*;
use crate::store::{RunOutput, Runner};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

pub struct ScriptRunner {
    keys: Vec<(String, RunOutput)>,
}

impl ScriptRunner {
    pub fn new(entries: Vec<(&str, RunOutput)>) -> Self {
        Self { keys: entries.into_iter().map(|(key, out)| (key.to_string(), out)).collect() }
    }

    fn key(program: &str, args: &[&str]) -> String {
        let mut key = program.to_string();
        for arg in args {
            key.push(' ');
            key.push_str(arg);
        }
        key
    }
}

impl Runner for ScriptRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, String> {
        let key = Self::key(program, args);
        self.keys
            .iter()
            .find(|(candidate, _)| *candidate == key)
            .map(|(_, out)| out.clone())
            .ok_or_else(|| format!("{program}: not scripted"))
    }

    fn run_stream(
        &self,
        program: &str,
        args: &[&str],
        _cancel: &std::sync::atomic::AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        let out = self.run(program, args)?;
        for line in out.stdout.lines() {
            on_line(line);
        }
        Ok(out.code)
    }
}

fn demo_tab(id: u64, title: &str, url: &str, memory: f32, idle: u64, sleeping: bool) -> Tab {
    Tab {
        id,
        title: title.into(),
        url: url.into(),
        pinned: id == 1,
        private: false,
        audible: false,
        muted: false,
        sleeping,
        last_active: now().saturating_sub(idle),
        memory_mb: memory,
        worst_frame_ms: if id == 3 { Some(21.4) } else { None },
    }
}

pub fn demo_support() -> Support {
    let mut profile_prefs = BTreeMap::new();
    profile_prefs.insert("security.sandbox.content.level".into(), "8".into());
    profile_prefs.insert("browser.tabs.unloadOnLowMemory".into(), "true".into());
    profile_prefs.insert("media.ffmpeg.vaapi.enabled".into(), "true".into());
    profile_prefs.insert("dom.security.https_only_mode".into(), "true".into());
    Support {
        binary: Some("/usr/bin/firefox-esr".into()),
        candidates: vec!["firefox-esr → /usr/bin/firefox-esr (demo fixture)".into()],
        version: "Firefox ESR (demo fixture)".into(),
        version_source: "demo fixture".into(),
        profile: Some(PathBuf::from("/home/aether/.zen/7f3a.default-release")),
        profile_prefs,
        ublock: Some("uBlock0@raymondhill.net".into()),
        engine: "External Firefox ESR · demo fixture".into(),
        os: "linux".into(),
        session: "wayland".into(),
        gpu: "AMD Radeon 780M".into(),
        vaapi: true,
        local_model: Some("aether-model".into()),
    }
}

pub fn demo_browser() -> Browser {
    let prefs = Prefs::default();
    let tabs = vec![
        demo_tab(1, "AetherOS — start", "https://aetheros.local/start", 84.0, 12, false),
        demo_tab(2, "Aether Gaming — documentation", "https://aetheros.local/docs/gaming", 132.0, 940, false),
        demo_tab(3, "MDN — CSS container queries", "https://developer.mozilla.org/en-US/docs/Web/CSS/CSS_containment", 168.0, 3600, false),
        demo_tab(4, "Zen Browser — building from source", "https://docs.zen-browser.app/contribute/desktop/building", 96.0, 7200, true),
    ];
    let at = now();
    let bookmarks = vec![
        Bookmark { title: "AetherOS docs".into(), url: "https://aetheros.local/docs".into(), at, folder: "Bookmarks".into() },
        Bookmark { title: "MDN Web Docs".into(), url: "https://developer.mozilla.org/".into(), at, folder: "Bookmarks".into() },
        Bookmark { title: "DuckDuckGo".into(), url: "https://duckduckgo.com/".into(), at, folder: "Bookmarks".into() },
        Bookmark { title: "uBlock Origin".into(), url: "https://ublockorigin.com/".into(), at, folder: "Reading".into() },
    ];
    let history = vec![
        HistoryEntry { title: "AetherOS — start".into(), url: "https://aetheros.local/start".into(), at: at - 90 },
        HistoryEntry { title: "Aether Gaming — documentation".into(), url: "https://aetheros.local/docs/gaming".into(), at: at - 1600 },
        HistoryEntry { title: "Zen Browser — building from source".into(), url: "https://docs.zen-browser.app/contribute/desktop/building".into(), at: at - 5400 },
        HistoryEntry { title: "MDN — CSS container queries".into(), url: "https://developer.mozilla.org/en-US/docs/Web/CSS/CSS_containment".into(), at: at - 9000 },
        HistoryEntry { title: "uBlock Origin".into(), url: "https://ublockorigin.com/".into(), at: at - 12000 },
    ];
    let downloads = vec![
        Download { name: "aether-gaming-1.4.tar.zst".into(), url: "https://aetheros.local/releases/aether-gaming-1.4.tar.zst".into(), at: at - 400, bytes: 48_211_968, state: DownloadState::Done, note: String::new() },
        Download { name: "ge-proton-11-15.tar.gz".into(), url: "https://github.com/GloriousEggroll/proton-ge-custom/releases".into(), at: at - 2600, bytes: 512_884_736, state: DownloadState::Done, note: String::new() },
        Download { name: "driver-installer.deb".into(), url: "https://example.invalid/driver-installer.deb".into(), at: at - 180, bytes: 0, state: DownloadState::Blocked, note: "Executable blocked by the download warning. Nothing was run.".into() },
    ];
    let memory = MemorySample { browser_mb: 612.0, desktop_mb: 148.0, total_mb: 15872.0, browser_procs: 7, cpu_percent: 3.4, measured: true, at };
    let mut browser = Browser::fixture(Arc::new(ScriptRunner::new(Vec::new())), demo_support(), prefs, tabs, bookmarks, history, downloads, memory);
    browser.ai.grant("aetheros.local", true, true);
    browser.ai.grant("developer.mozilla.org", true, false);
    browser.ai.audit.push(AuditEntry { at: at - 220, origin: "aetheros.local".into(), action: "summary".into(), allowed: true });
    browser.downloads[0].note = "Kept. Archives are extracted by you, never opened automatically.".into();
    browser.downloads[1].note = "Kept. A Proton runtime for Steam; Aether does not install it.".into();
    browser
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

    // Address handling.
    check!("bare host becomes HTTPS", parse_input("example.org") == Some(Target::Url("https://example.org".into())));
    check!("host with path keeps path", parse_input("example.org/docs") == Some(Target::Url("https://example.org/docs".into())));
    check!("scheme is preserved", parse_input("http://example.org") == Some(Target::Url("http://example.org".into())));
    check!("two words are a search", parse_input("frame time graph") == Some(Target::Search("frame time graph".into())));
    check!("single word is a search", parse_input("wayland") == Some(Target::Search("wayland".into())));
    check!("empty input does nothing", parse_input("   ").is_none());
    check!("localhost gets http", parse_input("localhost:8080") == Some(Target::Url("http://localhost:8080".into())));
    check!("about: is internal", parse_input("about:config") == Some(Target::Url("about:config".into())));
    check!("query encoding keeps unreserved", encode_query("a b/c?d=e&f") == "a+b%2Fc%3Fd%3De%26f");
    check!("search URL is DuckDuckGo", search_url("a b") == "https://duckduckgo.com/?q=a+b");
    check!("host strips scheme and path", host("https://news.example.org/a/b?c=1") == "news.example.org");
    check!("host ignores userinfo", host("https://user:pw@example.org/") == "example.org");
    check!("display_url trims scheme and slash", display_url("https://example.org/") == "example.org");
    check!("about pages stay whole", display_url("about:newtab") == "about:newtab");

    // Security states.
    check!("https is secure", security("https://example.org") == Security::Secure);
    check!("http is insecure", security("http://example.org") == Security::Insecure);
    check!("local http is local", security("http://localhost:8080") == Security::Local);
    check!("loopback is local", security("http://127.0.0.1/x") == Security::Local);
    check!("about is internal", security("about:preferences") == Security::Internal);
    check!("insecure detail is honest", Security::Insecure.detail().contains("Plain HTTP"));

    // Downloads.
    check!("deb is executable risk", download_risk("driver.deb") == Risk::Executable);
    check!("AppImage is executable risk", download_risk("Tool.AppImage") == Risk::Executable);
    check!("shell script is script risk", download_risk("install.sh") == Risk::Script);
    check!("archive is archive risk", download_risk("release.tar.zst") == Risk::Archive);
    check!("iso is disk image", download_risk("image.iso") == Risk::DiskImage);
    check!("ordinary file has no risk", download_risk("notes.txt") == Risk::None);
    check!("executable note says nothing runs", Risk::Executable.note().contains("never opened for you"));

    // Preferences.
    let prefs = Prefs::default();
    let rows: BTreeMap<String, String> = pref_rows(&prefs).into_iter().collect();
    check!("HTTPS-only is written", rows.get("dom.security.https_only_mode") == Some(&"true".to_string()));
    check!("unload on low memory is on", rows.get("browser.tabs.unloadOnLowMemory") == Some(&"true".to_string()));
    check!("sleep timeout is milliseconds", rows.get("browser.tabs.min_inactive_duration_before_unload") == Some(&"1800000".to_string()));
    check!("process count is written", rows.get("dom.ipc.processCount") == Some(&"4".to_string()));
    check!("hardware decode is written", rows.get("media.ffmpeg.vaapi.enabled") == Some(&"true".to_string()));
    check!("cache capacity is in KB", rows.get("browser.cache.disk.capacity") == Some(&(512u64 * 1024).to_string()));
    check!("strict tracking category", rows.get("browser.contentblocking.category") == Some(&"\"strict\"".to_string()));
    check!("strict enables tracking protection", rows.get("privacy.trackingprotection.enabled") == Some(&"true".to_string()));
    check!("cookies are isolated", rows.get("network.cookie.cookieBehavior") == Some(&"5".to_string()));
    let mut off = Prefs::default();
    off.tracking = Tracking::Off;
    off.cookie_isolation = false;
    off.sleep_after_min = 5;
    let off_rows: BTreeMap<String, String> = pref_rows(&off).into_iter().collect();
    check!("off uses custom category", off_rows.get("browser.contentblocking.category") == Some(&"\"custom\"".to_string()));
    check!("off leaves tracking protection disabled", off_rows.get("privacy.trackingprotection.enabled") == Some(&"false".to_string()));
    check!("no isolation rejects trackers only", off_rows.get("network.cookie.cookieBehavior") == Some(&"4".to_string()));
    check!("sleep timeout follows the slider", off_rows.get("browser.tabs.min_inactive_duration_before_unload") == Some(&"300000".to_string()));
    let mut clamped = Prefs { sleep_after_min: 1, process_count: 99, cache_mb: 4, ..Prefs::default() };
    clamped.clamp();
    check!("clamp keeps sleep usable", clamped.sleep_after_min == 5);
    check!("clamp keeps process count sane", clamped.process_count == 8);
    check!("clamp keeps cache sane", clamped.cache_mb == 128);

    // user.js merging.
    let block = managed_block(&prefs, &default_permissions());
    check!("block is delimited", block.starts_with(BLOCK_BEGIN) && block.trim_end().ends_with(BLOCK_END));
    check!("block is valid user_pref", block.contains("user_pref(\"dom.security.https_only_mode\", true);"));
    let existing = "// my own file\nuser_pref(\"browser.startup.page\", 3);\n";
    let merged = merge_user_js(existing, &block);
    check!("merge keeps the user's line", merged.contains("user_pref(\"browser.startup.page\", 3);"));
    check!("merge keeps the user's comment", merged.contains("// my own file"));
    check!("merge adds the managed block", merged.contains(BLOCK_BEGIN));
    let twice = merge_user_js(&merged, &block);
    check!("merge is idempotent", twice.matches(BLOCK_BEGIN).count() == 1);
    check!("merge preserves trailing content", merge_user_js(&format!("{block}\nuser_pref(\"x\", 1);\n"), &block).contains("user_pref(\"x\", 1);"));
    let parsed = parse_prefs_file("user_pref(\"a.b\", true);\npref(\"c.d\", 42);\n// user_pref(\"no\", 1);\n");
    check!("parser reads user_pref", parsed.get("a.b") == Some(&"true".to_string()));
    check!("parser reads pref", parsed.get("c.d") == Some(&"42".to_string()));
    check!("parser ignores comments", !parsed.contains_key("no"));
    check!("bool helper reads true", pref_bool(&parsed, "a.b") == Some(true));
    check!("int helper reads numbers", pref_u32(&parsed, "c.d") == Some(42));

    // Permissions.
    let mut permissions = default_permissions();
    permissions[0].state = PermissionState::Block;
    let rows: BTreeMap<String, String> = permission_rows(&permissions).into_iter().collect();
    check!("blocked camera is pref 2", rows.get("permissions.default.camera") == Some(&"2".to_string()));
    check!("ask writes no pref", rows.get("permissions.default.microphone").is_none());
    check!("clipboard has no default pref", PermissionKind::Clipboard.pref().is_none());
    check!("permission cycles", PermissionState::Allow.cycle() == PermissionState::Ask);
    check!("ask cycles to block", PermissionState::Ask.cycle() == PermissionState::Block);

    // Tabs and sleeping.
    let mut browser = demo_browser();
    check!("demo has four tabs", browser.tabs.len() == 4);
    check!("active tab is awake", browser.active_tab().map(|tab| !tab.sleeping).unwrap_or(false));
    let before = browser.sleeping_count();
    browser.prefs.sleep_after_min = 30;
    let slept = browser.sleep_idle(true);
    check!("idle tabs are put to sleep", slept >= 1);
    check!("sleeping count grows", browser.sleeping_count() >= before);
    check!("active tab is never slept", browser.active_tab().map(|tab| !tab.sleeping).unwrap_or(false));
    check!("pinned tab is never slept", browser.tabs.iter().any(|tab| tab.pinned && !tab.sleeping));
    check!("sleep does not close tabs", browser.tabs.len() == 4);
    let awake_before = browser.tabs.iter().filter(|tab| !tab.sleeping).count();
    check!("second pass sleeps nothing new", browser.sleep_idle(true) == 0 && awake_before >= 1);
    browser.toggle_sleep(browser.tabs[0].id);
    check!("manual sleep puts a tab to sleep", browser.tabs[0].sleeping);
    browser.toggle_sleep(browser.tabs[0].id);
    check!("manual toggle wakes it again", !browser.tabs[0].sleeping);
    check!("selecting a tab wakes it", {
        let id = browser.tabs.iter().find(|tab| tab.sleeping).map(|tab| tab.id);
        if let Some(id) = id {
            browser.select_tab(id);
            browser.active_tab().map(|tab| !tab.sleeping).unwrap_or(false)
        } else {
            true
        }
    });

    // Memory pressure.
    let mut pressured = demo_browser();
    pressured.memory.browser_mb = 2400.0;
    check!("pressure is detected above the limit", pressured.pressure());
    let relieved = pressured.relieve_pressure();
    check!("pressure sleeps at least one tab", relieved >= 1);
    check!("pressure never sleeps the active tab", pressured.active_tab().map(|tab| !tab.sleeping).unwrap_or(false));
    pressured.memory.browser_mb = 100.0;
    check!("no pressure below the limit", !pressured.pressure());
    check!("relief does nothing without pressure", pressured.relieve_pressure() == 0);

    // AI policy.
    let mut policy = AiPolicy { summaries: true, automation: true, ..AiPolicy::default() };
    let mut tab = Tab { title: "Docs".into(), url: "https://aetheros.local/docs".into(), ..Tab::default() };
    check!("ungranted site is refused", ai_context(&policy, &tab).is_err());
    policy.grant("aetheros.local", true, true);
    let context = ai_context(&policy, &tab).expect("granted");
    check!("context is title and URL", context.contains("Title: Docs") && context.contains("https://aetheros.local/docs"));
    check!("context carries no cookie or token", !context.to_lowercase().contains("cookie") && !context.contains("token"));
    tab.private = true;
    check!("private tab is refused", ai_context(&policy, &tab).is_err());
    check!("private automation is refused", ai_automation_allowed(&policy, &tab).is_err());
    tab.private = false;
    check!("granted automation is allowed", ai_automation_allowed(&policy, &tab).is_ok());
    policy.revoke("aetheros.local");
    check!("revoked site is refused", ai_context(&policy, &tab).is_err());

    // Launch plans.
    let support = demo_support();
    let plan = launch_plan(&support, "https://example.org", false).expect("plan");
    check!("launch uses the detected external browser path", plan.program == "/usr/bin/firefox-esr");
    check!("launch passes the URL as one argument", plan.args == vec!["https://example.org".to_string()]);
    check!("private launch uses the private flag", launch_plan(&support, "https://example.org", true).unwrap().args[0] == "--private-window");
    check!("no shell is used", !plan.display().contains("sh -c") && !plan.display().contains("&&"));
    check!("missing binary is reported", launch_plan(&Support::default(), "https://example.org", false).is_err());

    // Session persistence and crash recovery.
    let dir = std::env::temp_dir().join(format!("aether-zen-lite-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("session.json");
    let mut saved = SavedBrowser { prefs: Prefs::default(), tabs: vec![demo_tab(1, "A", "https://a", 10.0, 0, false)], active: Some(1), next_id: 2, clean: true, ..SavedBrowser::default() };
    check!("session saves", save_to(&path, &saved).is_ok());
    let loaded = load_from(&path);
    check!("session reloads tabs", loaded.tabs.len() == 1);
    check!("session reloads the active tab", loaded.active == Some(1));
    check!("clean session is not a crash", loaded.clean);
    saved.clean = false;
    let _ = save_to(&path, &saved);
    let crashed = load_from(&path);
    check!("unclean session is detected", !crashed.clean);
    check!("unknown session is empty", load_from(&dir.join("missing.json")).tabs.is_empty());
    let _ = std::fs::remove_dir_all(&dir);

    // Profile discovery must follow the selected browser, never a leftover profile
    // from another installation.
    let profile_home = Path::new("/home/profile-test");
    let firefox_roots = profile_roots(profile_home, Some("/usr/bin/firefox-esr"));
    let zen_roots = profile_roots(profile_home, Some("/opt/zen/zen"));
    check!("Firefox only probes Firefox profile roots", firefox_roots.first() == Some(&profile_home.join(".mozilla/firefox")) && !firefox_roots.iter().any(|root| root == &profile_home.join(".zen")));
    check!("Zen only probes Zen profile roots", zen_roots.first() == Some(&profile_home.join(".zen")) && !zen_roots.iter().any(|root| root == &profile_home.join(".mozilla/firefox")));
    check!("no browser means no profile probing", profile_roots(profile_home, None).is_empty());

    // Support parsing.
    check!("sandbox level is read", demo_support().sandbox_label().contains("level 8"));
    check!("missing sandbox is not invented", Support::default().sandbox_label().contains("not reported"));
    check!("ublock is detected from the profile", demo_support().ublock.is_some());
    check!("binary label includes the demo version", demo_support().binary_label().contains("Firefox ESR (demo fixture)"));
    check!("ready means a binary exists", demo_support().ready() && !Support::default().ready());

    // Measurement labels.
    let sample = MemorySample { browser_mb: 612.0, desktop_mb: 148.0, measured: true, browser_procs: 7, ..MemorySample::default() };
    check!("browser memory is labelled separately", sample.browser_label().contains("612 MB"));
    check!("desktop memory is labelled", sample.desktop_label() == "148 MB");
    check!("unmeasured sample says so", MemorySample::default().browser_label() == "not measured");

    // Library.
    let mut library = demo_browser();
    check!("history filters by text", {
        library.query = "container".into();
        library.filtered_history().len() == 1
    });
    check!("bookmarks filter by text", {
        library.query = "duck".into();
        library.filtered_bookmarks().len() == 1
    });
    library.query.clear();
    let before = library.history.len();
    library.remove_history(0);
    check!("history removes one entry", library.history.len() == before - 1);
    library.clear_history();
    check!("history clears", library.history.is_empty());
    library.toggle_bookmark();
    check!("bookmark toggles on", library.is_bookmarked("https://aetheros.local/start"));
    library.toggle_bookmark();
    check!("bookmark toggles off", !library.is_bookmarked("https://aetheros.local/start"));

    // Closing the last tab never leaves an empty window.
    let mut closer = demo_browser();
    for tab in closer.tabs.clone() {
        closer.close_tab(tab.id);
    }
    check!("closing everything leaves a new tab", closer.tabs.len() == 1);
    check!("new tab is active", closer.active == closer.tabs.first().map(|tab| tab.id));

    // Download labels.
    check!("download size formats MB", Download { bytes: 5_242_880, ..Download::default() }.size_label() == "5.0 MB");
    check!("empty download shows a dash", Download::default().size_label() == "—");

    println!("\n{checks} checks, {failures} failures");
    if failures == 0 {
        0
    } else {
        1
    }
}
