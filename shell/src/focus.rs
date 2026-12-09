//! Focus modes (mission 41): named profiles that change several settings at
//! once, plus rules that switch them automatically.
//!
//! The engine decides what a profile *asks for*; the shell applies it to the
//! real notification store, theme, volume and windows. That keeps the rules
//! testable and prevents a second source of truth for those settings.

use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notifications {
    All,
    Important,
    None,
}

impl Notifications {
    pub fn key(self) -> &'static str {
        match self {
            Notifications::All => "all",
            Notifications::Important => "important",
            Notifications::None => "none",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Notifications::All => "All notifications",
            Notifications::Important => "Only important ones",
            Notifications::None => "Silence them",
        }
    }
    pub fn parse(key: &str) -> Option<Self> {
        match key {
            "all" => Some(Notifications::All),
            "important" => Some(Notifications::Important),
            "none" => Some(Notifications::None),
            _ => None,
        }
    }
    fn next(self) -> Self {
        match self {
            Notifications::All => Notifications::Important,
            Notifications::Important => Notifications::None,
            Notifications::None => Notifications::All,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub detail: String,
    pub notifications: Notifications,
    /// "dark", "light" or None to leave the theme alone.
    pub mode: Option<String>,
    pub accent: Option<String>,
    pub volume: Option<f32>,
    /// Applications this profile wants open. None means "do not touch windows".
    pub open_apps: Option<Vec<String>>,
    pub desktop: Option<usize>,
}

impl Profile {
    fn new(id: &str, name: &str, detail: &str, notifications: Notifications) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            builtin: true,
            detail: detail.into(),
            notifications,
            mode: None,
            accent: None,
            volume: None,
            open_apps: None,
            desktop: None,
        }
    }
}

/// What the shell should change when a profile becomes active.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    pub profile: String,
    pub name: String,
    pub notifications: Option<Notifications>,
    pub mode: Option<String>,
    pub accent: Option<String>,
    pub volume: Option<f32>,
    pub open_apps: Option<Vec<String>>,
    pub desktop: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Trigger {
    Startup,
    AppOpened(String),
    Desktop(usize),
    Activated(String),
}

impl Trigger {
    pub fn text(&self) -> String {
        match self {
            Trigger::Startup => "start".into(),
            Trigger::AppOpened(app) => format!("app:{app}"),
            Trigger::Desktop(index) => format!("desktop:{index}"),
            Trigger::Activated(profile) => format!("profile:{profile}"),
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        if text == "start" {
            return Some(Trigger::Startup);
        }
        if let Some(rest) = text.strip_prefix("app:") {
            return Some(Trigger::AppOpened(rest.into()));
        }
        if let Some(rest) = text.strip_prefix("desktop:") {
            return rest.parse().ok().map(Trigger::Desktop);
        }
        text.strip_prefix("profile:").map(|rest| Trigger::Activated(rest.into()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub id: u64,
    pub trigger: Trigger,
    pub profile: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Focus {
    profiles: Vec<Profile>,
    active: Option<String>,
    rules: Vec<Rule>,
    next_rule: u64,
    pub notice: Option<String>,
}

impl Focus {
    pub fn new() -> Self {
        let mut focus = Self { profiles: Vec::new(), active: None, rules: Vec::new(), next_rule: 1, notice: None };
        focus.profiles.push(Profile {
            open_apps: Some(vec!["files".into(), "assistant".into(), "terminal".into()]),
            desktop: Some(0),
            ..Profile::new("deep-work", "Deep Work", "One desk, few windows, notifications held back.", Notifications::Important)
        });
        focus.profiles.push(Profile {
            open_apps: Some(vec!["files".into(), "terminal".into(), "dev".into(), "browser".into()]),
            volume: Some(0.55),
            ..Profile::new("development", "Development", "Editor, terminal and files; louder notifications.", Notifications::All)
        });
        focus.profiles.push(Profile {
            open_apps: Some(vec!["gaming".into(), "store".into()]),
            volume: Some(0.75),
            ..Profile::new("gaming", "Gaming", "Full volume, no interruptions.", Notifications::None)
        });
        focus.profiles.push(Profile {
            notifications: Notifications::All,
            ..Profile::new("personal", "Personal", "Everything on, windows untouched.", Notifications::All)
        });
        focus.profiles.push(Profile {
            open_apps: Some(vec!["files".into(), "assistant".into()]),
            mode: Some("light".into()),
            ..Profile::new("study", "Study", "A light desk for reading and notes.", Notifications::Important)
        });
        focus
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn active(&self) -> Option<&Profile> {
        self.active.as_ref().and_then(|id| self.profile(id))
    }

    pub fn active_id(&self) -> Option<&str> {
        self.active.as_deref()
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    pub fn profile_mut(&mut self, id: &str) -> Option<&mut Profile> {
        self.profiles.iter_mut().find(|profile| profile.id == id)
    }

    pub fn create(&mut self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A profile needs a name.".into());
        }
        if name.chars().count() > 32 {
            return Err("Profile names are limited to 32 characters.".into());
        }
        if self.profiles.len() >= 24 {
            return Err("This build keeps up to 24 profiles.".into());
        }
        let id = slug(name);
        if self.profile(&id).is_some() {
            return Err(format!("\"{name}\" already exists."));
        }
        self.profiles.push(Profile {
            open_apps: None,
            builtin: false,
            ..Profile::new(&id, name, "Your own profile.", Notifications::All)
        });
        Ok(id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let builtin = self.profile(id).map(|profile| profile.builtin).unwrap_or(true);
        if builtin {
            return false;
        }
        let before = self.profiles.len();
        self.profiles.retain(|profile| profile.id != id);
        self.rules.retain(|rule| rule.profile != id);
        if self.active_id() == Some(id) {
            self.active = None;
        }
        before != self.profiles.len()
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A profile needs a name.".into());
        }
        let profile = self.profile_mut(id).ok_or_else(|| "That profile is gone.".to_string())?;
        if profile.builtin {
            return Err("Built-in profiles keep their names.".into());
        }
        profile.name = name.chars().take(32).collect();
        Ok(())
    }

    pub fn activate(&mut self, id: &str) -> Result<Effects, String> {
        let profile = self.profile(id).cloned().ok_or_else(|| format!("No profile called \"{id}\"."))?;
        self.active = Some(id.to_string());
        self.notice = Some(format!("{} is active.", profile.name));
        Ok(Effects {
            profile: profile.id.clone(),
            name: profile.name.clone(),
            notifications: Some(profile.notifications),
            mode: profile.mode.clone(),
            accent: profile.accent.clone(),
            volume: profile.volume,
            open_apps: profile.open_apps.clone(),
            desktop: profile.desktop,
        })
    }

    pub fn deactivate(&mut self) -> Option<Effects> {
        let id = self.active.take()?;
        let name = self.profile(&id).map(|profile| profile.name.clone()).unwrap_or(id);
        self.notice = Some(format!("{name} is off. Settings stay as they are."));
        Some(Effects { profile: "none".into(), name, notifications: Some(Notifications::All), ..Default::default() })
    }

    pub fn cycle_notifications(&mut self, id: &str) -> Result<Notifications, String> {
        let profile = self.profile_mut(id).ok_or_else(|| "That profile is gone.".to_string())?;
        profile.notifications = profile.notifications.next();
        Ok(profile.notifications)
    }

    pub fn add_rule(&mut self, trigger: Trigger, profile: &str) -> Result<u64, String> {
        if self.profile(profile).is_none() {
            return Err("Choose an existing profile for the rule.".into());
        }
        if self.rules.len() >= 32 {
            return Err("This build keeps up to 32 rules.".into());
        }
        if self.rules.iter().any(|rule| rule.trigger == trigger) {
            return Err("A rule already watches that trigger.".into());
        }
        let id = self.next_rule;
        self.next_rule += 1;
        self.rules.push(Rule { id, trigger, profile: profile.into(), enabled: true });
        Ok(id)
    }

    pub fn remove_rule(&mut self, id: u64) -> bool {
        let before = self.rules.len();
        self.rules.retain(|rule| rule.id != id);
        before != self.rules.len()
    }

    pub fn toggle_rule(&mut self, id: u64) -> bool {
        if let Some(rule) = self.rules.iter_mut().find(|rule| rule.id == id) {
            rule.enabled = !rule.enabled;
            true
        } else {
            false
        }
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// The profile a rule asks for, if the trigger matches.
    pub fn match_startup(&self) -> Option<String> {
        self.match_trigger(&Trigger::Startup)
    }

    pub fn match_app(&self, app: &str) -> Option<String> {
        self.match_trigger(&Trigger::AppOpened(app.into()))
    }

    pub fn match_desktop(&self, index: usize) -> Option<String> {
        self.match_trigger(&Trigger::Desktop(index))
    }

    fn match_trigger(&self, trigger: &Trigger) -> Option<String> {
        self.rules
            .iter()
            .find(|rule| rule.enabled && &rule.trigger == trigger)
            .map(|rule| rule.profile.clone())
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether focus profiles\n# profile|name|notifications|mode|accent|volume|desktop|apps|active\n");
        for profile in &self.profiles {
            out.push_str(&format!(
                "{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
                profile.id,
                encode(&profile.name),
                profile.notifications.key(),
                profile.mode.clone().unwrap_or_default(),
                profile.accent.clone().unwrap_or_default(),
                profile.volume.map(|value| format!("{value:.2}")).unwrap_or_default(),
                profile.desktop.map(|value| value.to_string()).unwrap_or_default(),
                profile.open_apps.as_ref().map(|apps| apps.join(",")).unwrap_or_default(),
                if self.active_id() == Some(profile.id.as_str()) { "yes" } else { "no" },
            ));
        }
        out.push_str("# rule|trigger|profile|enabled\n");
        for rule in &self.rules {
            out.push_str(&format!("{}|{}|{}|{}\n", rule.id, rule.trigger.text(), rule.profile, if rule.enabled { "yes" } else { "no" }));
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut focus = Focus::new();
        let mut custom: Vec<Profile> = Vec::new();
        let mut rules: Vec<Rule> = Vec::new();
        let mut active: Option<String> = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() == 9 {
                let id = parts[0].to_string();
                let mut profile = if let Some(existing) = Focus::new().profile(&id).cloned() {
                    existing
                } else {
                    Profile {
                        open_apps: None,
                        builtin: false,
                        ..Profile::new(&id, &decode(parts[1]), "Your own profile.", Notifications::All)
                    }
                };
                profile.name = decode(parts[1]);
                profile.notifications = Notifications::parse(parts[2]).unwrap_or(Notifications::All);
                profile.mode = if parts[3].is_empty() { None } else { Some(parts[3].into()) };
                profile.accent = if parts[4].is_empty() { None } else { Some(parts[4].into()) };
                profile.volume = parts[5].parse().ok();
                profile.desktop = parts[6].parse().ok();
                profile.open_apps = if parts[7].is_empty() {
                    None
                } else {
                    Some(parts[7].split(',').filter(|app| !app.is_empty()).map(str::to_string).collect())
                };
                if parts[8] == "yes" {
                    active = Some(id.clone());
                }
                if focus.profile(&id).is_some() {
                    if let Some(slot) = focus.profile_mut(&id) {
                        *slot = profile;
                    }
                } else {
                    custom.push(profile);
                }
            } else if parts.len() == 4 {
                if let (Ok(id), Some(trigger)) = (parts[0].parse::<u64>(), Trigger::parse(parts[1])) {
                    rules.push(Rule { id, trigger, profile: parts[2].into(), enabled: parts[3] == "yes" });
                }
            }
        }
        for profile in custom {
            focus.profiles.push(profile);
        }
        if !rules.is_empty() {
            focus.next_rule = rules.iter().map(|rule| rule.id).max().unwrap_or(0) + 1;
            focus.rules = rules;
        }
        focus.active = active.filter(|id| focus.profile(id).is_some());
        focus
    }
}

fn encode(text: &str) -> String {
    text.replace('|', "\\p").replace('\n', "\\n")
}

fn decode(text: &str) -> String {
    text.replace("\\p", "|").replace("\\n", "\n")
}

pub fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "profile".into()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_exist_with_expected_effects() {
        let focus = Focus::new();
        assert_eq!(focus.profiles().len(), 5);
        let gaming = focus.profile("gaming").unwrap();
        assert_eq!(gaming.notifications, Notifications::None);
        assert_eq!(gaming.volume, Some(0.75));
        let deep = focus.profile("deep-work").unwrap();
        assert_eq!(deep.desktop, Some(0));
        assert!(deep.open_apps.as_ref().unwrap().contains(&"terminal".to_string()));
    }

    #[test]
    fn activation_returns_effects_and_can_be_switched() {
        let mut focus = Focus::new();
        let effects = focus.activate("study").unwrap();
        assert_eq!(effects.mode.as_deref(), Some("light"));
        assert_eq!(focus.active_id(), Some("study"));
        let off = focus.deactivate().unwrap();
        assert_eq!(off.notifications, Some(Notifications::All));
        assert!(focus.active().is_none());
        assert!(focus.activate("missing").is_err());
    }

    #[test]
    fn custom_profiles_are_validated_and_editable() {
        let mut focus = Focus::new();
        assert!(focus.create("").is_err());
        assert!(focus.create(&"x".repeat(40)).is_err());
        let id = focus.create("Night Shift").unwrap();
        assert_eq!(id, "night-shift");
        assert!(focus.create("night shift").is_err());
        focus.cycle_notifications(&id).unwrap();
        assert_eq!(focus.profile(&id).unwrap().notifications, Notifications::Important);
        focus.rename(&id, "Night").unwrap();
        assert_eq!(focus.profile(&id).unwrap().name, "Night");
        assert!(!focus.remove("gaming"));
        assert!(focus.remove(&id));
    }

    #[test]
    fn rules_follow_triggers_and_reject_duplicates() {
        let mut focus = Focus::new();
        let id = focus.add_rule(Trigger::AppOpened("gaming".into()), "gaming").unwrap();
        assert!(focus.add_rule(Trigger::AppOpened("gaming".into()), "personal").is_err());
        assert_eq!(focus.match_app("gaming").as_deref(), Some("gaming"));
        assert!(focus.match_app("files").is_none());
        focus.toggle_rule(id);
        assert!(focus.match_app("gaming").is_none());
        focus.toggle_rule(id);
        assert_eq!(focus.match_desktop(0), None);
        assert!(focus.add_rule(Trigger::Startup, "missing").is_err());
    }

    #[test]
    fn state_survives_a_round_trip() {
        let mut focus = Focus::new();
        focus.create("Night").unwrap();
        focus.add_rule(Trigger::Desktop(2), "night").unwrap();
        focus.activate("night").unwrap();
        let text = focus.render();
        let back = Focus::parse(&text);
        assert_eq!(back.profiles().len(), 6);
        assert_eq!(back.active_id(), Some("night"));
        assert_eq!(back.match_desktop(2).as_deref(), Some("night"));
        assert!(back.profile("development").unwrap().builtin);
        assert_eq!(back.profile("study").unwrap().mode.as_deref(), Some("light"));
    }
}
