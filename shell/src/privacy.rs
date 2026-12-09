//! Security and privacy center (mission 48).
//!
//! The center reads the real state it can see: which permissions the Intelligence
//! Layer grants, what each registered action would need, and which local records
//! the shell keeps. It reports counts and facts, never a made-up "score", and it
//! does not claim that an operating-system sandbox exists where there is none.

use crate::intel::{Intel, Permission};

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub permission: Permission,
    pub granted: bool,
    pub awaiting: bool,
    pub actions: usize,
    pub sensitive: bool,
}

impl Row {
    pub fn state(&self) -> &'static str {
        if self.granted {
            "Allowed"
        } else if self.awaiting {
            "Waiting for you"
        } else {
            "Blocked"
        }
    }
}

#[derive(Clone, Debug)]
pub struct Privacy {
    pub clipboard_history: bool,
    pub activity_recording: bool,
    pub terminal_history: bool,
    pub lock_on_idle: bool,
    pub idle_minutes: u32,
    pub notice: Option<String>,
}

impl Default for Privacy {
    fn default() -> Self {
        Self::new()
    }
}

impl Privacy {
    pub fn new() -> Self {
        Self { clipboard_history: true, activity_recording: true, terminal_history: true, lock_on_idle: false, idle_minutes: 10, notice: None }
    }

    pub fn rows(&self, intel: &Intel) -> Vec<Row> {
        Permission::ALL
            .into_iter()
            .map(|permission| Row {
                permission,
                granted: intel.grants.has(permission),
                awaiting: intel.grants.awaiting().contains(&permission),
                actions: intel.actions().iter().filter(|spec| spec.permissions.contains(&permission)).count(),
                sensitive: matches!(permission, Permission::Terminal | Permission::Clipboard | Permission::Extensions | Permission::System),
            })
            .collect()
    }

    pub fn set_permission(&mut self, intel: &mut Intel, permission: Permission, allow: bool) {
        intel.grants.resolve(permission, allow);
        self.notice = Some(format!("{} is now {}.", permission.label(), if allow { "allowed" } else { "blocked" }));
    }

    pub fn toggle(&mut self, field: &str) -> bool {
        match field {
            "clipboard" => {
                self.clipboard_history = !self.clipboard_history;
                true
            }
            "activity" => {
                self.activity_recording = !self.activity_recording;
                true
            }
            "terminal" => {
                self.terminal_history = !self.terminal_history;
                true
            }
            "idle_lock" => {
                self.lock_on_idle = !self.lock_on_idle;
                true
            }
            _ => false,
        }
    }

    pub fn cycle_idle(&mut self) {
        self.idle_minutes = match self.idle_minutes {
            5 => 10,
            10 => 15,
            15 => 30,
            _ => 5,
        };
    }

    pub fn warnings(&self, intel: &Intel) -> Vec<String> {
        let mut out = Vec::new();
        if intel.grants.has(Permission::Terminal) {
            out.push("Terminal actions can start commands on this computer.".into());
        }
        if !self.clipboard_history {
            out.push("Clipboard history is off; nothing you copy is kept by Aether.".into());
        }
        if intel.grants.has(Permission::Extensions) {
            out.push("Extensions may be added or removed from the Hub.".into());
        }
        if !self.lock_on_idle {
            out.push("The desktop does not lock itself when you step away.".into());
        }
        out
    }

    pub fn status(&self, intel: &Intel) -> String {
        let rows = self.rows(intel);
        let allowed = rows.iter().filter(|row| row.granted).count();
        let blocked = rows.len() - allowed;
        format!(
            "{allowed} of {} permissions allowed · {} blocked · clipboard history {} · activity {}",
            rows.len(),
            blocked,
            if self.clipboard_history { "on" } else { "off" },
            if self.activity_recording { "on" } else { "off" }
        )
    }

    pub fn render(&self) -> String {
        format!(
            "# Aether privacy\nclipboard_history|{}\nactivity_recording|{}\nterminal_history|{}\nlock_on_idle|{}\nidle_minutes|{}\n",
            self.clipboard_history, self.activity_recording, self.terminal_history, self.lock_on_idle, self.idle_minutes
        )
    }

    pub fn parse(text: &str) -> Self {
        let mut privacy = Privacy::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('|') else { continue };
            match key {
                "clipboard_history" => privacy.clipboard_history = value == "true",
                "activity_recording" => privacy.activity_recording = value == "true",
                "terminal_history" => privacy.terminal_history = value == "true",
                "lock_on_idle" => privacy.lock_on_idle = value == "true",
                "idle_minutes" => privacy.idle_minutes = value.parse().unwrap_or(10).clamp(1, 120),
                _ => {}
            }
        }
        privacy
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intel::ActionSpec;

    fn intel() -> Intel {
        let mut intel = Intel::new();
        intel.register(ActionSpec::new("window.close", "Close", "windows").needs(&[Permission::Windows])).unwrap();
        intel.register(ActionSpec::new("terminal.run", "Run", "terminal").needs(&[Permission::Terminal])).unwrap();
        intel
    }

    #[test]
    fn rows_reflect_the_real_grants_and_action_counts() {
        let mut intel = intel();
        intel.grants.revoke(Permission::Terminal);
        let privacy = Privacy::new();
        let rows = privacy.rows(&intel);
        assert_eq!(rows.len(), Permission::ALL.len());
        let terminal = rows.iter().find(|row| row.permission == Permission::Terminal).unwrap();
        assert!(!terminal.granted);
        assert!(terminal.sensitive);
        assert_eq!(terminal.actions, 1);
        assert_eq!(terminal.state(), "Blocked");
        let windows = rows.iter().find(|row| row.permission == Permission::Windows).unwrap();
        assert!(windows.granted);
        assert_eq!(windows.state(), "Allowed");
    }

    #[test]
    fn granting_and_revoking_is_immediate() {
        let mut intel = intel();
        let mut privacy = Privacy::new();
        privacy.set_permission(&mut intel, Permission::Terminal, false);
        assert!(!intel.grants.has(Permission::Terminal));
        assert!(privacy.notice.clone().unwrap().contains("blocked"));
        privacy.set_permission(&mut intel, Permission::Terminal, true);
        assert!(intel.grants.has(Permission::Terminal));
    }

    #[test]
    fn warnings_name_real_exposures() {
        let intel = intel();
        let privacy = Privacy::new();
        let warnings = privacy.warnings(&intel);
        assert!(warnings.iter().any(|warning| warning.contains("Terminal")));
        assert!(warnings.iter().any(|warning| warning.contains("lock")));
        assert!(!privacy.status(&intel).contains("score"));
    }

    #[test]
    fn toggles_and_state_round_trip() {
        let mut privacy = Privacy::new();
        assert!(privacy.toggle("clipboard"));
        assert!(!privacy.clipboard_history);
        assert!(!privacy.toggle("nope"));
        privacy.cycle_idle();
        assert_eq!(privacy.idle_minutes, 15);
        let back = Privacy::parse(&privacy.render());
        assert!(!back.clipboard_history);
        assert_eq!(back.idle_minutes, 15);
        assert!(back.activity_recording);
    }
}
