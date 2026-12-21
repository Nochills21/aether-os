//! Zen-Lite integration tests. They exercise the engine directly: no Gecko, no
//! network and no browser process.

use aether_shell::browser::{
    ai_automation_allowed, ai_context, default_permissions, demo_browser, display_url, download_risk,
    host, launch_plan, load_from, managed_block, merge_user_js, parse_input, parse_prefs_file,
    pref_rows, pref_u32, save_to, security, AiPolicy, Browser, Download, DownloadState,
    HistoryEntry, MemorySample, PermissionKind, PermissionState, Risk, SavedBrowser, ScriptRunner,
    Security, Support, Tab, Target, Tracking,
};
use std::collections::BTreeMap;
use std::sync::Arc;

fn blank_browser() -> Browser {
    let mut browser = demo_browser();
    browser.support = Support::default();
    browser.memory = MemorySample::default();
    browser
}

#[test]
fn address_input_distinguishes_urls_and_searches() {
    assert_eq!(parse_input("example.org"), Some(Target::Url("https://example.org".into())));
    assert_eq!(parse_input("example.org/docs"), Some(Target::Url("https://example.org/docs".into())));
    assert_eq!(parse_input("http://example.org"), Some(Target::Url("http://example.org".into())));
    assert_eq!(parse_input("localhost:8080"), Some(Target::Url("http://localhost:8080".into())));
    assert_eq!(parse_input("frame time"), Some(Target::Search("frame time".into())));
    assert_eq!(parse_input("wayland"), Some(Target::Search("wayland".into())));
    assert!(parse_input("   ").is_none());
    assert_eq!(display_url("https://example.org/"), "example.org");
}

#[test]
fn hosts_and_security_states_are_not_invented() {
    assert_eq!(host("https://user:pw@example.org/a?b=1"), "example.org");
    assert_eq!(security("https://example.org"), Security::Secure);
    assert_eq!(security("http://example.org"), Security::Insecure);
    assert_eq!(security("http://127.0.0.1:8080"), Security::Local);
    assert_eq!(security("about:preferences"), Security::Internal);
    assert!(Security::Secure.detail().contains("certificate"));
}

#[test]
fn downloads_never_claim_a_file_is_safe() {
    assert_eq!(download_risk("driver.deb"), Risk::Executable);
    assert_eq!(download_risk("Tool.AppImage"), Risk::Executable);
    assert_eq!(download_risk("install.sh"), Risk::Script);
    assert_eq!(download_risk("bundle.tar.zst"), Risk::Archive);
    assert_eq!(download_risk("image.iso"), Risk::DiskImage);
    assert_eq!(download_risk("notes.txt"), Risk::None);
    assert!(Risk::Executable.note().contains("never opened for you"));
    assert_eq!(Download { bytes: 5_242_880, ..Download::default() }.size_label(), "5.0 MB");
    assert_eq!(DownloadState::Blocked.label(), "Blocked");
}

#[test]
fn preferences_are_real_keys_with_sane_values() {
    let prefs = aether_shell::browser::Prefs::default();
    let rows: BTreeMap<String, String> = pref_rows(&prefs).into_iter().collect();
    assert_eq!(rows["dom.security.https_only_mode"], "true");
    assert_eq!(rows["browser.tabs.unloadOnLowMemory"], "true");
    assert_eq!(rows["browser.tabs.min_inactive_duration_before_unload"], "1800000");
    assert_eq!(rows["media.ffmpeg.vaapi.enabled"], "true");
    assert_eq!(rows["network.cookie.cookieBehavior"], "5");
    assert_eq!(rows["browser.contentblocking.category"], "\"strict\"");
    // Cache capacity is kilobytes, not megabytes.
    assert_eq!(rows["browser.cache.disk.capacity"], (512u64 * 1024).to_string());

    let mut off = aether_shell::browser::Prefs::default();
    off.tracking = Tracking::Off;
    off.cookie_isolation = false;
    off.sleep_after_min = 5;
    let off_rows: BTreeMap<String, String> = pref_rows(&off).into_iter().collect();
    assert_eq!(off_rows["privacy.trackingprotection.enabled"], "false");
    assert_eq!(off_rows["network.cookie.cookieBehavior"], "4");
    assert_eq!(off_rows["browser.tabs.min_inactive_duration_before_unload"], "300000");
}

#[test]
fn user_js_merge_preserves_everything_outside_the_block() {
    let prefs = aether_shell::browser::Prefs::default();
    let block = managed_block(&prefs, &default_permissions());
    let existing = "// mine\nuser_pref(\"browser.startup.page\", 3);\n";
    let merged = merge_user_js(existing, &block);
    assert!(merged.contains("// mine"));
    assert!(merged.contains("user_pref(\"browser.startup.page\", 3);"));
    assert!(merged.contains("user_pref(\"dom.security.https_only_mode\", true);"));
    assert_eq!(merged.matches("BEGIN Aether Zen-Lite").count(), 1);

    let twice = merge_user_js(&merged, &block);
    assert_eq!(twice.matches("BEGIN Aether Zen-Lite").count(), 1);
    assert!(twice.contains("user_pref(\"browser.startup.page\", 3);"));
    assert!(!twice.contains("BEGIN Aether Zen-Lite\nBEGIN"));
}

#[test]
fn permission_defaults_match_firefox_values() {
    let mut permissions = default_permissions();
    permissions[0].state = PermissionState::Block;
    let block = managed_block(&aether_shell::browser::Prefs::default(), &permissions);
    assert!(block.contains("user_pref(\"permissions.default.camera\", 2);"));
    assert!(!block.contains("permissions.default.microphone"));
    // Clipboard has no default preference, so it is not offered as a switch.
    assert!(PermissionKind::Clipboard.pref().is_none());
    assert!(!PermissionKind::ALL.contains(&PermissionKind::Clipboard));
    assert_eq!(PermissionState::Allow.pref_value(), 1);
    assert_eq!(PermissionState::Ask.pref_value(), 0);
    assert_eq!(PermissionState::Block.pref_value(), 2);
}

#[test]
fn sleeping_spares_the_active_pinned_and_audible_tabs() {
    let mut browser = demo_browser();
    browser.prefs.sleep_after_min = 30;
    let active = browser.active;
    let sleeping_before = browser.sleeping_count();
    browser.sleep_idle(true);
    assert_eq!(browser.active, active);
    assert!(browser.active_tab().map(|tab| !tab.sleeping).unwrap_or(false));
    assert!(browser.tabs.iter().any(|tab| tab.pinned && !tab.sleeping));
    assert!(browser.sleeping_count() >= sleeping_before);
    assert_eq!(browser.tabs.len(), 4, "sleeping never closes a tab");
    // A second pass has nothing new to unload and still closes nothing.
    assert_eq!(browser.sleep_idle(true), 0);
    assert_eq!(browser.tabs.len(), 4);
    // Waking is a state change, not a reload of a fake page.
    browser.select_tab(browser.tabs[2].id);
    assert!(!browser.tabs[2].sleeping);
}

#[test]
fn memory_pressure_unloads_idle_tabs_only() {
    let mut browser = demo_browser();
    browser.memory.browser_mb = 4096.0;
    assert!(browser.pressure());
    let active = browser.active;
    let slept = browser.relieve_pressure();
    assert!(slept >= 1);
    assert_eq!(browser.active, active);
    assert!(browser.active_tab().map(|tab| !tab.sleeping).unwrap_or(false));
    browser.memory.browser_mb = 100.0;
    assert!(!browser.pressure());
    assert_eq!(browser.relieve_pressure(), 0);
}

#[test]
fn private_tabs_are_never_summarised_or_automated() {
    let mut policy = AiPolicy { summaries: true, automation: true, ..AiPolicy::default() };
    policy.grant("aetheros.local", true, true);
    let mut tab = Tab { title: "Docs".into(), url: "https://aetheros.local/docs".into(), ..Tab::default() };
    let context = ai_context(&policy, &tab).expect("granted site");
    assert!(context.contains("Title: Docs"));
    assert!(!context.to_lowercase().contains("cookie"));
    assert!(ai_automation_allowed(&policy, &tab).is_ok());
    tab.private = true;
    assert!(ai_context(&policy, &tab).is_err());
    assert!(ai_automation_allowed(&policy, &tab).is_err());
}

#[test]
fn ai_requires_a_grant_and_audits_refusals() {
    let mut browser = demo_browser();
    browser.ai.sites.clear();
    browser.summarise_active();
    assert!(browser.ai_note.as_deref().unwrap_or("").contains("has not been granted"));
    assert_eq!(browser.ai.audit.last().map(|entry| entry.allowed), Some(false));

    let origin = browser.active_tab().map(|tab| host(&tab.url)).unwrap_or_default();
    browser.grant_ai_site(&origin, true, false);
    browser.summarise_active();
    let note = browser.ai_note.clone().unwrap_or_default();
    assert!(note.contains("Title:"));
    assert!(note.contains("nothing has been sent"));
    assert!(note.contains("no inference runs"));
    assert_eq!(browser.ai.audit.last().map(|entry| entry.allowed), Some(true));

    browser.revoke_ai_site(&origin);
    browser.summarise_active();
    assert_eq!(browser.ai.audit.last().map(|entry| entry.allowed), Some(false));
}

#[test]
fn launch_plans_are_exact_argv_and_never_use_a_shell() {
    let support = demo_browser().support;
    let plan = launch_plan(&support, "https://example.org", false).expect("plan");
    assert_eq!(plan.program, "/usr/bin/zen-lite");
    assert_eq!(plan.args, vec!["https://example.org".to_string()]);
    let private = launch_plan(&support, "https://example.org", true).expect("private plan");
    assert_eq!(private.args, vec!["--private-window".to_string(), "https://example.org".to_string()]);
    assert!(!plan.display().contains("sh -c"));
    assert!(!plan.display().contains('&'));
    assert!(launch_plan(&Support::default(), "https://example.org", false).is_err());
}

#[test]
fn session_round_trip_and_crash_detection() {
    let dir = std::env::temp_dir().join(format!("aether-zen-lite-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("session.json");
    let tab = Tab { id: 7, title: "A".into(), url: "https://a".into(), ..Tab::default() };
    let saved = SavedBrowser { tabs: vec![tab], active: Some(7), next_id: 8, clean: true, ..SavedBrowser::default() };
    save_to(&path, &saved).expect("save");
    let loaded = load_from(&path);
    assert_eq!(loaded.tabs.len(), 1);
    assert_eq!(loaded.active, Some(7));
    assert!(loaded.clean);

    let crashed = SavedBrowser { clean: false, ..loaded };
    save_to(&path, &crashed).expect("save crash");
    assert!(!load_from(&path).clean);
    assert!(load_from(&dir.join("missing.json")).tabs.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_tabs_never_leaves_an_empty_window() {
    let mut browser = demo_browser();
    for id in browser.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>() {
        browser.close_tab(id);
    }
    assert_eq!(browser.tabs.len(), 1);
    assert_eq!(browser.active, browser.tabs.first().map(|tab| tab.id));
    assert_eq!(browser.tabs[0].url, "about:newtab");
}

#[test]
fn history_and_bookmarks_filter_and_remove() {
    let mut browser = demo_browser();
    browser.query = "container".into();
    assert_eq!(browser.filtered_history().len(), 1);
    browser.query = "duck".into();
    assert_eq!(browser.filtered_bookmarks().len(), 1);
    browser.query.clear();

    let before = browser.history.len();
    browser.remove_history(0);
    assert_eq!(browser.history.len(), before - 1);
    browser.clear_history();
    assert!(browser.history.is_empty());

    let url = browser.active_tab().map(|tab| tab.url.clone()).unwrap_or_default();
    browser.toggle_bookmark();
    assert!(browser.is_bookmarked(&url));
    browser.toggle_bookmark();
    assert!(!browser.is_bookmarked(&url));
}

#[test]
fn applying_preferences_writes_only_the_managed_block() {
    let dir = std::env::temp_dir().join(format!("aether-zen-lite-profile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("profile dir");
    let user_js = dir.join("user.js");
    std::fs::write(&user_js, "user_pref(\"browser.startup.page\", 3);\n").expect("seed user.js");

    let mut browser = blank_browser();
    browser.support.profile = Some(dir.clone());
    browser.prefs.https_only = true;
    browser.request_apply_prefs();
    assert!(browser.pending.is_some(), "writing preferences needs approval");
    browser.approve();

    let written = std::fs::read_to_string(&user_js).expect("user.js");
    assert!(written.contains("user_pref(\"dom.security.https_only_mode\", true);"));
    assert!(written.contains("user_pref(\"browser.startup.page\", 3);"));
    assert_eq!(written.matches("BEGIN Aether Zen-Lite").count(), 1);

    // A second apply does not duplicate the block.
    browser.request_apply_prefs();
    browser.approve();
    let twice = std::fs::read_to_string(&user_js).expect("user.js");
    assert_eq!(twice.matches("BEGIN Aether Zen-Lite").count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clearing_the_cache_leaves_cookies_and_preferences_alone() {
    let dir = std::env::temp_dir().join(format!("aether-zen-lite-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = dir.join("cache2");
    std::fs::create_dir_all(&cache).expect("cache dir");
    std::fs::write(cache.join("entry"), b"cached").expect("cache entry");
    let cookies = dir.join("cookies.sqlite");
    std::fs::write(&cookies, b"cookies").expect("cookies");

    let mut browser = blank_browser();
    browser.support.profile = Some(dir.clone());
    browser.request_clear_cache();
    assert!(browser.pending.is_some());
    browser.approve();

    assert!(!cache.exists());
    assert!(cookies.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pref_file_parsing_reads_both_forms_and_ignores_comments() {
    let parsed = parse_prefs_file("user_pref(\"a.b\", true);\npref(\"c.d\", 42);\n// user_pref(\"no\", 1);\n");
    assert_eq!(parsed.get("a.b").map(String::as_str), Some("true"));
    assert_eq!(pref_u32(&parsed, "c.d"), Some(42));
    assert!(!parsed.contains_key("no"));
}

#[test]
fn a_new_tab_becomes_the_first_page_and_back_returns_to_it() {
    let mut browser = demo_browser();
    let before = browser.active_tab().map(|tab| tab.url.clone()).unwrap_or_default();
    let id = browser.open_tab("about:newtab", false, "New tab");
    browser.address = "example.org".into();
    browser.submit_address();
    // A fresh tab is navigated in place instead of opening a second tab.
    assert_eq!(browser.active_tab().map(|tab| tab.id), Some(id));
    assert_eq!(browser.active_tab().map(|tab| tab.url.as_str()), Some("https://example.org"));
    assert!(browser.can_go_back());
    assert!(!browser.can_go_forward());

    // A tab that already shows a page keeps it on the back stack.
    browser.address = "example.org/two".into();
    browser.submit_address();
    assert_eq!(browser.active_tab().map(|tab| tab.url.as_str()), Some("https://example.org/two"));
    assert!(browser.go_back());
    assert_eq!(browser.active_tab().map(|tab| tab.url.as_str()), Some("https://example.org"));
    assert!(browser.can_go_forward());
    assert!(browser.go_forward());
    assert_eq!(browser.active_tab().map(|tab| tab.url.as_str()), Some("https://example.org/two"));
    assert!(!browser.go_forward(), "the forward stack is empty at the end");
    assert!(browser.go_back());
    assert!(browser.go_back());
    assert_eq!(browser.active_tab().map(|tab| tab.url.clone()).unwrap_or_default(), before);
    assert!(!browser.go_back());
}

#[test]
fn a_search_from_a_fresh_tab_uses_the_search_engine() {
    let mut browser = demo_browser();
    let id = browser.open_tab("about:newtab", false, "New tab");
    browser.address = "aether violet".into();
    let target = browser.submit_address();
    assert_eq!(target, Some(Target::Search("aether violet".into())));
    let tab = browser.active_tab().cloned().unwrap();
    assert_eq!(tab.id, id);
    assert!(tab.url.starts_with("https://duckduckgo.com/?q=aether+violet"));
    // The address bar shows where the tab went, not the words that were typed.
    assert_eq!(browser.address, tab.url);
}

#[test]
fn a_closed_tab_can_be_reopened_once() {
    let mut browser = demo_browser();
    let id = browser.open_tab("https://example.org", false, "Example");
    let count = browser.tabs.len();
    browser.close_tab(id);
    assert_eq!(browser.tabs.len(), count - 1);
    assert!(browser.closed.is_some());
    assert!(browser.reopen_closed());
    assert_eq!(browser.tabs.len(), count);
    assert_eq!(browser.active_tab().map(|tab| tab.url.as_str()), Some("https://example.org"));
    assert!(!browser.reopen_closed(), "there is only one closed tab to reopen");
    assert!(browser.nav_status.is_some());
}

#[test]
fn tabs_can_move_duplicate_and_keep_their_order() {
    let mut browser = demo_browser();
    let ids: Vec<u64> = browser.tabs.iter().map(|tab| tab.id).collect();
    assert!(browser.move_tab(ids[1], -1));
    assert_eq!(browser.tabs[0].id, ids[1]);
    assert_eq!(browser.tabs[1].id, ids[0]);
    assert!(!browser.move_tab(ids[1], -1), "the first tab cannot move further left");
    let first = browser.tabs[0].id;
    assert!(!browser.move_tab(first, -1), "and no tab can go before the first place");
    assert!(browser.move_tab(ids[1], 1));
    assert_eq!(browser.tabs[0].id, ids[0]);

    let active = browser.active.unwrap();
    let url = browser.active_tab().map(|tab| tab.url.clone()).unwrap_or_default();
    let count = browser.tabs.len();
    let duplicate = browser.duplicate_tab(active);
    assert!(duplicate.is_some());
    assert_ne!(duplicate, Some(active));
    assert_eq!(browser.tabs.len(), count + 1);
    assert_eq!(browser.active_tab().map(|tab| tab.url.as_str()), Some(url.as_str()));
}

#[test]
fn download_records_filter_remove_and_clear_without_touching_files() {
    let mut browser = demo_browser();
    browser.downloads = vec![
        Download { name: "report.pdf".into(), url: "https://example.org/report.pdf".into(), bytes: 2048, state: DownloadState::Done, note: String::new(), ..Download::default() },
        Download { name: "setup.deb".into(), url: "https://example.org/setup.deb".into(), bytes: 4096, state: DownloadState::Active, note: String::new(), ..Download::default() },
        Download { name: "payload.sh".into(), url: "https://example.org/payload.sh".into(), bytes: 0, state: DownloadState::Blocked, note: "blocked by policy".into(), ..Download::default() },
    ];
    assert_eq!(browser.download_counts(), (1, 1, 1));

    browser.query = "setup".into();
    assert_eq!(browser.filtered_downloads().len(), 1);
    browser.query = "blocked".into();
    assert_eq!(browser.filtered_downloads().len(), 1, "the note is searched too");
    browser.query.clear();

    browser.remove_download(0);
    assert_eq!(browser.downloads.len(), 2);
    assert!(browser.downloads.iter().all(|entry| entry.name != "report.pdf"));

    // Clearing the list keeps the download that is still running.
    let removed = browser.clear_downloads();
    assert_eq!(removed, 1);
    assert_eq!(browser.downloads.len(), 1);
    assert_eq!(browser.downloads[0].state, DownloadState::Active);
    assert_eq!(browser.clear_downloads(), 0);
}

#[test]
fn history_is_grouped_by_day_and_keeps_real_indices() {
    let mut browser = demo_browser();
    browser.query.clear();
    let now = aether_shell::browser::now();
    browser.history = vec![
        HistoryEntry { title: "Today page".into(), url: "https://today.example".into(), at: now },
        HistoryEntry { title: "Today page two".into(), url: "https://today.example/two".into(), at: now.saturating_sub(60) },
        HistoryEntry { title: "Older page".into(), url: "https://older.example".into(), at: now.saturating_sub(3 * 86_400) },
    ];
    let groups = browser.history_groups();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].0, "Today");
    assert_eq!(groups[0].1.len(), 2);
    // Every group still points at the real entry, so removing one works.
    let (index, entry) = groups[1].1[0];
    assert_eq!(entry.url, "https://older.example");
    browser.remove_history(index);
    assert!(browser.history.iter().all(|entry| entry.url != "https://older.example"));

    browser.query = "two".into();
    let filtered = browser.history_groups();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].1.len(), 1);
}

#[test]
fn script_runner_makes_the_engine_testable_without_a_machine() {
    use aether_shell::store::{RunOutput, Runner};
    let runner = ScriptRunner::new(vec![(
        "which zen-lite",
        RunOutput { code: 0, stdout: "/usr/bin/zen-lite\n".into(), stderr: String::new() },
    )]);
    assert_eq!(runner.run("which", &["zen-lite"]).expect("scripted").stdout.trim(), "/usr/bin/zen-lite");
    assert!(runner.run("which", &["firefox"]).is_err());
    assert!(!runner.run("which", &["zen-lite"]).expect("scripted").stdout.contains("sh"));
}
