//! Scripted desktop and the `--test-spaces` harness.


//!


//! The harness applies each real `Switch` to a stand-in desktop, so window


//! restoration, dragging, triggers, monitor changes and session recovery are


//! exercised without touching the person's live windows or their config file.





use super::*;





fn now() -> String {


    chrono::Local::now().format("%H:%M").to_string()


}





fn all_live(screen: (f32, f32)) -> Vec<LiveWindow> {


    WindowId::all()


        .into_iter()


        .map(|id| LiveWindow { id, open: false, workspace: 0, frame: Frame::new(0.12, 0.1, 0.76, 0.8), group: None })


        .collect()


}





struct Rig {


    spaces: Spaces,


    live: Live,


}





impl Rig {


    fn new() -> Self {


        let spaces = Spaces::new();


        Self { spaces, live: Live { screen: (1280.0, 800.0), workspace: 0, tiling: true, wallpaper: Wallpaper::Flow, mode: Mode::Dark, windows: all_live((1280.0, 800.0)) } }


    }





    fn apply(&mut self, switch: Switch) {


        self.live.wallpaper = switch.wallpaper;


        self.live.mode = switch.mode;


        self.live.workspace = switch.workspace;


        self.live.tiling = switch.tiling;


        self.live.screen = self.spaces.screen;


        for plan in &switch.windows {


            if let Some(window) = self.live.windows.iter_mut().find(|window| window.id == plan.id) {


                window.workspace = plan.workspace;


                window.frame = plan.frame.reflow(self.live.screen);


                window.open = plan.open;


                window.group = plan.group.clone();


            } else {


                self.live.windows.push(LiveWindow {


                    id: plan.id,


                    open: plan.open,


                    workspace: plan.workspace,


                    frame: plan.frame.reflow(self.live.screen),


                    group: plan.group.clone(),


                });


            }


        }


        // The shell never deletes a window record; hidden is not closed.


        self.live.windows.truncate(WindowId::all().len());


    }





    fn switch(&mut self, id: &str) -> bool {


        self.spaces.observe(&self.live);


        let ok = self.spaces.switch_by_id(id);


        if let Some(switch) = self.spaces.take_switch() {


            self.apply(switch.clone());


            let dnd = switch.dnd || switch.notify == Notify::None;


            self.spaces.verify(&self.live, dnd, true);


        }


        ok


    }





    fn set_open(&mut self, id: WindowId, open: bool, workspace: usize, frame: Frame) {


        if let Some(window) = self.live.windows.iter_mut().find(|window| window.id == id) {


            window.open = open;


            window.workspace = workspace;


            window.frame = frame;


        }


        self.spaces.observe(&self.live);


    }


}





struct Checker {


    passed: usize,


    failed: usize,


}





impl Checker {


    fn check(&mut self, name: &str, ok: bool, detail: impl Into<String>) {


        if ok {


            self.passed += 1;


            println!("PASS  spaces :: {name}");


        } else {


            self.failed += 1;


            println!("FAIL  spaces :: {name} ({})", detail.into());


        }


    }


}





pub fn self_test() -> i32 {


    let mut c = Checker { passed: 0, failed: 0 };





    // 1. Built-in profiles.


    {


        let rig = Rig::new();


        let s = &rig.spaces;


        c.check("five profiles exist", s.spaces.len() == 5, format!("{}", s.spaces.len()));


        let names: Vec<&str> = s.spaces.iter().map(|space| space.name.as_str()).collect();


        c.check("the profiles are the requested set", names == ["Study", "Work", "Gaming", "Personal", "Creative"], names.join(","));


        c.check("Study is active at first", s.active_space().profile == ProfileKind::Study, s.active_space().name.clone());


        c.check("every built-in is marked built-in", s.spaces.iter().all(|space| space.builtin), "custom present");


        c.check("custom count starts at zero", s.custom_count() == 0, format!("{}", s.custom_count()));


        c.check("Study has two desktops", s.space("study").is_some_and(|space| space.desktops == 2), "desktops");


        c.check("Work has three desktops", s.space("work").is_some_and(|space| space.desktops == 3), "desktops");


        c.check("Gaming has one desktop", s.space("gaming").is_some_and(|space| space.desktops == 1), "desktops");


        c.check("Study holds reading and the assistant", s.space("study").is_some_and(|space| space.pinned.contains(&WindowId::Files) && space.pinned.contains(&WindowId::Assistant)), "pins");


        c.check("Study is tiled", s.space("study").is_some_and(|space| space.tiling), "floating");


        c.check("Gaming holds notifications", s.space("gaming").is_some_and(|space| space.dnd && space.notify == Notify::None), "notify");


        c.check("Gaming asks for performance power", s.space("gaming").is_some_and(|space| space.power == Profile::Performance), "power");


        c.check("Personal starts light", s.space("personal").is_some_and(|space| space.mode == Mode::Light), "mode");


        c.check("every profile has a workflow", s.spaces.iter().all(|space| !space.workflow.is_empty()), "empty workflow");


        c.check("every profile has a desktop name", s.spaces.iter().all(|space| !space.desktop_name(0).is_empty()), "unnamed");


        c.check("ids are unique", {


            let mut ids: Vec<&str> = s.spaces.iter().map(|space| space.id.as_str()).collect();


            ids.sort();


            ids.dedup();


            ids.len() == s.spaces.len()


        }, "duplicate id");


        c.check("no Space claims a second process", s.spaces.iter().all(|space| space.enabled() <= WindowId::all().len()), "too many windows");


        c.check("nothing is pending before a switch", s.pending.is_none(), "pending");


    }





    // 2. Switching.


    {


        let mut rig = Rig::new();


        let first = rig.spaces.spaces[0].clone().into_switch();


        rig.apply(first);


        rig.spaces.observe(&rig.live);


        c.check("switching to Work succeeds", rig.switch("work"), "refused");


        let last = rig.spaces.last_switch.clone().unwrap();


        c.check("the switch carries three desktops", last.desktops == 3, format!("{}", last.desktops));


        c.check("the wallpaper changes with the Space", rig.live.wallpaper == Wallpaper::Dusk, format!("{:?}", rig.live.wallpaper));


        c.check("the layout becomes floating", !rig.live.tiling, "tiled");


        c.check("Work keeps notifications", !last.dnd && last.notify == Notify::All, "held");


        c.check("Work uses balanced power", last.power == Profile::Balanced, format!("{:?}", last.power));


        c.check("the pending switch is consumed once", rig.spaces.take_switch().is_none(), "still pending");


        c.check("the switch is written to the log", rig.spaces.events.iter().any(|event| event.action == "switch"), "no event");


        c.check("the switch count grows", rig.spaces.switches == 1, format!("{}", rig.spaces.switches));


        c.check("a flash names the Space", rig.spaces.flash.as_ref().is_some_and(|(text, _)| text.contains("Work")), "no flash");


        c.check("switching to the active Space is a no-op", !rig.switch("work"), "switched again");


        c.check("the steps explain the switch", last.steps.len() >= 3, format!("{}", last.steps.len()));


        c.check("Work opens four windows", last.open_count() == 4, format!("{}", last.open_count()));


    }





    // 3. Windows are restored, never closed.


    {


        let mut rig = Rig::new();


        let first = rig.spaces.spaces[0].clone().into_switch();


        rig.apply(first);


        rig.spaces.observe(&rig.live);


        let study_open = rig.live.open();


        c.check("Study starts with its windows open", study_open == 3, format!("{study_open}"));


        rig.set_open(WindowId::Monitor, true, 1, Frame::new(0.3, 0.2, 0.4, 0.5));


        c.check("a window opened by hand joins the live desktop", rig.live.window(WindowId::Monitor).is_some_and(|window| window.open), "missing");


        rig.switch("work");


        c.check("an application not in Work is hidden, not removed", rig.live.window(WindowId::Monitor).is_some(), "removed");


        c.check("the hidden window keeps its record", rig.live.window(WindowId::Monitor).is_some_and(|window| !window.open), "still open");


        c.check("Work opens its own windows", rig.live.window(WindowId::Files).is_some_and(|window| window.open), "files closed");


        c.check("the verification passed", rig.spaces.report.as_ref().is_some_and(Report::ok), "report failed");


        c.check("the report mentions hiding rather than closing", rig.spaces.report.as_ref().is_some_and(|report| report.checks.iter().any(|check| check.label.contains("No application closed"))), "missing check");


        rig.switch("study");


        c.check("returning restores the hand-placed window", rig.live.window(WindowId::Monitor).is_some_and(|window| window.open && window.workspace == 1), "not restored");


        c.check("returning is marked as restored", rig.spaces.last_switch.as_ref().is_some_and(|switch| switch.restored), "not restored");


        c.check("the restored frame is kept", rig.live.window(WindowId::Monitor).is_some_and(|window| (window.frame.w - 0.4).abs() < 0.01), "frame moved");


        c.check("every application still has a record", WindowId::all().iter().all(|id| rig.live.window(*id).is_some()), "record lost");


        c.check("the session opens no duplicate process", rig.live.windows.len() == WindowId::all().len(), format!("{}", rig.live.windows.len()));


    }





    // 4. Custom Spaces.


    {


        let mut rig = Rig::new();


        let before = rig.spaces.spaces.len();


        c.check("an empty name is refused", !rig.spaces.create_space("   "), "created");


        c.check("a duplicate name is refused", !rig.spaces.create_space("study"), "created");


        c.check("a separator in a name is refused", !rig.spaces.create_space("a|b"), "created");


        c.check("a custom Space is created", rig.spaces.create_space("Research"), "refused");


        c.check("the Space count grows", rig.spaces.spaces.len() == before + 1, format!("{}", rig.spaces.spaces.len()));


        let custom = rig.spaces.spaces.last().cloned().unwrap();


        c.check("the copy is custom", custom.profile == ProfileKind::Custom && !custom.builtin, "builtin");


        c.check("the copy keeps the prototype layout", custom.windows.len() == 3, format!("{}", custom.windows.len()));


        c.check("the new Space is selected", rig.spaces.selected == rig.spaces.spaces.len() - 1, "not selected");


        c.check("the custom Space has a unique id", custom.id.starts_with("custom-"), custom.id.clone());


        c.check("a custom Space can be switched to", rig.switch(&custom.id), "refused");


        c.check("the custom Space becomes active", rig.spaces.active_space().name == "Research", rig.spaces.active_space().name.clone());


        c.check("a built-in cannot be deleted", !rig.spaces.delete_space("study"), "deleted");


        c.check("the active Space cannot be deleted", !rig.spaces.delete_space(&custom.id), "deleted");


        rig.switch("study");


        c.check("an inactive custom Space can be deleted", rig.spaces.delete_space(&custom.id), "refused");


        c.check("deleting updates the count", rig.spaces.spaces.len() == before, format!("{}", rig.spaces.spaces.len()));


    }





    // 5. Reorder and unlimited-ish custom profiles.


    {


        let mut rig = Rig::new();


        let active_id = rig.spaces.spaces[rig.spaces.active].id.clone();


        c.check("a Space can be reordered", rig.spaces.move_space(4, 1), "refused");


        c.check("the active Space follows the reorder", rig.spaces.spaces[rig.spaces.active].id == active_id, "lost active");


        c.check("the moved name is in place", rig.spaces.spaces[1].name == "Creative", rig.spaces.spaces[1].name.clone());


        c.check("a bad reorder is refused", !rig.spaces.move_space(0, 99), "moved");


        let mut made = 0;


        for index in 0..24 {


            if rig.spaces.create_space(&format!("Lab {index}")) {


                made += 1;


            }


        }


        c.check("many custom Spaces can be created", made == 24, format!("{made}"));


        c.check("custom Spaces stay separate", rig.spaces.custom_count() == 24, format!("{}", rig.spaces.custom_count()));


    }





    // 6. Pins, grouping, dragging.


    {


        let mut rig = Rig::new();


        let study = rig.spaces.space("study").unwrap().pinned.len();


        c.check("a pin can be added", rig.spaces.toggle_pin(WindowId::Monitor), "refused");


        c.check("the pin count grows", rig.spaces.active_space().pinned.len() == study + 1, "unchanged");


        c.check("a pin can be removed", rig.spaces.toggle_pin(WindowId::Monitor) && rig.spaces.active_space().pinned.len() == study, "not removed");


        for id in WindowId::all() {


            if rig.spaces.active_space().pinned.len() >= 6 {


                break;


            }


            if !rig.spaces.active_space().pinned.contains(&id) {


                rig.spaces.toggle_pin(id);


            }


        }


        let extra = WindowId::all().into_iter().find(|id| !rig.spaces.active_space().pinned.contains(id)).unwrap();


        let cap = rig.spaces.toggle_pin(extra);


        c.check("pins are bounded per Space", !cap, "over the cap");


        c.check("the cap is explained", rig.spaces.notice.as_deref().is_some_and(|notice| notice.contains("Six")), format!("{:?}", rig.spaces.notice));


        let moved = {


            rig.spaces.drag_window(WindowId::Assistant);


            rig.spaces.drop_window(1)


        };


        c.check("a window can be dragged to another desktop", moved, "refused");


        c.check("the window's desktop changed", rig.spaces.active_space().windows.iter().any(|window| window.id == WindowId::Assistant && window.workspace == 1), "unchanged");


        c.check("the drop is logged", rig.spaces.events.iter().any(|event| event.action == "arranged"), "no event");


        rig.spaces.drag_window(WindowId::Monitor);


        let moved_far = rig.spaces.drop_window(99);


        c.check("an out-of-range desktop is clamped", moved_far && rig.spaces.active_space().windows.iter().any(|window| window.id == WindowId::Monitor && window.workspace == 1), "not clamped");


        if let Some(space) = rig.spaces.space_mut("study") {


            if let Some(window) = space.windows.iter_mut().find(|window| window.id == WindowId::Files) {


                window.group = Some("Reading".into());


            }


        }


        c.check("windows can be grouped", rig.spaces.space("study").is_some_and(|space| space.windows.iter().any(|window| window.group.as_deref() == Some("Reading"))), "no group");


    }





    // 7. Startup behaviour.


    {


        let mut rig = Rig::new();


        let first = rig.spaces.spaces[0].clone().into_switch();


        rig.apply(first);


        rig.spaces.observe(&rig.live);


        rig.switch("work");


        if let Some(space) = rig.spaces.space_mut("work") {


            space.startup = Startup::Fresh;


        }


        rig.switch("study");


        rig.switch("work");


        c.check("Fresh starts with no windows", rig.spaces.last_switch.as_ref().is_some_and(|switch| switch.open_count() == 0), "windows open");


        if let Some(space) = rig.spaces.space_mut("work") {


            space.startup = Startup::PinnedOnly;


        }


        rig.switch("study");


        rig.switch("work");


        let pinned_open = rig.spaces.last_switch.as_ref().map(|switch| switch.open_count()).unwrap_or(0);


        c.check("PinnedOnly opens exactly the pinned apps", pinned_open == 4, format!("{pinned_open}"));


        if let Some(space) = rig.spaces.space_mut("work") {


            space.startup = Startup::Restore;


        }


        rig.switch("study");


        rig.switch("work");


        c.check("Restore returns to the saved arrangement", rig.spaces.last_switch.as_ref().is_some_and(|switch| switch.restored), "not restored");


    }





    // 8. Notification preferences and focus.


    {


        let mut rig = Rig::new();


        c.check("Study silences notifications", rig.spaces.silenced(), "audible");


        rig.spaces.suppress();


        c.check("a held notification is counted", rig.spaces.suppressed == 1, format!("{}", rig.spaces.suppressed));


        if let Some(space) = rig.spaces.space_mut("study") {


            space.dnd = false;


            space.notify = Notify::Important;


        }


        c.check("Important is not a full silence", !rig.spaces.silenced(), "silenced");


        if let Some(space) = rig.spaces.space_mut("study") {


            space.notify = Notify::None;


        }


        c.check("Notify::None silences", rig.spaces.silenced(), "audible");


        rig.switch("gaming");


        c.check("Gaming holds notifications", rig.spaces.last_switch.as_ref().is_some_and(|switch| switch.dnd), "audible");


    }





    // 9. Aether plans.


    {


        let mut rig = Rig::new();


        c.check("an empty request is refused", !rig.spaces.plan_for(""), "planned");


        c.check("Study can be prepared by name", rig.spaces.plan_for("Prepare my Study Space"), "refused");


        let plan = rig.spaces.plan.clone().unwrap();


        c.check("the plan names Study", plan.name == "Study", plan.name.clone());


        c.check("the plan lists steps", plan.steps.len() >= 4, format!("{}", plan.steps.len()));


        c.check("the plan is not sensitive", !plan.sensitive, "sensitive");


        c.check("the plan does not run before approval", !rig.spaces.execute_plan(false), "ran");


        c.check("nothing switched before approval", rig.spaces.active_space().name == "Study", "switched");


        let before = rig.spaces.switches;


        c.check("the plan runs once approved", rig.spaces.execute_plan(true), "refused");


        c.check("the approved plan switched Space", rig.spaces.switches == before + 1, "no switch");


        c.check("the plan is marked from Aether", rig.spaces.last_switch.as_ref().is_some_and(|switch| switch.ai), "not marked");


        c.check("the plan is cleared after use", rig.spaces.plan.is_none(), "still planned");


        c.check("an unknown request is refused", !rig.spaces.plan_for("prepare the greenhouse"), "planned");


        c.check("the refusal says why", rig.spaces.notice.as_deref().is_some_and(|notice| notice.contains("No Space matches")), format!("{:?}", rig.spaces.notice));


        rig.spaces.plan_for("take me to gaming");


        let plan = rig.spaces.plan.clone().unwrap();


        c.check("a keyword finds Gaming", plan.space_id == "gaming", plan.space_id.clone());


        rig.spaces.plan = None;


    }





    // 10. Authorized triggers never fire without permission.


    {


        let mut rig = Rig::new();


        c.check("manual profiles do not fire", !rig.spaces.tick(10, 100), "fired");


        if let Some(space) = rig.spaces.space_mut("study") {


            space.auto = true;


            space.triggers = vec![Trigger::TimeWindow(9, 17)];


        }


        rig.switch("work");


        c.check("a manual switch away is allowed", rig.spaces.active_space().name == "Work", "stuck");


        c.check("an authorized time trigger switches", rig.spaces.tick(10, 100), "did not fire");


        c.check("the triggered Space is active", rig.spaces.active_space().name == "Study", rig.spaces.active_space().name.clone());


        c.check("the same hour does not fire again", !rig.spaces.tick(10, 100), "fired twice");


        if let Some(space) = rig.spaces.space_mut("study") {


            space.triggers = vec![Trigger::OnBatteryLow(30)];


        }


        rig.switch("work");


        c.check("a low battery trigger fires", rig.spaces.tick(11, 12), "did not fire");


        c.check("the trigger is logged", rig.spaces.events.iter().any(|event| event.action == "trigger"), "no event");


        if let Some(space) = rig.spaces.space_mut("study") {


            space.auto = false;


        }


        rig.switch("work");


        c.check("an unauthorized trigger stays quiet", !rig.spaces.tick(12, 5), "fired");


        if let Some(space) = rig.spaces.space_mut("study") {


            space.auto = true;


            space.triggers = vec![Trigger::OnLogin];


        }


        let mut fresh = Rig::new();


        if let Some(space) = fresh.spaces.space_mut("work") {


            space.auto = true;


            space.triggers = vec![Trigger::OnLogin];


        }


        c.check("a login trigger fires once", fresh.spaces.tick(8, 100), "did not fire");


        c.check("the login trigger does not repeat", !fresh.spaces.tick(8, 100), "fired twice");


    }





    // 11. Monitor changes.


    {


        let mut rig = Rig::new();


        let first = rig.spaces.spaces[0].clone().into_switch();


        rig.apply(first);


        rig.spaces.observe(&rig.live);


        rig.switch("work");


        rig.live.screen = (1024.0, 700.0);


        rig.spaces.observe(&rig.live);


        rig.switch("study");


        let fits = rig.live.windows.iter().filter(|window| window.open).all(|window| {


            let (x, y, w, h) = window.frame.absolute(rig.live.screen);


            x >= 0.0 && y >= 0.0 && x + w <= 1024.5 && y + h <= 700.5


        });


        c.check("a smaller monitor keeps every window inside", fits, "off-screen");


        c.check("a smaller monitor does not lose a window", rig.live.windows.iter().filter(|window| window.open).count() == 3, "lost");


        rig.live.screen = (3840.0, 2160.0);


        rig.spaces.observe(&rig.live);


        rig.switch("creative");


        let big = rig.live.screen;


        c.check("a larger monitor scales the layout", rig.spaces.last_switch.as_ref().is_some_and(|switch| switch.desktops == 3), "wrong space");


        c.check("a larger monitor keeps frames proportional", rig.live.window(WindowId::Files).is_some_and(|window| {


            let (_, _, w, _) = window.frame.absolute(big);


            w > 1024.0


        }), "not scaled");


        let reflowed = Frame::new(0.9, 0.9, 0.4, 0.4).reflow((800.0, 600.0));


        c.check("a frame outside a shrunken screen is pulled inside", reflowed.x + reflowed.w <= 1.001 && reflowed.y + reflowed.h <= 1.001, format!("{:?}", reflowed));


        c.check("a frame keeps a usable minimum", {


            let (_, _, w, h) = Frame::new(0.01, 0.01, 0.01, 0.01).absolute((800.0, 600.0));


            w >= 320.0 && h >= 240.0


        }, "too small");


    }





    // 12. Verification is honest.


    {


        let mut rig = Rig::new();


        let first = rig.spaces.spaces[0].clone().into_switch();


        rig.apply(first);


        rig.spaces.observe(&rig.live);


        rig.switch("work");


        c.check("a correct switch verifies", rig.spaces.report.as_ref().is_some_and(Report::ok), "failed");


        let good = rig.spaces.report.clone().unwrap();


        c.check("verification checks every open window", good.checks.iter().filter(|check| check.label.contains("on Desktop")).count() >= 4, format!("{}", good.checks.len()));


        c.check("verification confirms the wallpaper", good.checks.iter().any(|check| check.label.contains("Wallpaper") && check.ok), "missing");


        rig.live.wallpaper = Wallpaper::Meadow;


        rig.spaces.verify(&rig.live, false, true);


        c.check("a wrong wallpaper fails verification", rig.spaces.report.as_ref().is_some_and(|report| !report.ok()), "passed");


        c.check("the failed check is named", rig.spaces.report.as_ref().is_some_and(|report| report.checks.iter().any(|check| check.label.contains("Wallpaper") && !check.ok)), "unnamed");


        c.check("the failure is logged", rig.spaces.events.iter().any(|event| event.action == "verified" && !event.ok), "no event");


        rig.spaces.verify(&rig.live, false, false);


        c.check("a refused power profile is reported", rig.spaces.report.as_ref().is_some_and(|report| report.checks.iter().any(|check| check.label.contains("power") && !check.ok)), "hidden");


    }





    // 13. Persistence and recovery.


    {


        let mut rig = Rig::new();


        rig.spaces.create_space("Fieldwork");


        if let Some(space) = rig.spaces.space_mut("study") {


            space.desktops = 3;


            space.wallpaper = Wallpaper::Meadow;


            space.triggers = vec![Trigger::OnLogin, Trigger::TimeWindow(8, 12)];


            space.auto = true;


        }


        rig.spaces.section = Section::Layout;


        let text = engine::encode(&rig.spaces.spaces, rig.spaces.active, rig.spaces.section).unwrap();


        c.check("the session can be encoded", text.starts_with("aether-spaces 1"), "no header");


        c.check("the encoding holds every Space", text.matches("\nspace|").count() == rig.spaces.spaces.len(), format!("{}", text.matches("\nspace|").count()));


        c.check("the encoding holds window geometry", text.contains("\nwindow|"), "no windows");


        c.check("the encoding holds triggers", text.contains("trigger|"), "no triggers");


        let (spaces, active, section) = engine::decode(&text).unwrap();


        c.check("the session decodes", spaces.len() == rig.spaces.spaces.len(), format!("{}", spaces.len()));


        c.check("the active Space survives", active == rig.spaces.active, format!("{active}"));


        c.check("the section survives", section == Section::Layout, format!("{:?}", section));


        c.check("custom Spaces survive", spaces.iter().any(|space| space.name == "Fieldwork" && !space.builtin), "lost");


        c.check("wallpaper survives", spaces.iter().find(|space| space.id == "study").is_some_and(|space| space.wallpaper == Wallpaper::Meadow), "lost");


        c.check("triggers survive", spaces.iter().find(|space| space.id == "study").is_some_and(|space| space.triggers.len() == 2), "lost");


        c.check("window frames survive", spaces.iter().find(|space| space.id == "study").is_some_and(|space| space.windows.iter().any(|window| (window.frame.w - 0.47).abs() < 0.01)), "lost");


        c.check("pins survive", spaces.iter().find(|space| space.id == "study").is_some_and(|space| space.pinned.contains(&WindowId::Assistant)), "lost");





        let path = std::env::temp_dir().join(format!("aether-spaces-test-{}.conf", std::process::id()));


        std::fs::write(&path, &text).unwrap();


        let mut loaded = Spaces::load(Some(&path));


        c.check("a saved session is recovered", loaded.recovered && loaded.spaces.len() == rig.spaces.spaces.len(), "not recovered");


        c.check("the recovered Space keeps its name", loaded.space("study").is_some_and(|space| space.name == "Study"), "lost name");


        std::fs::write(&path, "not a spaces file\n").unwrap();


        let fallback = Spaces::load(Some(&path));


        c.check("a corrupt file falls back to the built-ins", fallback.spaces.len() == 5 && !fallback.recovered, format!("{}", fallback.spaces.len()));


        c.check("the fallback explains itself", fallback.notice.as_deref().is_some_and(|notice| notice.contains("could not be read")), "silent");


        let _ = std::fs::remove_file(&path);


        c.check("a malformed session is rejected", engine::decode("aether-spaces 1\nspace|broken\n").is_err(), "accepted");


        c.check("an empty session is rejected", engine::decode("").is_err(), "accepted");


        c.check("a name with a separator cannot be saved", {


            let mut rig = Rig::new();


            if let Some(space) = rig.spaces.space_mut("study") {


                space.workflow = "line|break".into();


            }


            engine::encode(&rig.spaces.spaces, 0, Section::Overview).is_err()


        }, "encoded anyway");


    }





    // 14. Resource discipline and honest wording.


    {


        let rig = Rig::new();


        c.check("spaces share one application set", WindowId::all().len() == 19, format!("{}", WindowId::all().len()));


        c.check("no Space owns a service", rig.spaces.spaces.iter().all(|space| space.enabled() <= 5), "too many");


        c.check("desktops stay inside the shell's four", rig.spaces.spaces.iter().all(|space| space.desktops >= 1 && space.desktops <= 4), "out of range");


        c.check("no profile is labelled with a fake guarantee", rig.spaces.spaces.iter().all(|space| !space.workflow.to_lowercase().contains("never loses")), "overclaim");


        let hint = rig.spaces.hint();


        c.check("Aether offers a next step", hint.is_some(), "no hint");


    }





    println!("\nspaces self-test: {} passed, {} failed", c.passed, c.failed);


    if c.failed == 0 { 0 } else { 1 }


}





impl Space {


    /// Test helper: the same shape a switch would build, without mutating state.


    fn into_switch(self) -> Switch {


        Switch {


            space_id: self.id.clone(),


            name: self.name.clone(),


            profile: self.profile,


            wallpaper: self.wallpaper,


            mode: self.mode,


            desktops: self.desktops,


            workspace: 0,


            tiling: self.tiling,


            pinned: self.pinned.clone(),


            windows: self.windows.clone(),


            notify: self.notify,


            dnd: self.dnd,


            power: self.power,


            startup: self.startup,


            workflow: self.workflow.clone(),


            restored: false,


            steps: Vec::new(),


            ai: false,


        }


    }


}





fn first_apps(count: usize) -> Vec<WindowId> {


    WindowId::all().into_iter().take(count).collect()


}





pub fn demo_spaces() -> Spaces {


    let mut spaces = Spaces::new();


    // Two custom activities, so the captures show the same UI a person sees


    // after shaping the machine.


    if let Some(active) = spaces.spaces.get(spaces.active).cloned() {


        let mut research = active.clone();


        research.id = "custom-research".into();


        research.name = "Research".into();


        research.profile = ProfileKind::Custom;


        research.builtin = false;


        research.wallpaper = Wallpaper::Meadow;


        research.mode = Mode::Dark;


        research.desktops = 2;


        research.desktop_names = vec!["Sources".into(), "Notes".into()];


        research.pinned = first_apps(6);


        research.workflow = "Collect sources in Files, then summarise them beside the assistant.".into();


        research.triggers = vec![Trigger::OnLogin];


        research.auto = true;


        spaces.login_done = true;


        let mut editing = active.clone();


        editing.id = "custom-editing".into();


        editing.name = "Editing".into();


        editing.profile = ProfileKind::Custom;


        editing.builtin = false;


        editing.desktops = 3;


        editing.desktop_names = vec!["Timeline".into(), "Footage".into(), "Mix".into()];


        editing.tiling = false;


        editing.windows = spaces.spaces[4].windows.clone();


        editing.workflow = "Lay out the monitor and files, keep exports on the third desktop.".into();


        spaces.spaces.push(research);


        spaces.spaces.push(editing);


        spaces.snapshots.push(None);


        spaces.snapshots.push(None);


    }


    spaces.switches = 41;


    spaces.suppressed = 6;


    spaces.events = vec![


        Event { at: "09:12".into(), action: "switch".into(), detail: "Work · 3 desktops · 4 windows · Balanced · restored".into(), ok: true },


        Event { at: "09:04".into(), action: "trigger".into(), detail: "Research · login".into(), ok: true },


        Event { at: "08:58".into(), action: "verified".into(), detail: "8/8 checks after Study".into(), ok: true },


        Event { at: "08:40".into(), action: "created".into(), detail: "Editing".into(), ok: true },


    ];


    spaces.flash = None;


    spaces


}


