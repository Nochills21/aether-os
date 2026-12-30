//! Context menus and dialogs. One surface, one border, placement that flips at
//! the window edge, and destructive actions kept away from routine ones.

use crate::app::{Cmd, Dialog, MenuKind, MenuState};
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

struct Item {
    label: &'static str,
    shortcut: &'static str,
    cmd: Option<Cmd>,
    icon: Icon,
    danger: bool,
    enabled: bool,
    divider: bool,
    reason: &'static str,
}

pub fn draw_menu(
    menu: &mut MenuState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    screen: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
) {
    let items = items(menu);

    let width = 244.0;
    let row_h = 30.0;
    let separators = items.iter().filter(|i| i.divider).count();
    let height = items.len() as f32 * row_h + separators as f32 * 7.0 + 12.0;
    let rect = widgets::popup_rect(menu.anchor, Vec2::new(width, height), screen);
    let painter = ui.painter().clone();
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, rect, theme.radii().component("menu"), "glass-thick", false);

    let outside = ui.interact(screen, egui::Id::new("menu-outside"), Sense::click());
    if outside.clicked() {
        if let Some(pos) = outside.interact_pointer_pos() {
            if !rect.contains(pos) {
                cmds.push(Cmd::CloseMenu);
            }
        }
    }

    if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowDown)) {
        menu.focus = (menu.focus + 1) % items.len();
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowUp)) {
        menu.focus = (menu.focus + items.len() - 1) % items.len();
    }

    let mut y = rect.top() + 6.0;
    for (index, item) in items.iter().enumerate() {
        if item.divider {
            painter.line_segment(
                [Pos2::new(rect.left() + 10.0, y + 3.0), Pos2::new(rect.right() - 10.0, y + 3.0)],
                Stroke::new(1.0, theme.colors.border_subtle()),
            );
            y += 7.0;
        }
        let row = Rect::from_min_size(Pos2::new(rect.left() + 6.0, y), Vec2::new(width - 12.0, row_h));
        y += row_h;
        let response = ui.interact(row, egui::Id::new(("menu-item", menu.kind as u8, index)), Sense::click());
        let focused = focus.register(response.id, row);
        let hovered = response.hovered() || menu.focus == index;
        if hovered && item.enabled {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        let color = if !item.enabled {
            theme.colors.text_tertiary()
        } else if item.danger {
            theme.colors.danger()
        } else {
            theme.colors.text_primary()
        };
        widgets::icon(
            &painter,
            Rect::from_center_size(Pos2::new(row.left() + 16.0, row.center().y), Vec2::splat(13.0)),
            item.icon,
            if !item.enabled { theme.colors.text_disabled() } else if item.danger { theme.colors.danger() } else { theme.colors.text_secondary() },
        );
        painter.text(Pos2::new(row.left() + 32.0, row.center().y), Align2::LEFT_CENTER, item.label, ty.regular(ty.meta), color);
        if !item.shortcut.is_empty() {
            painter.text(Pos2::new(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, item.shortcut, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        if item.enabled {
            if widgets::activated(ui.ctx(), &response, focused) {
                if let Some(cmd) = item.cmd.clone() {
                    cmds.push(cmd);
                }
                cmds.push(Cmd::CloseMenu);
            }
        } else {
            response.on_hover_text_at_pointer(item.reason);
        }
    }
}

pub fn draw_dialog(
    dialog: &mut Dialog,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    screen: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, theme.colors.surface(0).gamma_multiply(0.6));
    let width = 440.0_f32.min(screen.width() - 48.0);
    let lines = widgets::wrap_lines(&painter, &dialog.body, ty.regular(ty.body), width - 48.0);
    let height = 150.0 + lines.len() as f32 * (ty.body + 6.0);
    let size = Vec2::new(width, height);
    let rect = match dialog.anchor {
        Some(anchor) => widgets::popup_rect(anchor, size, screen),
        None => Rect::from_center_size(screen.center(), size),
    };
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, rect, theme.radii().component("dialog"), "glass-thick", false);

    painter.text(Pos2::new(rect.left() + 24.0, rect.top() + 32.0), Align2::LEFT_BOTTOM, &dialog.title, ty.semibold(ty.window_title), theme.colors.text_primary());
    for (index, line) in lines.iter().enumerate() {
        painter.text(
            Pos2::new(rect.left() + 24.0, rect.top() + 52.0 + index as f32 * (ty.body + 6.0)),
            Align2::LEFT_TOP,
            line,
            ty.regular(ty.body),
            theme.colors.text_secondary(),
        );
    }

    let confirm_w = 136.0;
    let cancel_w = 88.0;
    let confirm = Rect::from_min_size(
        Pos2::new(rect.right() - 24.0 - confirm_w, rect.bottom() - 72.0),
        Vec2::new(confirm_w, 34.0),
    );
    let cancel = Rect::from_min_size(
        Pos2::new(confirm.left() - 8.0 - cancel_w, rect.bottom() - 72.0),
        Vec2::new(cancel_w, 34.0),
    );
    let response = widgets::button_in(ui, theme, ty, focus, cancel, "Cancel", widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(cancel)) {
        cmds.push(Cmd::CancelDialog);
    }
    let danger = matches!(dialog.action, "empty-trash" | "trash-forever" | "kill");
    let confirm_label = dialog.confirm.clone();
    let response = widgets::button_in(ui, theme, ty, focus, confirm, &confirm_label, if danger { widgets::ButtonKind::Secondary } else { widgets::ButtonKind::Primary });
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(confirm)) {
        cmds.push(Cmd::Confirm);
    }
    painter.text(Pos2::new(rect.left() + 24.0, rect.bottom() - 24.0), Align2::LEFT_CENTER, "Escape cancels, Enter confirms", ty.regular(ty.caption), theme.colors.text_tertiary());

    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        cmds.push(Cmd::CancelDialog);
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) && ui.ctx().memory(|m| m.focused().is_none()) {
        cmds.push(Cmd::Confirm);
    }
}

/// The menu contents. The paint path and the interaction harness read the
/// same list, so a test clicks the row a person actually sees.
fn items(menu: &MenuState) -> Vec<Item> {
    match menu.kind {
        MenuKind::Desktop => vec![
            Item { label: "Open Files", shortcut: "Enter", cmd: Some(Cmd::Open(crate::app::WindowId::Files)), icon: Icon::Files, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Open Settings", shortcut: "", cmd: Some(Cmd::Open(crate::app::WindowId::Settings)), icon: Icon::Settings, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "New folder", shortcut: "", cmd: None, icon: Icon::Folder, danger: false, enabled: false, divider: false, reason: "Files is read-only in this build" },
            Item { label: "Next wallpaper", shortcut: "", cmd: Some(Cmd::CycleWallpaper), icon: Icon::Sun, danger: false, enabled: true, divider: true, reason: "" },
            Item { label: "Toggle desktop icons", shortcut: "", cmd: Some(Cmd::ToggleShortcuts), icon: Icon::Grid, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Toggle clock widget", shortcut: "", cmd: Some(Cmd::ToggleWidget), icon: Icon::Monitor, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Lock screen", shortcut: "Super L", cmd: Some(Cmd::LockScreen), icon: Icon::Lock, danger: false, enabled: true, divider: true, reason: "" },
            Item { label: "Reload theme", shortcut: "Ctrl R", cmd: Some(Cmd::AskReload), icon: Icon::Sun, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Display scale", shortcut: "", cmd: Some(Cmd::Open(crate::app::WindowId::Settings)), icon: Icon::Monitor, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Open Aether Store", shortcut: "", cmd: Some(Cmd::Open(crate::app::WindowId::Store)), icon: Icon::Store, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Open Aether Recovery", shortcut: "", cmd: Some(Cmd::Open(crate::app::WindowId::Recovery)), icon: Icon::Shield, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Open Aether Hardware", shortcut: "", cmd: Some(Cmd::Open(crate::app::WindowId::Hardware)), icon: Icon::Chip, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Open Aether Power", shortcut: "", cmd: Some(Cmd::Open(crate::app::WindowId::Power)), icon: Icon::Bolt, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Open Aether Connect", shortcut: "", cmd: Some(Cmd::Open(crate::app::WindowId::Connect)), icon: Icon::Network, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Open Aether Spaces", shortcut: "", cmd: Some(Cmd::Open(crate::app::WindowId::Spaces)), icon: Icon::Grid, danger: false, enabled: true, divider: false, reason: "" },
        ],
        MenuKind::Dock => vec![
            Item { label: "Files", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Files)), icon: Icon::Files, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "System Monitor", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Monitor)), icon: Icon::Monitor, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Settings", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Settings)), icon: Icon::Settings, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Aether", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Assistant)), icon: Icon::Aether, danger: false, enabled: true, divider: true, reason: "" },
            Item { label: "Rotate dock position", shortcut: "", cmd: Some(Cmd::CycleDockPosition), icon: Icon::Grid, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Floating / taskbar", shortcut: "", cmd: Some(Cmd::ToggleDockStyle), icon: Icon::Window, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Compact / expanded", shortcut: "", cmd: Some(Cmd::ToggleDockSize), icon: Icon::Window, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Lock screen", shortcut: "Super L", cmd: Some(Cmd::LockScreen), icon: Icon::Lock, danger: false, enabled: true, divider: true, reason: "" },
            Item { label: "Aether Store", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Store)), icon: Icon::Store, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Aether Recovery", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Recovery)), icon: Icon::Shield, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Aether Hardware", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Hardware)), icon: Icon::Chip, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Aether Power", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Power)), icon: Icon::Bolt, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Aether Connect", shortcut: "", cmd: Some(Cmd::Toggle(crate::app::WindowId::Connect)), icon: Icon::Network, danger: false, enabled: true, divider: false, reason: "" },
            Item { label: "Aether Spaces", shortcut: "Ctrl Alt S", cmd: Some(Cmd::Toggle(crate::app::WindowId::Spaces)), icon: Icon::Grid, danger: false, enabled: true, divider: false, reason: "" },
        ],
        MenuKind::File => vec![
            Item { label: "Open", shortcut: "Enter", cmd: menu.target.clone().map(Cmd::OpenPath), icon: Icon::Doc, danger: false, enabled: menu.target.is_some(), divider: false, reason: "Select an item first" },
            Item { label: "Copy path", shortcut: "Ctrl C", cmd: menu.target.clone().map(Cmd::CopyPath), icon: Icon::Check, danger: false, enabled: menu.target.is_some(), divider: false, reason: "Select an item first" },
            Item { label: "Open containing folder", shortcut: "", cmd: menu.target.as_ref().and_then(|path| path.parent().map(|parent| Cmd::OpenPath(parent.to_path_buf()))), icon: Icon::Folder, danger: false, enabled: menu.target.as_ref().and_then(|path| path.parent()).is_some(), divider: false, reason: "The selected item has no parent folder" },
            Item { label: "Rename", shortcut: "F2", cmd: None, icon: Icon::Doc, danger: false, enabled: false, divider: true, reason: "Rename is not connected to the Files interface yet" },
            Item { label: "Move to Trash", shortcut: "Del", cmd: menu.target.clone().map(Cmd::FilesTrash), icon: Icon::Trash, danger: true, enabled: menu.target.is_some(), divider: false, reason: "Select an item first" },
        ],
    }
}

/// Centre of item `index` in screen coordinates, mirroring `draw_menu`.
pub fn item_point(menu: &MenuState, screen: Rect, index: usize) -> Option<Pos2> {
    let items = items(menu);
    if index >= items.len() {
        return None;
    }
    let row_h = 30.0;
    let separators = items.iter().filter(|item| item.divider).count();
    let height = items.len() as f32 * row_h + separators as f32 * 7.0 + 12.0;
    let rect = widgets::popup_rect(menu.anchor, Vec2::new(244.0, height), screen);
    let mut y = rect.top() + 6.0;
    for (slot, item) in items.iter().enumerate() {
        if item.divider {
            y += 7.0;
        }
        let row = Rect::from_min_size(Pos2::new(rect.left() + 6.0, y), Vec2::new(232.0, row_h));
        if slot == index {
            return Some(row.center());
        }
        y += row_h;
    }
    None
}
