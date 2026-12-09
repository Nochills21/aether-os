//! Window management geometry: snapping, layouts, focus order and resize.

use aether_shell::windows::{clamp, resize, zone_rect, Area, Edge, Layout, Manager, Zone, GAP, MIN_HEIGHT, MIN_WIDTH};

fn work() -> Area {
    Area::new(0.0, 40.0, 1280.0, 760.0)
}

#[test]
fn every_zone_stays_inside_the_work_area() {
    for zone in Zone::ALL {
        let area = zone_rect(zone, work(), GAP);
        assert!(area.x >= work().x + GAP - 0.01, "{} left", zone.label());
        assert!(area.y >= work().y + GAP - 0.01, "{} top", zone.label());
        assert!(area.right() <= work().right() - GAP + 0.01, "{} right", zone.label());
        assert!(area.bottom() <= work().bottom() - GAP + 0.01, "{} bottom", zone.label());
        assert!(!area.overlaps(&Area::new(0.0, 0.0, 1280.0, 40.0)), "{} covers the panel", zone.label());
    }
}

#[test]
fn quarters_split_the_screen_without_overlap() {
    let zones = [Zone::TopLeft, Zone::TopRight, Zone::BottomLeft, Zone::BottomRight];
    let areas: Vec<Area> = zones.iter().map(|zone| zone_rect(*zone, work(), GAP)).collect();
    for (index, area) in areas.iter().enumerate() {
        for other in areas.iter().skip(index + 1) {
            assert!(!area.overlaps(other));
        }
    }
    assert!((areas[0].x - (work().x + GAP)).abs() < 0.01);
    assert!((areas[0].y - (work().y + GAP)).abs() < 0.01);
    assert!((areas[1].right() - (work().right() - GAP)).abs() < 0.01);
    assert!((areas[2].bottom() - (work().bottom() - GAP)).abs() < 0.01);
    assert!((areas[0].w - areas[1].w).abs() < 0.01);
    assert!((areas[0].h - areas[2].h).abs() < 0.01);
}

#[test]
fn layouts_are_exact_and_do_not_overlap() {
    for layout in Layout::ALL {
        let areas = layout.areas(work(), GAP);
        assert_eq!(areas.len(), layout.max_windows());
        for (index, area) in areas.iter().enumerate() {
            assert!(area.w >= MIN_WIDTH - 0.01 && area.h >= MIN_HEIGHT - 0.01);
            for other in areas.iter().skip(index + 1) {
                assert!(!area.overlaps(other), "{} overlaps", layout.label());
            }
        }
    }
}

#[test]
fn resize_keeps_a_readable_size_and_the_work_area() {
    let area = Area::new(200.0, 100.0, 600.0, 400.0);
    let shrunk = resize(area, Edge::Right, -2000.0, 0.0, work());
    assert_eq!(shrunk.w, MIN_WIDTH);
    let grown = resize(area, Edge::Bottom, 5000.0, 5000.0, work());
    assert!(grown.bottom() <= work().bottom() + 0.01);
    let left = resize(area, Edge::Left, 100.0, 0.0, work());
    assert!((left.right() - area.right()).abs() < 0.01);
    let clamped = clamp(Area::new(-500.0, -500.0, 200.0, 100.0), work());
    assert!(clamped.x >= work().x && clamped.y >= work().y);
}

#[test]
fn z_order_minimize_and_cycle_follow_focus() {
    let mut manager = Manager::new();
    manager.open("files");
    manager.open("settings");
    manager.open("terminal");
    assert_eq!(manager.focused.as_deref(), Some("terminal"));
    manager.focus("files");
    assert_eq!(manager.order.last().map(String::as_str), Some("files"));
    assert!(manager.minimize("files"));
    assert!(manager.is_minimized("files"));
    assert_eq!(manager.focused.as_deref(), Some("terminal"));
    assert_eq!(manager.cycle(1).map(String::as_str), Some("settings"));
    assert!(manager.restore("files"));
    manager.close("settings");
    assert!(!manager.order.contains(&"settings".to_string()));
}

#[test]
fn edge_detection_matches_the_pointer() {
    let near_left = Zone::from_edge(4.0, 300.0, work());
    assert_eq!(near_left, Some(Zone::Left));
    let corner = Zone::from_edge(4.0, 44.0, work());
    assert_eq!(corner, Some(Zone::TopLeft));
    assert_eq!(Zone::from_edge(640.0, 400.0, work()), None);
    assert_eq!(Zone::from_edge(-10.0, 400.0, work()), None);
}
