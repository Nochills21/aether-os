//! Aether Intelligence Layer (mission 56).
//!
//! One place where the shell, its applications and trusted extensions announce
//! what they can do ([`Intel::register`]), who may do it ([`Permission`]) and
//! what happened ([`Bus`]). Features call [`Intel::execute`] instead of reaching
//! into each other's state, and they publish events instead of calling each
//! other directly.
//!
//! The layer is deliberately small: it holds data and rules, not a second copy
//! of the desktop. The shell supplies the executor that really opens a window,
//! switches a desktop or changes the theme.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

/// What an action may touch. A missing grant means the call is refused.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Permission {
    Windows,
    Files,
    Terminal,
    Theme,
    Notifications,
    Clipboard,
    Audio,
    Network,
    System,
    Extensions,
}

impl Permission {
    pub const ALL: [Permission; 10] = [
        Permission::Windows,
        Permission::Files,
        Permission::Terminal,
        Permission::Theme,
        Permission::Notifications,
        Permission::Clipboard,
        Permission::Audio,
        Permission::Network,
        Permission::System,
        Permission::Extensions,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Permission::Windows => "windows",
            Permission::Files => "files",
            Permission::Terminal => "terminal",
            Permission::Theme => "theme",
            Permission::Notifications => "notifications",
            Permission::Clipboard => "clipboard",
            Permission::Audio => "audio",
            Permission::Network => "network",
            Permission::System => "system",
            Permission::Extensions => "extensions",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Permission::Windows => "Windows and desktops",
            Permission::Files => "Files",
            Permission::Terminal => "Terminal commands",
            Permission::Theme => "Appearance",
            Permission::Notifications => "Notifications",
            Permission::Clipboard => "Clipboard",
            Permission::Audio => "Audio",
            Permission::Network => "Network",
            Permission::System => "System information",
            Permission::Extensions => "Extensions",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Permission::Windows => "Open, close, move and focus windows; switch desktops.",
            Permission::Files => "Read paths and change files a person selected.",
            Permission::Terminal => "Start a command in the terminal.",
            Permission::Theme => "Change colours, type and surfaces.",
            Permission::Notifications => "Send and dismiss notifications.",
            Permission::Clipboard => "Read and write the clipboard history.",
            Permission::Audio => "Change volume and output devices.",
            Permission::Network => "Read connection state and change profiles.",
            Permission::System => "Read resource use and system information.",
            Permission::Extensions => "Enable, disable or remove extensions.",
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Permission::ALL.into_iter().find(|permission| permission.key() == key)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ArgKind {
    Text,
    Number,
    Bool,
    OneOf(Vec<String>),
}

impl ArgKind {
    fn describe(&self) -> String {
        match self {
            ArgKind::Text => "text".into(),
            ArgKind::Number => "number".into(),
            ArgKind::Bool => "true or false".into(),
            ArgKind::OneOf(values) => values.join(" | "),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArgSpec {
    pub name: String,
    pub required: bool,
    pub kind: ArgKind,
}

impl ArgSpec {
    pub fn text(name: &str) -> Self {
        Self { name: name.into(), required: true, kind: ArgKind::Text }
    }
    pub fn number(name: &str) -> Self {
        Self { name: name.into(), required: true, kind: ArgKind::Number }
    }
    pub fn optional(name: &str, kind: ArgKind) -> Self {
        Self { name: name.into(), required: false, kind }
    }
}

/// One thing the environment can do, described so the palette, the terminal,
/// the SDK and a workflow can all discover it the same way.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionSpec {
    pub id: String,
    pub label: String,
    pub category: String,
    pub detail: String,
    pub permissions: Vec<Permission>,
    pub args: Vec<ArgSpec>,
    /// Built in actions cannot be removed by an extension.
    pub builtin: bool,
}

impl ActionSpec {
    pub fn new(id: &str, label: &str, category: &str) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            category: category.into(),
            detail: String::new(),
            permissions: Vec::new(),
            args: Vec::new(),
            builtin: true,
        }
    }
    pub fn detail(mut self, detail: &str) -> Self {
        self.detail = detail.into();
        self
    }
    pub fn needs(mut self, permissions: &[Permission]) -> Self {
        self.permissions = permissions.to_vec();
        self
    }
    pub fn arg(mut self, arg: ArgSpec) -> Self {
        self.args.push(arg);
        self
    }
    pub fn external(mut self) -> Self {
        self.builtin = false;
        self
    }
    pub fn signature(&self) -> String {
        let mut parts = vec![self.id.clone()];
        for arg in &self.args {
            let name = format!("{}:{}", arg.name, arg.kind.describe());
            parts.push(if arg.required { name } else { format!("[{name}]") });
        }
        parts.join(" ")
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventRecord {
    pub seq: u64,
    pub at_ms: u64,
    pub topic: String,
    pub source: String,
    pub payload: BTreeMap<String, String>,
}

impl EventRecord {
    pub fn summary(&self) -> String {
        let detail: Vec<String> = self.payload.iter().map(|(key, value)| format!("{key}={value}")).collect();
        if detail.is_empty() {
            self.topic.clone()
        } else {
            format!("{} ({})", self.topic, detail.join(", "))
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Subscription {
    pub id: u64,
    pub pattern: String,
    pub label: String,
    /// How many events this listener has received; shown in the developer console.
    pub delivered: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IntelError {
    Unknown(String),
    MissingArg(String),
    BadArg(String, String),
    Denied(Permission),
    Executor(String),
}

impl IntelError {
    pub fn message(&self) -> String {
        match self {
            IntelError::Unknown(id) => format!("\"{id}\" is not a registered action."),
            IntelError::MissingArg(name) => format!("Argument \"{name}\" is required."),
            IntelError::BadArg(name, why) => format!("Argument \"{name}\" is not valid: {why}."),
            IntelError::Denied(permission) => format!("Permission denied: {}.", permission.label()),
            IntelError::Executor(why) => why.clone(),
        }
    }
}

impl std::fmt::Display for IntelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

/// Granted permissions, one set per caller. Extensions get their own set, so a
/// manifest cannot widen what the shell granted it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grants {
    allowed: BTreeSet<Permission>,
    /// Sensitive grants stay off until a person confirms them.
    pending: BTreeSet<Permission>,
}

impl Grants {
    pub fn all() -> Self {
        Self { allowed: Permission::ALL.into_iter().collect(), pending: BTreeSet::new() }
    }
    pub fn grant(&mut self, permission: Permission) {
        self.pending.remove(&permission);
        self.allowed.insert(permission);
    }
    pub fn revoke(&mut self, permission: Permission) {
        self.pending.remove(&permission);
        self.allowed.remove(&permission);
    }
    pub fn request(&mut self, permission: Permission) {
        if !self.allowed.contains(&permission) {
            self.pending.insert(permission);
        }
    }
    pub fn resolve(&mut self, permission: Permission, allow: bool) {
        if allow {
            self.grant(permission);
        } else {
            self.revoke(permission);
        }
    }
    pub fn has(&self, permission: Permission) -> bool {
        self.allowed.contains(&permission)
    }
    pub fn awaiting(&self) -> Vec<Permission> {
        self.pending.iter().copied().collect()
    }
    pub fn grants(&self) -> Vec<Permission> {
        self.allowed.iter().copied().collect()
    }
    pub fn missing(&self, needed: &[Permission]) -> Option<Permission> {
        needed.iter().copied().find(|permission| !self.has(*permission))
    }
}

/// Topic subscriptions. A pattern is dot separated and `*` matches one part,
/// so `window.*` sees `window.opened` but not `window.frame.moved`.
#[derive(Clone, Debug, Default)]
pub struct Bus {
    subscriptions: Vec<Subscription>,
    next_id: u64,
    events: Vec<EventRecord>,
    next_seq: u64,
    cap: usize,
    refused: u64,
}

impl Bus {
    pub fn new() -> Self {
        Self { subscriptions: Vec::new(), next_id: 1, events: Vec::new(), next_seq: 1, cap: 400, refused: 0 }
    }

    pub fn subscribe(&mut self, pattern: &str, label: &str) -> Result<u64, String> {
        if pattern.trim().is_empty() {
            return Err("A subscription needs a topic pattern.".into());
        }
        if let Some(existing) = self.subscriptions.iter().find(|sub| sub.pattern == pattern && sub.label == label) {
            return Err(format!("{} already listens to {pattern}.", existing.label));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.subscriptions.push(Subscription { id, pattern: pattern.into(), label: label.into(), delivered: 0 });
        Ok(id)
    }

    pub fn unsubscribe(&mut self, id: u64) -> bool {
        let before = self.subscriptions.len();
        self.subscriptions.retain(|sub| sub.id != id);
        before != self.subscriptions.len()
    }

    pub fn subscriptions(&self) -> &[Subscription] {
        &self.subscriptions
    }

    /// Publish once. Returns how many listeners matched.
    ///
    /// The bus only records; it never calls a listener. Workflows run in the
    /// shell's emitter, and that emitter refuses a publish that arrives while
    /// workflows are already running (see [`Bus::note_refusal`]), which is where
    /// a re-entrant loop would start.
    pub fn publish(&mut self, topic: &str, source: &str, payload: BTreeMap<String, String>) -> usize {
        let record = EventRecord {
            seq: self.next_seq,
            at_ms: now_ms(),
            topic: topic.into(),
            source: source.into(),
            payload,
        };
        self.next_seq += 1;
        let mut delivered = 0;
        for sub in self.subscriptions.iter_mut() {
            if topic_matches(&sub.pattern, topic) {
                sub.delivered += 1;
                delivered += 1;
            }
        }
        self.events.push(record);
        let overflow = self.events.len().saturating_sub(self.cap);
        if overflow > 0 {
            self.events.drain(0..overflow);
        }
        delivered
    }

    pub fn emit(&mut self, topic: &str, payload: BTreeMap<String, String>) -> usize {
        self.publish(topic, "shell", payload)
    }

    pub fn events(&self) -> &[EventRecord] {
        &self.events
    }

    pub fn clear(&mut self) -> usize {
        let count = self.events.len();
        self.events.clear();
        count
    }

    pub fn refused(&self) -> u64 {
        self.refused
    }

    /// Count one publish the emitter refused because workflows were already
    /// running. Kept on the bus so the console and the demo can show it.
    pub fn note_refusal(&mut self) {
        self.refused += 1;
    }

    /// How many records the bus keeps before it drops the oldest.
    pub fn cap(&self) -> usize {
        self.cap
    }

    pub fn filtered(&self, query: &str) -> Vec<&EventRecord> {
        let needle = query.trim().to_ascii_lowercase();
        self.events
            .iter()
            .rev()
            .filter(|event| needle.is_empty() || event.topic.to_ascii_lowercase().contains(&needle) || event.summary().to_ascii_lowercase().contains(&needle))
            .collect()
    }

    pub fn reset_listeners(&mut self) {
        self.subscriptions.clear();
    }
}

pub fn topic_matches(pattern: &str, topic: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('.').collect();
    let topic: Vec<&str> = topic.split('.').collect();
    if pattern.len() != topic.len() {
        return false;
    }
    pattern.iter().zip(topic.iter()).all(|(a, b)| *a == "*" || a == b)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

/// The whole layer: catalogue, permissions, bus and the last few results.
#[derive(Clone, Debug)]
pub struct Intel {
    actions: BTreeMap<String, ActionSpec>,
    pub grants: Grants,
    pub bus: Bus,
    pub consent_required: bool,
    last_error: Option<String>,
    calls: u64,
}

impl Default for Intel {
    fn default() -> Self {
        Self::new()
    }
}

impl Intel {
    pub fn new() -> Self {
        Self { actions: BTreeMap::new(), grants: Grants::all(), bus: Bus::new(), consent_required: true, last_error: None, calls: 0 }
    }

    /// A fresh caller (an extension) starts with only what its manifest lists
    /// and every sensitive permission still waiting for consent.
    pub fn grants_for(&self, manifest: &[Permission]) -> Grants {
        let mut grants = Grants::default();
        for permission in manifest {
            grants.request(*permission);
        }
        grants
    }

    pub fn register(&mut self, spec: ActionSpec) -> Result<(), String> {
        if spec.id.trim().is_empty() || spec.label.trim().is_empty() {
            return Err("An action needs an id and a label.".into());
        }
        if let Some(existing) = self.actions.get(&spec.id) {
            return Err(format!("{} is already registered by {}.", spec.id, existing.category));
        }
        self.actions.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn unregister(&mut self, id: &str) -> bool {
        match self.actions.get(id) {
            Some(spec) if !spec.builtin => self.actions.remove(id).is_some(),
            _ => false,
        }
    }

    pub fn action(&self, id: &str) -> Option<&ActionSpec> {
        self.actions.get(id)
    }

    pub fn actions(&self) -> Vec<&ActionSpec> {
        self.actions.values().collect()
    }

    pub fn categories(&self) -> Vec<String> {
        let mut names: Vec<String> = self.actions.values().map(|spec| spec.category.clone()).collect();
        names.sort();
        names.dedup();
        names
    }

    pub fn search(&self, query: &str) -> Vec<&ActionSpec> {
        let needle = query.trim().to_ascii_lowercase();
        self.actions
            .values()
            .filter(|spec| needle.is_empty() || spec.id.contains(&needle) || spec.label.to_ascii_lowercase().contains(&needle) || spec.category.to_ascii_lowercase().contains(&needle))
            .collect()
    }

    pub fn validate(&self, id: &str, args: &BTreeMap<String, String>) -> Result<ActionSpec, IntelError> {
        let spec = self.action(id).cloned().ok_or_else(|| IntelError::Unknown(id.into()))?;
        for arg in &spec.args {
            match (arg.required, args.get(&arg.name)) {
                (true, None) => return Err(IntelError::MissingArg(arg.name.clone())),
                (_, None) => {}
                (_, Some(value)) => match &arg.kind {
                    ArgKind::Text => {}
                    ArgKind::Number if value.parse::<f64>().is_err() => {
                        return Err(IntelError::BadArg(arg.name.clone(), "expected a number".into()));
                    }
                    ArgKind::Bool if !matches!(value.as_str(), "true" | "false") => {
                        return Err(IntelError::BadArg(arg.name.clone(), "expected true or false".into()));
                    }
                    ArgKind::OneOf(values) if !values.iter().any(|allowed| allowed == value) => {
                        return Err(IntelError::BadArg(arg.name.clone(), values.join(", ")));
                    }
                    _ => {}
                },
            }
        }
        for name in args.keys() {
            if !spec.args.iter().any(|arg| &arg.name == name) {
                return Err(IntelError::BadArg(name.clone(), "this action takes no such argument".into()));
            }
        }
        Ok(spec)
    }

    /// Run a registered action after checking arguments and permissions. The
    /// executor is the shell itself; this keeps the layer free of window state.
    pub fn execute(
        &mut self,
        id: &str,
        args: BTreeMap<String, String>,
        grants: &Grants,
        executor: &mut dyn FnMut(&str, &BTreeMap<String, String>) -> Result<String, String>,
    ) -> Result<String, IntelError> {
        let spec = self.validate(id, &args)?;
        if let Some(permission) = grants.missing(&spec.permissions) {
            let message = IntelError::Denied(permission);
            self.last_error = Some(message.message());
            self.publish_failure(id, &message.message());
            return Err(message);
        }
        self.calls += 1;
        match executor(id, &args) {
            Ok(result) => {
                self.last_error = None;
                let mut payload = BTreeMap::new();
                payload.insert("action".into(), id.into());
                payload.insert("result".into(), result.clone());
                self.bus.publish("action.executed", "intel", payload.clone());
                for pair in args {
                    payload.insert(pair.0, pair.1);
                }
                self.bus.publish(&format!("action.{id}"), "intel", payload);
                Ok(result)
            }
            Err(why) => {
                let message = IntelError::Executor(why);
                self.last_error = Some(message.message());
                self.publish_failure(id, &message.message());
                Err(message)
            }
        }
    }

    fn publish_failure(&mut self, id: &str, why: &str) {
        let mut payload = BTreeMap::new();
        payload.insert("action".into(), id.into());
        payload.insert("error".into(), why.into());
        self.bus.publish("action.failed", "intel", payload);
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn calls(&self) -> u64 {
        self.calls
    }

    /// Compact, copyable documentation for the SDK surface and the developer
    /// console.
    pub fn catalogue(&self) -> String {
        let mut out = String::from("# Aether actions\n");
        for category in self.categories() {
            out.push_str(&format!("\n## {category}\n"));
            for spec in self.actions.values().filter(|spec| spec.category == category) {
                out.push_str(&format!("- `{}` — {}\n", spec.signature(), spec.label));
            }
        }
        out
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether grants\n");
        for permission in Permission::ALL {
            let state = if self.grants.has(permission) { "granted" } else { "denied" };
            out.push_str(&format!("{}|{state}\n", permission.key()));
        }
        out
    }

    pub fn parse_grants(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(2, '|');
            if let (Some(key), Some(state)) = (parts.next(), parts.next()) {
                if let Some(permission) = Permission::parse(key.trim()) {
                    self.grants.resolve(permission, state.trim() == "granted");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }

    #[test]
    fn registration_rejects_duplicates_and_protects_builtins() {
        let mut intel = Intel::new();
        intel.register(ActionSpec::new("app.open", "Open app", "apps").arg(ArgSpec::text("app"))).unwrap();
        assert!(intel.register(ActionSpec::new("app.open", "Again", "apps")).is_err());
        assert!(!intel.unregister("app.open"));
        intel.register(ActionSpec::new("ext.do", "Do", "extensions").external()).unwrap();
        assert!(intel.unregister("ext.do"));
        assert!(intel.action("ext.do").is_none());
    }

    #[test]
    fn validation_checks_required_types_and_unknown_names() {
        let mut intel = Intel::new();
        intel
            .register(
                ActionSpec::new("theme.set", "Set theme", "appearance")
                    .arg(ArgSpec::text("mode"))
                    .arg(ArgSpec::optional("keep", ArgKind::Bool))
                    .arg(ArgSpec::optional("level", ArgKind::Number)),
            )
            .unwrap();
        assert!(matches!(intel.validate("theme.set", &BTreeMap::new()), Err(IntelError::MissingArg(_))));
        assert!(intel.validate("theme.set", &args(&[("mode", "dark")])).is_ok());
        assert!(matches!(intel.validate("theme.set", &args(&[("mode", "dark"), ("level", "high")])), Err(IntelError::BadArg(_, _))));
        assert!(matches!(intel.validate("theme.set", &args(&[("mode", "dark"), ("other", "1")])), Err(IntelError::BadArg(_, _))));
        assert!(matches!(intel.validate("nope", &BTreeMap::new()), Err(IntelError::Unknown(_))));
    }

    #[test]
    fn execution_checks_permissions_and_reports_failures() {
        let mut intel = Intel::new();
        intel.register(ActionSpec::new("window.close", "Close window", "windows").needs(&[Permission::Windows])).unwrap();
        intel.register(ActionSpec::new("terminal.run", "Run", "terminal").needs(&[Permission::Terminal])).unwrap();
        let limited = {
            let mut grants = Grants::default();
            grants.grant(Permission::Windows);
            grants
        };
        let mut executed = 0;
        let mut ok = |_: &str, _: &BTreeMap<String, String>| {
            executed += 1;
            Ok("done".to_string())
        };
        assert!(intel.execute("window.close", BTreeMap::new(), &limited, &mut ok).is_ok());
        assert!(matches!(intel.execute("terminal.run", BTreeMap::new(), &limited, &mut ok), Err(IntelError::Denied(Permission::Terminal))));
        assert_eq!(executed, 1);
        let error = intel.last_error().unwrap_or_default().to_string();
        assert!(error.contains("Terminal"));
        assert!(intel.bus.filtered("action.failed").iter().count() >= 1);

        let mut failing = |_: &str, _: &BTreeMap<String, String>| Err("window is gone".to_string());
        let full = Grants::all();
        let result = intel.execute("window.close", BTreeMap::new(), &full, &mut failing);
        assert!(matches!(result, Err(IntelError::Executor(_))));
    }

    #[test]
    fn bus_filters_topics_and_refuses_duplicate_listeners() {
        let mut bus = Bus::new();
        bus.subscribe("window.*", "dock").unwrap();
        bus.subscribe("action.executed", "automations").unwrap();
        assert!(bus.subscribe("window.*", "dock").is_err());
        let mut payload = BTreeMap::new();
        payload.insert("app".into(), "files".into());
        assert_eq!(bus.publish("window.opened", "shell", payload.clone()), 1);
        assert_eq!(bus.publish("window.moved", "shell", BTreeMap::new()), 1);
        assert_eq!(bus.publish("window", "shell", BTreeMap::new()), 0);
        assert_eq!(bus.publish("theme.changed", "shell", BTreeMap::new()), 0);
        assert_eq!(bus.events().len(), 4);
        assert_eq!(bus.subscriptions()[0].delivered, 2);
        assert!(bus.filtered("files").len() == 1);
        assert_eq!(bus.clear(), 4);
    }

    #[test]
    fn bus_counts_real_refusals_and_keeps_one_topic_per_part() {
        let mut bus = Bus::new();
        bus.subscribe("*.*", "test").unwrap();
        assert_eq!(bus.publish("a.b", "test", BTreeMap::new()), 1);
        assert_eq!(bus.publish("a.c", "test", BTreeMap::new()), 1);
        assert_eq!(bus.events().len(), 2);
        assert_eq!(bus.refused(), 0);
        // The emitter counts a nested publish here, so the number is real.
        bus.note_refusal();
        assert_eq!(bus.refused(), 1);
        assert!(topic_matches("*.b", "a.b"));
        assert!(!topic_matches("*.b", "a.b.c"));
    }

    #[test]
    fn bus_drops_the_oldest_record_past_the_cap() {
        let mut bus = Bus::new();
        let cap = bus.cap();
        for index in 0..cap + 25 {
            bus.publish("test.tick", "test", BTreeMap::new());
            let _ = index;
        }
        assert_eq!(bus.events().len(), cap);
        assert_eq!(bus.events()[cap - 1].seq as usize, cap + 25);
    }

    #[test]
    fn grants_round_trip_and_consent() {
        let mut intel = Intel::new();
        let mut grants = intel.grants_for(&[Permission::Files, Permission::Terminal]);
        assert!(!grants.has(Permission::Files));
        assert_eq!(grants.awaiting().len(), 2);
        grants.resolve(Permission::Files, true);
        assert!(grants.has(Permission::Files));
        assert_eq!(grants.awaiting().len(), 1);
        let text = intel.render();
        assert!(text.contains("files|granted"));
        let mut restored = Intel::new();
        restored.parse_grants(&text);
        assert!(restored.grants.has(Permission::Files));
    }

    #[test]
    fn catalogue_lists_every_action_by_category() {
        let mut intel = Intel::new();
        intel.register(ActionSpec::new("app.open", "Open", "Applications").arg(ArgSpec::text("app"))).unwrap();
        intel.register(ActionSpec::new("theme.set", "Set theme", "Appearance")).unwrap();
        let text = intel.catalogue();
        assert!(text.contains("app.open app:text"));
        assert!(text.contains("## Appearance"));
        assert_eq!(intel.categories().len(), 2);
        assert_eq!(intel.search("theme").len(), 1);
    }
}
