//! Accessibility tree (mission 47).
//!
//! The shell paints its own controls instead of using egui widgets, so a
//! platform tree built from egui alone would be nearly empty. This module holds
//! the tree the shell itself produces: every frame it is rebuilt from the live
//! state (open windows, the dock, the panel, overlays) plus the controls that
//! were described while they were painted. A node carries a role, a name, a
//! value, its bounds, its states and, when it can be operated, an action key.
//!
//! The same description is published to the platform bridge: a described
//! control calls `Response::widget_info`, so with the `accesskit` feature on,
//! egui hands the node to the operating system and a screen reader can focus,
//! read and activate it. `--a11y-tree` prints the tree as JSON lines.

use eframe::egui::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Desktop,
    Panel,
    Dock,
    Window,
    Dialog,
    Menu,
    MenuItem,
    Button,
    Toggle,
    Notification,
    Status,
    Text,
}

impl Role {
    pub fn key(self) -> &'static str {
        match self {
            Role::Desktop => "desktop",
            Role::Panel => "panel",
            Role::Dock => "dock",
            Role::Window => "window",
            Role::Dialog => "dialog",
            Role::Menu => "menu",
            Role::MenuItem => "menuitem",
            Role::Button => "button",
            Role::Toggle => "toggle",
            Role::Notification => "notification",
            Role::Status => "status",
            Role::Text => "text",
        }
    }

    /// The egui widget role used for the platform bridge.
    pub fn widget(self) -> eframe::egui::WidgetType {
        use eframe::egui::WidgetType;
        match self {
            Role::Button | Role::MenuItem => WidgetType::Button,
            Role::Toggle => WidgetType::Checkbox,
            _ => WidgetType::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct States {
    pub focused: bool,
    pub selected: bool,
    pub checked: bool,
    pub disabled: bool,
    pub expanded: bool,
    pub hidden: bool,
}

impl States {
    pub fn key(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.focused {
            parts.push("focused");
        }
        if self.selected {
            parts.push("selected");
        }
        if self.checked {
            parts.push("checked");
        }
        if self.disabled {
            parts.push("disabled");
        }
        if self.expanded {
            parts.push("expanded");
        }
        if self.hidden {
            parts.push("hidden");
        }
        parts.join(" ")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub parent: Option<String>,
    pub role: Role,
    pub name: String,
    pub value: Option<String>,
    pub bounds: Option<Rect>,
    pub states: States,
    /// The shell command a screen reader activation maps to, when it has one.
    pub action: Option<String>,
}

impl Node {
    pub fn json(&self) -> String {
        let mut out = format!(
            "{{\"id\":{}, \"role\":\"{}\", \"name\":{}",
            quote(&self.id),
            self.role.key(),
            quote(&self.name)
        );
        if let Some(parent) = &self.parent {
            out.push_str(&format!(", \"parent\":{}", quote(parent)));
        }
        if let Some(value) = &self.value {
            out.push_str(&format!(", \"value\":{}", quote(value)));
        }
        if let Some(bounds) = self.bounds {
            out.push_str(&format!(
                ", \"bounds\":[{:.0},{:.0},{:.0},{:.0}]",
                bounds.min.x,
                bounds.min.y,
                bounds.width(),
                bounds.height()
            ));
        }
        let states = self.states.key();
        if !states.is_empty() {
            out.push_str(&format!(", \"states\":{}", quote(&states)));
        }
        if let Some(action) = &self.action {
            out.push_str(&format!(", \"action\":{}", quote(action)));
        }
        out.push('}');
        out
    }
}

/// A control recorded while it was painted, with the rectangle it was given.
#[derive(Clone, Debug, PartialEq)]
pub struct Described {
    pub id: String,
    pub role: Role,
    pub name: String,
    pub value: Option<String>,
    pub bounds: Rect,
    pub states: States,
    pub action: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub nodes: Vec<Node>,
    /// Rises each time the tree really changes, not on every frame.
    pub revision: u64,
    pub signature: String,
}

impl Tree {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the tree and report whether it changed.
    pub fn refresh(&mut self, nodes: Vec<Node>) -> bool {
        let mut signature = String::with_capacity(nodes.len() * 48);
        for node in &nodes {
            signature.push_str(&node.id);
            signature.push('|');
            signature.push_str(&node.name);
            signature.push('|');
            signature.push_str(&node.states.key());
            signature.push('|');
            signature.push_str(node.value.as_deref().unwrap_or(""));
            if let Some(bounds) = node.bounds {
                signature.push_str(&format!("|{:.0},{:.0},{:.0},{:.0}", bounds.min.x, bounds.min.y, bounds.width(), bounds.height()));
            }
            signature.push('\n');
        }
        let changed = signature != self.signature;
        if changed {
            self.revision += 1;
            self.signature = signature;
        }
        self.nodes = nodes;
        changed
    }

    pub fn find(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Names of the nodes that are controls, in tree order.
    pub fn controls(&self) -> Vec<String> {
        self.nodes
            .iter()
            .filter(|node| matches!(node.role, Role::Button | Role::Toggle | Role::MenuItem))
            .map(|node| node.name.clone())
            .collect()
    }

    pub fn focused(&self) -> Option<&Node> {
        self.nodes.iter().find(|node| node.states.focused)
    }

    /// The control that holds the keyboard focus ring, not the active window.
    pub fn keyboard_focus(&self) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|node| node.states.focused && matches!(node.role, Role::Button | Role::Toggle | Role::MenuItem))
    }

    /// The whole tree as JSON lines: one header, then one node per line.
    pub fn json(&self) -> String {
        let mut out = format!(
            "{{\"tree\":\"aether\",\"revision\":{},\"nodes\":{},\"controls\":{}}}\n",
            self.revision,
            self.nodes.len(),
            self.controls().len()
        );
        for node in &self.nodes {
            out.push_str(&node.json());
            out.push('\n');
        }
        out
    }
}

/// A JSON string: quotes, backslashes and controls are escaped.
pub fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for unit in value.chars() {
        match unit {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            unit if (unit as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", unit as u32)),
            unit => out.push(unit),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Vec2};

    fn node(id: &str, name: &str) -> Node {
        Node {
            id: id.into(),
            parent: Some("desktop".into()),
            role: Role::Button,
            name: name.into(),
            value: None,
            bounds: Some(Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(30.0, 40.0))),
            states: States::default(),
            action: Some("open:files".into()),
        }
    }

    #[test]
    fn a_node_is_written_as_json() {
        let mut first = node("ctl:a", "Files \"open\"");
        first.states.focused = true;
        let line = first.json();
        assert!(line.contains("\"role\":\"button\""));
        assert!(line.contains("\"name\":\"Files \\\"open\\\"\""));
        assert!(line.contains("\"parent\":\"desktop\""));
        assert!(line.contains("\"bounds\":[10,20,30,40]"));
        assert!(line.contains("\"states\":\"focused\""));
        assert!(line.contains("\"action\":\"open:files\""));
        assert!(line.starts_with('{') && line.ends_with('}'));
    }

    #[test]
    fn the_revision_rises_only_when_the_tree_changes() {
        let mut tree = Tree::new();
        assert!(tree.refresh(vec![node("ctl:a", "Files")]));
        assert_eq!(tree.revision, 1);
        assert!(!tree.refresh(vec![node("ctl:a", "Files")]));
        assert_eq!(tree.revision, 1);
        assert!(tree.refresh(vec![node("ctl:a", "Files"), node("ctl:b", "Monitor")]));
        assert_eq!(tree.revision, 2);
        assert_eq!(tree.controls(), vec!["Files".to_string(), "Monitor".to_string()]);
        assert!(tree.find("ctl:b").is_some());
        assert!(tree.find("ctl:missing").is_none());
        // A state change is a real change.
        let mut moved = node("ctl:a", "Files");
        moved.states.selected = true;
        assert!(tree.refresh(vec![moved]));
        assert_eq!(tree.revision, 3);
        assert!(tree.find("ctl:a").is_some_and(|node| node.states.selected));
        assert!(tree.focused().is_none());
    }

    #[test]
    fn the_tree_is_a_header_and_one_line_per_node() {
        let mut tree = Tree::new();
        tree.refresh(vec![node("ctl:a", "Files")]);
        let text = tree.json();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"revision\":1"));
        assert!(lines[0].contains("\"controls\":1"));
        assert!(lines[1].contains("\"name\":\"Files\""));
    }

    #[test]
    fn roles_map_to_platform_widgets() {
        assert_eq!(Role::Button.widget(), eframe::egui::WidgetType::Button);
        assert_eq!(Role::Toggle.widget(), eframe::egui::WidgetType::Checkbox);
        assert_eq!(Role::Dock.widget(), eframe::egui::WidgetType::Other);
        assert_eq!(Role::Text.key(), "text");
    }
}
