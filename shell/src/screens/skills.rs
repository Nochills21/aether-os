//! Aether Flow — Skills Library.
//!
//! One window for the whole agent surface: installed and custom skills, a
//! visual workflow builder, execution history, per-workflow permissions and
//! activation controls. Everything is local; the screen never uploads anything
//! and every destructive step is gated by an approval switch.

use crate::app::Cmd;
use crate::fonts::Type;
use aether_shell::skills::automation::{
    self, AutomationEngine, HostSnapshot, ScheduleState, SkillDraft,
};
use aether_shell::skills::{
    ActivationDeclaration, Capability, ExecutionStatus, NodeId, RecurrenceBounds,
    ScheduleDeclaration, ScheduleKind, SkillKind, TriggerMode, Workflow, WorkflowId,
    WorkflowKind, WorkflowStep,
};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Installed,
    Custom,
    Workflows,
    History,
    Permissions,
    Activation,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Installed => "Installed",
            Tab::Custom => "Custom skills",
            Tab::Workflows => "Workflow builder",
            Tab::History => "Execution history",
            Tab::Permissions => "Permissions",
            Tab::Activation => "Activation",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Tab::Installed => "1",
            Tab::Custom => "2",
            Tab::Workflows => "3",
            Tab::History => "4",
            Tab::Permissions => "5",
            Tab::Activation => "6",
        }
    }
}

const TABS: [Tab; 6] = [
    Tab::Installed,
    Tab::Custom,
    Tab::Workflows,
    Tab::History,
    Tab::Permissions,
    Tab::Activation,
];

pub struct SkillsFlowState {
    pub engine: AutomationEngine,
    pub tab: Tab,
    pub selected: Option<String>,
    pub selected_step: Option<u32>,
    pub skill_input: String,
    pub workflow_input: String,
    pub draft: Option<SkillDraft>,
    pub notice: Option<String>,
    pub notified: usize,
    pub host: HostSnapshot,
}

impl Default for SkillsFlowState {
    fn default() -> Self {
        Self::new()
    }
}

impl SkillsFlowState {
    pub fn new() -> Self {
        // Reload the local library so workflows, history and activation survive
        // a restart; fall back to the demo catalogue on first run.
        let mut engine = AutomationEngine::load_from(&automation::default_library_path())
            .unwrap_or_else(|_| AutomationEngine::new(automation::demo_library()));
        if engine.library.workflows.is_empty() {
            engine = AutomationEngine::new(automation::demo_library());
        }
        Self::from_engine(engine)
    }

    /// A deterministic library for offscreen captures; never reads or writes
    /// the person's saved state.
    pub fn demo() -> Self {
        let mut state = Self::from_engine(AutomationEngine::new(automation::demo_library()));
        state.engine.autosave = false;
        state
    }

    /// Put the window into a representative state for a capture.
    pub fn prepare_capture(&mut self, tab: &str) {
        self.notice = None;
        match tab {
            "custom" => {
                self.tab = Tab::Custom;
                self.skill_input = "Summarize my study notes every evening".into();
                self.draft = automation::draft_from_text(&self.skill_input).ok();
            }
            "workflows" => {
                self.tab = Tab::Workflows;
                self.install_expired_demo();
                self.selected = Some("expired-review".into());
                self.selected_step = self
                    .selected_workflow()
                    .and_then(|workflow| workflow.steps.first())
                    .map(|step| step.id.0);
            }
            "history" => {
                self.tab = Tab::History;
                let _ = self.engine.run_manual(&WorkflowId("study-mode".into()), &self.host);
                let _ = self.engine.run_manual(&WorkflowId("storage-guard".into()), &self.host);
                let _ = self.engine.run_manual(&WorkflowId("backup-watcher".into()), &self.host);
            }
            "permissions" => self.tab = Tab::Permissions,
            "activation" => {
                self.tab = Tab::Activation;
                self.install_expired_demo();
            }
            _ => self.tab = Tab::Installed,
        }
    }

    fn from_engine(mut engine: AutomationEngine) -> Self {
        // Read-only capabilities are pre-granted so the examples can be
        // activated; write/delete rights always need an explicit grant.
        let workflows: Vec<Workflow> = engine.library.workflows.values().cloned().collect();
        for workflow in &workflows {
            let read_only: BTreeSet<Capability> = automation::workflow_capabilities(workflow)
                .into_iter()
                .filter(|capability| {
                    !matches!(
                        capability,
                        Capability::WriteFiles
                            | Capability::DeleteFiles
                            | Capability::NetworkAccess
                            | Capability::RunCommands
                    )
                })
                .collect();
            engine.grant_all(&workflow.id.0, &read_only);
        }
        let selected = workflows.first().map(|workflow| workflow.id.0.clone());

        let mut host = HostSnapshot::now();
        host.free_storage_gb = Some(12.4);
        host.battery_percent = Some(68.0);
        host.cpu_load_percent = Some(18.0);
        for path in [
            "/home/user/Downloads/report.pdf",
            "/home/user/Documents",
            "/home/user/notes.md",
            "/home/user/tmp/old.log",
        ] {
            host.existing_paths.insert(std::path::PathBuf::from(path));
        }
        host.running_apps.insert("aether-shell".into());

        SkillsFlowState {
            engine,
            tab: Tab::Installed,
            selected,
            selected_step: None,
            skill_input: String::new(),
            workflow_input: String::new(),
            draft: None,
            notice: None,
            notified: 0,
            host,
        }
    }

    /// A workflow whose `until` bound is in the past, so captures exercise the
    /// expired/disabled state that the UI must show instead of a run button.
    fn install_expired_demo(&mut self) {
        if self.engine.library.workflows.contains_key("expired-review") {
            return;
        }
        let now = aether_shell::skills::serde_epoch::Instant::now();
        let workflow = Workflow {
            id: WorkflowId("expired-review".into()),
            name: "Weekly Review".into(),
            description: "A review session that ended on 2020-01-01.".into(),
            entry: Some(NodeId(1)),
            steps: vec![WorkflowStep {
                id: NodeId(1),
                name: "Notify review".into(),
                action: automation::STEP_NOTIFY.into(),
                inputs: [
                    ("title".to_string(), "Weekly review".to_string()),
                    ("body".to_string(), "Time for the weekly review.".to_string()),
                ]
                .into_iter()
                .collect(),
                on_success: None,
                on_failure: None,
            }],
            variables: [("trigger".to_string(), "schedule".to_string())]
                .into_iter()
                .collect(),
            created: now.clone(),
            updated: now,
            kind: WorkflowKind::Custom,
            schedule: Some(ScheduleDeclaration {
                kind: ScheduleKind::Recurrent {
                    interval_seconds: 604800,
                    bounds: RecurrenceBounds {
                        max_runs: None,
                        until: Some("2020-01-01".into()),
                    },
                },
                expression: "every week".into(),
                timezone_aware: false,
                survive_reboot: true,
            }),
            activation: ActivationDeclaration {
                trigger_mode: TriggerMode::Scheduled,
                manual_only: false,
            },
        };
        let id = workflow.id.clone();
        self.engine.library.workflows.insert(id.0.clone(), workflow);
        self.engine.set_active(&id, true);
    }

    fn selected_workflow(&self) -> Option<&Workflow> {
        let id = self.selected.as_ref()?;
        self.engine.library.workflows.get(id)
    }

    fn persist(&mut self) {
        if let Err(error) = self.engine.save() {
            self.notice = Some(format!("Could not save locally: {error}"));
        }
    }
}

// ---------------------------------------------------------------------------
// Small painted helpers
// ---------------------------------------------------------------------------

fn card(painter: &egui::Painter, theme: &Theme, rect: Rect, strong: bool) {
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(
        rect,
        theme.radii().component("card"),
        Stroke::new(1.0_f32, if strong { theme.colors.border_strong() } else { theme.colors.border_subtle() }),
    );
}

fn chip(
    painter: &egui::Painter,
    theme: &Theme,
    ty: &Type,
    pos: Pos2,
    text: &str,
    accent: bool,
) -> f32 {
    let font = ty.regular(ty.caption);
    let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), theme.colors.text_secondary());
    let width = galley.size().x + 12.0;
    let rect = Rect::from_min_size(pos, Vec2::new(width, 18.0));
    painter.rect_filled(
        rect,
        theme.radii().xs,
        if accent { theme.colors.accent_muted() } else { theme.colors.surface(2) },
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font,
        if accent { theme.colors.accent() } else { theme.colors.text_secondary() },
    );
    width
}

fn click(
    ui: &mut Ui,
    focus: &mut Focus,
    theme: &Theme,
    rect: Rect,
    id: &str,
) -> bool {
    let response = ui.interact(rect, egui::Id::new(("skills-flow", id)), Sense::click());
    let focused = focus.register(response.id, rect);
    if focused {
        widgets::focus_ring(ui.painter(), theme, rect);
    }
    widgets::activated(ui.ctx(), &response, focused)
}

fn switch(
    ui: &mut Ui,
    focus: &mut Focus,
    theme: &Theme,
    rect: Rect,
    on: bool,
    id: &str,
) -> bool {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, rect.height() / 2.0, if on { theme.colors.accent() } else { theme.colors.surface(1) });
    if !on {
        painter.rect_stroke(rect, rect.height() / 2.0, Stroke::new(1.0_f32, theme.colors.border_strong()));
    }
    painter.circle_filled(
        Pos2::new(if on { rect.right() - rect.height() / 2.0 } else { rect.left() + rect.height() / 2.0 }, rect.center().y),
        rect.height() / 2.0 - 3.0,
        if on { theme.colors.on_accent() } else { theme.colors.text_tertiary() },
    );
    click(ui, focus, theme, rect, id)
}

fn disabled_pill(painter: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, label: &str) {
    painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(1));
    painter.rect_stroke(
        rect,
        theme.radii().component("control"),
        Stroke::new(1.0_f32, theme.colors.border_subtle()),
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        ty.medium(ty.meta),
        theme.colors.text_disabled(),
    );
}

fn field(
    ui: &mut Ui,
    theme: &Theme,
    ty: &Type,
    rect: Rect,
    value: &mut String,
    hint: &str,
    id: &str,
) -> egui::Response {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, theme.radii().component("input"), theme.colors.surface(1));
    painter.rect_stroke(rect, theme.radii().component("input"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
    let inner = rect.shrink2(Vec2::new(8.0, 4.0));
    let response = ui.put(
        inner,
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .font(ty.regular(ty.body))
            .frame(false)
            .desired_width(inner.width())
            .id_source(id),
    );
    if response.has_focus() {
        widgets::focus_ring(&painter, theme, rect);
    }
    response
}

fn status_color(theme: &Theme, status: ExecutionStatus) -> eframe::egui::Color32 {
    match status {
        ExecutionStatus::Completed => theme.colors.success(),
        ExecutionStatus::Failed => theme.colors.danger(),
        ExecutionStatus::Cancelled => theme.colors.text_tertiary(),
        ExecutionStatus::Running => theme.colors.accent(),
        ExecutionStatus::Pending => theme.colors.warning(),
    }
}

fn status_label(status: ExecutionStatus) -> &'static str {
    match status {
        ExecutionStatus::Pending => "Pending",
        ExecutionStatus::Running => "Running",
        ExecutionStatus::Completed => "Completed",
        ExecutionStatus::Failed => "Failed",
        ExecutionStatus::Cancelled => "Cancelled",
    }
}

fn short(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        let mut out: String = value.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn trigger_label(workflow: &Workflow) -> String {
    automation::trigger_label(workflow)
}

// ---------------------------------------------------------------------------
// Draw
// ---------------------------------------------------------------------------

pub fn draw(
    state: &mut SkillsFlowState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    let pad = 16.0;
    let left = body.left() + pad;
    let right = body.right() - pad;

    // Header.
    painter.text(
        Pos2::new(left, body.top() + 30.0),
        Align2::LEFT_BOTTOM,
        "Aether Flow",
        ty.medium(ty.heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(left, body.top() + 48.0),
        Align2::LEFT_TOP,
        "Skills Library · local only · nothing leaves this machine",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let active = state
        .engine
        .library
        .workflows
        .keys()
        .filter(|id| state.engine.is_active(&WorkflowId((*id).clone())))
        .count();
    painter.text(
        Pos2::new(right, body.top() + 30.0),
        Align2::RIGHT_BOTTOM,
        format!(
            "{active} active · {} workflows · {} skills",
            state.engine.library.workflows.len(),
            state.engine.library.skills.len()
        ),
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );

    let header_bottom = body.top() + 62.0;
    painter.line_segment(
        [Pos2::new(body.left(), header_bottom), Pos2::new(body.right(), header_bottom)],
        Stroke::new(1.0_f32, theme.colors.border_subtle()),
    );

    // Left rail.
    let rail = Rect::from_min_max(
        Pos2::new(left, header_bottom + 12.0),
        Pos2::new(left + 168.0, body.bottom() - pad),
    );
    let mut y = rail.top();
    for tab in TABS {
        let row = Rect::from_min_size(Pos2::new(rail.left(), y), Vec2::new(rail.width(), 32.0));
        let selected = state.tab == tab;
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
            painter.rect_filled(
                Rect::from_min_size(row.min, Vec2::new(2.0, row.height())),
                theme.radii().xs,
                theme.colors.accent(),
            );
        }
        painter.text(
            Pos2::new(row.left() + 14.0, row.center().y),
            Align2::LEFT_CENTER,
            format!("{}  {}", tab.glyph(), tab.label()),
            ty.regular(ty.meta),
            if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        if click(ui, focus, theme, row, tab.label()) {
            state.tab = tab;
        }
        y += 36.0;
    }
    // Keep the note inside the rail: the old two-line footer overflowed into
    // the content column and collided with the bottom actions.
    for (index, line) in ["Local file only.", "No account, no cloud."].iter().enumerate() {
        painter.text(
            Pos2::new(
                rail.left() + 2.0,
                rail.top() + TABS.len() as f32 * 36.0 + 12.0 + index as f32 * 15.0,
            ),
            Align2::LEFT_TOP,
            *line,
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }

    let content = Rect::from_min_max(
        Pos2::new(rail.right() + 16.0, header_bottom + 12.0),
        Pos2::new(right, body.bottom() - pad),
    );

    match state.tab {
        Tab::Installed => draw_installed(state, theme, ty, ui, &painter, content, focus),
        Tab::Custom => draw_custom(state, theme, ty, ui, &painter, content, focus),
        Tab::Workflows => draw_workflows(state, theme, ty, ui, &painter, content, focus),
        Tab::History => draw_history(state, theme, ty, ui, &painter, content, focus),
        Tab::Permissions => draw_permissions(state, theme, ty, ui, &painter, content, focus),
        Tab::Activation => draw_activation(state, theme, ty, ui, &painter, content, focus),
    }

    // Surface new local notifications through the shell's notification centre.
    while state.notified < state.engine.notifications.len() {
        let note = state.engine.notifications[state.notified].clone();
        cmds.push(Cmd::SkillNotify(note.title, note.body));
        state.notified += 1;
    }
}

fn draw_installed(
    state: &mut SkillsFlowState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    area: Rect,
    focus: &mut Focus,
) {
    painter.text(
        Pos2::new(area.left(), area.top()),
        Align2::LEFT_TOP,
        "Installed skills",
        ty.medium(ty.section),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(area.left(), area.top() + 30.0),
        Align2::LEFT_TOP,
        "Each skill declares its tools, permissions and limits before it can run.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let mut y = area.top() + 56.0;
    let skills: Vec<_> = state.engine.library.skills.values().cloned().collect();
    for skill in skills.iter().take(5) {
        let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 72.0));
        card(painter, theme, rect, false);
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 16.0),
            Align2::LEFT_CENTER,
            &skill.name,
            ty.medium(ty.body),
            theme.colors.text_primary(),
        );
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 37.0),
            Align2::LEFT_CENTER,
            short(&skill.description, 74),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.bottom() - 14.0),
            Align2::LEFT_BOTTOM,
            format!(
                "{} actions/run · {}s · {} scheduled max",
                skill.limits.max_actions_per_run,
                skill.limits.max_runtime_seconds,
                skill.limits.schedule_cap.max_scheduled
            ),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let mut x = rect.right() - 12.0;
        for permission in skill.permissions.iter().rev() {
            let label = permission.capability.key();
            let width = painter
                .layout_no_wrap(label.to_owned(), ty.regular(ty.caption), theme.colors.text_secondary())
                .size()
                .x
                + 12.0;
            x -= width;
            chip(painter, theme, ty, Pos2::new(x, rect.top() + 10.0), label, false);
            x -= 6.0;
        }
        if skill.approval.requires_explicit_approval {
            let width = painter
                .layout_no_wrap("needs approval".to_owned(), ty.regular(ty.caption), theme.colors.text_secondary())
                .size()
                .x
                + 12.0;
            x -= width;
            chip(painter, theme, ty, Pos2::new(x, rect.bottom() - 27.0), "needs approval", true);
        }
        y += 80.0;
        if y + 72.0 > area.bottom() {
            break;
        }
    }

    // Quick actions: run the first workflow, or jump to the composer.
    let actions_y = area.bottom() - 34.0;
    let run = Rect::from_min_size(Pos2::new(area.left(), actions_y), Vec2::new(118.0, 30.0));
    let response = widgets::button_in(ui, theme, ty, focus, run, "Workflow builder", ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(run)) {
        state.tab = Tab::Workflows;
    }
    let create = Rect::from_min_size(Pos2::new(run.right() + 8.0, actions_y), Vec2::new(128.0, 30.0));
    let response = widgets::button_in(ui, theme, ty, focus, create, "Create a skill", ButtonKind::Primary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(create)) {
        state.tab = Tab::Custom;
    }
}

fn draw_custom(
    state: &mut SkillsFlowState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    area: Rect,
    focus: &mut Focus,
) {
    painter.text(
        Pos2::new(area.left(), area.top()),
        Align2::LEFT_TOP,
        "Describe a skill in your own words",
        ty.medium(ty.section),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(area.left(), area.top() + 30.0),
        Align2::LEFT_TOP,
        "Aether drafts the skill locally. Permissions come from the task, never from prose.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let input = Rect::from_min_size(Pos2::new(area.left(), area.top() + 58.0), Vec2::new(area.width() - 140.0, 34.0));
    field(ui, theme, ty, input, &mut state.skill_input, "e.g. Summarize my study notes every evening", "custom-skill");
    let create = Rect::from_min_size(Pos2::new(input.right() + 8.0, input.top()), Vec2::new(132.0, 34.0));
    let response = widgets::button_in(ui, theme, ty, focus, create, "Draft skill", ButtonKind::Primary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(create)) {
        match automation::draft_from_text(&state.skill_input) {
            Ok(draft) => state.draft = Some(draft),
            Err(error) => state.notice = Some(error),
        }
    }

    let mut y = input.bottom() + 16.0;
    if let Some(draft) = state.draft.clone() {
        let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 168.0));
        card(painter, theme, rect, true);
        painter.text(
            Pos2::new(rect.left() + 14.0, rect.top() + 20.0),
            Align2::LEFT_BOTTOM,
            &draft.name,
            ty.medium(ty.body),
            theme.colors.text_primary(),
        );
        painter.text(
            Pos2::new(rect.left() + 14.0, rect.top() + 40.0),
            Align2::LEFT_TOP,
            short(&draft.description, 82),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let mut x = rect.left() + 14.0;
        for capability in &draft.capabilities {
            x += chip(painter, theme, ty, Pos2::new(x, rect.top() + 62.0), capability.key(), false) + 6.0;
        }
        if draft.capabilities.is_empty() {
            painter.text(
                Pos2::new(rect.left() + 14.0, rect.top() + 66.0),
                Align2::LEFT_TOP,
                "No permissions requested.",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        if draft.needs_approval {
            chip(painter, theme, ty, Pos2::new(rect.left() + 14.0, rect.top() + 88.0), "needs approval", true);
        }
        if draft.injection_detected {
            painter.text(
                Pos2::new(rect.left() + 14.0, rect.top() + 118.0),
                Align2::LEFT_TOP,
                "Blocked an instruction that tried to widen permissions. The draft keeps only the task's capabilities.",
                ty.regular(ty.caption),
                theme.colors.warning(),
            );
        }
        let save = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.bottom() - 42.0), Vec2::new(136.0, 30.0));
        let response = widgets::button_in(ui, theme, ty, focus, save, "Save to library", ButtonKind::Primary);
        if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(save)) {
            let skill = automation::skill_from_draft(&draft);
            state.engine.library.insert_skill(skill);
            state.persist();
            state.notice = Some(format!("{} saved to your local library.", draft.name));
            state.draft = None;
            state.skill_input.clear();
        }
        let discard = Rect::from_min_size(Pos2::new(save.right() + 8.0, save.top()), Vec2::new(96.0, 30.0));
        let response = widgets::button_in(ui, theme, ty, focus, discard, "Discard", ButtonKind::Ghost);
        if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(discard)) {
            state.draft = None;
        }
        y = rect.bottom() + 12.0;
    }

    let custom: Vec<_> = state
        .engine
        .library
        .skills
        .values()
        .filter(|skill| skill.kind == SkillKind::Custom)
        .cloned()
        .collect();
    if !custom.is_empty() && y < area.bottom() - 22.0 {
        painter.text(
            Pos2::new(area.left(), y),
            Align2::LEFT_TOP,
            format!("Your custom skills ({})", custom.len()),
            ty.medium(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 20.0;
        for skill in custom.iter().take(3) {
            if y > area.bottom() - 20.0 {
                break;
            }
            painter.text(
                Pos2::new(area.left(), y),
                Align2::LEFT_TOP,
                format!("{} — {}", skill.name, short(&skill.description, 60)),
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            y += 18.0;
        }
    }
    if let Some(notice) = &state.notice {
        painter.text(
            Pos2::new(area.left(), area.bottom() - 18.0),
            Align2::LEFT_TOP,
            short(notice, 96),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
    }
}

fn draw_workflows(
    state: &mut SkillsFlowState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    area: Rect,
    focus: &mut Focus,
) {
    let list_w = 168.0;
    let graph = Rect::from_min_max(
        Pos2::new(area.left() + list_w + 14.0, area.top()),
        Pos2::new(area.right(), area.bottom()),
    );

    // Natural-language creation sits at the top of the list column so it can
    // never collide with the inspector in the graph column.
    let composer = Rect::from_min_size(Pos2::new(area.left(), area.top()), Vec2::new(list_w, 28.0));
    field(ui, theme, ty, composer, &mut state.workflow_input, "Describe a flow", "wf-nl");
    let build = Rect::from_min_size(Pos2::new(area.left(), area.top() + 32.0), Vec2::new(96.0, 26.0));
    let response = widgets::button_in(ui, theme, ty, focus, build, "Build flow", ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(build)) {
        match automation::workflow_from_text(&state.workflow_input) {
            Ok(workflow) => {
                let id = workflow.id.clone();
                let caps = automation::workflow_capabilities(&workflow);
                state.engine.grant_all(&id.0, &caps);
                state
                    .engine
                    .library
                    .workflows
                    .insert(id.0.clone(), workflow);
                state.selected = Some(id.0);
                state.notice = Some("Workflow drafted. Review each step below.".into());
                state.persist();
            }
            Err(error) => state.notice = Some(error),
        }
    }

    // Workflow list.
    let mut y = area.top() + 68.0;
    for workflow in state.engine.library.workflows.values().cloned().collect::<Vec<_>>().iter().take(6) {
        let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(list_w, 40.0));
        let selected = state.selected.as_deref() == Some(workflow.id.0.as_str());
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
            painter.rect_stroke(row, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.accent()));
        }
        painter.text(
            Pos2::new(row.left() + 10.0, row.top() + 14.0),
            Align2::LEFT_CENTER,
            short(&workflow.name, 20),
            ty.medium(ty.caption),
            theme.colors.text_primary(),
        );
        painter.text(
            Pos2::new(row.left() + 10.0, row.top() + 29.0),
            Align2::LEFT_CENTER,
            short(&trigger_label(workflow), 24),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if click(ui, focus, theme, row, &format!("wf-{}", workflow.id.0)) {
            state.selected = Some(workflow.id.0.clone());
            state.selected_step = None;
        }
        y += 46.0;
    }

    let Some(workflow) = state.selected_workflow().cloned() else {
        painter.text(
            Pos2::new(graph.left(), graph.top()),
            Align2::LEFT_TOP,
            "No workflow selected.",
            ty.regular(ty.body),
            theme.colors.text_tertiary(),
        );
        return;
    };

    painter.text(
        Pos2::new(graph.left(), graph.top() + 4.0),
        Align2::LEFT_TOP,
        short(&workflow.name, 40),
        ty.medium(ty.body),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(graph.left(), graph.top() + 24.0),
        Align2::LEFT_TOP,
        format!("Trigger: {}", trigger_label(&workflow)),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    // Run / activate. A bounded workflow that has reached its bound is shown as
    // expired with no run control at all, instead of a button that does nothing.
    let schedule_state = state.engine.schedule_state(&workflow, &state.host.now);
    let bound_reason = state.engine.disabled_reason(&workflow, &state.host.now);
    if let Some(reason) = &bound_reason {
        let pill = Rect::from_min_size(
            Pos2::new(graph.right() - 180.0, graph.top()),
            Vec2::new(180.0, 26.0),
        );
        let label = match schedule_state {
            ScheduleState::Expired { .. } => "Expired · stopped",
            ScheduleState::Exhausted { .. } => "Run limit reached",
            ScheduleState::InvalidBound => "Fix the end date",
            ScheduleState::Running => "Disabled",
        };
        disabled_pill(painter, theme, ty, pill, label);
        let response = ui.interact(pill, egui::Id::new("skills-bound"), Sense::hover());
        let _ = response.on_hover_text_at_pointer(reason.clone());
        painter.text(
            Pos2::new(graph.left(), graph.top() + 40.0),
            Align2::LEFT_TOP,
            short(reason, 96),
            ty.regular(ty.caption),
            theme.colors.warning(),
        );
    } else {
        let run = Rect::from_min_size(Pos2::new(graph.right() - 180.0, graph.top()), Vec2::new(84.0, 26.0));
        let response = widgets::button_in(ui, theme, ty, focus, run, "Run now", ButtonKind::Primary);
        if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(run)) {
            match state.engine.run_manual(&workflow.id, &state.host) {
                Ok(report) => {
                    state.notice = Some(if report.duplicate {
                        "That run already happened; nothing was repeated.".into()
                    } else {
                        format!("Run {}: {}", short(&report.record.id.0, 12), status_label(report.record.status))
                    });
                    state.persist();
                }
                Err(error) => state.notice = Some(error),
            }
        }
        let activate = Rect::from_min_size(Pos2::new(graph.right() - 88.0, graph.top()), Vec2::new(88.0, 26.0));
        let active = state.engine.is_active(&workflow.id);
        let response = widgets::button_in(
            ui,
            theme,
            ty,
            focus,
            activate,
            if active { "Deactivate" } else { "Activate" },
            if active { ButtonKind::Secondary } else { ButtonKind::Primary },
        );
        if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(activate)) {
            if active {
                state.engine.set_active(&workflow.id, false);
                state.notice = Some("Workflow deactivated.".into());
            } else {
                match state.engine.activate(&workflow.id) {
                    Ok(()) => state.notice = Some("Activated. It will run locally.".into()),
                    Err(error) => {
                        state.notice = Some(error);
                        state.tab = Tab::Permissions;
                    }
                }
            }
            state.persist();
        }
    }

    // Node graph.
    let inspector_h = 172.0;
    let graph_bottom = graph.bottom() - inspector_h;
    let mut y = graph.top() + if bound_reason.is_some() { 62.0 } else { 46.0 };
    let node_w = graph.width();
    for (index, step) in workflow.steps.iter().enumerate() {
        let node = Rect::from_min_size(Pos2::new(graph.left(), y), Vec2::new(node_w, 44.0));
        if node.bottom() > graph_bottom {
            painter.text(
                Pos2::new(graph.left(), graph_bottom - 18.0),
                Align2::LEFT_BOTTOM,
                format!("+{} more steps", workflow.steps.len() - index),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            break;
        }
        let selected = state.selected_step == Some(step.id.0);
        if selected {
            painter.rect_filled(node, theme.radii().component("card"), theme.colors.surface(3));
            painter.rect_stroke(node, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.accent()));
        } else {
            card(painter, theme, node, false);
        }
        painter.circle_filled(
            Pos2::new(node.left() + 18.0, node.center().y),
            9.0,
            if selected { theme.colors.accent() } else { theme.colors.surface(3) },
        );
        painter.text(
            Pos2::new(node.left() + 18.0, node.center().y),
            Align2::CENTER_CENTER,
            format!("{}", step.id.0),
            ty.regular(ty.caption),
            if selected { theme.colors.on_accent() } else { theme.colors.text_secondary() },
        );
        painter.text(
            Pos2::new(node.left() + 36.0, node.center().y - 8.0),
            Align2::LEFT_CENTER,
            short(&step.name, 34),
            ty.medium(ty.caption),
            theme.colors.text_primary(),
        );
        painter.text(
            Pos2::new(node.left() + 36.0, node.center().y + 9.0),
            Align2::LEFT_CENTER,
            format!("{} · {}", step.action, short(&describe_inputs(step), 44)),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if let Some(target) = step.on_failure {
            painter.text(
                Pos2::new(node.right() - 12.0, node.center().y),
                Align2::RIGHT_CENTER,
                format!("fail → {target:?}"),
                ty.regular(ty.caption),
                theme.colors.warning(),
            );
        }
        if click(ui, focus, theme, node, &format!("node-{}", step.id.0)) {
            state.selected_step = Some(step.id.0);
        }
        // Connector to the next step.
        if index + 1 < workflow.steps.len() {
            let cx = node.left() + 18.0;
            painter.line_segment(
                [Pos2::new(cx, node.bottom()), Pos2::new(cx, node.bottom() + 8.0)],
                Stroke::new(1.0_f32, theme.colors.border_strong()),
            );
        }
        y = node.bottom() + 8.0;
    }

    // Inspector for manual editing.
    // Follow the graph instead of pinning to the window bottom, so a short
    // workflow does not leave a large empty band and the composer below stays
    // clear of the inspector.
    let inspector_top = (y + 8.0)
        .min(graph.bottom() - inspector_h)
        .max(graph.top() + 46.0);
    let inspector = Rect::from_min_max(
        Pos2::new(graph.left(), inspector_top),
        Pos2::new(graph.right(), inspector_top + inspector_h),
    );
    card(painter, theme, inspector, true);
    let step_index = state
        .selected_step
        .and_then(|id| workflow.steps.iter().position(|step| step.id.0 == id));

    match step_index {
        Some(index) => {
            painter.text(
                Pos2::new(inspector.left() + 12.0, inspector.top() + 10.0),
                Align2::LEFT_TOP,
                format!("Step {} · {}", workflow.steps[index].id.0, workflow.steps[index].action),
                ty.medium(ty.caption),
                theme.colors.text_secondary(),
            );
            paint_step_editor(state, theme, ty, ui, inspector, focus, index);
        }
        None => {
            painter.text(
                Pos2::new(inspector.left() + 12.0, inspector.top() + 12.0),
                Align2::LEFT_TOP,
                "Select a step to edit it, or add one.",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            let add = Rect::from_min_size(Pos2::new(inspector.left() + 12.0, inspector.top() + 36.0), Vec2::new(96.0, 28.0));
            let response = widgets::button_in(ui, theme, ty, focus, add, "Add step", ButtonKind::Secondary);
            if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(add)) {
                add_step(state, &workflow.id, automation::STEP_NOTIFY);
            }
            let condition = Rect::from_min_size(Pos2::new(add.right() + 6.0, add.top()), Vec2::new(104.0, 28.0));
            let response = widgets::button_in(ui, theme, ty, focus, condition, "Add condition", ButtonKind::Secondary);
            if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(condition)) {
                add_step(state, &workflow.id, automation::STEP_CONDITION);
            }
            let delay = Rect::from_min_size(Pos2::new(condition.right() + 6.0, condition.top()), Vec2::new(88.0, 28.0));
            let response = widgets::button_in(ui, theme, ty, focus, delay, "Add delay", ButtonKind::Ghost);
            if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(delay)) {
                add_step(state, &workflow.id, automation::STEP_DELAY);
            }
        }
    }

    if let Some(notice) = &state.notice {
        painter.text(
            Pos2::new(graph.left(), graph.bottom() + 2.0),
            Align2::LEFT_TOP,
            short(notice, 80),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }
}

fn describe_inputs(step: &WorkflowStep) -> String {
    step.inputs
        .iter()
        .take(2)
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn paint_step_editor(
    state: &mut SkillsFlowState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    inspector: Rect,
    focus: &mut Focus,
    index: usize,
) {
    let Some(id) = state.selected.clone() else { return };
    let next_node = state
        .engine
        .library
        .workflows
        .get(&id)
        .and_then(|workflow| workflow.steps.get(index + 1))
        .map(|candidate| candidate.id);
    let Some(workflow) = state.engine.library.workflows.get_mut(&id) else { return };
    let Some(step) = workflow.steps.get_mut(index) else { return };

    let label_w = 74.0;
    let row = |offset: f32| {
        Rect::from_min_size(
            Pos2::new(inspector.left() + 12.0 + label_w, inspector.top() + offset),
            Vec2::new(inspector.width() - 24.0 - label_w - 100.0, 26.0),
        )
    };

    painter_label(ui, theme, ty, inspector, 34.0, "Name");
    let mut dirty = field(ui, theme, ty, row(30.0), &mut step.name, "step name", "step-name")
        .lost_focus();

    // Up to two inputs, editable in place.
    let mut keys: Vec<String> = step.inputs.keys().take(2).cloned().collect();
    for (slot, key) in keys.drain(..).enumerate() {
        let offset = 64.0 + slot as f32 * 30.0;
        painter_label(ui, theme, ty, inspector, offset + 4.0, &short(&key, 10));
        if let Some(value) = step.inputs.get_mut(&key) {
            let id_source = format!("input-{index}-{slot}");
            if field(ui, theme, ty, row(offset), value, &key, &id_source).lost_focus() {
                dirty = true;
            }
        }
    }
    if step.inputs.is_empty() {
        painter_label(ui, theme, ty, inspector, 66.0, "No inputs");
    }

    // Branch declaration: failure goes to the next step or nowhere.
    let branch = Rect::from_min_size(
        Pos2::new(inspector.right() - 100.0, inspector.top() + 30.0),
        Vec2::new(88.0, 26.0),
    );
    let painter = ui.painter().clone();
    painter.rect_filled(branch, theme.radii().component("control"), theme.colors.surface(2));
    painter.rect_stroke(branch, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
    painter.text(
        branch.center(),
        Align2::CENTER_CENTER,
        if step.on_failure.is_some() { "Fail: branch" } else { "Fail: stop" },
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    if click(ui, focus, theme, branch, "branch-toggle") {
        if step.on_failure.is_some() {
            step.on_failure = None;
        } else {
            step.on_failure = next_node;
        }
        dirty = true;
    }

    let actions_y = inspector.bottom() - 34.0;
    let add = Rect::from_min_size(Pos2::new(inspector.left() + 12.0, actions_y), Vec2::new(92.0, 26.0));
    let response = widgets::button_in(ui, theme, ty, focus, add, "Add step", ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(add)) {
        add_step(state, &WorkflowId(id.clone()), automation::STEP_NOTIFY);
        return;
    }
    let remove = Rect::from_min_size(Pos2::new(add.right() + 6.0, add.top()), Vec2::new(92.0, 26.0));
    let response = widgets::button_in(ui, theme, ty, focus, remove, "Remove", ButtonKind::Ghost);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(remove)) {
        if let Some(workflow) = state.engine.library.workflows.get_mut(&id) {
            workflow.steps.remove(index);
            workflow.entry = workflow.steps.first().map(|step| step.id);
        }
        state.selected_step = None;
        dirty = true;
    }
    if dirty {
        state.persist();
    }
}

fn painter_label(ui: &Ui, theme: &Theme, ty: &Type, inspector: Rect, y: f32, text: &str) {
    ui.painter().text(
        Pos2::new(inspector.left() + 12.0, inspector.top() + y + 9.0),
        Align2::LEFT_CENTER,
        text,
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

fn add_step(state: &mut SkillsFlowState, id: &WorkflowId, action: &str) {
    let Some(workflow) = state.engine.library.workflows.get_mut(&id.0) else { return };
    let next_id = workflow.steps.iter().map(|step| step.id.0).max().unwrap_or(0) + 1;
    let (name, inputs) = match action {
        automation::STEP_CONDITION => (
            "Condition",
            vec![
                ("check".to_string(), "path-exists".to_string()),
                ("path".to_string(), "/home/user/Documents".to_string()),
            ],
        ),
        automation::STEP_DELAY => ("Delay", vec![("seconds".to_string(), "5".to_string())]),
        _ => (
            "Notify",
            vec![
                ("title".to_string(), "Aether Flow".to_string()),
                ("body".to_string(), "Workflow step".to_string()),
            ],
        ),
    };
    workflow.steps.push(WorkflowStep {
        id: NodeId(next_id),
        name: name.into(),
        action: action.into(),
        inputs: inputs.into_iter().collect(),
        on_success: None,
        on_failure: None,
    });
    if workflow.entry.is_none() {
        workflow.entry = Some(NodeId(next_id));
    }
    state.selected_step = Some(next_id);
    state.persist();
}

fn draw_history(
    state: &mut SkillsFlowState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    area: Rect,
    focus: &mut Focus,
) {
    let interrupted = state
        .engine
        .library
        .history
        .iter()
        .filter(|record| record.status == ExecutionStatus::Running)
        .count();

    painter.text(
        Pos2::new(area.left(), area.top()),
        Align2::LEFT_TOP,
        "Execution history",
        ty.medium(ty.section),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(area.left(), area.top() + 30.0),
        Align2::LEFT_TOP,
        format!("{} runs · {} notifications · {} interrupted", state.engine.library.history.len(), state.engine.notifications.len(), interrupted),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    if interrupted > 0 {
        let resume = Rect::from_min_size(Pos2::new(area.right() - 170.0, area.top()), Vec2::new(170.0, 28.0));
        let response = widgets::button_in(ui, theme, ty, focus, resume, "Resume interrupted", ButtonKind::Primary);
        if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(resume)) {
            let ids = state.engine.resume_after_reboot(&state.host);
            state.notice = Some(format!("Resumed {} interrupted run(s).", ids.len()));
            state.persist();
        }
    }

    let mut y = area.top() + 62.0;
    let records: Vec<_> = state.engine.library.history.iter().rev().take(6).cloned().collect();
    if records.is_empty() {
        painter.text(
            Pos2::new(area.left(), y + 8.0),
            Align2::LEFT_TOP,
            "No executions yet. Run a workflow from the builder.",
            ty.regular(ty.body),
            theme.colors.text_tertiary(),
        );
    }
    for record in records {
        let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 46.0));
        if rect.bottom() > area.bottom() { break; }
        card(painter, theme, rect, false);
        let color = status_color(theme, record.status);
        painter.circle_filled(Pos2::new(rect.left() + 14.0, rect.center().y), 3.5, color);
        painter.text(
            Pos2::new(rect.left() + 26.0, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            short(
                state
                    .engine
                    .library
                    .workflows
                    .get(&record.workflow_id.0)
                    .map(|workflow| workflow.name.as_str())
                    .unwrap_or(&record.workflow_id.0),
                30,
            ),
            ty.medium(ty.caption),
            theme.colors.text_primary(),
        );
        let total = state
            .engine
            .library
            .workflows
            .get(&record.workflow_id.0)
            .map(|workflow| workflow.steps.len())
            .unwrap_or(0);
        painter.text(
            Pos2::new(rect.left() + 26.0, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            match &record.error {
                Some(error) => short(error, 52),
                None => format!(
                    "{} · {}/{} steps · {}",
                    status_label(record.status),
                    record.completed_nodes.len(),
                    total,
                    record.started.0.format("%H:%M UTC")
                ),
            },
            ty.regular(ty.caption),
            if record.error.is_some() { theme.colors.danger() } else { theme.colors.text_tertiary() },
        );
        if matches!(record.status, ExecutionStatus::Running | ExecutionStatus::Pending) {
            let cancel = Rect::from_min_size(
                Pos2::new(rect.right() - 78.0, rect.center().y - 13.0),
                Vec2::new(66.0, 26.0),
            );
            let response = widgets::button_in(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Secondary);
            if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(cancel)) {
                state.engine.cancel(&record.id);
                state.notice = Some("Execution cancelled.".into());
                state.persist();
            }
        }
        y += 52.0;
    }

    if let Some(notice) = &state.notice {
        painter.text(
            Pos2::new(area.left(), area.bottom() - 16.0),
            Align2::LEFT_TOP,
            short(notice, 96),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }
}

fn draw_permissions(
    state: &mut SkillsFlowState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    area: Rect,
    focus: &mut Focus,
) {
    painter.text(
        Pos2::new(area.left(), area.top()),
        Align2::LEFT_TOP,
        "Permissions",
        ty.medium(ty.section),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(area.left(), area.top() + 30.0),
        Align2::LEFT_TOP,
        "A workflow can only use what it declared here. Revoking stops the next step immediately.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let mut y = area.top() + 60.0;
    for workflow in state.engine.library.workflows.values().cloned().collect::<Vec<_>>() {
        if y + 56.0 > area.bottom() { break; }
        let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 52.0));
        card(painter, theme, rect, false);
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            short(&workflow.name, 22),
            ty.medium(ty.caption),
            theme.colors.text_primary(),
        );
        let declared = automation::workflow_capabilities(&workflow);
        let mut x = rect.left() + 150.0;
        if declared.is_empty() {
            painter.text(
                Pos2::new(x, rect.center().y),
                Align2::LEFT_CENTER,
                "no permissions requested",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        for capability in declared {
            let granted = state.engine.granted(&workflow.id.0).contains(&capability);
            let label = capability.key();
            let width = painter
                .layout_no_wrap(label.to_owned(), ty.regular(ty.caption), theme.colors.text_secondary())
                .size()
                .x
                + 14.0;
            let pill = Rect::from_min_size(Pos2::new(x, rect.center().y - 9.0), Vec2::new(width, 18.0));
            chip(painter, theme, ty, pill.min, label, granted);
            if click(ui, focus, theme, pill, &format!("cap-{}-{}", workflow.id.0, label)) {
                if granted {
                    state.engine.revoke(&workflow.id.0, capability);
                    state.engine.set_active(&workflow.id, false);
                    state.notice = Some(format!("{label} revoked; the workflow was deactivated."));
                } else {
                    state.engine.grant(&workflow.id.0, capability);
                    state.notice = Some(format!("{label} granted."));
                }
            }
            x += width + 6.0;
            if x > rect.right() - 20.0 { break; }
        }
        y += 58.0;
    }
    if let Some(notice) = &state.notice {
        painter.text(
            Pos2::new(area.left(), area.bottom() - 16.0),
            Align2::LEFT_TOP,
            short(notice, 96),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }
}

fn draw_activation(
    state: &mut SkillsFlowState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    area: Rect,
    focus: &mut Focus,
) {
    painter.text(
        Pos2::new(area.left(), area.top()),
        Align2::LEFT_TOP,
        "Activation",
        ty.medium(ty.section),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(area.left(), area.top() + 30.0),
        Align2::LEFT_TOP,
        "Scheduled workflows survive reboot. Destructive steps need a separate approval.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let check = Rect::from_min_size(Pos2::new(area.right() - 170.0, area.top() - 2.0), Vec2::new(170.0, 28.0));
    let response = widgets::button_in(ui, theme, ty, focus, check, "Check schedules now", ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(check)) {
        let report = state.engine.tick(&state.host, &[]);
        state.notice = Some(format!(
            "{} started · {} duplicates · {} blocked",
            report.started.len(),
            report.duplicates,
            report.blocked.len()
        ));
        state.persist();
    }

    let mut y = area.top() + 60.0;
    for workflow in state.engine.library.workflows.values().cloned().collect::<Vec<_>>() {
        if y + 50.0 > area.bottom() { break; }
        let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 46.0));
        card(painter, theme, rect, false);
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            short(&workflow.name, 24),
            ty.medium(ty.caption),
            theme.colors.text_primary(),
        );
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.center().y + 8.0),
            Align2::LEFT_CENTER,
            trigger_label(&workflow),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        // A workflow past its bound is disabled: no switch, no activation.
        if let Some(reason) = state.engine.disabled_reason(&workflow, &state.host.now) {
            let status = match state.engine.schedule_state(&workflow, &state.host.now) {
                ScheduleState::Expired { .. } => "Expired",
                ScheduleState::Exhausted { .. } => "Limit reached",
                ScheduleState::InvalidBound => "Bad end date",
                ScheduleState::Running => "Disabled",
            };
            painter.text(
                Pos2::new(rect.right() - 12.0, rect.center().y),
                Align2::RIGHT_CENTER,
                status,
                ty.medium(ty.caption),
                theme.colors.warning(),
            );
            if click(ui, focus, theme, rect, &format!("activation-row-{}", workflow.id.0)) {
                state.notice = Some(reason);
            }
            y += 52.0;
            continue;
        }
        // Destructive approval switch.
        let destructive = automation::workflow_capabilities(&workflow)
            .iter()
            .any(|capability| matches!(capability, Capability::DeleteFiles | Capability::WriteFiles));
        if destructive {
            painter.text(
                Pos2::new(rect.right() - 214.0, rect.center().y),
                Align2::LEFT_CENTER,
                "Allow destructive",
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            let toggle = Rect::from_min_size(Pos2::new(rect.right() - 112.0, rect.center().y - 10.0), Vec2::new(36.0, 20.0));
            if switch(ui, focus, theme, toggle, state.engine.destructive_approved(&workflow.id), &format!("destructive-{}", workflow.id.0)) {
                let now = !state.engine.destructive_approved(&workflow.id);
                state.engine.approve_destructive(&workflow.id, now);
                state.persist();
            }
        }
        let toggle = Rect::from_min_size(Pos2::new(rect.right() - 40.0, rect.center().y - 10.0), Vec2::new(36.0, 20.0));
        let active = state.engine.is_active(&workflow.id);
        if switch(ui, focus, theme, toggle, active, &format!("active-{}", workflow.id.0)) {
            if active {
                state.engine.set_active(&workflow.id, false);
            } else {
                match state.engine.activate(&workflow.id) {
                    Ok(()) => state.notice = Some(format!("{} activated.", workflow.name)),
                    Err(error) => {
                        state.notice = Some(error);
                        state.tab = Tab::Permissions;
                    }
                }
            }
            state.persist();
        }
        y += 52.0;
    }

    if let Some(notice) = &state.notice {
        painter.text(
            Pos2::new(area.left(), area.bottom() - 16.0),
            Align2::LEFT_TOP,
            short(notice, 96),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
    }

    // Notification strip: the last local notification, if any.
    if let Some(note) = state.engine.notifications.last() {
        let rect = Rect::from_min_size(
            Pos2::new(area.left(), area.bottom() - 44.0),
            Vec2::new(area.width(), 24.0),
        );
        painter.text(
            Pos2::new(rect.left(), rect.top()),
            Align2::LEFT_TOP,
            format!("Last local notification: {} — {}", short(&note.title, 24), short(&note.body, 52)),
            ty.regular(ty.caption),
            theme.colors.accent(),
        );
    }
}
