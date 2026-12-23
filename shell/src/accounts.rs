//! Local accounts for AetherOS.
//!
//! An account is a name, an avatar, a password and a small set of preferences.
//! Everything stays on this machine: there is no cloud account, no remote
//! sign-in and no sign-up into another service. The file is
//! `<config>/aether/accounts/accounts.json` and it is written whenever a
//! decision changes, so the people on this computer survive a reboot.
//!
//! The password is never stored. A per-account random salt and a repeated
//! SHA-256 digest are stored instead; the salt comes from the clock, the
//! process id and a counter, which is enough to make two equal passwords hash
//! differently but is not a cryptographic random source. Aether does not
//! claim more than that.
//!
//! This manager is separate from the system login (`auth.rs`, PAM). It owns
//! the people the shell shows, their avatars and their preferences; it does
//! not change the operating system password.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_ACCOUNTS: usize = 8;
pub const MIN_PASSWORD: usize = 8;
pub const MAX_PASSWORD: usize = 64;
pub const MAX_NAME: usize = 32;
/// Avatar tile colours, as indices into the theme's `app-*` tokens. The UI
/// resolves them, so this module never holds a colour.
pub const AVATAR_TILES: usize = 6;
const HASH_ROUNDS: u32 = 20_000;

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// One local account. Fields have defaults so an older file still loads.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Account {
    pub id: String,
    pub name: String,
    /// One or two characters drawn inside the avatar. It starts as the first
    /// letter of the name and the person may keep it.
    pub glyph: String,
    /// Index into `AVATAR_TILES`.
    pub avatar: u8,
    pub salt: String,
    pub hash: String,
    pub rounds: u32,
    pub created: u64,
    pub last_sign_in: u64,
    /// Per-user preferences: `theme`, `scale`, `wallpaper`, and any later key.
    pub prefs: BTreeMap<String, String>,
}

impl Default for Account {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            glyph: "A".into(),
            avatar: 0,
            salt: String::new(),
            hash: String::new(),
            rounds: HASH_ROUNDS,
            created: 0,
            last_sign_in: 0,
            prefs: BTreeMap::new(),
        }
    }
}

impl Account {
    pub fn glyph_or_letter(&self) -> String {
        let glyph = self.glyph.trim();
        if glyph.is_empty() {
            first_letter(&self.name)
        } else {
            glyph.chars().take(2).collect()
        }
    }

    pub fn has_password(&self) -> bool {
        !self.hash.is_empty() && !self.salt.is_empty()
    }

    /// Read one preference with a fallback.
    pub fn pref(&self, key: &str) -> Option<&str> {
        self.prefs.get(key).map(String::as_str)
    }

    pub fn pref_or<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.pref(key).unwrap_or(fallback)
    }
}

/// A password-free account record for drawing a chosen avatar before
/// the account exists. It is never inserted into or saved by the account store.
pub fn avatar_preview(name: &str, tile: u8) -> Account {
    Account {
        name: name.to_string(),
        glyph: first_letter(name),
        avatar: tile % AVATAR_TILES as u8,
        ..Account::default()
    }
}

fn first_letter(name: &str) -> String {
    name.trim()
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "A".into())
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_whitespace() || ch == '-' || ch == '_' || ch == '.' {
            if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "account".into()
    } else {
        out
    }
}

/// Check a display name: 1 to 32 characters, letters, digits, spaces, `_`,
/// `-` and `.`. No control characters, so a name cannot break the file.
pub fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter a name for the account.".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("Use at most {MAX_NAME} characters for the name."));
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '_' || c == '-' || c == '.')
    {
        return Err("Use letters, digits, spaces, `_`, `-` or `.` in the name.".into());
    }
    Ok(name.to_string())
}

pub fn validate_password(password: &str) -> Result<(), String> {
    let count = password.chars().count();
    if count < MIN_PASSWORD {
        return Err(format!("Use at least {MIN_PASSWORD} characters for the password."));
    }
    if count > MAX_PASSWORD {
        return Err(format!("Keep the password under {MAX_PASSWORD} characters."));
    }
    Ok(())
}

fn salt_for(name: &str) -> String {
    // Not a CSPRNG. It mixes independent sources so that two accounts with the
    // same password do not share a digest.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tick = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let mut hasher = Sha256::new();
    hasher.update(nanos.to_le_bytes());
    hasher.update(pid.to_le_bytes());
    hasher.update(tick.to_le_bytes());
    hasher.update(name.as_bytes());
    hasher.update(format!("{:p}", &tick).as_bytes());
    hex::encode(&hasher.finalize()[..16])
}

/// Repeated SHA-256 over salt, password and the previous digest.
pub fn hash_password(password: &str, salt_hex: &str, rounds: u32) -> String {
    let salt = hex::decode(salt_hex).unwrap_or_default();
    let rounds = rounds.max(1);
    let mut hasher = Sha256::new();
    hasher.update(&salt);
    hasher.update(password.as_bytes());
    let mut digest = hasher.finalize().to_vec();
    for _ in 1..rounds {
        let mut hasher = Sha256::new();
        hasher.update(&digest);
        hasher.update(&salt);
        hasher.update(password.as_bytes());
        digest = hasher.finalize().to_vec();
    }
    hex::encode(digest)
}

fn same(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn choose_avatar(name: &str) -> u8 {
    let mut sum = 0u32;
    for ch in name.chars() {
        sum = sum.wrapping_add(ch as u32);
    }
    (sum % AVATAR_TILES as u32) as u8
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    accounts: Vec<Account>,
    active: Option<String>,
    signed_out: bool,
}

/// The account manager.
#[derive(Clone, Debug)]
pub struct Accounts {
    pub accounts: Vec<Account>,
    /// The account in use, if one is running.
    pub active: Option<String>,
    /// True after a sign-out or a switch: the sign-in screen is shown.
    pub signed_out: bool,
    pub notice: Option<String>,
    pub error: Option<String>,
    path: PathBuf,
}

impl Default for Accounts {
    fn default() -> Self {
        Self::load(default_path())
    }
}

impl Accounts {
    pub fn load(path: PathBuf) -> Self {
        let stored = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<Stored>(&text).ok())
            .unwrap_or_default();
        let active = stored
            .active
            .filter(|id| stored.accounts.iter().any(|account| &account.id == id))
            .or_else(|| stored.accounts.first().map(|account| account.id.clone()));
        // An empty list has nobody to sign in, so it is not "signed out".
        let signed_out = stored.signed_out && !stored.accounts.is_empty();
        Self { accounts: stored.accounts, active, signed_out, notice: None, error: None, path }
    }

    /// Build a manager over a list, with no file behind it. Used by tests and
    /// by the first-run wizard on a live session.
    pub fn memory(accounts: Vec<Account>, active: Option<String>) -> Self {
        let active = active.or_else(|| accounts.first().map(|account| account.id.clone()));
        Self { accounts, active, signed_out: false, notice: None, error: None, path: PathBuf::new() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn save(&self) -> Result<(), String> {
        if self.path.as_os_str().is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        let stored = Stored { accounts: self.accounts.clone(), active: self.active.clone(), signed_out: self.signed_out };
        let text = serde_json::to_string_pretty(&stored).map_err(|error| error.to_string())?;
        std::fs::write(&self.path, text).map_err(|error| format!("{}: {error}", self.path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn find(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|account| account.id == id)
    }

    pub fn find_by_name(&self, name: &str) -> Option<&Account> {
        let name = name.trim().to_lowercase();
        self.accounts.iter().find(|account| account.name.to_lowercase() == name)
    }

    /// The account running now. `None` while signed out.
    pub fn current(&self) -> Option<&Account> {
        if self.signed_out {
            return None;
        }
        self.active.as_deref().and_then(|id| self.find(id))
    }

    pub fn current_mut(&mut self) -> Option<&mut Account> {
        if self.signed_out {
            return None;
        }
        let id = self.active.clone()?;
        self.accounts.iter_mut().find(|account| account.id == id)
    }

    pub fn needs_sign_in(&self) -> bool {
        !self.accounts.is_empty() && self.signed_out
    }

    /// Create an account and sign it in. The name must be unique.
    pub fn create(&mut self, name: &str, password: &str) -> Result<Account, String> {
        let name = validate_name(name)?;
        validate_password(password)?;
        if self.accounts.len() >= MAX_ACCOUNTS {
            return Err(format!("This computer keeps up to {MAX_ACCOUNTS} accounts."));
        }
        if self.find_by_name(&name).is_some() {
            return Err(format!("\"{name}\" already has an account on this computer."));
        }
        let mut id = slug(&name);
        let mut suffix = 2;
        while self.find(&id).is_some() {
            id = format!("{}-{suffix}", slug(&name));
            suffix += 1;
        }
        let salt = salt_for(&name);
        let account = Account {
            id: id.clone(),
            name: name.clone(),
            glyph: first_letter(&name),
            avatar: choose_avatar(&name),
            salt: salt.clone(),
            hash: hash_password(password, &salt, HASH_ROUNDS),
            rounds: HASH_ROUNDS,
            created: now(),
            last_sign_in: now(),
            prefs: BTreeMap::new(),
        };
        self.accounts.push(account.clone());
        self.active = Some(id);
        self.signed_out = false;
        self.error = None;
        self.notice = Some(format!("{name} is ready on this computer."));
        let _ = self.save();
        Ok(account)
    }

    /// Check a password without changing any state.
    pub fn verify(&self, id: &str, password: &str) -> Result<(), String> {
        let account = self.find(id).ok_or_else(|| "That account is not on this computer.".to_string())?;
        if !account.has_password() {
            return Err("This account has no password yet.".into());
        }
        if password.is_empty() {
            return Err("Enter the password.".into());
        }
        let candidate = hash_password(password, &account.salt, account.rounds.max(1));
        if same(&candidate, &account.hash) {
            Ok(())
        } else {
            Err("That password does not match this account.".into())
        }
    }

    pub fn sign_in(&mut self, id: &str, password: &str) -> Result<(), String> {
        self.verify(id, password)?;
        let at = now();
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.last_sign_in = at;
        }
        self.active = Some(id.to_string());
        self.signed_out = false;
        self.error = None;
        self.notice = None;
        let _ = self.save();
        Ok(())
    }

    pub fn sign_out(&mut self) {
        self.signed_out = true;
        self.error = None;
        let _ = self.save();
    }

    /// Sign in without a password: only for an account that has none yet.
    pub fn unlock_without_password(&mut self, id: &str) -> Result<(), String> {
        let account = self.find(id).ok_or_else(|| "That account is not on this computer.".to_string())?;
        if account.has_password() {
            return Err("This account has a password. Enter it.".into());
        }
        self.active = Some(id.to_string());
        self.signed_out = false;
        let _ = self.save();
        Ok(())
    }

    pub fn change_password(&mut self, id: &str, current: &str, new: &str) -> Result<(), String> {
        validate_password(new)?;
        self.verify(id, current)?;
        if current == new {
            return Err("The new password is the same as the current one.".into());
        }
        let salt = salt_for(id);
        let hash = hash_password(new, &salt, HASH_ROUNDS);
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.salt = salt;
            account.rounds = HASH_ROUNDS;
            account.hash = hash;
        }
        self.notice = Some("Password changed.".into());
        self.error = None;
        let _ = self.save();
        Ok(())
    }

    /// Set the password of an account that has none (the first-run case).
    pub fn set_initial_password(&mut self, id: &str, new: &str) -> Result<(), String> {
        validate_password(new)?;
        let account = self.find(id).ok_or_else(|| "That account is not on this computer.".to_string())?;
        if account.has_password() {
            return Err("This account already has a password. Use change_password instead.".into());
        }
        let salt = salt_for(id);
        let hash = hash_password(new, &salt, HASH_ROUNDS);
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.salt = salt;
            account.rounds = HASH_ROUNDS;
            account.hash = hash;
        }
        let _ = self.save();
        Ok(())
    }

    /// Keep the local profile digest in step with a password the OS or PAM
    /// has already verified (first-run setup). Not for ordinary password
    /// changes, which must use `change_password`.
    pub(crate) fn sync_verified_password(&mut self, id: &str, new: &str) -> Result<(), String> {
        validate_password(new)?;
        if self.find(id).is_none() {
            return Err("That account is not on this computer.".into());
        }
        let salt = salt_for(id);
        let hash = hash_password(new, &salt, HASH_ROUNDS);
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.salt = salt;
            account.rounds = HASH_ROUNDS;
            account.hash = hash;
        }
        let _ = self.save();
        Ok(())
    }

    pub fn set_avatar(&mut self, id: &str, tile: u8) {
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.avatar = tile % AVATAR_TILES as u8;
        }
        let _ = self.save();
    }

    pub fn set_glyph(&mut self, id: &str, glyph: &str) {
        let glyph: String = glyph.trim().chars().take(2).collect();
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.glyph = if glyph.is_empty() { first_letter(&account.name) } else { glyph };
        }
        let _ = self.save();
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        let name = validate_name(name)?;
        if self.accounts.iter().any(|account| account.id != id && account.name.eq_ignore_ascii_case(&name)) {
            return Err(format!("\"{name}\" already has an account on this computer."));
        }
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.name = name;
        }
        let _ = self.save();
        Ok(())
    }

    /// Remove an account. The last account cannot be removed, and a password
    /// is required for every other one.
    pub fn remove(&mut self, id: &str, password: &str) -> Result<(), String> {
        if self.accounts.len() <= 1 {
            return Err("This computer needs at least one account.".into());
        }
        let account = self.find(id).ok_or_else(|| "That account is not on this computer.".to_string())?;
        if account.has_password() {
            self.verify(id, password)?;
        }
        self.accounts.retain(|account| account.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.accounts.first().map(|account| account.id.clone());
            self.signed_out = true;
        }
        let _ = self.save();
        Ok(())
    }

    pub fn set_pref(&mut self, id: &str, key: &str, value: &str) {
        if let Some(account) = self.accounts.iter_mut().find(|account| account.id == id) {
            account.prefs.insert(key.to_string(), value.to_string());
        }
        let _ = self.save();
    }

    pub fn pref(&self, id: &str, key: &str) -> Option<String> {
        self.find(id).and_then(|account| account.pref(key).map(str::to_string))
    }

    pub fn current_pref(&self, key: &str) -> Option<String> {
        self.current().and_then(|account| account.pref(key).map(str::to_string))
    }

    /// The person who should be signed in on start: the saved active account,
    /// or the most recently used one.
    pub fn resume(&self) -> Option<&Account> {
        if let Some(account) = self.current() {
            return Some(account);
        }
        self.accounts.iter().max_by_key(|account| account.last_sign_in)
    }

    pub fn summary(&self) -> String {
        match self.current() {
            Some(account) => format!("{} · {} account{} on this computer", account.name, self.accounts.len(), if self.accounts.len() == 1 { "" } else { "s" }),
            None if self.accounts.is_empty() => "No account yet".into(),
            None => format!("Signed out · {} accounts", self.accounts.len()),
        }
    }
}

/// `<config>/aether/accounts/accounts.json`, with an override for tests.
pub fn default_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("AETHER_ACCOUNTS") {
        if !explicit.is_empty() {
            return PathBuf::from(explicit);
        }
    }
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::var("HOME").map(|home| PathBuf::from(home).join(".config")).unwrap_or_else(|_| PathBuf::from(".config")));
    base.join("aether/accounts/accounts.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("aether-accounts-{}-{tag}.json", std::process::id()))
    }

    #[test]
    fn names_are_validated() {
        assert!(validate_name("").is_err());
        assert!(validate_name("   ").is_err());
        assert!(validate_name("bad\\name").is_err());
        assert_eq!(validate_name("  Ada Lovelace ").unwrap(), "Ada Lovelace");
        assert!(validate_name(&"x".repeat(33)).is_err());
    }

    #[test]
    fn password_hashes_are_salted_and_never_stored() {
        let mut accounts = Accounts::memory(Vec::new(), None);
        accounts.create("Ada", "correct horse").unwrap();
        accounts.create("Grace", "correct horse").unwrap();
        let ada = accounts.find("ada").unwrap();
        let grace = accounts.find("grace").unwrap();
        assert_ne!(ada.salt, grace.salt);
        assert_ne!(ada.hash, grace.hash);
        assert!(!ada.hash.contains("correct"));
        assert_eq!(ada.hash.len(), 64);
    }

    #[test]
    fn sign_in_checks_the_password() {
        let mut accounts = Accounts::memory(Vec::new(), None);
        let account = accounts.create("Ada", "correct horse").unwrap();
        assert!(accounts.verify(&account.id, "wrong horse").is_err());
        accounts.sign_out();
        assert!(accounts.current().is_none());
        assert!(accounts.sign_in(&account.id, "wrong horse").is_err());
        assert!(accounts.signed_out);
        accounts.sign_in(&account.id, "correct horse").unwrap();
        assert!(!accounts.signed_out);
        assert_eq!(accounts.current().map(|a| a.name.as_str()), Some("Ada"));
    }

    #[test]
    fn a_duplicate_name_is_refused() {
        let mut accounts = Accounts::memory(Vec::new(), None);
        accounts.create("Ada", "correct horse").unwrap();
        assert!(accounts.create("Ada", "another one").is_err());
        assert!(accounts.create("ada", "another one").is_err());
        assert_eq!(accounts.accounts.len(), 1);
    }

    #[test]
    fn changing_a_password_needs_the_current_one() {
        let mut accounts = Accounts::memory(Vec::new(), None);
        let account = accounts.create("Ada", "correct horse").unwrap();
        assert!(accounts.change_password(&account.id, "nope", "new password").is_err());
        assert!(accounts.change_password(&account.id, "correct horse", "short").is_err());
        accounts.change_password(&account.id, "correct horse", "new password").unwrap();
        assert!(accounts.verify(&account.id, "correct horse").is_err());
        assert!(accounts.verify(&account.id, "new password").is_ok());
    }

    #[test]
    fn preferences_belong_to_one_account() {
        let mut accounts = Accounts::memory(Vec::new(), None);
        let ada = accounts.create("Ada", "correct horse").unwrap();
        let grace = accounts.create("Grace", "another horse").unwrap();
        accounts.set_pref(&ada.id, "theme", "light");
        accounts.set_pref(&grace.id, "theme", "dark");
        assert_eq!(accounts.pref(&ada.id, "theme").as_deref(), Some("light"));
        assert_eq!(accounts.pref(&grace.id, "theme").as_deref(), Some("dark"));
        assert_eq!(accounts.current_pref("theme").as_deref(), Some("dark"));
    }

    #[test]
    fn accounts_persist_and_a_sign_out_survives_a_reload() {
        let path = temp_path("persist");
        let _ = std::fs::remove_file(&path);
        let mut accounts = Accounts::load(path.clone());
        accounts.create("Ada", "correct horse").unwrap();
        accounts.create("Grace", "another horse").unwrap();
        accounts.sign_out();
        let reloaded = Accounts::load(path.clone());
        assert_eq!(reloaded.accounts.len(), 2);
        assert_eq!(reloaded.active.as_deref(), Some("grace"));
        assert!(reloaded.signed_out);
        assert!(reloaded.needs_sign_in());
        assert!(reloaded.verify("ada", "correct horse").is_ok());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_last_account_cannot_be_removed() {
        let mut accounts = Accounts::memory(Vec::new(), None);
        let ada = accounts.create("Ada", "correct horse").unwrap();
        assert!(accounts.remove(&ada.id, "correct horse").is_err());
        let grace = accounts.create("Grace", "another horse").unwrap();
        assert!(accounts.remove(&grace.id, "wrong").is_err());
        assert!(accounts.remove(&grace.id, "").is_err(), "an empty password must not skip the check");
        assert_eq!(accounts.remove(&grace.id, "another horse"), Ok(()));
        assert_eq!(accounts.accounts.len(), 1);
        assert!(accounts.signed_out);
    }

    #[test]
    fn an_account_without_a_password_can_be_unlocked_but_not_created() {
        let mut accounts = Accounts::memory(
            vec![Account { id: "guest".into(), name: "Guest".into(), glyph: "G".into(), ..Account::default() }],
            Some("guest".into()),
        );
        accounts.sign_out();
        assert!(accounts.sign_in("guest", "anything").is_err());
        accounts.unlock_without_password("guest").unwrap();
        assert!(!accounts.signed_out);
        accounts.set_initial_password("guest", "now with password").unwrap();
        assert!(accounts.verify("guest", "now with password").is_ok());
        assert!(accounts.set_initial_password("guest", "another password").is_err());
        assert!(accounts.verify("guest", "now with password").is_ok());
    }

    #[test]
    fn avatars_wrap_inside_the_tile_list() {
        let mut accounts = Accounts::memory(Vec::new(), None);
        let ada = accounts.create("Ada", "correct horse").unwrap();
        assert!(ada.avatar < AVATAR_TILES as u8);
        accounts.set_avatar(&ada.id, 9);
        assert_eq!(accounts.find(&ada.id).unwrap().avatar, (9 % AVATAR_TILES) as u8);
    }

    #[test]
    fn account_names_and_ids_are_separate() {
        let mut accounts = Accounts::memory(Vec::new(), None);
        let ada = accounts.create("Ada Lovelace", "correct horse").unwrap();
        assert_eq!(ada.id, "ada-lovelace");
        assert_eq!(ada.glyph, "A");
        accounts.rename(&ada.id, "Ada L").unwrap();
        assert_eq!(accounts.find("ada-lovelace").unwrap().name, "Ada L");
        assert!(accounts.rename(&ada.id, "").is_err());
    }
}
