//! Space profiles, switching, restoration, triggers, verification and the
//! small persistence format. All decisions live here so the harness can drive
//! them without a window.

use super::*;

pub const MAX_SPACES: usize = 64;

fn frame(x: f32, y: f32, w: f32, h: f32) -> Frame {
    Frame::new(x, y, w, h)
}

fn plan(id: WindowId, workspace: usize, frame: Frame) -> WindowPlan {
    WindowPlan { id, workspace, frame, open: true, group: None }
}

fn study() -> Space {
    Space {
        id: "study".into(),
        name: "Study".into(),
        profile: ProfileKind::Study,
        builtin: true,
        wallpaper: Wallpaper::Flow,
        mode: Mode::Dark,
        desktops: 2,
        desktop_names: vec!["Reading".into(), "Reference".into()],
        pinned: vec![WindowId::Files, WindowId::Assistant],
        tiling: true,
        windows: vec![
            plan(WindowId::Files, 0, frame(0.02, 0.06, 0.47, 0.86)),
            plan(WindowId::Assistant, 0, frame(0.51, 0.06, 0.47, 0.86)),
            plan(WindowId::Settings, 1, frame(0.06, 0.08, 0.88, 0.84)),
        ],
        notify: Notify::Important,
        dnd: true,
        power: Profile::Saver,
        startup: Startup::Restore,
        workflow: "Summarise the open reading and list what to review first.".into(),
        triggers: vec![Trigger::Manual],
        auto: false,
    }
}

fn work() -> Space {
    Space {
        id: "work".into(),
        name: "Work".into(),
        profile: ProfileKind::Work,
        builtin: true,
        wallpaper: Wallpaper::Dusk,
        mode: Mode::Dark,
        desktops: 3,
        desktop_names: vec!["Writing".into(), "Calls".into(), "Admin".into()],
        pinned: vec![WindowId::Files, WindowId::Settings, WindowId::Store, WindowId::Assistant],
        tiling: false,
        windows: vec![
            plan(WindowId::Files, 0, frame(0.03, 0.07, 0.56, 0.70)),
            plan(WindowId::Assistant, 0, frame(0.62, 0.10, 0.34, 0.62)),
            plan(WindowId::Settings, 1, frame(0.08, 0.08, 0.84, 0.80)),
            plan(WindowId::Store, 2, frame(0.10, 0.10, 0.80, 0.78)),
        ],
        notify: Notify::All,
        dnd: false,
        power: Profile::Balanced,
        startup: Startup::Restore,
        workflow: "Start the day: files beside the assistant, calls on desktop two.".into(),
        triggers: vec![Trigger::Manual],
        auto: false,
    }
}

fn gaming() -> Space {
    Space {
        id: "gaming".into(),
        name: "Gaming".into(),
        profile: ProfileKind::Gaming,
        builtin: true,
        wallpaper: Wallpaper::Meadow,
        mode: Mode::Dark,
        desktops: 1,
        desktop_names: vec!["Play".into()],
        pinned: vec![WindowId::Store, WindowId::Monitor],
        tiling: false,
        windows: vec![
            plan(WindowId::Store, 0, frame(0.04, 0.05, 0.92, 0.88)),
            plan(WindowId::Monitor, 0, frame(0.64, 0.10, 0.30, 0.46)),
        ],
        notify: Notify::None,
        dnd: true,
        power: Profile::Performance,
        startup: Startup::Restore,
        workflow: "Hold notifications, raise the power profile, leave one desktop.".into(),
        triggers: vec![Trigger::Manual],
        auto: false,
    }
}

fn personal() -> Space {
    Space {
        id: "personal".into(),
        name: "Personal".into(),
        profile: ProfileKind::Personal,
        builtin: true,
        wallpaper: Wallpaper::Flow,
        mode: Mode::Light,
        desktops: 2,
        desktop_names: vec!["Home".into(), "Plans".into()],
        pinned: vec![WindowId::Files, WindowId::Connect],
        tiling: false,
        windows: vec![
            plan(WindowId::Files, 0, frame(0.06, 0.08, 0.60, 0.74)),
            plan(WindowId::Connect, 0, frame(0.62, 0.12, 0.34, 0.66)),
        ],
        notify: Notify::All,
        dnd: false,
        power: Profile::Saver,
        startup: Startup::Restore,
        workflow: "Open files and the devices near me, with notifications intact.".into(),
        triggers: vec![Trigger::Manual],
        auto: false,
    }
}

fn creative() -> Space {
    Space {
        id: "creative".into(),
        name: "Creative".into(),
        profile: ProfileKind::Creative,
        builtin: true,
        wallpaper: Wallpaper::Dusk,
        mode: Mode::Dark,
        desktops: 3,
        desktop_names: vec!["Canvas".into(), "Sources".into(), "Export".into()],
        pinned: vec![WindowId::Files, WindowId::Monitor, WindowId::Store],
        tiling: true,
        windows: vec![
            plan(WindowId::Files, 0, frame(0.02, 0.06, 0.62, 0.86)),
            plan(WindowId::Monitor, 0, frame(0.66, 0.06, 0.32, 0.50)),
            plan(WindowId::Store, 1, frame(0.08, 0.10, 0.84, 0.78)),
        ],
        notify: Notify::Important,
        dnd: false,
        power: Profile::Performance,
        startup: Startup::Restore,
        workflow: "Lay out files and the performance monitor side by side, references behind.".into(),
        triggers: vec![Trigger::Manual],
        auto: false,
    }
}

pub(super) fn default_spaces() -> Vec<Space> {
    vec![study(), work(), gaming(), personal(), creative()]
}

fn now_label() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

fn push_event(spaces: &mut Spaces, action: &str, detail: &str, ok: bool) {
    spaces.events.insert(0, Event { at: now_label(), action: action.into(), detail: detail.into(), ok });
    if spaces.events.len() > 12 {
        spaces.events.truncate(12);
    }
}

fn default_window(id: WindowId) -> WindowPlan {
    WindowPlan { id, workspace: 0, frame: frame(0.12, 0.1, 0.76, 0.8), open: false, group: None }
}

fn complete(mut windows: Vec<WindowPlan>) -> Vec<WindowPlan> {
    let mut all = Vec::new();
    for id in WindowId::all() {
        // The dashboard is the surface doing the switching; no Space owns it,
        // so it is never hidden by a switch.
        if id == WindowId::Spaces {
            continue;
        }
        if let Some(index) = windows.iter().position(|window| window.id == id) {
            all.push(windows.remove(index));
        } else {
            all.push(default_window(id));
        }
    }
    all
}

fn from_snapshot(live: &Live, space: &Space) -> Vec<WindowPlan> {
    let mut windows = live
        .windows
        .iter()
        .filter(|window| window.id != WindowId::Spaces)
        .map(|window| WindowPlan {
            id: window.id,
            workspace: window.workspace.min(space.desktops.saturating_sub(1)),
            frame: window.frame.reflow(live.screen),
            open: window.open,
            group: window.group.clone(),
        })
        .collect::<Vec<_>>();
    for pinned in &space.pinned {
        if !windows.iter().any(|window| window.id == *pinned) {
            let template = space.windows.iter().find(|window| window.id == *pinned);
            windows.push(template.cloned().unwrap_or_else(|| default_window(*pinned)));
        }
    }
    complete(windows)
}

fn window_list(space: &Space) -> Vec<WindowPlan> {
    complete(space.windows.clone())
}

fn steps_for(space: &Space, restored: bool) -> Vec<String> {
    let mut steps = vec![format!("Switch to {} on {} desktop{}", space.name, space.desktops, if space.desktops == 1 { "" } else { "s" })];
    for window in space.windows.iter().filter(|window| window.open).take(5) {
        steps.push(format!("Open {} on {}", window.id.title(), space.desktop_name(window.workspace)));
    }
    steps.push(if space.tiling { "Tile the windows on this desktop".into() } else { "Keep windows floating where they were".into() });
    if space.dnd || space.notify == Notify::None {
        steps.push("Hold notifications".into());
    }
    steps.push(format!("Set {} power", space.power.label()));
    if restored {
        steps.push("Restore the layout from your last visit".into());
    }
    steps
}

pub(super) fn switch_index(spaces: &mut Spaces, index: usize, live: &Live) -> bool {
    if index >= spaces.spaces.len() {
        spaces.notice = Some("That Space is no longer available.".into());
        return false;
    }
    if index == spaces.active {
        spaces.notice = Some(format!("{} is already the active Space.", spaces.spaces[index].name));
        return false;
    }
    spaces.observe(live);
    spaces.snapshots[spaces.active] = Some(live.clone());

    let target = spaces.spaces[index].clone();
    let snapshot = spaces.snapshots[index].clone();
    let restored = matches!(target.startup, Startup::Restore) && snapshot.is_some();
    let windows = match (&target.startup, &snapshot) {
        (Startup::Fresh, _) => complete(Vec::new()),
        (Startup::PinnedOnly, _) => {
            let mut list = Vec::new();
            for pinned in &target.pinned {
                if let Some(template) = target.windows.iter().find(|window| window.id == *pinned) {
                    list.push(template.clone());
                }
            }
            complete(list)
        }
        (Startup::Restore, Some(snapshot)) => from_snapshot(snapshot, &target),
        (Startup::Restore, None) => window_list(&target),
    };
    let workspace = snapshot.as_ref().map(|snapshot| snapshot.workspace.min(target.desktops.saturating_sub(1))).unwrap_or(0);
    let switch = Switch {
        space_id: target.id.clone(),
        name: target.name.clone(),
        profile: target.profile,
        wallpaper: target.wallpaper,
        mode: target.mode,
        desktops: target.desktops,
        workspace,
        tiling: target.tiling,
        pinned: target.pinned.clone(),
        windows,
        notify: target.notify,
        dnd: target.dnd,
        power: target.power,
        startup: target.startup,
        workflow: target.workflow.clone(),
        restored,
        steps: steps_for(&target, restored),
        ai: false,
    };
    spaces.active = index;
    spaces.selected = index;
    spaces.last_switch = Some(switch.clone());
    let open_count = switch.open_count();
    spaces.pending = Some(switch);
    spaces.screen = live.screen;
    spaces.switches = spaces.switches.saturating_add(1);
    spaces.notice = None;
    spaces.flash = Some((format!("{} · {}", target.name, target.desktop_name(workspace)), Instant::now()));
    let detail = format!(
        "{} · {} desktop{} · {} window{} · {}{}",
        target.name,
        target.desktops,
        if target.desktops == 1 { "" } else { "s" },
        open_count,
        if open_count == 1 { "" } else { "s" },
        target.power.label(),
        if restored { " · restored" } else { "" }
    );
    push_event(spaces, "switch", &detail, true);
    true
}

pub(super) fn switch_id(spaces: &mut Spaces, id: &str, live: &Live) -> bool {
    let Some(index) = spaces.spaces.iter().position(|space| space.id == id) else {
        spaces.notice = Some("That Space is no longer available.".into());
        return false;
    };
    switch_index(spaces, index, live)
}

pub(super) fn reapply(spaces: &mut Spaces) -> bool {
    let live = spaces.last_live.clone();
    let target = spaces.spaces[spaces.active].clone();
    let windows = complete(
        live.windows
            .iter()
            .map(|window| WindowPlan {
                id: window.id,
                workspace: window.workspace.min(target.desktops.saturating_sub(1)),
                frame: window.frame.reflow(live.screen),
                open: window.open,
                group: window.group.clone(),
            })
            .collect(),
    );
    let switch = Switch {
        space_id: target.id.clone(),
        name: target.name.clone(),
        profile: target.profile,
        wallpaper: target.wallpaper,
        mode: target.mode,
        desktops: target.desktops,
        workspace: live.workspace.min(target.desktops.saturating_sub(1)),
        tiling: target.tiling,
        pinned: target.pinned.clone(),
        windows,
        notify: target.notify,
        dnd: target.dnd,
        power: target.power,
        startup: target.startup,
        workflow: target.workflow.clone(),
        restored: true,
        steps: vec![format!("Apply {} settings to the current desktop", target.name)],
        ai: false,
    };
    spaces.pending = Some(switch.clone());
    spaces.last_switch = Some(switch);
    spaces.notice = None;
    push_event(spaces, "applied", &format!("{} settings", target.name), true);
    spaces.save();
    true
}

pub(super) fn create_space(spaces: &mut Spaces, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        spaces.notice = Some("Give the Space a name first.".into());
        return false;
    }
    if name.len() > 32 || name.contains('|') || name.contains('\n') {
        spaces.notice = Some("A Space name is up to 32 characters and cannot contain | or line breaks.".into());
        return false;
    }
    if spaces.spaces.iter().any(|space| space.name.eq_ignore_ascii_case(name)) {
        spaces.notice = Some(format!("A Space called {name} already exists."));
        return false;
    }
    if spaces.spaces.len() >= MAX_SPACES {
        spaces.notice = Some(format!("This session holds {MAX_SPACES} Spaces; remove one before adding another."));
        return false;
    }
    let mut next = 1;
    while spaces.spaces.iter().any(|space| space.id == format!("custom-{next}")) {
        next += 1;
    }
    let mut space = spaces.spaces[spaces.active].clone();
    space.id = format!("custom-{next}");
    space.name = name.to_string();
    space.profile = ProfileKind::Custom;
    space.builtin = false;
    space.triggers = vec![Trigger::Manual];
    space.auto = false;
    spaces.spaces.push(space);
    spaces.snapshots.push(None);
    spaces.selected = spaces.spaces.len() - 1;
    spaces.notice = Some(format!("{name} created from {}", spaces.spaces[spaces.active].name));
    push_event(spaces, "created", name, true);
    spaces.save();
    true
}

pub(super) fn delete_space(spaces: &mut Spaces, id: &str) -> bool {
    let Some(index) = spaces.spaces.iter().position(|space| space.id == id) else {
        return false;
    };
    if spaces.spaces[index].builtin {
        spaces.notice = Some("Built-in profiles stay; duplicate one and change the copy.".into());
        return false;
    }
    if index == spaces.active {
        spaces.notice = Some("Switch away before removing the Space you are in.".into());
        return false;
    }
    let removed = spaces.spaces.remove(index);
    spaces.snapshots.remove(index);
    if spaces.active > index {
        spaces.active -= 1;
    }
    spaces.selected = spaces.selected.min(spaces.spaces.len() - 1);
    spaces.notice = Some(format!("{} removed. Its windows stay open in the session.", removed.name));
    push_event(spaces, "removed", &removed.name, true);
    spaces.save();
    true
}

pub(super) fn move_space(spaces: &mut Spaces, from: usize, to: usize) -> bool {
    if from >= spaces.spaces.len() || to >= spaces.spaces.len() || from == to {
        return false;
    }
    let active_id = spaces.spaces[spaces.active].id.clone();
    let space = spaces.spaces.remove(from);
    spaces.spaces.insert(to, space);
    let snapshot = spaces.snapshots.remove(from);
    spaces.snapshots.insert(to, snapshot);
    spaces.active = spaces.spaces.iter().position(|space| space.id == active_id).unwrap_or(0);
    spaces.selected = to;
    let name = spaces.spaces[to].name.clone();
    push_event(spaces, "reordered", &name, true);
    spaces.save();
    true
}

pub(super) fn move_window(spaces: &mut Spaces, id: WindowId, workspace: usize) -> bool {
    let space = &mut spaces.spaces[spaces.active];
    let workspace = workspace.min(space.desktops.saturating_sub(1));
    let mut moved = false;
    if let Some(window) = space.windows.iter_mut().find(|window| window.id == id) {
        window.workspace = workspace;
        window.open = true;
        moved = true;
    } else {
        let mut new = default_window(id);
        new.workspace = workspace;
        new.open = true;
        space.windows.push(new);
        moved = true;
    }
    if moved {
        if let Some(snapshot) = spaces.snapshots[spaces.active].as_mut() {
            if let Some(window) = snapshot.windows.iter_mut().find(|window| window.id == id) {
                window.workspace = workspace;
                window.open = true;
            }
        }
        let name = spaces.spaces[spaces.active].name.clone();
        spaces.notice = Some(format!("{} moved to {} in {name}", id.title(), spaces.spaces[spaces.active].desktop_name(workspace)));
        spaces.flash = Some((format!("{} · {}", id.title(), spaces.spaces[spaces.active].desktop_name(workspace)), Instant::now()));
        push_event(spaces, "arranged", &format!("{} → {}", id.title(), spaces.spaces[spaces.active].desktop_name(workspace)), true);
    }
    moved
}

pub(super) fn plan_for(spaces: &mut Spaces, request: &str) -> bool {
    let text = request.trim().to_lowercase();
    if text.is_empty() {
        spaces.notice = Some("Ask Aether for a Space, for example \"Prepare my Study Space\".".into());
        return false;
    }
    let found = spaces
        .spaces
        .iter()
        .find(|space| text.contains(&space.name.to_lowercase()))
        .map(|space| space.id.clone())
        .or_else(|| {
            let needle = ["study", "work", "gaming", "game", "personal", "creative"]
                .into_iter()
                .find(|word| text.contains(word))?;
            let kind = match needle {
                "game" | "gaming" => ProfileKind::Gaming,
                "study" => ProfileKind::Study,
                "work" => ProfileKind::Work,
                "personal" => ProfileKind::Personal,
                _ => ProfileKind::Creative,
            };
            spaces.spaces.iter().find(|space| space.profile == kind).map(|space| space.id.clone())
        });
    let Some(id) = found else {
        spaces.notice = Some("No Space matches that request. Name a Space or a built-in profile.".into());
        return false;
    };
    let space = spaces.space(&id).cloned().unwrap();
    let steps = steps_for(&space, false);
    let mut body = format!("Switch to {}, open {} window{} across {} desktop{}, set {} power", space.name, space.enabled(), if space.enabled() == 1 { "" } else { "s" }, space.desktops, if space.desktops == 1 { "" } else { "s" }, space.power.label());
    if space.dnd || space.notify == Notify::None {
        body.push_str(", and hold notifications");
    }
    body.push_str(". Existing windows are kept, not closed.");
    spaces.plan = Some(Plan { space_id: id, name: space.name.clone(), body, steps, sensitive: false });
    spaces.notice = None;
    true
}

pub(super) fn execute_plan(spaces: &mut Spaces, approved: bool) -> bool {
    let Some(plan) = spaces.plan.clone() else {
        spaces.notice = Some("There is no plan to run.".into());
        return false;
    };
    if !approved {
        spaces.notice = Some("The plan is ready; approve it before anything moves.".into());
        return false;
    }
    let Some(index) = spaces.spaces.iter().position(|space| space.id == plan.space_id) else {
        spaces.plan = None;
        spaces.notice = Some("That Space was removed after the plan was made.".into());
        return false;
    };
    let live = spaces.last_live.clone();
    if index == spaces.active {
        // Preparing the Space you are already in still arranges it: the plan
        // opens its applications rather than refusing as a redundant switch.
        spaces.observe(&live);
        let target = spaces.spaces[index].clone();
        let windows = window_list(&target);
        let switch = Switch {
            space_id: target.id.clone(),
            name: target.name.clone(),
            profile: target.profile,
            wallpaper: target.wallpaper,
            mode: target.mode,
            desktops: target.desktops,
            workspace: live.workspace.min(target.desktops.saturating_sub(1)),
            tiling: target.tiling,
            pinned: target.pinned.clone(),
            windows,
            notify: target.notify,
            dnd: target.dnd,
            power: target.power,
            startup: target.startup,
            workflow: target.workflow.clone(),
            restored: false,
            steps: plan.steps.clone(),
            ai: true,
        };
        spaces.last_switch = Some(switch.clone());
        spaces.pending = Some(switch);
        spaces.switches = spaces.switches.saturating_add(1);
        spaces.flash = Some((format!("{} · prepared by Aether", target.name), Instant::now()));
        spaces.plan = None;
        spaces.notice = Some(format!("Aether prepared {}; verify the result before relying on it.", target.name));
        push_event(spaces, "aether", &format!("prepared {}", target.name), true);
        return true;
    }
    if !switch_index(spaces, index, &live) {
        return false;
    }
    if let Some(pending) = spaces.pending.as_mut() {
        pending.ai = true;
        pending.steps = plan.steps.clone();
    }
    if let Some(last) = spaces.last_switch.as_mut() {
        last.ai = true;
        last.steps = plan.steps.clone();
    }
    spaces.plan = None;
    spaces.notice = Some(format!("Aether prepared {}; verify the result before relying on it.", plan.name));
    push_event(spaces, "aether", &format!("prepared {}", plan.name), true);
    true
}

pub(super) fn tick(spaces: &mut Spaces, hour: u8, battery: u8) -> bool {
    if spaces.spaces.len() < 2 {
        return false;
    }
    let active_id = spaces.spaces[spaces.active].id.clone();
    let mut chosen: Option<(usize, String)> = None;
    for (index, space) in spaces.spaces.iter().enumerate() {
        if !space.auto || space.id == active_id {
            continue;
        }
        if spaces.last_trigger.as_ref().is_some_and(|(id, last_hour)| *id == space.id && *last_hour == hour) {
            continue;
        }
        for trigger in &space.triggers {
            let fires = match trigger {
                Trigger::Manual => false,
                Trigger::OnLogin => !spaces.login_done,
                Trigger::TimeWindow(start, end) => {
                    if start <= end { hour >= *start && hour < *end } else { hour >= *start || hour < *end }
                }
                Trigger::OnBatteryLow(threshold) => battery < *threshold,
            };
            if fires {
                chosen = Some((index, trigger.key()));
                break;
            }
        }
        if chosen.is_some() {
            break;
        }
    }
    spaces.login_done = true;
    let Some((index, trigger)) = chosen else { return false };
    let live = spaces.last_live.clone();
    if !switch_index(spaces, index, &live) {
        return false;
    }
    let name = spaces.spaces[index].name.clone();
    spaces.last_trigger = Some((spaces.spaces[index].id.clone(), hour));
    spaces.notice = Some(format!("{name} became active because its {trigger} trigger is authorized."));
    push_event(spaces, "trigger", &format!("{name} · {trigger}"), true);
    true
}

pub(super) fn verify(spaces: &mut Spaces, live: &Live, dnd: bool, power_ok: bool) {
    let Some(switch) = spaces.last_switch.clone() else { return };
    let mut checks = Vec::new();
    checks.push(Check { label: "Wallpaper applied".into(), ok: live.wallpaper == switch.wallpaper });
    checks.push(Check { label: format!("On {} desktops", switch.desktops), ok: switch.desktops >= 1 && switch.desktops <= 4 });
    checks.push(Check { label: "Desktop restored".into(), ok: live.workspace < switch.desktops });
    checks.push(Check { label: "Layout matches".into(), ok: live.tiling == switch.tiling });
    checks.push(Check { label: "Do Not Disturb matches".into(), ok: dnd == (switch.dnd || switch.notify == Notify::None) });
    checks.push(Check { label: format!("{} power requested", switch.power.label()), ok: power_ok });
    for window in switch.windows.iter().filter(|window| window.open) {
        let ok = live.window(window.id).is_some_and(|live| live.open && live.workspace == window.workspace);
        checks.push(Check { label: format!("{} on {}", window.id.title(), switch.desktop_name(window.workspace)), ok });
    }
    checks.push(Check {
        label: "No application closed or restarted".into(),
        ok: switch.windows.iter().filter(|window| !window.open).all(|window| live.window(window.id).is_some()),
    });
    let report = Report { checks };
    let passed = report.passed();
    let total = report.checks.len();
    spaces.report = Some(report);
    push_event(spaces, "verified", &format!("{passed}/{total} checks after {}", switch.name), passed == total);
}

// ---------------------------------------------------------------------------
// Persistence: one small line-based file beside the shell's preferences.
// ---------------------------------------------------------------------------

fn window_key(id: WindowId) -> String {
    format!("{id:?}").to_lowercase()
}

fn parse_window(value: &str) -> Option<WindowId> {
    WindowId::all().into_iter().find(|id| window_key(*id) == value.to_ascii_lowercase())
}

fn section_key(section: Section) -> &'static str {
    match section {
        Section::Overview => "overview",
        Section::Spaces => "spaces",
        Section::Layout => "layout",
        Section::Focus => "focus",
    }
}

fn parse_section(value: &str) -> Section {
    match value {
        "spaces" => Section::Spaces,
        "layout" => Section::Layout,
        "focus" => Section::Focus,
        _ => Section::Overview,
    }
}

fn profile_key(profile: ProfileKind) -> &'static str {
    match profile {
        ProfileKind::Study => "study",
        ProfileKind::Work => "work",
        ProfileKind::Gaming => "gaming",
        ProfileKind::Personal => "personal",
        ProfileKind::Creative => "creative",
        ProfileKind::Custom => "custom",
    }
}

fn parse_profile(value: &str) -> ProfileKind {
    match value {
        "study" => ProfileKind::Study,
        "work" => ProfileKind::Work,
        "gaming" => ProfileKind::Gaming,
        "personal" => ProfileKind::Personal,
        "creative" => ProfileKind::Creative,
        _ => ProfileKind::Custom,
    }
}

fn power_key(profile: Profile) -> &'static str {
    match profile {
        Profile::Saver => "saver",
        Profile::Balanced => "balanced",
        Profile::Performance => "performance",
        Profile::Max => "max",
    }
}

fn parse_power(value: &str) -> Profile {
    match value {
        "saver" => Profile::Saver,
        "performance" => Profile::Performance,
        "max" => Profile::Max,
        _ => Profile::Balanced,
    }
}

fn notify_key(value: Notify) -> &'static str {
    match value {
        Notify::All => "all",
        Notify::Important => "important",
        Notify::None => "none",
    }
}

fn parse_notify(value: &str) -> Notify {
    match value {
        "important" => Notify::Important,
        "none" => Notify::None,
        _ => Notify::All,
    }
}

fn startup_key(value: Startup) -> &'static str {
    match value {
        Startup::Restore => "restore",
        Startup::PinnedOnly => "pinned",
        Startup::Fresh => "fresh",
    }
}

fn parse_startup(value: &str) -> Startup {
    match value {
        "fresh" => Startup::Fresh,
        "pinned" => Startup::PinnedOnly,
        _ => Startup::Restore,
    }
}

fn clean(value: &str) -> bool {
    !value.contains('|') && !value.contains('\n') && !value.contains('\r')
}

pub(super) fn encode(spaces: &[Space], active: usize, section: Section) -> Result<String, String> {
    let mut out = String::from("aether-spaces 1\n");
    out.push_str(&format!("active={active}\n"));
    out.push_str(&format!("section={}\n", section_key(section)));
    for space in spaces {
        if !clean(&space.id) || !clean(&space.name) || !clean(&space.workflow) || space.desktop_names.iter().any(|name| !clean(name)) {
            return Err(format!("{} contains a character the Spaces file cannot store", space.name));
        }
        let pinned = space.pinned.iter().map(|id| window_key(*id)).collect::<Vec<_>>().join(",");
        out.push_str(&format!(
            "space|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            space.id,
            space.name,
            profile_key(space.profile),
            if space.builtin { 1 } else { 0 },
            space.wallpaper.key(),
            if space.mode == Mode::Light { "light" } else { "dark" },
            space.desktops,
            if space.tiling { 1 } else { 0 },
            notify_key(space.notify),
            if space.dnd { 1 } else { 0 },
            power_key(space.power),
            startup_key(space.startup),
            if space.auto { 1 } else { 0 },
            pinned,
            space.workflow,
            space.desktop_names.join(","),
            space.triggers.iter().map(Trigger::key).collect::<Vec<_>>().join(","),
        ));
        for window in &space.windows {
            if window.group.as_ref().is_some_and(|group| !clean(group)) {
                return Err("A window group contains a character the Spaces file cannot store".into());
            }
            out.push_str(&format!(
                "window|{}|{}|{}|{}|{}|{:.4}|{:.4}|{:.4}|{:.4}\n",
                space.id,
                window_key(window.id),
                window.workspace,
                if window.open { 1 } else { 0 },
                window.group.clone().unwrap_or_default(),
                window.frame.x,
                window.frame.y,
                window.frame.w,
                window.frame.h,
            ));
        }
        for trigger in &space.triggers {
            out.push_str(&format!("trigger|{}|{}\n", space.id, trigger.key()));
        }
    }
    Ok(out)
}

fn parse_trigger(value: &str) -> Option<Trigger> {
    if value == "manual" {
        return Some(Trigger::Manual);
    }
    if value == "login" {
        return Some(Trigger::OnLogin);
    }
    if let Some(rest) = value.strip_prefix("time:") {
        let (start, end) = rest.split_once('-')?;
        return Some(Trigger::TimeWindow(start.parse().ok()?, end.parse().ok()?));
    }
    if let Some(rest) = value.strip_prefix("battery:") {
        return Some(Trigger::OnBatteryLow(rest.parse().ok()?));
    }
    None
}

pub(super) fn decode(text: &str) -> Result<(Vec<Space>, usize, Section), String> {
    if !text.lines().next().is_some_and(|line| line.trim() == "aether-spaces 1") {
        return Err("unknown format".into());
    }
    let mut active = 0usize;
    let mut section = Section::Overview;
    let mut spaces: Vec<Space> = Vec::new();
    for line in text.lines().skip(1) {
        if let Some(value) = line.strip_prefix("active=") {
            active = value.parse().unwrap_or(0);
            continue;
        }
        if let Some(value) = line.strip_prefix("section=") {
            section = parse_section(value);
            continue;
        }
        let fields: Vec<&str> = line.split('|').collect();
        match fields.as_slice() {
            ["active", value] => active = value.parse().unwrap_or(0),
            ["section", value] => section = parse_section(value),
            ["space", id, name, profile, builtin, wallpaper, mode, desktops, tiling, notify, dnd, power, startup, auto, pinned, workflow, names, triggers] => {
                if spaces.iter().any(|space| space.id == *id) {
                    return Err(format!("duplicate space {id}"));
                }
                let desktops = desktops.parse::<usize>().unwrap_or(2).clamp(1, 4);
                let mut desktop_names: Vec<String> = names.split(',').map(|name| name.to_string()).collect();
                while desktop_names.len() < desktops {
                    desktop_names.push(format!("Desktop {}", desktop_names.len() + 1));
                }
                let mut triggers = triggers.split(',').filter_map(parse_trigger).collect::<Vec<_>>();
                if triggers.is_empty() {
                    triggers.push(Trigger::Manual);
                }
                spaces.push(Space {
                    id: id.to_string(),
                    name: name.to_string(),
                    profile: parse_profile(profile),
                    builtin: *builtin == "1",
                    wallpaper: Wallpaper::parse(wallpaper).unwrap_or(Wallpaper::Flow),
                    mode: if *mode == "light" { Mode::Light } else { Mode::Dark },
                    desktops,
                    desktop_names,
                    pinned: pinned.split(',').filter_map(parse_window).collect(),
                    tiling: *tiling == "1",
                    windows: Vec::new(),
                    notify: parse_notify(notify),
                    dnd: *dnd == "1",
                    power: parse_power(power),
                    startup: parse_startup(startup),
                    workflow: workflow.to_string(),
                    triggers,
                    auto: *auto == "1",
                });
            }
            ["window", space_id, id, workspace, open, group, x, y, w, h] => {
                let Some(space) = spaces.iter_mut().find(|space| space.id == *space_id) else { continue };
                let Some(id) = parse_window(id) else { continue };
                space.windows.push(WindowPlan {
                    id,
                    workspace: workspace.parse::<usize>().unwrap_or(0).min(space.desktops - 1),
                    open: *open == "1",
                    group: if group.is_empty() { None } else { Some(group.to_string()) },
                    frame: Frame::new(x.parse().unwrap_or(0.1), y.parse().unwrap_or(0.1), w.parse().unwrap_or(0.8), h.parse().unwrap_or(0.8)),
                });
            }
            ["trigger", space_id, value] => {
                if let Some(space) = spaces.iter_mut().find(|space| space.id == *space_id) {
                    if let Some(trigger) = parse_trigger(value) {
                        if !space.triggers.contains(&trigger) {
                            space.triggers.push(trigger);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if spaces.is_empty() {
        return Err("no spaces".into());
    }
    for space in &mut spaces {
        space.windows = complete(space.windows.clone());
    }
    let active = active.min(spaces.len() - 1);
    Ok((spaces, active, section))
}
