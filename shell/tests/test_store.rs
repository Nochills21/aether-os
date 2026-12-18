//! Batch B5: APT backend parsers and failure messages.
//!
//! Fixtures under `tests/fixtures/apt/` are recorded `apt-cache` output from
//! Debian trixie. Nothing here runs apt or touches host packages.

use aether_shell::store::*;

const POLICY: &str = include_str!("../../tests/fixtures/apt/apt_cache_policy.txt");
const SHOW: &str = include_str!("../../tests/fixtures/apt/apt_cache_show.txt");
const SEARCH: &str = include_str!("../../tests/fixtures/apt/apt_cache_search.txt");

#[test]
fn policy_fixture_reads_candidate_and_repository() {
    let policy = parse_apt_policy(POLICY);
    assert_eq!(policy.installed, None);
    assert_eq!(policy.candidate.as_deref(), Some("2.10-5"));
    assert_eq!(
        policy.repository_url.as_deref(),
        Some("https://deb.debian.org/debian")
    );
    let repository = policy.repository.expect("repository label");
    assert!(repository.contains("trixie"), "{repository}");
    assert!(repository.contains("deb.debian.org"), "{repository}");
    assert_eq!(policy.priority.as_deref(), Some("500"));
}

#[test]
fn policy_without_repository_reports_none() {
    let policy = parse_apt_policy(
        "hello:\n  Installed: 2.10-5\n  Candidate: (none)\n  Version table:\n     2.10-5 100\n        100 /var/lib/dpkg/status\n",
    );
    assert_eq!(policy.installed.as_deref(), Some("2.10-5"));
    assert_eq!(policy.candidate, None);
    assert_eq!(policy.repository, None);
}

#[test]
fn show_fixture_reads_maintainer_size_depends_and_description() {
    let show = parse_apt_show(SHOW);
    assert_eq!(show.version.as_deref(), Some("2.10-5"));
    assert_eq!(show.installed_size_kb, Some(280));
    assert!(show
        .maintainer
        .as_deref()
        .is_some_and(|m| m.contains("Santiago Vila")));
    assert!(show.depends.iter().any(|d| d.starts_with("libc6")));
    assert_eq!(show.summary, "example package based on GNU hello");
    assert!(show.description.contains("familiar, friendly greeting"));
    assert!(!show.description.contains("Description-en"));
}

#[test]
fn search_fixture_parses_rows_and_skips_warnings() {
    let rows = parse_apt_search(&format!(
        "W: Some warning line\nE: Some error line\n{SEARCH}"
    ));
    assert!(!rows.is_empty());
    let hello = rows.iter().find(|p| p.id == "hello").expect("hello row");
    assert_eq!(hello.summary, "example package based on GNU hello");
    assert_eq!(hello.origin, "apt");
    assert!(!hello.installed);
}

#[test]
fn ids_and_queries_reject_option_and_shell_text() {
    assert!(valid_package_id("hello"));
    assert!(valid_package_id("libc6"));
    assert!(valid_package_id("g++"));
    assert!(valid_package_id("org.gnome.Builder"));
    assert!(!valid_package_id(""));
    assert!(!valid_package_id("--help"));
    assert!(!valid_package_id("hello;rm -rf /"));
    assert!(!valid_package_id("hello world"));
    assert!(valid_search_query("web browser"));
    assert!(!valid_search_query("-o"));
    assert!(!valid_search_query("term -x"));
    assert!(!valid_search_query(""));
}

#[test]
fn failures_are_explained_in_plain_words() {
    let lock = vec![
        "E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 1".to_string(),
    ];
    assert!(classify_failure(100, &lock).contains("busy"));
    let offline = vec!["Temporary failure resolving 'deb.debian.org'".to_string()];
    assert!(classify_failure(100, &offline).contains("No network connection"));
    let fetch = vec!["E: Failed to fetch https://deb.debian.org/x".to_string()];
    assert!(classify_failure(100, &fetch).contains("No network connection"));
    let dismissed = vec!["Error executing command as another user: Request dismissed".to_string()];
    assert!(classify_failure(126, &dismissed).contains("Authentication was cancelled or refused"));
    assert!(classify_failure(126, &[]).contains("Authentication was cancelled or refused"));
    let missing = vec!["E: Unable to locate package ghost".to_string()];
    assert!(classify_failure(100, &missing).contains("not found"));
    let interrupted = vec!["dpkg was interrupted, you must manually run 'dpkg --configure -a'".to_string()];
    assert!(classify_failure(100, &interrupted).contains("interrupted"));
    let full = vec!["E: You don't have enough free space in /var/cache/apt/archives/.".to_string()];
    assert!(classify_failure(100, &full).contains("Not enough free disk space"));
    let unknown = vec!["E: Something odd happened".to_string()];
    assert!(classify_failure(100, &unknown).contains("Something odd happened"));
}

#[test]
fn apt_download_progress_parses_real_byte_lines() {
    assert_eq!(apt_need_bytes("Need to get 1,234 kB of archives."), Some(1234 * 1024));
    assert_eq!(
        apt_get_bytes("Get:1 https://deb.debian.org/debian trixie/main amd64 hello amd64 2.10-5 [56.8 kB]"),
        Some((56.8 * 1024.0) as u64)
    );
    assert_eq!(apt_get_bytes("Unpacking hello (2.10-5)"), None);
    assert_eq!(apt_need_bytes("Reading package lists..."), None);
}

#[test]
fn backend_names_and_sandbox_states_are_honest() {
    assert_eq!(Backend::Apt.label(), "APT");
    assert_eq!(Backend::Apt.sandbox(), "Not sandboxed (native package)");
    assert!(Backend::Apt.signature().contains("GPG-signed repository"));
    assert!(Backend::Flatpak.signature().contains("GPG-verified"));
}
