//! Visual user profiles (mission 46).
//!
//! A profile is a bundle of appearance choices: a theme recipe, a wallpaper, a
//! scale, dock placement and an optional shortcut set. This is a *preference*
//! profile, not an operating-system account. The shell never claims that files
//! or applications are isolated between profiles, because they are not.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct UserProfile {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    pub recipe: String,
    pub wallpaper: String,
    pub text_scale: f32,
    pub dock_position: String,
    pub dock_style: String,
    pub dock_size: String,
    /// Rendered shortcut set, applied through the normal shortcut parser.
    pub shortcuts: Option<String>,
    /// A focus profile that starts with this profile, if any.
    pub focus: Option<String>,
}

impl UserProfile {
    pub fn new(id: &str, name: &str, recipe: &str, wallpaper: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            builtin: false,
            recipe: recipe.into(),
            wallpaper: wallpaper.into(),
            text_scale: 1.0,
            dock_position: "bottom".into(),
            dock_style: "floating".into(),
            dock_size: "expanded".into(),
            shortcuts: None,
            focus: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Effects {
    pub profile: String,
    pub name: String,
    pub recipe: String,
    pub wallpaper: String,
    pub text_scale: f32,
    pub dock_position: String,
    pub dock_style: String,
    pub dock_size: String,
    pub shortcuts: Option<String>,
    pub focus: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Profiles {
    profiles: Vec<UserProfile>,
    active: String,
    pub notice: Option<String>,
}

impl Default for Profiles {
    fn default() -> Self {
        Self::new()
    }
}

impl Profiles {
    pub fn new() -> Self {
        let profiles = vec![
            UserProfile { builtin: true, ..UserProfile::new("daylight", "Daylight", "quiet", "flow") },
            UserProfile { builtin: true, focus: Some("deep-work".into()), ..UserProfile::new("evening", "Evening", "ember", "dusk") },
            UserProfile { builtin: true, text_scale: 1.1, dock_style: "taskbar".into(), ..UserProfile::new("reading", "Reading", "study", "meadow") },
        ];
        Self { profiles, active: "daylight".into(), notice: None }
    }

    pub fn profiles(&self) -> &[UserProfile] {
        &self.profiles
    }

    pub fn active(&self) -> &UserProfile {
        self.profiles.iter().find(|profile| profile.id == self.active).unwrap_or(&self.profiles[0])
    }

    pub fn active_id(&self) -> &str {
        &self.active
    }

    pub fn get(&self, id: &str) -> Option<&UserProfile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    pub fn create(&mut self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A profile needs a name.".into());
        }
        if self.profiles.len() >= 12 {
            return Err("This build keeps up to 12 profiles.".into());
        }
        let id = crate::focus::slug(name);
        if self.get(&id).is_some() {
            return Err(format!("\"{name}\" already exists."));
        }
        let mut profile = self.active().clone();
        profile.id = id.clone();
        profile.name = name.chars().take(32).collect();
        profile.builtin = false;
        self.profiles.push(profile);
        Ok(id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        if self.get(id).map(|profile| profile.builtin).unwrap_or(true) {
            return false;
        }
        let before = self.profiles.len();
        self.profiles.retain(|profile| profile.id != id);
        if self.active == id {
            self.active = "daylight".into();
        }
        before != self.profiles.len()
    }

    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A profile needs a name.".into());
        }
        match self.profiles.iter_mut().find(|profile| profile.id == id) {
            Some(profile) if !profile.builtin => {
                profile.name = name.chars().take(32).collect();
                Ok(())
            }
            Some(_) => Err("Built-in profiles keep their names.".into()),
            None => Err("That profile is gone.".into()),
        }
    }

    pub fn activate(&mut self, id: &str) -> Result<Effects, String> {
        let profile = self.get(id).cloned().ok_or_else(|| format!("No profile called \"{id}\"."))?;
        self.active = id.into();
        self.notice = Some(format!("{} is active.", profile.name));
        Ok(Effects {
            profile: profile.id,
            name: profile.name,
            recipe: profile.recipe,
            wallpaper: profile.wallpaper,
            text_scale: profile.text_scale,
            dock_position: profile.dock_position,
            dock_style: profile.dock_style,
            dock_size: profile.dock_size,
            shortcuts: profile.shortcuts,
            focus: profile.focus,
        })
    }

    /// Copy the current appearance into a profile.
    pub fn capture(&mut self, id: &str, values: BTreeMap<String, String>) -> bool {
        let Some(profile) = self.profiles.iter_mut().find(|profile| profile.id == id) else { return false };
        if let Some(value) = values.get("recipe") {
            profile.recipe = value.clone();
        }
        if let Some(value) = values.get("wallpaper") {
            profile.wallpaper = value.clone();
        }
        if let Some(value) = values.get("text_scale").and_then(|value| value.parse().ok()) {
            profile.text_scale = value;
        }
        if let Some(value) = values.get("dock_position") {
            profile.dock_position = value.clone();
        }
        true
    }

    pub fn isolation_note() -> &'static str {
        "Profiles change appearance and preferences. They are not operating-system accounts: files, applications and permissions stay shared."
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether visual profiles (not OS accounts)\n# id|name|recipe|wallpaper|type|dock|style|size|focus|active\n");
        for profile in &self.profiles {
            out.push_str(&format!(
                "{}|{}|{}|{}|{:.2}|{}|{}|{}|{}|{}\n",
                profile.id,
                profile.name.replace('|', "/"),
                profile.recipe,
                profile.wallpaper,
                profile.text_scale,
                profile.dock_position,
                profile.dock_style,
                profile.dock_size,
                profile.focus.clone().unwrap_or_default(),
                if profile.id == self.active { "yes" } else { "no" }
            ));
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut profiles = Profiles::new();
        let mut custom = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 10 {
                continue;
            }
            let mut profile = UserProfile::new(parts[0], parts[1], parts[2], parts[3]);
            profile.text_scale = parts[4].parse::<f32>().unwrap_or(1.0).clamp(0.85, 1.4);
            profile.dock_position = parts[5].into();
            profile.dock_style = parts[6].into();
            profile.dock_size = parts[7].into();
            profile.focus = if parts[8].is_empty() { None } else { Some(parts[8].into()) };
            if let Some(existing) = profiles.profiles.iter_mut().find(|existing| existing.id == profile.id) {
                profile.builtin = existing.builtin;
                *existing = profile;
            } else {
                custom.push(profile);
            }
            if parts[9] == "yes" {
                profiles.active = parts[0].into();
            }
        }
        profiles.profiles.extend(custom);
        if profiles.get(&profiles.active).is_none() {
            profiles.active = "daylight".into();
        }
        profiles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_are_distinct_and_usable() {
        let profiles = Profiles::new();
        assert_eq!(profiles.profiles().len(), 3);
        assert!(profiles.profiles().iter().all(|profile| profile.builtin));
        assert_eq!(profiles.active().id, "daylight");
    }

    #[test]
    fn activation_reports_every_effect() {
        let mut profiles = Profiles::new();
        let effects = profiles.activate("reading").unwrap();
        assert_eq!(effects.recipe, "study");
        assert_eq!(effects.wallpaper, "meadow");
        assert!((effects.text_scale - 1.1).abs() < 0.01);
        assert_eq!(effects.dock_style, "taskbar");
        assert!(profiles.activate("missing").is_err());
        let evening = profiles.activate("evening").unwrap();
        assert_eq!(evening.focus.as_deref(), Some("deep-work"));
    }

    #[test]
    fn custom_profiles_copy_the_current_look_and_are_validated() {
        let mut profiles = Profiles::new();
        assert!(profiles.create("").is_err());
        let id = profiles.create("Studio").unwrap();
        assert_eq!(profiles.get(&id).unwrap().recipe, "quiet");
        assert!(profiles.create("Studio").is_err());
        profiles.rename(&id, "Atelier").unwrap();
        assert_eq!(profiles.get(&id).unwrap().name, "Atelier");
        assert!(profiles.rename("daylight", "x").is_err());
        assert!(!profiles.remove("daylight"));
        assert!(profiles.remove(&id));
    }

    #[test]
    fn capture_updates_a_profile_from_live_values() {
        let mut profiles = Profiles::new();
        let id = profiles.create("Mine").unwrap();
        let mut values = BTreeMap::new();
        values.insert("recipe".to_string(), "mint".to_string());
        values.insert("wallpaper".to_string(), "dusk".to_string());
        values.insert("text_scale".to_string(), "1.2".to_string());
        assert!(profiles.capture(&id, values));
        let profile = profiles.get(&id).unwrap();
        assert_eq!(profile.recipe, "mint");
        assert_eq!(profile.wallpaper, "dusk");
        assert!((profile.text_scale - 1.2).abs() < 0.01);
        assert!(!profiles.capture("missing", BTreeMap::new()));
    }

    #[test]
    fn state_survives_a_round_trip() {
        let mut profiles = Profiles::new();
        profiles.create("Studio").unwrap();
        profiles.activate("reading").unwrap();
        let text = profiles.render();
        let back = Profiles::parse(&text);
        assert_eq!(back.profiles().len(), 4);
        assert_eq!(back.active_id(), "reading");
        assert!(back.get("studio").is_some());
        assert!(back.get("studio").unwrap().builtin == false);
        assert!(Profiles::isolation_note().contains("not operating-system accounts"));
    }
}
