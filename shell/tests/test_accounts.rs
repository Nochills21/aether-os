//! Local account manager tests. No system account, network or PAM is touched:
//! every case uses `Accounts::load` on a temporary file or `Accounts::memory`.

use aether_shell::accounts::{
    hash_password, validate_name, validate_password, Account, Accounts, AVATAR_TILES, MAX_ACCOUNTS,
    MIN_PASSWORD,
};

fn temp(tag: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("aether-accounts-test-{}-{tag}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn create_needs_a_valid_name_and_a_long_enough_password() {
    let mut accounts = Accounts::memory(Vec::new(), None);
    assert!(accounts.create("", "correct horse").is_err());
    assert!(accounts.create("Ada", "short").is_err());
    assert!(accounts.create("Ada", &"x".repeat(65)).is_err());
    assert!(accounts.accounts.is_empty());
    let account = accounts.create("Ada", "correct horse").expect("created");
    assert_eq!(account.name, "Ada");
    assert_eq!(account.id, "ada");
    assert!(account.avatar < AVATAR_TILES as u8);
    assert!(account.created > 0);
    assert_eq!(validate_password(&"a".repeat(MIN_PASSWORD)).is_ok(), true);
}

#[test]
fn two_accounts_with_the_same_password_get_different_hashes() {
    let mut accounts = Accounts::memory(Vec::new(), None);
    accounts.create("Ada", "correct horse").unwrap();
    accounts.create("Grace", "correct horse").unwrap();
    let first = accounts.find("ada").unwrap().clone();
    let second = accounts.find("grace").unwrap().clone();
    assert_ne!(first.salt, second.salt);
    assert_ne!(first.hash, second.hash);
    assert!(!first.hash.contains("correct"));
    assert_eq!(first.hash, hash_password("correct horse", &first.salt, first.rounds));
    assert_ne!(first.hash, hash_password("wrong horse", &first.salt, first.rounds));
}

#[test]
fn sign_in_checks_the_password_and_records_when() {
    let path = temp("signin");
    let mut accounts = Accounts::load(path.clone());
    let account = accounts.create("Ada", "correct horse").unwrap();
    assert!(accounts.verify(&account.id, "nope").is_err());
    accounts.sign_out();
    assert!(accounts.current().is_none());
    assert!(accounts.needs_sign_in());
    assert!(accounts.sign_in(&account.id, "nope").is_err());
    assert!(accounts.needs_sign_in(), "a wrong password keeps the screen locked");
    accounts.sign_in(&account.id, "correct horse").unwrap();
    assert!(!accounts.needs_sign_in());
    assert_eq!(accounts.current().unwrap().name, "Ada");
    assert!(accounts.current().unwrap().last_sign_in > 0);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn more_than_one_account_persists_across_a_reload() {
    let path = temp("persist");
    {
        let mut accounts = Accounts::load(path.clone());
        accounts.create("Ada", "correct horse").unwrap();
        accounts.create("Grace", "another horse").unwrap();
        accounts.sign_in("ada", "correct horse").unwrap();
    }
    let reopened = Accounts::load(path.clone());
    assert_eq!(reopened.accounts.len(), 2);
    assert_eq!(reopened.current().map(|a| a.id.as_str()), Some("ada"));
    assert!(reopened.verify("grace", "another horse").is_ok());
    assert_eq!(reopened.find("grace").unwrap().name, "Grace");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_sign_out_and_an_avatar_survive_a_reboot() {
    let path = temp("signout");
    {
        let mut accounts = Accounts::load(path.clone());
        accounts.create("Ada", "correct horse").unwrap();
        accounts.set_avatar("ada", 4);
        accounts.sign_out();
    }
    let mut reopened = Accounts::load(path.clone());
    assert!(reopened.needs_sign_in());
    assert_eq!(reopened.find("ada").unwrap().avatar, 4);
    reopened.sign_in("ada", "correct horse").unwrap();
    assert!(!reopened.needs_sign_in());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn preferences_are_kept_per_person() {
    let path = temp("prefs");
    let mut accounts = Accounts::load(path.clone());
    accounts.create("Ada", "correct horse").unwrap();
    accounts.create("Grace", "another horse").unwrap();
    accounts.set_pref("ada", "theme", "light");
    accounts.set_pref("ada", "scale", "1.15");
    accounts.set_pref("grace", "theme", "dark");
    let reopened = Accounts::load(path.clone());
    assert_eq!(reopened.pref("ada", "theme").as_deref(), Some("light"));
    assert_eq!(reopened.pref("ada", "scale").as_deref(), Some("1.15"));
    assert_eq!(reopened.pref("grace", "theme").as_deref(), Some("dark"));
    assert_eq!(reopened.pref("grace", "scale"), None);
    assert_eq!(reopened.current_pref("theme").as_deref(), Some("dark"), "Grace was created last");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn changing_a_password_requires_the_current_one() {
    let mut accounts = Accounts::memory(Vec::new(), None);
    accounts.create("Ada", "correct horse").unwrap();
    assert!(accounts.change_password("ada", "wrong", "a new password").is_err());
    assert!(accounts.change_password("ada", "correct horse", "tiny").is_err());
    assert!(accounts.change_password("ada", "correct horse", "correct horse").is_err());
    assert!(accounts.verify("ada", "correct horse").is_ok());
    accounts.change_password("ada", "correct horse", "a new password").unwrap();
    assert!(accounts.verify("ada", "correct horse").is_err());
    assert!(accounts.verify("ada", "a new password").is_ok());
}

#[test]
fn the_number_of_accounts_is_bounded_and_the_last_one_stays() {
    let mut accounts = Accounts::memory(Vec::new(), None);
    accounts.create("First", "correct horse").unwrap();
    assert!(accounts.remove("first", "correct horse").is_err(), "at least one account stays");
    for index in 1..MAX_ACCOUNTS {
        accounts.create(&format!("Person {index}"), "correct horse").unwrap();
    }
    assert_eq!(accounts.accounts.len(), MAX_ACCOUNTS);
    assert!(accounts.create("One too many", "correct horse").is_err());
    assert!(accounts.remove("person-1", "").is_err(), "an empty password does not skip verification");
    accounts.remove("person-1", "correct horse").unwrap();
    assert!(accounts.find("person-1").is_none());
}

#[test]
fn duplicate_names_are_refused_whatever_the_case() {
    let mut accounts = Accounts::memory(Vec::new(), None);
    accounts.create("Ada", "correct horse").unwrap();
    assert!(accounts.create("Ada", "correct horse").is_err());
    assert!(accounts.create("ada", "correct horse").is_err());
    assert_eq!(accounts.accounts.len(), 1);
    assert!(validate_name("Ada Lovelace").is_ok());
    assert!(validate_name("bad/name").is_err());
}

#[test]
fn an_account_without_a_password_unlocks_then_gets_one() {
    let mut accounts = Accounts::memory(
        vec![Account { id: "guest".into(), name: "Guest".into(), glyph: "G".into(), ..Account::default() }],
        Some("guest".into()),
    );
    accounts.sign_out();
    assert!(accounts.sign_in("guest", "anything").is_err());
    accounts.unlock_without_password("guest").unwrap();
    assert_eq!(accounts.current().map(|a| a.id.as_str()), Some("guest"));
    accounts.set_initial_password("guest", "now protected").unwrap();
    assert!(accounts.set_initial_password("guest", "silently reset").is_err(), "initial setup cannot overwrite an existing password");
    accounts.sign_out();
    assert!(accounts.sign_in("guest", "anything").is_err());
    assert!(accounts.sign_in("guest", "now protected").is_ok());
}

#[test]
fn an_account_manager_starts_empty_and_signed_in_on_nothing() {
    let path = temp("empty");
    let accounts = Accounts::load(path);
    assert!(accounts.accounts.is_empty());
    assert!(!accounts.needs_sign_in());
    assert!(accounts.current().is_none());
    assert_eq!(accounts.summary(), "No account yet");
}
