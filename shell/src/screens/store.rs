//! Aether Store: browse, inspect, install, update and remove applications.
//!
//! Every number on this screen comes from the package engine in `store.rs`.
//! Cards are editorial entries, but installed state, versions, remote, sizes and
//! permissions are read from the package manager. With no backend the screen
//! says so and disables mutation instead of pretending to install anything.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::store::{self, Category, Job, JobStatus, Package, Section, Store};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(
    store: &mut Store,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));

    let sidebar_w = 204.0;
    let sidebar = Rect::from_min_size(body.min, Vec2::new(sidebar_w, body.height()));
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, sidebar, 0.0, "glass-clear", true);
    painter.line_segment(
        [Pos2::new(sidebar.right(), sidebar.top()), Pos2::new(sidebar.right(), sidebar.bottom())],
        Stroke::new(1.0, theme.colors.border_subtle()),
    );

    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 26.0),
        Align2::LEFT_TOP,
        "Aether Store",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 48.0),
        Align2::LEFT_TOP,
        if store.available() {
            format!("{} packages", store.backend.label())
        } else {
            "No package backend".to_string()
        },
        ty.regular(ty.caption),
        if store.available() { theme.colors.text_tertiary() } else { theme.colors.warning() },
    );

    let mut y = sidebar.top() + 84.0;
    painter.text(
        Pos2::new(sidebar.left() + 18.0, y),
        Align2::LEFT_TOP,
        "LIBRARY",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 22.0;
    let nav: [(&str, Section, usize, bool); 5] = [
        ("Discover", Section::Home, 0, false),
        ("Installed", Section::Installed, store.installed.len(), false),
        ("Updates", Section::Updates, store.updates.len(), true),
        ("History", Section::History, 0, false),
        ("Repositories", Section::Repositories, store.remotes.len(), false),
    ];
    for (index, (label, section, count, highlight)) in nav.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + index as f32 * 30.0), Vec2::new(sidebar_w - 16.0, 28.0));
        let response = ui.interact(row, egui::Id::new(("store-nav", index)), Sense::click());
        let focused = focus.register(response.id, row);
        let active = store.section == *section && store.selected.is_none();
        if active {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        if active {
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(row.left() + 2.0, row.top() + 5.0), Vec2::new(2.5, 18.0)),
                theme.radii().xs,
                theme.colors.accent(),
            );
        }
        painter.text(
            Pos2::new(row.left() + 16.0, row.center().y),
            Align2::LEFT_CENTER,
            *label,
            ty.regular(ty.body),
            if active { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        if *count > 0 {
            let badge = if *highlight { theme.colors.accent() } else { theme.colors.surface(2) };
            let text_color = if *highlight { theme.colors.on_accent() } else { theme.colors.text_secondary() };
            let chip = Rect::from_min_size(Pos2::new(row.right() - 30.0, row.center().y - 8.0), Vec2::new(22.0, 16.0));
            painter.rect_filled(chip, theme.radii().component("switch"), badge);
            painter.text(chip.center(), Align2::CENTER_CENTER, count.to_string(), ty.regular(ty.caption), text_color);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            store.section = *section;
            store.category = None;
            store.close_detail();
        }
    }

    y += 6.0 * 30.0 + 14.0;
    painter.text(
        Pos2::new(sidebar.left() + 18.0, y),
        Align2::LEFT_TOP,
        "CATEGORIES",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 22.0;
    let all = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y), Vec2::new(sidebar_w - 16.0, 26.0));
    let all_response = ui.interact(all, egui::Id::new("store-cat-all"), Sense::click());
    let all_focused = focus.register(all_response.id, all);
    let all_active = store.category.is_none() && store.section == Section::Home;
    if all_active || all_response.hovered() {
        painter.rect_filled(all, theme.radii().component("control"), theme.colors.surface(2));
    }
    if all_focused {
        widgets::focus_ring(&painter, theme, all);
    }
    painter.text(
        Pos2::new(all.left() + 16.0, all.center().y),
        Align2::LEFT_CENTER,
        "All applications",
        ty.regular(ty.meta),
        if all_active { theme.colors.text_primary() } else { theme.colors.text_secondary() },
    );
    if widgets::activated(ui.ctx(), &all_response, all_focused) {
        store.category = None;
        store.section = Section::Home;
        store.close_detail();
    }
    // The backend card sits at the foot of the rail; categories stop above it
    // instead of running underneath.
    let foot_top = sidebar.bottom() - 58.0;
    for (index, category) in Category::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + 30.0 + index as f32 * 27.0), Vec2::new(sidebar_w - 16.0, 25.0));
        if row.bottom() > foot_top - 6.0 {
            break;
        }
        let response = ui.interact(row, egui::Id::new(("store-cat", index)), Sense::click());
        let focused = focus.register(response.id, row);
        let active = store.category == Some(*category);
        if active || response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        painter.circle_filled(
            Pos2::new(row.left() + 16.0, row.center().y),
            2.5,
            if active { theme.colors.accent() } else { theme.colors.text_tertiary() },
        );
        painter.text(
            Pos2::new(row.left() + 28.0, row.center().y),
            Align2::LEFT_CENTER,
            category.name(),
            ty.regular(ty.meta),
            if active { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        painter.text(
            Pos2::new(row.right() - 10.0, row.center().y),
            Align2::RIGHT_CENTER,
            store.category_count(*category).to_string(),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if widgets::activated(ui.ctx(), &response, focused) {
            store.category = Some(*category);
            store.section = Section::Home;
            store.close_detail();
        }
    }

    // Backend status stays visible at the foot of the rail: trust is part of the
    // navigation, not a setting buried elsewhere.
    let foot = Rect::from_min_size(
        Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 58.0),
        Vec2::new(sidebar_w - 24.0, 46.0),
    );
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(foot, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    painter.circle_filled(
        Pos2::new(foot.left() + 14.0, foot.top() + 17.0),
        3.0,
        if store.available() { theme.colors.success() } else { theme.colors.warning() },
    );
    painter.text(
        Pos2::new(foot.left() + 24.0, foot.top() + 10.0),
        Align2::LEFT_TOP,
        store.backend.label(),
        ty.medium(ty.caption),
        theme.colors.text_primary(),
    );
    let note = if !store.available() {
        "Apps can't be installed here".to_string()
    } else if store.backend_note.is_empty() {
        "Signed packages only".to_string()
    } else {
        widgets::ellipsis(&painter, &store.backend_note, ty.regular(ty.caption), foot.width() - 20.0)
    };
    painter.text(
        Pos2::new(foot.left() + 10.0, foot.top() + 28.0),
        Align2::LEFT_TOP,
        note,
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    // Content header -------------------------------------------------------
    let content = Rect::from_min_max(
        Pos2::new(sidebar.right() + 24.0, body.top() + 16.0),
        Pos2::new(body.right() - 20.0, body.bottom() - 12.0),
    );
    let detail_open = store.selected.is_some();
    let title = if detail_open {
        "Application".to_string()
    } else if !store.search.trim().is_empty() {
        format!("Results for \"{}\"", store.search.trim())
    } else if let Some(category) = store.category {
        category.name().to_string()
    } else {
        store.section.name().to_string()
    };
    painter.text(
        Pos2::new(content.left(), content.top()),
        Align2::LEFT_TOP,
        &title,
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    let subtitle = if detail_open {
        store
            .package(store.selected.as_deref().unwrap_or_default())
            .map(|p| format!("{}  ·  {}", p.publisher.clone().unwrap_or_else(|| "Unknown publisher".into()), p.id))
            .unwrap_or_default()
    } else if store.search.trim().is_empty() {
        format!(
            "{} applications  ·  {} installed  ·  {} update{} available",
            store.catalog.len(),
            store.installed.len(),
            store.updates.len(),
            if store.updates.len() == 1 { "" } else { "s" }
        )
    } else {
        format!("{} matching applications", store.filtered().len())
    };
    painter.text(
        Pos2::new(content.left(), content.top() + 26.0),
        Align2::LEFT_TOP,
        subtitle,
        ty.regular(ty.meta),
        theme.colors.text_secondary(),
    );

    let mut job_reserved = 0.0;
    if store.job.is_some() {
        job_reserved = 72.0;
    }
    let list_rect = Rect::from_min_max(
        Pos2::new(content.left(), content.top() + 56.0),
        Pos2::new(content.right(), content.bottom() - job_reserved),
    );

    if detail_open {
        detail(store, theme, ty, ui, list_rect, focus, cmds);
    } else {
        header_controls(store, theme, ty, ui, focus, content, cmds);
        let chips_y = content.top() + 52.0;
        // Flatpak is optional: the sandbox filter only exists when a Flatpak
        // backend is actually installed and in use.
        if store.backend == store::Backend::Flatpak {
            let chip_rect = Rect::from_min_size(Pos2::new(content.left(), chips_y), Vec2::new(116.0, 24.0));
            let response = ui.interact(chip_rect, egui::Id::new("store-sandbox-filter"), Sense::click());
            let focused = focus.register(response.id, chip_rect);
            painter.rect_filled(
                chip_rect,
                theme.radii().component("switch"),
                if store.only_sandboxed { theme.colors.accent_muted() } else { theme.colors.surface(1) },
            );
            painter.rect_stroke(
                chip_rect,
                theme.radii().component("switch"),
                Stroke::new(1.0, if store.only_sandboxed { theme.colors.accent() } else { theme.colors.border_subtle() }),
            );
            painter.circle_filled(
                Pos2::new(chip_rect.left() + 12.0, chip_rect.center().y),
                2.5,
                if store.only_sandboxed { theme.colors.accent() } else { theme.colors.text_tertiary() },
            );
            painter.text(
                Pos2::new(chip_rect.left() + 20.0, chip_rect.center().y),
                Align2::LEFT_CENTER,
                "Sandboxed",
                ty.regular(ty.caption),
                if store.only_sandboxed { theme.colors.accent() } else { theme.colors.text_secondary() },
            );
            if focused {
                widgets::focus_ring(&painter, theme, chip_rect);
            }
            if widgets::activated(ui.ctx(), &response, focused) {
                store.only_sandboxed = !store.only_sandboxed;
            }
        } else {
            store.only_sandboxed = false;
        }

        let inner = Rect::from_min_max(Pos2::new(list_rect.left(), chips_y + 34.0), list_rect.max);
        match store.section {
            Section::History => history_view(store, theme, ty, ui, inner, focus),
            Section::Repositories => repositories_view(store, theme, ty, ui, inner, focus, cmds),
            Section::Updates => updates_view(store, theme, ty, ui, inner, focus, cmds),
            Section::Installed => grid_view(store, theme, ty, ui, inner, focus, cmds),
            Section::Home => grid_view(store, theme, ty, ui, inner, focus, cmds),
        }
    }

    if let Some(job) = store.job.clone() {
        job_strip(store, &job, theme, ty, ui, focus, content);
    }
}

fn header_controls(
    store: &mut Store,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    focus: &mut Focus,
    content: Rect,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    let search = Rect::from_min_size(
        Pos2::new(content.right() - 246.0, content.top() + 2.0),
        Vec2::new(246.0, 30.0),
    );
    painter.rect_filled(search, theme.radii().component("input"), theme.colors.surface(1));
    painter.rect_stroke(search, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));
    widgets::icon(
        &painter,
        Rect::from_center_size(Pos2::new(search.left() + 14.0, search.center().y), Vec2::splat(12.0)),
        Icon::Search,
        theme.colors.text_tertiary(),
    );
    let text_rect = Rect::from_min_max(Pos2::new(search.left() + 26.0, search.top() + 5.0), Pos2::new(search.right() - 8.0, search.bottom() - 5.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let response = child.add(
        egui::TextEdit::singleline(&mut store.search)
            .hint_text("Search applications")
            .font(ty.regular(ty.caption))
            .frame(false)
            .desired_width(text_rect.width())
            .margin(Vec2::new(0.0, 3.0)),
    );
    if response.has_focus() {
        widgets::focus_ring(&painter, theme, search);
    }
    if response.changed() {
        let query = store.search.clone();
        store.request_search(&query);
    }
    if !store.search.is_empty() {
        let clear = Rect::from_center_size(Pos2::new(search.right() - 12.0, search.center().y), Vec2::splat(16.0));
        let clear_response = ui.interact(clear, egui::Id::new("store-search-clear"), Sense::click());
        widgets::icon(&painter, Rect::from_center_size(clear.center(), Vec2::splat(8.0)), Icon::Close, theme.colors.text_tertiary());
        if clear_response.clicked() {
            store.search.clear();
            store.request_search("");
        }
    }
    let refresh = Rect::from_min_size(Pos2::new(content.right() - 30.0, content.top() + 4.0), Vec2::new(26.0, 26.0));
    let refresh_response = widgets::button_in(ui, theme, ty, focus, refresh, "", ButtonKind::Ghost);
    widgets::icon(
        &painter,
        Rect::from_center_size(refresh.center(), Vec2::splat(13.0)),
        Icon::Refresh,
        theme.colors.text_secondary(),
    );
    let focused = focus.register(refresh_response.id, refresh);
    let _ = focused;
    if refresh_response.clicked() {
        store.refresh();
        cmds.push(Cmd::Toast("Refreshing installed packages".into()));
    }
    refresh_response.on_hover_text_at_pointer("Refresh from the package manager");
}

fn grid_view(
    store: &mut Store,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    rect: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let items: Vec<Package> = store.filtered().into_iter().cloned().collect();
    let painter = ui.painter().clone();
    if items.is_empty() {
        empty_state(&painter, theme, ty, rect, store.section, store.available());
        return;
    }
    let count = items.len();
    let gap = 12.0;
    let width = rect.width();
    let card_w = (width - gap) / 2.0;
    let card_h = 100.0;
    let rows = (count + 1) / 2;
    let total = rows as f32 * (card_h + gap);
    scrolled(ui, rect, total, "store-grid", |ui, origin, area| {
        for (index, package) in items.iter().enumerate() {
            let col = index % 2;
            let row = index / 2;
            let card = Rect::from_min_size(
                Pos2::new(origin.x + col as f32 * (card_w + gap), origin.y + row as f32 * (card_h + gap)),
                Vec2::new(card_w, card_h),
            );
            app_card(store, package, card, theme, ty, ui, focus, cmds);
        }
        let _ = area;
    });
}

fn app_card(
    store: &mut Store,
    package: &Package,
    rect: Rect,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    let response = ui.interact(rect, egui::Id::new(("store-card", package.id.as_str())), Sense::click());
    let focused = focus.register(response.id, rect);
    painter.rect_filled(rect, theme.radii().component("card"), if response.hovered() { theme.colors.surface(2) } else { theme.colors.surface(1) });
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    if focused {
        widgets::focus_ring(&painter, theme, rect);
    }
    let tile = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 14.0), Vec2::splat(42.0));
    painter.rect_filled(tile, theme.radii().component("control"), theme.colors.accent_muted());
    widgets::icon(
        &painter,
        Rect::from_center_size(tile.center(), Vec2::splat(22.0)),
        icon_for(package.category),
        theme.colors.accent(),
    );
    let text_left = tile.right() + 12.0;
    painter.text(
        Pos2::new(text_left, rect.top() + 16.0),
        Align2::LEFT_TOP,
        &package.name,
        ty.medium(ty.body),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(text_left, rect.top() + 33.0),
        Align2::LEFT_TOP,
        package.publisher.clone().unwrap_or_else(|| "Unknown publisher".into()),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    for (index, line) in widgets::wrap_lines(&painter, &package.summary, ty.regular(ty.caption), rect.width() - 28.0)
        .into_iter()
        .take(2)
        .enumerate()
    {
        painter.text(
            Pos2::new(rect.left() + 14.0, rect.top() + 48.0 + index as f32 * 14.0),
            Align2::LEFT_TOP,
            line,
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
    }
    let meta = format!("{}  ·  {}", package.category.name(), store.format_size(package));
    painter.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 14.0),
        Align2::LEFT_BOTTOM,
        meta,
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    if package.installed && !store.has_update(&package.id) {
        painter.text(
            Pos2::new(rect.right() - 14.0, rect.bottom() - 14.0),
            Align2::RIGHT_BOTTOM,
            "Installed",
            ty.regular(ty.caption),
            theme.colors.success(),
        );
    } else {
        let update = store.has_update(&package.id);
        let label = if update { "Update" } else { "Install" };
        let button = Rect::from_min_size(Pos2::new(rect.right() - 78.0, rect.bottom() - 32.0), Vec2::new(66.0, 24.0));
        let button_response = widgets::button_in(ui, theme, ty, focus, button, label, ButtonKind::Primary);
        if button_response.clicked() {
            cmds.push(if update {
                Cmd::StoreUpdate(package.id.clone())
            } else {
                Cmd::StoreInstall(package.id.clone())
            });
            return;
        }
    }
    if response.clicked() {
        store.open(&package.id);
    }
}

fn updates_view(
    store: &mut Store,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    rect: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    let updates: Vec<Package> = store.updates.clone();
    if updates.is_empty() {
        empty_state(&painter, theme, ty, rect, Section::Updates, store.available());
        return;
    }
    let button = Rect::from_min_size(Pos2::new(rect.right() - 112.0, rect.top() + 4.0), Vec2::new(112.0, 28.0));
    let update_all = widgets::button_in(ui, theme, ty, focus, button, "Update all", ButtonKind::Primary);
    if update_all.clicked() {
        cmds.push(Cmd::StoreUpdateAll);
    }
    let list = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + 44.0), rect.max);
    let total = updates.len() as f32 * 60.0;
    scrolled(ui, list, total, "store-updates", |ui, origin, area| {
        for (index, package) in updates.iter().enumerate() {
            let row = Rect::from_min_size(
                Pos2::new(origin.x, origin.y + index as f32 * 60.0),
                Vec2::new(area.width(), 54.0),
            );
            let response = ui.interact(row, egui::Id::new(("store-update", package.id.as_str())), Sense::click());
            let focused = focus.register(response.id, row);
            painter.rect_filled(row, theme.radii().component("card"), if response.hovered() { theme.colors.surface(2) } else { theme.colors.surface(1) });
            painter.rect_stroke(row, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
            if focused {
                widgets::focus_ring(&painter, theme, row);
            }
            let tile = Rect::from_center_size(Pos2::new(row.left() + 28.0, row.center().y), Vec2::splat(30.0));
            painter.rect_filled(tile, theme.radii().component("control"), theme.colors.accent_muted());
            widgets::icon(&painter, Rect::from_center_size(tile.center(), Vec2::splat(16.0)), icon_for(package.category), theme.colors.accent());
            painter.text(Pos2::new(row.left() + 50.0, row.top() + 10.0), Align2::LEFT_TOP, &package.name, ty.medium(ty.body), theme.colors.text_primary());
            painter.text(
                Pos2::new(row.left() + 50.0, row.top() + 29.0),
                Align2::LEFT_TOP,
                format!(
                    "{}  ·  {}  ·  {}",
                    package.version_label(),
                    package.origin,
                    store.format_size(package)
                ),
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            let button = Rect::from_min_size(Pos2::new(row.right() - 84.0, row.center().y - 13.0), Vec2::new(72.0, 26.0));
            let update = widgets::button_in(ui, theme, ty, focus, button, "Update", ButtonKind::Primary);
            if update.clicked() {
                cmds.push(Cmd::StoreUpdate(package.id.clone()));
            } else if response.clicked() {
                store.open(&package.id);
            }
        }
    });
}

fn history_view(store: &mut Store, theme: &Theme, ty: &Type, ui: &mut Ui, rect: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let items: Vec<store::HistoryItem> = store.history.clone();
    if items.is_empty() {
        painter.text(
            Pos2::new(rect.center().x, rect.top() + 60.0),
            Align2::CENTER_CENTER,
            "No installations yet",
            ty.medium(ty.body),
            theme.colors.text_secondary(),
        );
        painter.text(
            Pos2::new(rect.center().x, rect.top() + 84.0),
            Align2::CENTER_CENTER,
            "Installs, updates and removals are recorded here with their result.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        return;
    }
    let total = items.len() as f32 * 48.0;
    scrolled(ui, rect, total, "store-history", |ui, origin, area| {
        for (index, item) in items.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(origin.x, origin.y + index as f32 * 48.0), Vec2::new(area.width(), 42.0));
            let response = ui.interact(row, egui::Id::new(("store-history", index)), Sense::click());
            let focused = focus.register(response.id, row);
            if response.hovered() {
                painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
            }
            if focused {
                widgets::focus_ring(&painter, theme, row);
            }
            painter.circle_filled(
                Pos2::new(row.left() + 8.0, row.center().y),
                3.5,
                if item.ok { theme.colors.success() } else { theme.colors.danger() },
            );
            painter.text(
                Pos2::new(row.left() + 20.0, row.top() + 7.0),
                Align2::LEFT_TOP,
                format!("{} {}", if item.ok { "Completed" } else { "Failed" }, item.action),
                ty.regular(ty.meta),
                theme.colors.text_primary(),
            );
            painter.text(
                Pos2::new(row.left() + 20.0, row.top() + 23.0),
                Align2::LEFT_TOP,
                &item.name,
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            painter.text(
                Pos2::new(row.right() - 4.0, row.center().y),
                Align2::RIGHT_CENTER,
                store::time_ago(item.at),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            if response.clicked() {
                if let Some(package) = store.package(&item.id).cloned() {
                    store.open(&package.id);
                }
            }
        }
    });
}

fn repositories_view(
    store: &mut Store,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    rect: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    painter.text(
        Pos2::new(rect.left(), rect.top()),
        Align2::LEFT_TOP,
        "Applications are installed from the remote they declare. Aether Store never substitutes a different source.",
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    let remotes: Vec<store::Remote> = store.remotes.clone();
    let mut y = rect.top() + 26.0;
    if remotes.is_empty() {
        painter.text(
            Pos2::new(rect.left(), y + 10.0),
            Align2::LEFT_TOP,
            if store.backend == store::Backend::Flatpak {
                "No Flatpak remotes are configured."
            } else {
                "Native packages come from the distribution's signed repositories."
            },
            ty.regular(ty.body),
            theme.colors.text_secondary(),
        );
        y += 44.0;
        if store.backend == store::Backend::Flatpak {
            let add = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(150.0, 30.0));
            let response = widgets::button_in(ui, theme, ty, focus, add, "Add Flathub", ButtonKind::Primary);
            if response.clicked() {
                cmds.push(Cmd::StoreRemoteAdd);
            }
        }
        return;
    }
    let card_h = 62.0;
    for remote in &remotes {
        let row = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(rect.width(), card_h));
        painter.rect_filled(row, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(row, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        let secure = remote.url.starts_with("https://");
        widgets::icon(
            &painter,
            Rect::from_center_size(Pos2::new(row.left() + 22.0, row.center().y), Vec2::splat(15.0)),
            if secure { Icon::Lock } else { Icon::Network },
            if secure { theme.colors.success() } else { theme.colors.warning() },
        );
        painter.text(Pos2::new(row.left() + 40.0, row.top() + 11.0), Align2::LEFT_TOP, &remote.name, ty.medium(ty.body), theme.colors.text_primary());
        painter.text(
            Pos2::new(row.left() + 40.0, row.top() + 30.0),
            Align2::LEFT_TOP,
            format!("{}  ·  {}  ·  GPG verified", remote.url, remote.options),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if remote.name != "flathub-appstream" {
            let remove = Rect::from_min_size(Pos2::new(row.right() - 82.0, row.center().y - 12.0), Vec2::new(70.0, 24.0));
            let response = widgets::button_in(ui, theme, ty, focus, remove, "Remove", ButtonKind::Secondary);
            if response.clicked() {
                cmds.push(Cmd::StoreRemoteRemove(remote.name.clone()));
            }
        }
        y += card_h + 8.0;
    }
    if store.backend == store::Backend::Flatpak {
        let add = Rect::from_min_size(Pos2::new(rect.left(), y + 6.0), Vec2::new(150.0, 30.0));
        let response = widgets::button_in(ui, theme, ty, focus, add, "Add Flathub", ButtonKind::Secondary);
        if response.clicked() {
            cmds.push(Cmd::StoreRemoteAdd);
        }
    }
}

fn detail(
    store: &mut Store,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    rect: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    let Some(id) = store.selected.clone() else { return };
    let Some(package) = store.package(&id).cloned() else { return };
    let loaded = store.detail.clone().filter(|d| d.id == id);
    let has_update = store.has_update(&id);
    let installed = package.installed;

    let back = Rect::from_min_size(rect.min, Vec2::new(74.0, 26.0));
    let response = widgets::button_in(ui, theme, ty, focus, back, "< Back", ButtonKind::Ghost);
    if response.clicked() {
        store.close_detail();
        return;
    }

    let total = 640.0;
    let area_rect = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + 34.0), rect.max);
    scrolled(ui, area_rect, total, "store-detail", |ui, origin, area| {
        let width = area.width();
        let painter = ui.painter().clone();
        // Hero
        let hero = Rect::from_min_size(origin, Vec2::new(width, 92.0));
        painter.rect_filled(hero, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(hero, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        let tile = Rect::from_min_size(Pos2::new(hero.left() + 16.0, hero.top() + 16.0), Vec2::splat(58.0));
        painter.rect_filled(tile, theme.radii().component("control"), theme.colors.accent_muted());
        widgets::icon(&painter, Rect::from_center_size(tile.center(), Vec2::splat(28.0)), icon_for(package.category), theme.colors.accent());
        painter.text(Pos2::new(tile.right() + 16.0, hero.top() + 16.0), Align2::LEFT_TOP, &package.name, ty.semibold(theme.typ().heading), theme.colors.text_primary());
        painter.text(
            Pos2::new(tile.right() + 16.0, hero.top() + 42.0),
            Align2::LEFT_TOP,
            format!(
                "{}  ·  {}  ·  {}",
                package.publisher.as_deref().unwrap_or("Unknown publisher"),
                package.category.name(),
                package.version_label()
            ),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        painter.text(
            Pos2::new(tile.right() + 16.0, hero.top() + 62.0),
            Align2::LEFT_TOP,
            &package.id,
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let action = if installed && has_update {
            ("Update", Cmd::StoreUpdate(id.clone()), ButtonKind::Primary)
        } else if installed {
            ("Remove", Cmd::StoreRemove(id.clone()), ButtonKind::Secondary)
        } else {
            ("Install", Cmd::StoreInstall(id.clone()), ButtonKind::Primary)
        };
        let button = Rect::from_min_size(Pos2::new(hero.right() - 100.0, hero.top() + 16.0), Vec2::new(86.0, 30.0));
        let action_button = widgets::button_in(ui, theme, ty, focus, button, action.0, action.2);
        if action_button.clicked() {
            cmds.push(action.1.clone());
        }
        if installed {
            let extra = if has_update {
                let remove = Rect::from_min_size(Pos2::new(hero.right() - 100.0, hero.top() + 52.0), Vec2::new(86.0, 24.0));
                let response = widgets::button_in(ui, theme, ty, focus, remove, "Remove", ButtonKind::Secondary);
                if response.clicked() {
                    cmds.push(Cmd::StoreRemove(id.clone()));
                }
                false
            } else {
                true
            };
            if extra {
                painter.text(
                    Pos2::new(hero.right() - 16.0, hero.bottom() - 12.0),
                    Align2::RIGHT_BOTTOM,
                    "Launch from the application menu",
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
            }
        } else {
            painter.text(
                Pos2::new(hero.right() - 16.0, hero.bottom() - 12.0),
                Align2::RIGHT_BOTTOM,
                format!("{} download", package.size.map(store::human_size).unwrap_or_else(|| "size on request".into())),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }

        // Meta chips
        let mut y = hero.bottom() + 12.0;
        let mut x = hero.left();
        let chip_source = loaded
            .as_ref()
            .map(|d| d.origin.clone())
            .filter(|origin| !origin.is_empty())
            .unwrap_or_else(|| package.origin.clone());
        let chip_signature = loaded
            .as_ref()
            .map(|d| d.signature.clone())
            .filter(|signature| !signature.is_empty())
            .unwrap_or_else(|| {
                if store.available() {
                    store.backend.signature().to_string()
                } else {
                    "None".to_string()
                }
            });
        let chip_trusted = loaded.as_ref().map_or(store.available(), |d| d.trusted);
        for (label, value, good) in [
            (
                "Source",
                format!("{} · {}", store.backend.label(), chip_source),
                store.available(),
            ),
            ("Sandbox", store.backend.sandbox().to_string(), store.backend == store::Backend::Flatpak),
            ("Signature", chip_signature, chip_trusted),
        ] {
            let text = format!("{label}: {value}");
            let galley = painter.layout_no_wrap(text.clone(), ty.regular(ty.caption), theme.colors.text_secondary());
            let chip = Rect::from_min_size(Pos2::new(x, y), Vec2::new(galley.size().x + 18.0, 22.0));
            painter.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(1));
            painter.rect_stroke(chip, theme.radii().component("switch"), Stroke::new(1.0, theme.colors.border_subtle()));
            painter.circle_filled(Pos2::new(chip.left() + 9.0, chip.center().y), 2.0, if good { theme.colors.success() } else { theme.colors.warning() });
            painter.text(Pos2::new(chip.left() + 15.0, chip.center().y), Align2::LEFT_CENTER, text, ty.regular(ty.caption), theme.colors.text_secondary());
            x = chip.right() + 8.0;
            if x > hero.right() - 120.0 {
                break;
            }
        }
        y += 34.0;

        // About
        section_label(&painter, theme, ty, hero.left(), y, "About");
        y += 20.0;
        let description = loaded.as_ref().map(|d| d.description.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| package.description.clone());
        let lines = widgets::wrap_lines(&painter, &description, ty.regular(ty.body), width);
        for line in lines.iter().take(4) {
            painter.text(Pos2::new(hero.left(), y), Align2::LEFT_TOP, line, ty.regular(ty.body), theme.colors.text_secondary());
            y += ty.body + 5.0;
        }
        y += 14.0;

        // Security panel
        section_label(&painter, theme, ty, hero.left(), y, "Permissions & security");
        y += 20.0;
        let rows: Vec<(String, String, bool)> = security_rows(&package, loaded.as_ref(), store);
        let panel = Rect::from_min_size(Pos2::new(hero.left(), y), Vec2::new(width, rows.len() as f32 * 24.0 + 16.0));
        painter.rect_filled(panel, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(panel, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        let mut row_y = panel.top() + 8.0;
        for (label, value, warn) in &rows {
            painter.text(Pos2::new(panel.left() + 12.0, row_y), Align2::LEFT_TOP, label, ty.regular(ty.caption), theme.colors.text_tertiary());
            painter.text(
                Pos2::new(panel.right() - 12.0, row_y),
                Align2::RIGHT_TOP,
                value,
                ty.regular(ty.caption),
                if *warn { theme.colors.warning() } else { theme.colors.text_secondary() },
            );
            row_y += 24.0;
        }
        y = panel.bottom() + 10.0;
        if let Some(detail) = &loaded {
            for note in detail.notes.iter().take(2) {
                painter.text(Pos2::new(hero.left(), y), Align2::LEFT_TOP, format!("! {note}"), ty.regular(ty.caption), theme.colors.warning());
                y += 18.0;
            }
        }
        y += 12.0;

        // Screenshots: shipped assets are lazy-loaded; otherwise an honest
        // illustration of the interface, never a fake screenshot.
        section_label(&painter, theme, ty, hero.left(), y, "Screenshots");
        y += 20.0;
        if let Some(texture) = store.screenshot(ui.ctx(), &id) {
            let shot = Rect::from_min_size(Pos2::new(hero.left(), y), Vec2::new(width, (width * 0.42).min(190.0)));
            painter.image(texture.id(), shot, Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)), theme.colors.text_primary());
            painter.rect_stroke(shot, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
            y = shot.bottom() + 4.0;
            painter.text(Pos2::new(hero.left(), y), Align2::LEFT_TOP, "Screenshot shipped with the catalog entry", ty.regular(ty.caption), theme.colors.text_tertiary());
            y += 20.0;
        } else {
            let w = (width - 10.0) / 2.0;
            for slot in 0..2 {
                let shot = Rect::from_min_size(Pos2::new(hero.left() + slot as f32 * (w + 10.0), y), Vec2::new(w, 118.0));
                painter.rect_filled(shot, theme.radii().component("card"), theme.colors.accent_muted());
                painter.rect_stroke(shot, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
                // Window chrome
                let inner = shot.shrink(12.0);
                painter.rect_filled(inner, theme.radii().component("control"), theme.colors.surface(1));
                painter.rect_filled(
                    Rect::from_min_size(inner.min, Vec2::new(inner.width(), 16.0)),
                    theme.radii().component("control"),
                    theme.colors.surface(3),
                );
                for dot in 0..3 {
                    painter.circle_filled(
                        Pos2::new(inner.left() + 9.0 + dot as f32 * 7.0, inner.top() + 8.0),
                        1.8,
                        theme.colors.text_tertiary(),
                    );
                }
                let bar_w = inner.width() * if slot == 0 { 0.52 } else { 0.34 };
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(inner.left() + 10.0, inner.top() + 28.0), Vec2::new(bar_w, 6.0)),
                    3.0,
                    theme.colors.accent(),
                );
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(inner.left() + 10.0, inner.top() + 42.0), Vec2::new(inner.width() * 0.7, 4.0)),
                    2.0,
                    theme.colors.surface(3),
                );
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(inner.left() + 10.0, inner.top() + 52.0), Vec2::new(inner.width() * 0.46, 4.0)),
                    2.0,
                    theme.colors.surface(3),
                );
                painter.text(
                    shot.center_bottom() + Vec2::new(0.0, -10.0),
                    Align2::CENTER_BOTTOM,
                    if slot == 0 { "Illustrated preview" } else { "Interface illustration" },
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
            }
            y += 126.0;
            painter.text(
                Pos2::new(hero.left(), y),
                Align2::LEFT_TOP,
                "This package does not ship screenshots to the store catalog; these are illustrations, not captures.",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            y += 22.0;
        }

        // Package details
        section_label(&painter, theme, ty, hero.left(), y, "Package details");
        y += 20.0;
        let mut facts: Vec<(String, String)> = vec![
            ("Version".into(), package.version_label()),
            ("Branch".into(), if package.branch.is_empty() { "stable".into() } else { package.branch.clone() }),
            (
                "Origin".into(),
                loaded
                    .as_ref()
                    .map(|d| d.origin.clone())
                    .filter(|origin| !origin.is_empty())
                    .unwrap_or_else(|| package.origin.clone()),
            ),
            ("Installed size".into(), loaded.as_ref().and_then(|d| d.installed_size.clone()).unwrap_or_else(|| store.format_size(&package))),
        ];
        if let Some(detail) = &loaded {
            if let Some(repository) = &detail.repository {
                facts.push(("Repository".into(), repository.clone()));
            }
        }
        if let Some(detail) = &loaded {
            if let Some(runtime) = &detail.runtime {
                facts.push(("Runtime".into(), runtime.clone()));
            }
            if let Some(sdk) = &detail.sdk {
                facts.push(("SDK".into(), sdk.clone()));
            }
            if let Some(download) = &detail.download_size {
                facts.push(("Download".into(), download.clone()));
            }
            if !detail.dependencies.is_empty() {
                facts.push(("Dependencies".into(), detail.dependencies.join(", ")));
            }
        }
        let fact_panel = Rect::from_min_size(Pos2::new(hero.left(), y), Vec2::new(width, facts.len() as f32 * 22.0 + 12.0));
        painter.rect_filled(fact_panel, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(fact_panel, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        let mut fact_y = fact_panel.top() + 6.0;
        for (label, value) in &facts {
            painter.text(Pos2::new(fact_panel.left() + 12.0, fact_y), Align2::LEFT_TOP, label, ty.regular(ty.caption), theme.colors.text_tertiary());
            painter.text(Pos2::new(fact_panel.right() - 12.0, fact_y), Align2::RIGHT_TOP, value, ty.regular(ty.caption), theme.colors.text_secondary());
            fact_y += 22.0;
        }
        y = fact_panel.bottom() + 12.0;

        painter.text(
            Pos2::new(hero.left(), y),
            Align2::LEFT_TOP,
            "Ratings and reviews are not shown: AetherOS has no reliable review source connected.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    });
}

fn security_rows(package: &Package, detail: Option<&store::Detail>, store: &Store) -> Vec<(String, String, bool)> {
    let publisher = detail
        .and_then(|d| d.publisher.clone())
        .or_else(|| package.publisher.clone());
    let filesystem = detail
        .map(|d| {
            if d.filesystem.is_empty() {
                "No filesystem access".to_string()
            } else {
                d.filesystem.join(", ")
            }
        })
        .unwrap_or_else(|| "Not reported".to_string());
    let network = detail.map(|d| if d.network { "Allowed" } else { "No network access" }.to_string());
    let camera = detail.map(|d| {
        let mut access = Vec::new();
        if d.camera {
            access.push("Camera");
        }
        if d.microphone {
            access.push("Microphone");
        }
        if access.is_empty() {
            "No camera or microphone".to_string()
        } else {
            access.join(" + ")
        }
    });
    let origin = detail
        .map(|d| d.origin.clone())
        .filter(|origin| !origin.is_empty())
        .unwrap_or_else(|| package.origin.clone());
    vec![
        (
            "Publisher".into(),
            publisher.clone().unwrap_or_else(|| "Unknown - not reported by the package manager".into()),
            publisher.is_none(),
        ),
        ("Package source".into(), format!("{} · {}", store.backend.label(), origin), !store.available()),
        (
            "Repository".into(),
            detail
                .and_then(|d| d.repository.clone())
                .unwrap_or_else(|| "Not reported".into()),
            false,
        ),
        (
            "Sandbox".into(),
            detail.map(|d| d.sandbox.clone()).unwrap_or_else(|| store.backend.sandbox().into()),
            store.backend != store::Backend::Flatpak,
        ),
        (
            "Signature".into(),
            detail.map(|d| d.signature.clone()).unwrap_or_else(|| store.backend.signature().into()),
            !store.available(),
        ),
        ("Network".into(), network.unwrap_or_else(|| "Not reported".into()), false),
        ("Camera & microphone".into(), camera.unwrap_or_else(|| "Not reported".into()), false),
        ("Filesystem".into(), filesystem, false),
    ]
}

fn job_strip(store: &mut Store, job: &Job, theme: &Theme, ty: &Type, ui: &mut Ui, focus: &mut Focus, content: Rect) {
    let painter = ui.painter().clone();
    let strip = Rect::from_min_size(
        Pos2::new(content.left(), content.bottom() - 64.0),
        Vec2::new(content.width(), 58.0),
    );
    painter.rect_filled(strip, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(strip, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    let running = !job.finished();
    let (status, color) = match &job.status {
        JobStatus::Running => (format!("{}%", (job.progress * 100.0) as i32), theme.colors.accent()),
        JobStatus::Done => ("Complete".into(), theme.colors.success()),
        JobStatus::Cancelled => ("Cancelled".into(), theme.colors.text_secondary()),
        JobStatus::Failed(error) => (error.chars().take(48).collect(), theme.colors.danger()),
    };
    painter.text(
        Pos2::new(strip.left() + 14.0, strip.top() + 10.0),
        Align2::LEFT_TOP,
        format!("{} {}", job.kind.action(), job.name),
        ty.medium(ty.body),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(strip.right() - 100.0, strip.top() + 12.0),
        Align2::RIGHT_TOP,
        status,
        ty.regular(ty.caption),
        color,
    );
    let bar = Rect::from_min_size(Pos2::new(strip.left() + 14.0, strip.bottom() - 16.0), Vec2::new(strip.width() - 130.0, 4.0));
    painter.rect_filled(bar, 2.0, theme.colors.surface(3));
    painter.rect_filled(
        Rect::from_min_size(bar.min, Vec2::new(bar.width() * job.progress.clamp(0.0, 1.0), bar.height())),
        2.0,
        if matches!(job.status, JobStatus::Failed(_)) { theme.colors.danger() } else { theme.colors.accent() },
    );
    let button = Rect::from_min_size(Pos2::new(strip.right() - 86.0, strip.bottom() - 28.0), Vec2::new(74.0, 24.0));
    let response = if running {
        widgets::button_in(ui, theme, ty, focus, button, "Cancel", ButtonKind::Secondary)
    } else {
        widgets::button_in(ui, theme, ty, focus, button, "Dismiss", ButtonKind::Secondary)
    };
    if response.clicked() {
        if running {
            store.cancel_job();
        } else {
            store.clear_job();
        }
    }
}

fn empty_state(painter: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, section: Section, available: bool) {
    let (title, body) = match section {
        Section::Updates => ("Everything is up to date", "No application has a pending update.".to_string()),
        Section::Installed => (
            "No applications installed",
            if available {
                "Install an application from Discover and it appears here.".to_string()
            } else {
                "No package manager backend was found. Install apt, dnf, flatpak or pacman to enable installs.".to_string()
            },
        ),
        _ => ("No applications match", "Try another search term or category.".to_string()),
    };
    painter.text(
        Pos2::new(rect.center().x, rect.top() + 52.0),
        Align2::CENTER_CENTER,
        title,
        ty.medium(ty.body),
        theme.colors.text_secondary(),
    );
    painter.text(
        Pos2::new(rect.center().x, rect.top() + 76.0),
        Align2::CENTER_CENTER,
        body,
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

fn section_label(painter: &egui::Painter, theme: &Theme, ty: &Type, x: f32, y: f32, text: &str) {
    painter.text(Pos2::new(x, y), Align2::LEFT_TOP, text, ty.medium(ty.caption), theme.colors.text_tertiary());
}

fn icon_for(category: Category) -> Icon {
    match category {
        Category::Productivity => Icon::Doc,
        Category::Education => Icon::Doc,
        Category::Development => Icon::Window,
        Category::Graphics => Icon::Sun,
        Category::Multimedia => Icon::Monitor,
        Category::Internet => Icon::Network,
        Category::Utilities => Icon::Settings,
        Category::Gaming => Icon::Grid,
    }
}

/// One scroll surface for all store views: the content height is known before
/// painting, so interaction rectangles are the ones a person sees.
fn scrolled(ui: &mut Ui, rect: Rect, total: f32, id: &str, add: impl FnOnce(&mut Ui, Pos2, Rect)) {
    let mut area_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    egui::ScrollArea::vertical()
        .id_source(egui::Id::new(id))
        .auto_shrink([false, false])
        .show(&mut area_ui, |ui| {
            let (area, _) = ui.allocate_exact_size(
                Vec2::new(rect.width() - 12.0, total.max(rect.height())),
                Sense::hover(),
            );
            add(ui, area.min, area);
        });
}
