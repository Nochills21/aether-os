//! Window groups surface: create a collection, pin it, put windows in it by
//! dragging them from the open list, and open the whole collection at once.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::groups::Groups;
use crate::tokens::Theme;
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Debug, Default)]
pub struct GroupsView {
    pub name: String,
    pub editing: Option<usize>,
    pub edit_text: String,
    /// Window key being dragged from the open list.
    pub drag: Option<String>,
    pub message: Option<String>,
}

pub fn draw(groups: &mut Groups, view: &mut GroupsView, open: &[(String, String)], theme: &Theme, ty: &Type, ui: &mut Ui, screen: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let painter = ui.painter().clone();
    let width = 720.0_f32.min(screen.width() - 40.0);
    let height = 604.0_f32.min(screen.height() - 60.0);
    let rect = Rect::from_center_size(screen.center(), Vec2::new(width, height));
    crate::materials::shadow(&painter, rect, theme.radii().component("card"), theme.mode == crate::tokens::Mode::Light);
    crate::materials::glass_tokens(&painter, theme, rect, theme.radii().component("card"), "glass-thick", false);
    let left = rect.left() + 20.0;
    let right = rect.right() - 20.0;
    painter.text(Pos2::new(left, rect.top() + 26.0), Align2::LEFT_BOTTOM, "Window groups", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(left, rect.top() + 44.0), Align2::LEFT_TOP, "Collections of windows you use together. They arrange work; they never close an application.", ty.regular(ty.caption), theme.colors.text_tertiary());

    let close = Rect::from_center_size(Pos2::new(right - 4.0, rect.top() + 22.0), Vec2::splat(20.0));
    let cresp = ui.interact(close, egui::Id::new("groups-close"), Sense::click());
    if cresp.hovered() {
        painter.rect_filled(close, 4.0, theme.colors.surface(3));
    }
    widgets::icon(&painter, Rect::from_center_size(close.center(), Vec2::splat(10.0)), widgets::Icon::Close, theme.colors.text_secondary());
    if cresp.clicked() {
        cmds.push(Cmd::GroupsOpen(false));
    }

    // Create row.
    let field = Rect::from_min_size(Pos2::new(left, rect.top() + 68.0), Vec2::new(240.0, 30.0));
    painter.rect_filled(field, theme.radii().component("control"), theme.colors.surface(0));
    painter.rect_stroke(field, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
    let name_id = egui::Id::new("groups-name");
    widgets::put(ui, field.shrink2(Vec2::new(8.0, 4.0)), |ui| {
        ui.add(egui::TextEdit::singleline(&mut view.name).id(name_id).frame(false).hint_text("New collection name").desired_width(field.width() - 16.0));
    });
    let create = Rect::from_min_size(Pos2::new(field.right() + 8.0, field.top()), Vec2::new(74.0, 30.0));
    let cre = ui.interact(create, egui::Id::new("groups-create"), Sense::click());
    let cfocused = focus.register(cre.id, create);
    if cre.hovered() || cfocused {
        painter.rect_filled(create, theme.radii().component("control"), theme.colors.surface(3));
    }
    painter.text(create.center(), Align2::CENTER_CENTER, "Create", ty.regular(ty.caption), theme.colors.text_primary());
    if widgets::activated(ui.ctx(), &cre, cfocused) {
        cmds.push(Cmd::GroupCreate(view.name.clone()));
        view.name.clear();
    }
    let smart = Rect::from_min_size(Pos2::new(create.right() + 8.0, field.top()), Vec2::new(170.0, 30.0));
    let sresp = ui.interact(smart, egui::Id::new("groups-smart"), Sense::click());
    let sfocused = focus.register(sresp.id, smart);
    if sresp.hovered() || sfocused {
        painter.rect_filled(smart, theme.radii().component("control"), theme.colors.surface(3));
    }
    painter.text(smart.center(), Align2::CENTER_CENTER, "Group related windows", ty.regular(ty.caption), theme.colors.accent());
    if widgets::activated(ui.ctx(), &sresp, sfocused) {
        cmds.push(Cmd::GroupSmart);
    }
    if let Some(message) = view.message.clone().or_else(|| groups.notice.clone()) {
        painter.text(Pos2::new(right, field.center().y), Align2::RIGHT_CENTER, widgets::ellipsis(&painter, &message, ty.regular(ty.caption), 180.0), ty.regular(ty.caption), theme.colors.text_secondary());
    }

    // Collections.
    let mut y = field.bottom() + 14.0;
    let list_bottom = rect.bottom() - 118.0;
    if groups.collections.is_empty() {
        painter.text(Pos2::new(left, y + 4.0), Align2::LEFT_TOP, "No collections yet. Type a name above, or let Aether group the windows that are open.", ty.regular(ty.body), theme.colors.text_tertiary());
    }
    let mut remove: Option<(usize, String)> = None;
    let mut pin: Option<usize> = None;
    let mut delete: Option<usize> = None;
    let mut apply: Option<usize> = None;
    let mut desktop: Option<usize> = None;
    let mut rename: Option<(usize, String)> = None;
    let mut start_edit: Option<(usize, String)> = None;
    for index in 0..groups.collections.len() {
        if y + 62.0 > list_bottom {
            painter.text(Pos2::new(left, list_bottom - 16.0), Align2::LEFT_TOP, "More collections are saved but not shown at this height.", ty.regular(ty.caption), theme.colors.text_tertiary());
            break;
        }
        let row = Rect::from_min_size(Pos2::new(left, y), Vec2::new(right - left, 58.0));
        // The row is itself the drop target; registering it keeps the hit area
        // readable to tests and to keyboard focus alike.
        ui.interact(row, egui::Id::new(("group-row", index)), Sense::hover());
        let collection = groups.collections[index].clone();
        let hovered = ui.rect_contains_pointer(row);
        painter.rect_filled(row, theme.radii().component("control"), if hovered { theme.colors.surface(2) } else { theme.colors.surface(0) });
        painter.rect_stroke(row, theme.radii().component("control"), Stroke::new(1.0, if collection.pinned { theme.colors.accent_muted() } else { theme.colors.border_subtle() }));

        if view.editing == Some(index) {
            let edit = Rect::from_min_size(Pos2::new(row.left() + 10.0, row.top() + 8.0), Vec2::new(180.0, 24.0));
            let edit_id = egui::Id::new(("group-edit", index));
            widgets::put(ui, edit, |ui| {
                ui.add(egui::TextEdit::singleline(&mut view.edit_text).id(edit_id).frame(false).desired_width(edit.width()));
            });
            let save = Rect::from_min_size(Pos2::new(edit.right() + 6.0, edit.top()), Vec2::new(50.0, 24.0));
            let sresp = ui.interact(save, egui::Id::new(("group-save", index)), Sense::click());
            painter.text(save.center(), Align2::CENTER_CENTER, "Save", ty.regular(ty.caption), theme.colors.accent());
            if sresp.clicked() {
                rename = Some((index, view.edit_text.clone()));
                view.editing = None;
            }
        } else {
            let name = Rect::from_min_size(Pos2::new(row.left() + 10.0, row.top() + 6.0), Vec2::new(200.0, 22.0));
            let nresp = ui.interact(name, egui::Id::new(("group-name", index)), Sense::click());
            painter.text(name.left_center(), Align2::LEFT_CENTER, widgets::ellipsis(&painter, &collection.name, ty.medium(ty.body), name.width()), ty.medium(ty.body), theme.colors.text_primary());
            if nresp.clicked() {
                start_edit = Some((index, collection.name.clone()));
            }
            // Pin.
            let pin_rect = Rect::from_center_size(Pos2::new(row.right() - 196.0, row.top() + 17.0), Vec2::splat(20.0));
            let presp = ui.interact(pin_rect, egui::Id::new(("group-pin", index)), Sense::click());
            if presp.hovered() {
                painter.rect_filled(pin_rect, 4.0, theme.colors.surface(3));
            }
            painter.text(pin_rect.center(), Align2::CENTER_CENTER, if collection.pinned { "Pinned" } else { "Pin" }, ty.regular(ty.caption), if collection.pinned { theme.colors.accent() } else { theme.colors.text_tertiary() });
            if presp.clicked() {
                pin = Some(index);
            }
            // Desktop binding.
            let desk = Rect::from_center_size(Pos2::new(row.right() - 136.0, row.top() + 17.0), Vec2::new(84.0, 20.0));
            let dresp = ui.interact(desk, egui::Id::new(("group-desktop", index)), Sense::click());
            if dresp.hovered() {
                painter.rect_filled(desk, 4.0, theme.colors.surface(3));
            }
            let desk_label = collection.desktop.map(|value| format!("Desktop {}", value + 1)).unwrap_or_else(|| "Any desktop".into());
            painter.text(desk.center(), Align2::CENTER_CENTER, desk_label, ty.regular(ty.caption), theme.colors.text_secondary());
            if dresp.clicked() {
                desktop = Some(index);
            }
            let apply_rect = Rect::from_center_size(Pos2::new(row.right() - 40.0, row.top() + 17.0), Vec2::new(44.0, 22.0));
            let aresp = ui.interact(apply_rect, egui::Id::new(("group-apply", index)), Sense::click());
            if aresp.hovered() {
                painter.rect_filled(apply_rect, theme.radii().component("control"), theme.colors.surface(3));
            }
            painter.text(apply_rect.center(), Align2::CENTER_CENTER, "Open", ty.regular(ty.caption), theme.colors.accent());
            if aresp.clicked() {
                apply = Some(index);
            }
            let del = Rect::from_center_size(Pos2::new(row.right() - 84.0, row.top() + 17.0), Vec2::splat(18.0));
            let dresp = ui.interact(del, egui::Id::new(("group-delete", index)), Sense::click());
            if dresp.hovered() {
                painter.rect_filled(del, 4.0, theme.colors.surface(3));
            }
            widgets::icon(&painter, Rect::from_center_size(del.center(), Vec2::splat(9.0)), widgets::Icon::Close, theme.colors.text_tertiary());
            if dresp.clicked() {
                delete = Some(index);
            }
        }

        // Member chips.
        let mut cx = row.left() + 10.0;
        for key in &collection.members {
            let label = key;
            let chip = Rect::from_min_size(Pos2::new(cx, row.top() + 30.0), Vec2::new(28.0 + label.chars().count() as f32 * 7.0, 20.0));
            painter.rect_filled(chip, 4.0, theme.colors.surface(2));
            painter.text(Pos2::new(chip.left() + 8.0, chip.center().y), Align2::LEFT_CENTER, label, ty.regular(ty.caption), theme.colors.text_secondary());
            let x = Rect::from_center_size(Pos2::new(chip.right() - 8.0, chip.center().y), Vec2::splat(12.0));
            let xresp = ui.interact(x, egui::Id::new(("group-member", index, key)), Sense::click());
            if xresp.hovered() {
                painter.rect_filled(x, 3.0, theme.colors.surface(4));
            }
            widgets::icon(&painter, Rect::from_center_size(x.center(), Vec2::splat(6.0)), widgets::Icon::Close, theme.colors.text_tertiary());
            if xresp.clicked() {
                remove = Some((index, key.clone()));
            }
            cx += chip.width() + 6.0;
        }
        if collection.members.is_empty() {
            painter.text(Pos2::new(row.left() + 10.0, row.top() + 30.0), Align2::LEFT_TOP, "Drag an open window here", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        // Drop target.
        if let Some(key) = view.drag.clone() {
            if ui.input(|i| i.pointer.primary_released()) && ui.rect_contains_pointer(row) {
                view.drag = None;
                cmds.push(Cmd::GroupAdd(index, key));
            }
        }
        y += 64.0;
    }

    if let Some(index) = pin {
        cmds.push(Cmd::GroupPin(index));
    }
    if let Some(index) = delete {
        cmds.push(Cmd::GroupDelete(index));
    }
    if let Some(index) = apply {
        cmds.push(Cmd::GroupApply(index));
    }
    if let Some(index) = desktop {
        cmds.push(Cmd::GroupDesktop(index));
    }
    if let Some((index, name)) = rename {
        cmds.push(Cmd::GroupRename(index, name));
    }
    if let Some((index, name)) = start_edit {
        view.editing = Some(index);
        view.edit_text = name;
    }
    if let Some((index, key)) = remove {
        cmds.push(Cmd::GroupRemove(index, key));
    }

    // Open windows, draggable into a collection.
    let shelf_y = rect.bottom() - 104.0;
    painter.line_segment([Pos2::new(left, shelf_y - 10.0), Pos2::new(right, shelf_y - 10.0)], Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(Pos2::new(left, shelf_y), Align2::LEFT_TOP, "OPEN WINDOWS", ty.medium(ty.caption), theme.colors.text_tertiary());
    let mut x = left;
    let mut row_y = shelf_y + 18.0;
    if open.is_empty() {
        painter.text(Pos2::new(left, row_y), Align2::LEFT_TOP, "Nothing is open on this desktop.", ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    for (key, title) in open {
        let chip_width = 44.0 + title.chars().count() as f32 * 6.4;
        if x + chip_width > right {
            x = left;
            row_y += 30.0;
        }
        if row_y + 24.0 > rect.bottom() - 8.0 {
            break;
        }
        let chip = Rect::from_min_size(Pos2::new(x, row_y), Vec2::new(chip_width, 24.0));
        let resp = ui.interact(chip, egui::Id::new(("group-open", key)), Sense::drag());
        if resp.drag_started() {
            view.drag = Some(key.clone());
        }
        if resp.hovered() || resp.dragged() {
            painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(3));
        } else {
            painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
        }
        painter.text(chip.center(), Align2::CENTER_CENTER, title, ty.regular(ty.caption), theme.colors.text_primary());
        x += chip_width + 6.0;
    }
    if view.drag.is_some() {
        painter.text(Pos2::new(right, shelf_y), Align2::RIGHT_TOP, "Drop on a collection to add it", ty.regular(ty.caption), theme.colors.accent());
    }
}
