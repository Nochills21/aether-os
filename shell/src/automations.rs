//! Aether Automations (mission 40).
//!
//! A workflow is a trigger, optional conditions and a short list of registered
//! actions. The engine matches events and sequences the calls; the shell runs
//! each action through the Intelligence Layer, so a workflow can only do what a
//! person could do by hand and only after the same permission checks.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::intel::topic_matches;

#[derive(Clone, Debug, PartialEq)]
pub enum Trigger {
    Startup,
    AppOpened(String),
    Desktop(usize),
    Focus(String),
    Event { topic: String, contains: Option<(String, String)> },
}

impl Trigger {
    pub fn describe(&self) -> String {
        match self {
            Trigger::Startup => "When a session starts".into(),
            Trigger::AppOpened(app) => format!("When {app} opens"),
            Trigger::Desktop(index) => format!("On desktop {}", index + 1),
            Trigger::Focus(profile) => format!("When the {profile} profile starts"),
            Trigger::Event { topic, contains } => match contains {
                Some((key, value)) => format!("On {topic} where {key} is {value}"),
                None => format!("On {topic}"),
            },
        }
    }

    /// True when this trigger should run for the event.
    pub fn matches(&self, topic: &str, payload: &BTreeMap<String, String>) -> bool {
        match self {
            Trigger::Startup => topic == "session.started",
            Trigger::AppOpened(app) => topic == "window.opened" && payload.get("app").map(String::as_str) == Some(app.as_str()),
            Trigger::Desktop(index) => {
                topic == "desktop.switched" && payload.get("index").and_then(|value| value.parse::<usize>().ok()) == Some(*index)
            }
            Trigger::Focus(profile) => topic == "focus.activated" && payload.get("profile").map(String::as_str) == Some(profile.as_str()),
            Trigger::Event { topic: wanted, contains } => {
                if !topic_matches(wanted, topic) {
                    return false;
                }
                match contains {
                    None => true,
                    Some((key, value)) => payload.get(key).map(|actual| actual.contains(value)).unwrap_or(false),
                }
            }
        }
    }

    fn render(&self) -> String {
        match self {
            Trigger::Startup => "start".into(),
            Trigger::AppOpened(app) => format!("app:{app}"),
            Trigger::Desktop(index) => format!("desktop:{index}"),
            Trigger::Focus(profile) => format!("focus:{profile}"),
            Trigger::Event { topic, contains } => match contains {
                Some((key, value)) => format!("event:{topic}:{key}={value}"),
                None => format!("event:{topic}"),
            },
        }
    }

    fn parse(text: &str) -> Option<Self> {
        if text == "start" {
            return Some(Trigger::Startup);
        }
        if let Some(rest) = text.strip_prefix("app:") {
            return Some(Trigger::AppOpened(rest.into()));
        }
        if let Some(rest) = text.strip_prefix("desktop:") {
            return rest.parse().ok().map(Trigger::Desktop);
        }
        if let Some(rest) = text.strip_prefix("focus:") {
            return Some(Trigger::Focus(rest.into()));
        }
        let rest = text.strip_prefix("event:")?;
        match rest.split_once(':') {
            Some((topic, pair)) => {
                let (key, value) = pair.split_once('=')?;
                Some(Trigger::Event { topic: topic.into(), contains: Some((key.into(), value.into())) })
            }
            None => Some(Trigger::Event { topic: rest.into(), contains: None }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    pub key: String,
    /// None means "the key must be present".
    pub equals: Option<String>,
}

impl Condition {
    pub fn holds(&self, context: &BTreeMap<String, String>) -> bool {
        match (&self.equals, context.get(&self.key)) {
            (None, value) => value.is_some(),
            (Some(wanted), Some(actual)) => actual == wanted,
            (_, None) => false,
        }
    }

    pub fn describe(&self) -> String {
        match &self.equals {
            Some(value) => format!("{} is {value}", self.key),
            None => format!("{} is set", self.key),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OnFailure {
    Stop,
    Continue,
}

impl OnFailure {
    pub fn label(self) -> &'static str {
        match self {
            OnFailure::Stop => "Stop the workflow",
            OnFailure::Continue => "Continue with the next step",
        }
    }
    fn key(self) -> &'static str {
        match self {
            OnFailure::Stop => "stop",
            OnFailure::Continue => "continue",
        }
    }
    fn parse(key: &str) -> Option<Self> {
        match key {
            "stop" => Some(OnFailure::Stop),
            "continue" => Some(OnFailure::Continue),
            _ => None,
        }
    }
    pub fn toggle(self) -> Self {
        match self {
            OnFailure::Stop => OnFailure::Continue,
            OnFailure::Continue => OnFailure::Stop,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub action: String,
    pub args: BTreeMap<String, String>,
    /// Index into the workflow's conditions; the step runs only when it holds.
    pub only_if: Option<usize>,
}

impl Step {
    pub fn describe(&self) -> String {
        let mut text = self.action.clone();
        for (key, value) in &self.args {
            text.push_str(&format!(" {key}={value}"));
        }
        if let Some(index) = self.only_if {
            text.push_str(&format!(" (if condition {})", index + 1));
        }
        text
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workflow {
    pub id: u64,
    pub name: String,
    pub enabled: bool,
    pub trigger: Trigger,
    pub conditions: Vec<Condition>,
    pub steps: Vec<Step>,
    pub on_failure: OnFailure,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepResult {
    pub action: String,
    pub ok: bool,
    pub skipped: bool,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunReport {
    pub workflow: u64,
    pub name: String,
    pub at_ms: u64,
    pub steps: Vec<StepResult>,
    pub ok: bool,
    pub error: Option<String>,
}

impl RunReport {
    pub fn summary(&self) -> String {
        let done = self.steps.iter().filter(|step| step.ok && !step.skipped).count();
        let skipped = self.steps.iter().filter(|step| step.skipped).count();
        let failed = self.steps.iter().filter(|step| !step.ok && !step.skipped).count();
        let mut text = format!("{}: {done} done", self.name);
        if skipped > 0 {
            text.push_str(&format!(", {skipped} skipped"));
        }
        if failed > 0 {
            text.push_str(&format!(", {failed} failed"));
        }
        if let Some(error) = &self.error {
            text.push_str(&format!(" — {error}"));
        }
        text
    }
}

#[derive(Clone, Debug)]
pub struct Automations {
    workflows: Vec<Workflow>,
    history: Vec<RunReport>,
    next_id: u64,
    pub notice: Option<String>,
}

impl Default for Automations {
    fn default() -> Self {
        Self::new()
    }
}

impl Automations {
    pub fn new() -> Self {
        Self { workflows: Vec::new(), history: Vec::new(), next_id: 1, notice: None }
    }

    /// Three example workflows that only use actions the shell registers.
    pub fn with_examples() -> Self {
        let mut engine = Self::new();
        let id = engine.create("Open the development desk").unwrap_or(0);
        if let Some(workflow) = engine.workflow_mut(id) {
            workflow.trigger = Trigger::AppOpened("dev".into());
            workflow.conditions.push(Condition { key: "desktop".into(), equals: Some("0".into()) });
            workflow.steps.push(Step { action: "app.open".into(), args: pair(&[("app", "terminal")]), only_if: None });
            workflow.steps.push(Step { action: "app.open".into(), args: pair(&[("app", "files")]), only_if: Some(0) });
            workflow.steps.push(Step { action: "notify".into(), args: pair(&[("title", "Development"), ("body", "Terminal and Files are ready.")]), only_if: None });
        }
        let id = engine.create("Quiet the desk for gaming").unwrap_or(0);
        if let Some(workflow) = engine.workflow_mut(id) {
            workflow.trigger = Trigger::AppOpened("gaming".into());
            workflow.steps.push(Step { action: "focus.activate".into(), args: pair(&[("profile", "gaming")]), only_if: None });
        }
        let id = engine.create("Report a finished download").unwrap_or(0);
        if let Some(workflow) = engine.workflow_mut(id) {
            workflow.trigger = Trigger::Event { topic: "file.operation".into(), contains: Some(("status".into(), "done".into())) };
            workflow.steps.push(Step { action: "notify".into(), args: pair(&[("title", "Download finished"), ("body", "The file is in place.")]), only_if: None });
        }
        engine.notice = Some("Three example workflows are ready. Open one to see its steps.".into());
        engine
    }

    pub fn workflows(&self) -> &[Workflow] {
        &self.workflows
    }

    pub fn workflow(&self, id: u64) -> Option<&Workflow> {
        self.workflows.iter().find(|workflow| workflow.id == id)
    }

    pub fn workflow_mut(&mut self, id: u64) -> Option<&mut Workflow> {
        self.workflows.iter_mut().find(|workflow| workflow.id == id)
    }

    pub fn create(&mut self, name: &str) -> Result<u64, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A workflow needs a name.".into());
        }
        if name.chars().count() > 48 {
            return Err("Workflow names are limited to 48 characters.".into());
        }
        if self.workflows.len() >= 40 {
            return Err("This build keeps up to 40 workflows.".into());
        }
        let id = self.next_id;
        self.next_id += 1;
        self.workflows.push(Workflow {
            id,
            name: name.into(),
            enabled: true,
            trigger: Trigger::Startup,
            conditions: Vec::new(),
            steps: Vec::new(),
            on_failure: OnFailure::Stop,
        });
        self.notice = Some(format!("\"{name}\" created. Add a step to make it do something."));
        Ok(id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.workflows.len();
        self.workflows.retain(|workflow| workflow.id != id);
        before != self.workflows.len()
    }

    pub fn rename(&mut self, id: u64, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A workflow needs a name.".into());
        }
        let workflow = self.workflow_mut(id).ok_or_else(|| "That workflow is gone.".to_string())?;
        workflow.name = name.chars().take(48).collect();
        Ok(())
    }

    pub fn toggle(&mut self, id: u64) -> bool {
        match self.workflow_mut(id) {
            Some(workflow) => {
                workflow.enabled = !workflow.enabled;
                true
            }
            None => false,
        }
    }

    pub fn add_step(&mut self, id: u64, action: &str) -> Result<usize, String> {
        if action.trim().is_empty() {
            return Err("Choose an action for the step.".into());
        }
        let workflow = self.workflow_mut(id).ok_or_else(|| "That workflow is gone.".to_string())?;
        if workflow.steps.len() >= 12 {
            return Err("A workflow keeps up to 12 steps.".into());
        }
        workflow.steps.push(Step { action: action.into(), args: BTreeMap::new(), only_if: None });
        Ok(workflow.steps.len() - 1)
    }

    pub fn remove_step(&mut self, id: u64, index: usize) -> bool {
        match self.workflow_mut(id) {
            Some(workflow) if index < workflow.steps.len() => {
                workflow.steps.remove(index);
                true
            }
            _ => false,
        }
    }

    pub fn set_step_arg(&mut self, id: u64, index: usize, key: &str, value: &str) -> bool {
        match self.workflow_mut(id).and_then(|workflow| workflow.steps.get_mut(index)) {
            Some(step) => {
                step.args.insert(key.into(), value.into());
                true
            }
            None => false,
        }
    }

    pub fn add_condition(&mut self, id: u64, key: &str, equals: Option<&str>) -> Result<usize, String> {
        let key = key.trim();
        if key.is_empty() {
            return Err("A condition needs a context name, such as desktop.".into());
        }
        let workflow = self.workflow_mut(id).ok_or_else(|| "That workflow is gone.".to_string())?;
        if workflow.conditions.len() >= 8 {
            return Err("A workflow keeps up to 8 conditions.".into());
        }
        workflow.conditions.push(Condition { key: key.into(), equals: equals.map(str::to_string) });
        Ok(workflow.conditions.len() - 1)
    }

    pub fn remove_condition(&mut self, id: u64, index: usize) -> bool {
        match self.workflow_mut(id) {
            Some(workflow) if index < workflow.conditions.len() => {
                workflow.conditions.remove(index);
                true
            }
            _ => false,
        }
    }

    /// Workflows whose trigger matches this event.
    pub fn match_event(&self, topic: &str, payload: &BTreeMap<String, String>) -> Vec<u64> {
        self.workflows
            .iter()
            .filter(|workflow| workflow.enabled && workflow.trigger.matches(topic, payload))
            .map(|workflow| workflow.id)
            .collect()
    }

    /// Run one workflow. Conditions are read from `context`; every step goes
    /// through `executor`, which is the permission-checked action runner.
    pub fn run(
        &mut self,
        id: u64,
        context: &BTreeMap<String, String>,
        executor: &mut dyn FnMut(&str, &BTreeMap<String, String>) -> Result<String, String>,
    ) -> Result<RunReport, String> {
        let workflow = self.workflow(id).cloned().ok_or_else(|| "That workflow is gone.".to_string())?;
        if !workflow.enabled {
            return Err(format!("\"{}\" is switched off.", workflow.name));
        }
        let conditions: Vec<bool> = workflow.conditions.iter().map(|condition| condition.holds(context)).collect();
        let mut report = RunReport {
            workflow: id,
            name: workflow.name.clone(),
            at_ms: now_ms(),
            steps: Vec::new(),
            ok: true,
            error: None,
        };
        if let Some((index, _)) = conditions.iter().enumerate().find(|(_, holds)| !**holds) {
            report.ok = false;
            report.error = Some(format!("Condition {} is false: {}.", index + 1, workflow.conditions[index].describe()));
            self.push(report.clone());
            return Ok(report);
        }
        for step in &workflow.steps {
            if let Some(index) = step.only_if {
                if !conditions.get(index).copied().unwrap_or(false) {
                    report.steps.push(StepResult { action: step.action.clone(), ok: true, skipped: true, message: "condition was false".into() });
                    continue;
                }
            }
            match executor(&step.action, &step.args) {
                Ok(message) => report.steps.push(StepResult { action: step.action.clone(), ok: true, skipped: false, message }),
                Err(why) => {
                    report.steps.push(StepResult { action: step.action.clone(), ok: false, skipped: false, message: why.clone() });
                    report.ok = false;
                    report.error = Some(format!("{}: {why}", step.action));
                    if workflow.on_failure == OnFailure::Stop {
                        break;
                    }
                }
            }
        }
        self.push(report.clone());
        Ok(report)
    }

    fn push(&mut self, report: RunReport) {
        self.history.insert(0, report);
        self.history.truncate(40);
    }

    pub fn history(&self) -> &[RunReport] {
        &self.history
    }

    pub fn last(&self) -> Option<&RunReport> {
        self.history.first()
    }

    pub fn clear_history(&mut self) -> usize {
        let count = self.history.len();
        self.history.clear();
        count
    }

    pub fn enabled_count(&self) -> usize {
        self.workflows.iter().filter(|workflow| workflow.enabled).count()
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether automations\n");
        for workflow in &self.workflows {
            out.push_str(&format!(
                "W|{}|{}|{}|{}|{}\n",
                workflow.id,
                if workflow.enabled { "yes" } else { "no" },
                workflow.on_failure.key(),
                escape(&workflow.name),
                workflow.trigger.render()
            ));
            for condition in &workflow.conditions {
                out.push_str(&format!("C|{}|{}|{}\n", workflow.id, escape(&condition.key), condition.equals.as_ref().map(|value| escape(value)).unwrap_or_default()));
            }
            for step in &workflow.steps {
                let args: Vec<String> = step.args.iter().map(|(key, value)| format!("{}={}", escape(key), escape(value))).collect();
                out.push_str(&format!(
                    "S|{}|{}|{}|{}\n",
                    workflow.id,
                    escape(&step.action),
                    step.only_if.map(|index| index.to_string()).unwrap_or_default(),
                    args.join(";")
                ));
            }
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut engine = Automations::new();
        let mut highest = 0;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            match parts.as_slice() {
                ["W", id, enabled, on_failure, name, trigger] => {
                    let Ok(id) = id.parse::<u64>() else { continue };
                    let Some(trigger) = Trigger::parse(trigger) else { continue };
                    highest = highest.max(id);
                    engine.workflows.push(Workflow {
                        id,
                        name: unescape(name),
                        enabled: *enabled == "yes",
                        trigger,
                        conditions: Vec::new(),
                        steps: Vec::new(),
                        on_failure: OnFailure::parse(on_failure).unwrap_or(OnFailure::Stop),
                    });
                }
                ["C", id, key, equals] => {
                    let Ok(id) = id.parse::<u64>() else { continue };
                    if let Some(workflow) = engine.workflow_mut(id) {
                        workflow.conditions.push(Condition {
                            key: unescape(key),
                            equals: if equals.is_empty() { None } else { Some(unescape(equals)) },
                        });
                    }
                }
                ["S", id, action, only_if, args] => {
                    let Ok(id) = id.parse::<u64>() else { continue };
                    let mut values = BTreeMap::new();
                    for pair in args.split(';').filter(|pair| !pair.is_empty()) {
                        if let Some((key, value)) = pair.split_once('=') {
                            values.insert(unescape(key), unescape(value));
                        }
                    }
                    if let Some(workflow) = engine.workflow_mut(id) {
                        workflow.steps.push(Step {
                            action: unescape(action),
                            args: values,
                            only_if: only_if.parse().ok(),
                        });
                    }
                }
                _ => {}
            }
        }
        engine.next_id = highest + 1;
        engine
    }
}

fn pair(items: &[(&str, &str)]) -> BTreeMap<String, String> {
    items.iter().map(|(key, value)| ((*key).to_string(), (*value).to_string())).collect()
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('|', "\\p").replace(';', "\\s").replace('=', "\\e").replace('\n', "\\n")
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('p') => out.push('|'),
            Some('s') => out.push(';'),
            Some('e') => out.push('='),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pair(pairs)
    }

    #[test]
    fn triggers_match_their_events() {
        assert!(Trigger::Startup.matches("session.started", &BTreeMap::new()));
        assert!(Trigger::AppOpened("dev".into()).matches("window.opened", &ctx(&[("app", "dev")])));
        assert!(!Trigger::AppOpened("dev".into()).matches("window.opened", &ctx(&[("app", "files")])));
        assert!(Trigger::Desktop(2).matches("desktop.switched", &ctx(&[("index", "2")])));
        assert!(!Trigger::Desktop(2).matches("desktop.switched", &ctx(&[("index", "1")])));
        let event = Trigger::Event { topic: "file.*".into(), contains: Some(("status".into(), "done".into())) };
        assert!(event.matches("file.operation", &ctx(&[("status", "done")])));
        assert!(!event.matches("file.operation", &ctx(&[("status", "failed")])));
        assert!(!event.matches("window.opened", &ctx(&[("status", "done")])));
    }

    #[test]
    fn a_workflow_runs_its_steps_in_order() {
        let mut engine = Automations::new();
        let id = engine.create("Open desk").unwrap();
        engine.add_step(id, "app.open").unwrap();
        engine.set_step_arg(id, 0, "app", "terminal");
        engine.add_step(id, "notify").unwrap();
        let mut calls = Vec::new();
        let report = engine
            .run(id, &BTreeMap::new(), &mut |action, args| {
                calls.push(format!("{action}:{:?}", args.get("app")));
                Ok("ok".into())
            })
            .unwrap();
        assert!(report.ok);
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0], "app.open:Some(\"terminal\")");
        assert_eq!(engine.history().len(), 1);
        assert!(engine.last().unwrap().summary().contains("2 done"));
    }

    #[test]
    fn conditions_gate_the_whole_workflow_and_single_steps() {
        let mut engine = Automations::new();
        let id = engine.create("Gated").unwrap();
        engine.add_condition(id, "desktop", Some("0")).unwrap();
        engine.add_step(id, "one").unwrap();
        let mut runs = 0;
        let report = engine
            .run(id, &ctx(&[("desktop", "1")]), &mut |_, _| {
                runs += 1;
                Ok("ok".into())
            })
            .unwrap();
        assert!(!report.ok);
        assert_eq!(runs, 0);
        assert!(report.error.unwrap().contains("desktop is 0"));

        let id = engine.create("Partial").unwrap();
        engine.add_condition(id, "desktop", Some("0")).unwrap();
        let step = engine.add_step(id, "two").unwrap();
        engine.workflow_mut(id).unwrap().steps[step].only_if = Some(0);
        let report = engine.run(id, &ctx(&[("desktop", "0")]), &mut |_, _| Ok("ok".into())).unwrap();
        assert!(report.ok);
        assert!(!report.steps[0].skipped);
    }

    #[test]
    fn failure_handling_follows_the_choice() {
        let mut engine = Automations::new();
        let id = engine.create("Stop").unwrap();
        engine.add_step(id, "a").unwrap();
        engine.add_step(id, "b").unwrap();
        let report = engine
            .run(id, &BTreeMap::new(), &mut |action, _| if action == "a" { Err("nope".into()) } else { Ok("ok".into()) })
            .unwrap();
        assert!(!report.ok);
        assert_eq!(report.steps.len(), 1);

        let id = engine.create("Continue").unwrap();
        engine.add_step(id, "a").unwrap();
        engine.add_step(id, "b").unwrap();
        engine.workflow_mut(id).unwrap().on_failure = OnFailure::Continue;
        let report = engine
            .run(id, &BTreeMap::new(), &mut |action, _| if action == "a" { Err("nope".into()) } else { Ok("ok".into()) })
            .unwrap();
        assert!(!report.ok);
        assert_eq!(report.steps.len(), 2);
        assert!(report.steps[1].ok);
    }

    #[test]
    fn disabled_workflows_do_not_match_or_run() {
        let mut engine = Automations::new();
        let id = engine.create("Off").unwrap();
        engine.toggle(id);
        assert!(engine.match_event("session.started", &BTreeMap::new()).is_empty());
        assert!(engine.run(id, &BTreeMap::new(), &mut |_, _| Ok("ok".into())).is_err());
        assert_eq!(engine.enabled_count(), 0);
    }

    #[test]
    fn state_round_trips_with_args_and_conditions() {
        let engine = Automations::with_examples();
        let text = engine.render();
        let back = Automations::parse(&text);
        assert_eq!(back.workflows().len(), 3);
        let dev = back.workflows().iter().find(|workflow| workflow.name.starts_with("Open the")).unwrap();
        assert_eq!(dev.steps.len(), 3);
        assert_eq!(dev.conditions.len(), 1);
        assert_eq!(dev.steps[0].args.get("app").map(String::as_str), Some("terminal"));
        assert!(back.next_id > 3);
        let trigger = back.workflows().iter().find(|workflow| workflow.name.starts_with("Report")).unwrap();
        assert!(trigger.trigger.matches("file.operation", &ctx(&[("status", "done")])));
    }

    #[test]
    fn matching_and_limits_are_enforced() {
        let mut engine = Automations::new();
        assert!(engine.create("").is_err());
        let id = engine.create("Watch").unwrap();
        engine.workflow_mut(id).unwrap().trigger = Trigger::Event { topic: "theme.*".into(), contains: None };
        assert_eq!(engine.match_event("theme.changed", &BTreeMap::new()), vec![id]);
        assert!(engine.match_event("window.opened", &BTreeMap::new()).is_empty());
        for _ in 0..12 {
            let _ = engine.add_step(id, "notify");
        }
        assert!(engine.add_step(id, "notify").is_err());
        assert!(engine.remove(id));
        assert!(engine.workflow(id).is_none());
    }
}
