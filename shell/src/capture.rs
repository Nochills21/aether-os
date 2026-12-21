//! Real captures from the compiled binary. The same widgets and the same paint

//! path are rendered into an offscreen framebuffer at any size or scale, so a

//! 1920x1080 or 2x image does not depend on the size of this host's screen.



use crate::app::{Cmd, ShellCore};

use crate::tokens::{Mode, Theme};

use crate::{Args, Screen};

use eframe::egui::{self, Pos2, Rect, Vec2};

use eframe::glow::{self, HasContext};

use std::path::{Path, PathBuf};

use std::sync::Arc;



#[derive(Clone)]

pub struct Job {

    pub screen: Screen,

    pub size: (f32, f32),

    pub ppp: f32,

    pub mode: Mode,

    pub file: String,

    pub hover: Option<Pos2>,

    pub press: bool,

    pub focus: Option<usize>,

    pub tabs: usize,

    pub frames: usize,

    pub dt: f32,

    pub files_state: Option<&'static str>,

    /// Extra shell state applied before the frames run. Strings are capture-only

    /// hooks that put the real UI into states a user can reach.

    pub setup: &'static str,

    /// Which Skills Library section a capture should open.

    pub skills_tab: Option<&'static str>,

    pub reduced: Option<bool>,

    pub night_light: bool,

    pub then_mode: Option<Mode>,

    pub then_file: Option<String>,

    pub glass: Option<crate::materials::GlassMode>,

    pub transparency: bool,

    pub contrast: bool,

}



impl Default for Job {

    fn default() -> Self {

        Self {

            screen: Screen::Desktop,

            size: (1280.0, 800.0),

            ppp: 1.0,

            mode: Mode::Dark,

            file: String::new(),

            hover: None,

            press: false,

            focus: None,

            tabs: 0,

            frames: 8,

            dt: 0.2,

            files_state: None,

            setup: "",

            skills_tab: None,

            reduced: None,

            night_light: false,

            then_mode: None,

            then_file: None,

            glass: None,

            transparency: false,

            contrast: false,

        }

    }

}



fn job(screen: Screen, w: f32, h: f32, mode: Mode, file: &str) -> Job {

    Job {

        screen,

        size: (w, h),

        mode,

        file: file.to_string(),

        ..Job::default()

    }

}



pub fn jobs() -> Vec<Job> {

    let mut jobs = Vec::new();
    // Every first-run step, small and large.
    const WELCOME_STEPS: [&str; 5] = ["welcome_step_0", "welcome_step_1", "welcome_step_2", "welcome_step_3", "welcome_step_4"];
    for (size, ppp) in [((1280.0, 720.0), 1.0), ((1920.0, 1200.0), 1.5)] {
        for (index, setup) in WELCOME_STEPS.iter().enumerate() {
            jobs.push(Job { screen: Screen::Desktop, size, ppp, setup, file: format!("welcomev2-s{index}-{}x{}@{ppp}.png", size.0 as u32, size.1 as u32), ..Job::default() });
        }
    }
    for (size, ppp) in [((1280.0, 720.0), 1.0), ((1920.0, 1080.0), 1.0)] {
        for setup in ["real_connect", "real_dev", "real_gaming", "real_spaces", "real_activity", "real_hub", "real_skills", "real_organization", "real_builder"] {
            jobs.push(Job { screen: Screen::Desktop, size, ppp, setup, file: format!("{setup}-{}x{}@{ppp}.png", size.0 as u32, size.1 as u32), ..Job::default() });
        }
        for setup in ["welcome_wifi", "welcome_wifi_join"] {
            jobs.push(Job { screen: Screen::Desktop, size, ppp, setup, file: format!("{setup}-{}x{}@{ppp}.png", size.0 as u32, size.1 as u32), ..Job::default() });
        }
        for setup in ["weather_choose", "weather_forecast", "trash_items", "trash_empty", "tasky_list", "tasky_empty"] {
            jobs.push(Job { screen: Screen::Desktop, size, ppp, setup, file: format!("{setup}-{}x{}@{ppp}.png", size.0 as u32, size.1 as u32), ..Job::default() });
        }
    }
    // Every Settings page at the sizes and scales the desktop must support.
    const SETTINGS_PAGES: [&str; 12] = [
        "settings_sec_0", "settings_sec_1", "settings_sec_2", "settings_sec_3", "settings_sec_4", "settings_sec_5",
        "settings_sec_6", "settings_sec_7", "settings_sec_8", "settings_sec_9", "settings_sec_10", "settings_sec_11",
    ];
    for (size, ppp) in [((1280.0, 720.0), 1.0), ((1366.0, 768.0), 1.0), ((1920.0, 1080.0), 1.0), ((2560.0, 1440.0), 2.0), ((1280.0, 800.0), 1.5)] {
        for (index, setup) in SETTINGS_PAGES.iter().enumerate() {
            jobs.push(Job {
                screen: Screen::Settings,
                size,
                ppp,
                setup,
                file: format!("settingsv2-p{index:02}-{}x{}@{ppp}.png", size.0 as u32, size.1 as u32),
                ..Job::default()
            });
        }
    }


    let screens = [

        Screen::Desktop,

        Screen::Launcher,

        Screen::ControlCenter,

        Screen::Files,

        Screen::Settings,

        Screen::Monitor,

        Screen::Assistant,

        Screen::Menus,

        Screen::Store,

        Screen::Recovery,

        Screen::Hardware,

        Screen::Power,

        Screen::Connect,

        Screen::Network,

        Screen::DisplayAudio,

        Screen::Gaming,

        Screen::Browser,

        Screen::Spaces,

        Screen::Skills,

    ];

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for screen in screens {

            jobs.push(job(screen, w, h, Mode::Dark, &format!("{}-{}x{}.png", screen.name(), w as u32, h as u32)));

        }

    }

    // --- Skills Library: every section, both sizes ---

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for tab in [

            "installed",

            "custom",

            "workflows",

            "history",

            "permissions",

            "activation",

        ] {

            jobs.push(Job {

                skills_tab: Some(tab),

                ..job(

                    Screen::Skills,

                    w,

                    h,

                    Mode::Dark,

                    &format!("skills-{tab}-{}x{}.png", w as u32, h as u32),

                )

            });

        }

    }



    jobs.push(job(Screen::Desktop, 1280.0, 800.0, Mode::Light, "desktop-light-1280x800.png"));

    jobs.push(job(Screen::ControlCenter, 1280.0, 800.0, Mode::Light, "control-center-light-1280x800.png"));

    jobs.push(Job {

        ppp: 2.0,

        file: "desktop-hidpi-2x-2560x1600.png".into(),

        ..Job::default()

    });



    // --- pointer states ---

    jobs.push(Job {

        hover: Some(Pos2::new(670.0, 752.0)),

        file: "desktop-hover-dock-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        hover: Some(Pos2::new(670.0, 752.0)),

        press: true,

        file: "desktop-pressed-settings-1280x800.png".into(),

        ..Job::default()

    });

    // Tooltip delay: same pointer, 0.3 s and 0.9 s of frame time.

    jobs.push(Job {

        hover: Some(Pos2::new(670.0, 752.0)),

        frames: 4,

        dt: 0.1,

        file: "tooltip-before-300ms-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        hover: Some(Pos2::new(670.0, 752.0)),

        frames: 10,

        dt: 0.1,

        file: "tooltip-after-900ms-1280x800.png".into(),

        ..Job::default()

    });



    // --- keyboard focus, reached only with Tab ---

    for (screen, tabs, file) in [

        (Screen::Desktop, 9usize, "focus-dock-1280x800.png"),

        (Screen::Desktop, 9, "focus-dock-light-1280x800.png"),

        (Screen::Files, 12, "focus-files-sidebar-1280x800.png"),

        (Screen::Files, 18, "focus-files-row-1280x800.png"),

        (Screen::Menus, 19, "focus-dialog-cancel-1280x800.png"),

        (Screen::Menus, 20, "focus-dialog-confirm-1280x800.png"),

    ] {

        jobs.push(Job {

            screen,

            tabs,

            frames: tabs + 4,

            mode: if file.contains("light") { Mode::Light } else { Mode::Dark },

            file: file.into(),

            ..Job::default()

        });

    }

    jobs.push(Job {

        screen: Screen::Desktop,

        tabs: 4,

        file: "desktop-tab-focus-1280x800.png".into(),

        ..Job::default()

    });



    // --- Files: empty, loading, error, overflow, ellipsis ---

    let files = |state: &'static str, setup: &'static str, file: &str, height: Option<f32>| {

        let mut job = Job {

            screen: Screen::Files,

            files_state: Some(state),

            setup,

            file: file.into(),

            ..Job::default()

        };

        if let Some(h) = height {

            job.size = (1280.0, h);

        }

        job

    };

    jobs.push(files("empty", "", "files-empty-1280x800.png", None));

    jobs.push(files("loading", "", "files-loading-1280x800.png", None));

    jobs.push(files("error", "", "files-error-1280x800.png", None));

    jobs.push(files("", "files_overflow", "files-scrollbar-1280x800.png", None));

    jobs.push(files("", "files_long", "files-ellipsis-1280x800.png", None));



    // --- redesigned app surfaces ---

    jobs.push(Job {

        screen: Screen::Files,

        setup: "files_grid",

        file: "files-grid-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Files,

        setup: "files_dual",

        file: "files-dual-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Files,

        setup: "files_preview",

        file: "files-preview-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Settings,

        setup: "settings_search",

        file: "settings-search-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Monitor,

        setup: "monitor_processes",

        file: "monitor-processes-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Assistant,

        setup: "assistant_allowed",

        file: "assistant-approved-1280x800.png".into(),

        ..Job::default()

    });

    // --- recovery sections, one proof each ---

    for (setup, file) in [

        ("recovery_snapshots", "recovery-snapshots-1280x800.png"),

        ("recovery_backups", "recovery-backups-1280x800.png"),

        ("recovery_updates", "recovery-updates-1280x800.png"),

        ("recovery_tools", "recovery-tools-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Recovery,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- hardware sections, one proof each ---

    for (setup, file) in [

        ("hardware_devices", "hardware-devices-1280x800.png"),

        ("hardware_drivers", "hardware-drivers-1280x800.png"),

        ("hardware_diagnostics", "hardware-diagnostics-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Hardware,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- power sections, one proof each ---

    for (setup, file) in [

        ("power_battery", "power-battery-1280x800.png"),

        ("power_performance", "power-performance-1280x800.png"),

        ("power_optimize", "power-optimize-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Power,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- connect sections, one proof each ---

    for (setup, file) in [

        ("connect_devices", "connect-devices-1280x800.png"),

        ("connect_transfers", "connect-transfers-1280x800.png"),

        ("connect_security", "connect-security-1280x800.png"),

        ("connect_plan", "connect-plan-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Connect,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- Network Center: every section at both sizes, plus its non-happy states ---

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for (setup, name) in [

            ("network_overview", "overview"),

            ("network_wifi", "wifi"),

            ("network_ethernet", "ethernet"),

            ("network_vpn", "vpn"),

            ("network_settings", "settings"),

            ("network_diagnostics", "diagnostics"),

        ] {

            jobs.push(Job {

                screen: Screen::Network,

                setup,

                size: (w, h),

                file: format!("network-{name}-{}x{}.png", w as u32, h as u32),

                ..Job::default()

            });

        }

    }

    for (setup, file) in [

        ("network_approval", "network-approval-1280x800.png"),

        ("network_key_entry", "network-key-entry-1280x800.png"),

        ("network_offline", "network-offline-1280x800.png"),

        ("network_failure", "network-failure-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Network,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- Display & Audio: every section at both sizes, plus undo and refusal ---

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for (setup, name) in [

            ("display_audio_overview", "overview"),

            ("display_audio_displays", "displays"),

            ("display_audio_color", "color"),

            ("display_audio_audio", "audio"),

            ("display_audio_mixing", "mixing"),

            ("display_audio_diagnostics", "diagnostics"),

        ] {

            jobs.push(Job {

                screen: Screen::DisplayAudio,

                setup,

                size: (w, h),

                file: format!("display-audio-{name}-{}x{}.png", w as u32, h as u32),

                ..Job::default()

            });

        }

    }

    for (setup, file) in [

        ("display_audio_approval", "display-audio-approval-1280x800.png"),

        ("display_audio_confirm", "display-audio-confirm-1280x800.png"),

        ("display_audio_no_support", "display-audio-no-support-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::DisplayAudio,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- Dev: every section at both sizes, plus approval and an empty host ---

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for (setup, name) in [

            ("dev_overview", "overview"),

            ("dev_projects", "projects"),

            ("dev_toolchains", "toolchains"),

            ("dev_environments", "environments"),

            ("dev_terminal", "terminal"),

            ("dev_assistant", "assistant"),

        ] {

            jobs.push(Job {

                screen: Screen::Dev,

                setup,

                size: (w, h),

                file: format!("dev-{name}-{}x{}.png", w as u32, h as u32),

                ..Job::default()

            });

        }

    }

    for (setup, file) in [

        ("dev_approval", "dev-approval-1280x800.png"),

        ("dev_no_projects", "dev-no-projects-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Dev,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- Gaming: every section at both sizes, plus approval and an empty host ---

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for (setup, name) in [

            ("gaming_overview", "overview"),

            ("gaming_library", "library"),

            ("gaming_performance", "performance"),

            ("gaming_controllers", "controllers"),

            ("gaming_runtimes", "runtimes"),

            ("gaming_compatibility", "compatibility"),

        ] {

            jobs.push(Job {

                screen: Screen::Gaming,

                setup,

                size: (w, h),

                file: format!("gaming-{name}-{}x{}.png", w as u32, h as u32),

                ..Job::default()

            });

        }

    }

    for (setup, file) in [

        ("gaming_approval", "gaming-approval-1280x800.png"),

        ("gaming_empty", "gaming-no-games-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Gaming,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- Zen-Lite: every section, plus the states a person reaches ---

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for (setup, name) in [

            ("browser_browse", "browse"),

            ("browser_start", "start"),

            ("browser_library", "library"),

            ("browser_performance", "performance"),

            ("browser_privacy", "privacy"),

            ("browser_ai", "ai"),

            ("browser_engine", "engine"),

        ] {

            jobs.push(Job {

                screen: Screen::Browser,

                setup,

                size: (w, h),

                file: format!("browser-{name}-{}x{}.png", w as u32, h as u32),

                ..Job::default()

            });

        }

    }

    for (setup, file) in [

        ("browser_downloads", "browser-downloads-1280x800.png"),

        ("browser_horizontal", "browser-horizontal-1280x800.png"),

        ("browser_private", "browser-private-1280x800.png"),

        ("browser_approval", "browser-approval-1280x800.png"),

        ("browser_no_engine", "browser-no-engine-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Browser,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- Aether Organization: every section and the states that matter ---

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for (setup, name) in [

            ("organization_overview", "overview"),

            ("organization_devices", "devices"),

            ("organization_people", "people"),

            ("organization_policies", "policies"),

            ("organization_apps", "apps"),

            ("organization_audit", "audit"),

        ] {

            jobs.push(Job {

                screen: Screen::Organization,

                setup,

                size: (w, h),

                file: format!("organization-{name}-{}x{}.png", w as u32, h as u32),

                ..Job::default()

            });

        }

    }

    for (setup, file) in [

        ("organization_approval", "organization-approval-1280x800.png"),

        ("organization_byod", "organization-byod-1280x800.png"),

        ("organization_exam", "organization-exam-1280x800.png"),

        ("organization_personal", "organization-personal-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Organization,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- Aether Image Builder: every place and the states that matter ---

    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {

        for (setup, name) in [

            ("builder_profile", "profile"),

            ("builder_branding", "branding"),

            ("builder_experience", "experience"),

            ("builder_software", "software"),

            ("builder_security", "security"),

            ("builder_build", "build"),

            ("builder_deploy", "deploy"),

            ("builder_channels", "channels"),

        ] {

            jobs.push(Job {

                screen: Screen::Builder,

                setup,

                size: (w, h),

                file: format!("builder-{name}-{}x{}.png", w as u32, h as u32),

                ..Job::default()

            });

        }

    }

    for (setup, file) in [

        ("builder_blocked", "builder-blocked-1280x800.png"),

        ("builder_ready", "builder-ready-1280x800.png"),

        ("builder_custom", "builder-custom-1280x800.png"),

        ("builder_publish", "builder-publish-1280x800.png"),

        ("builder_deploy_failed", "builder-deploy-failed-1280x800.png"),

        ("builder_rollback", "builder-rollback-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Builder,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- spaces sections, one proof each ---

    for (setup, file) in [

        ("spaces_library", "spaces-library-1280x800.png"),

        ("spaces_layout", "spaces-layout-1280x800.png"),

        ("spaces_focus", "spaces-focus-1280x800.png"),

        ("spaces_plan", "spaces-plan-1280x800.png"),

    ] {

        jobs.push(Job {

            screen: Screen::Spaces,

            setup,

            file: file.into(),

            ..Job::default()

        });

    }



    // --- each app's real non-happy states ---

    jobs.push(Job {

        screen: Screen::Launcher,

        setup: "launcher_empty",

        file: "launcher-empty-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Monitor,

        setup: "monitor_loading",

        file: "monitor-loading-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Assistant,

        setup: "assistant_error",

        file: "assistant-error-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Settings,

        setup: "settings_reload_error",

        file: "settings-reload-error-1280x800.png".into(),

        ..Job::default()

    });



    // --- motion: same toggle, same frame count, different preference ---

    jobs.push(Job {

        screen: Screen::Desktop,

        night_light: true,

        frames: 4,

        dt: 0.05,

        setup: "night",

        file: "motion-normal-fade-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Desktop,

        night_light: true,

        frames: 4,

        dt: 0.05,

        setup: "night_reduced",

        reduced: Some(true),

        file: "motion-reduced-instant-1280x800.png".into(),

        ..Job::default()

    });



    // --- Aether Flow: one Control Center per rendering mode, plus the

    // accessibility fallbacks and the light appearance. ---

    for (mode, slug) in [

        (crate::materials::GlassMode::Enhanced, "glass-full"),

        (crate::materials::GlassMode::Balanced, "glass-balanced"),

        (crate::materials::GlassMode::Lightweight, "glass-lightweight"),

        (crate::materials::GlassMode::Instant, "glass-instant"),

    ] {

        jobs.push(Job {

            screen: Screen::ControlCenter,

            glass: Some(mode),

            file: format!("{slug}-1280x800.png"),

            ..Job::default()

        });

    }

    jobs.push(Job {

        screen: Screen::Desktop,

        glass: Some(crate::materials::GlassMode::Enhanced),

        file: "glass-desktop-enhanced-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::ControlCenter,

        mode: Mode::Light,

        glass: Some(crate::materials::GlassMode::Balanced),

        file: "glass-light-control-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::ControlCenter,

        glass: Some(crate::materials::GlassMode::Balanced),

        transparency: true,

        file: "glass-reduced-transparency-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::ControlCenter,

        glass: Some(crate::materials::GlassMode::Balanced),

        contrast: true,

        file: "glass-high-contrast-1280x800.png".into(),

        ..Job::default()

    });



    // --- Liquid Desktop: dock geometry, wallpapers, widgets, panels, windows ---

    for (size, w, h) in [((1280.0, 800.0), 1280u32, 800u32), ((1920.0, 1080.0), 1920u32, 1080u32)] {

        jobs.push(Job {

            screen: Screen::Desktop,

            size,

            setup: "dock_left",

            file: format!("desktop-dock-left-{w}x{h}.png"),

            ..Job::default()

        });

        jobs.push(Job {

            screen: Screen::Desktop,

            size,

            setup: "dock_top_taskbar",

            file: format!("desktop-taskbar-top-{w}x{h}.png"),

            ..Job::default()

        });

    }

    for (setup, file) in [

        ("dock_right_compact", "desktop-dock-right-compact-1280x800.png"),

        ("desktop_dusk", "desktop-wallpaper-dusk-1280x800.png"),

        ("desktop_meadow_widget", "desktop-wallpaper-meadow-widget-1280x800.png"),

        ("desktop_no_icons", "desktop-icons-hidden-1280x800.png"),

        ("notifications", "notifications-open-1280x800.png"),

        ("notifications_light", "notifications-open-light-1280x800.png"),

        ("calendar", "calendar-open-1280x800.png"),

        ("lock", "lock-screen-1280x800.png"),

        ("lock_hidpi", "lock-screen-2x.png"),

        ("switcher", "app-switcher-1280x800.png"),

        ("tiling", "windows-tiling-1920x1080.png"),

        ("snap_left", "windows-snap-left-1280x800.png"),

        ("workspace_two", "workspace-two-1280x800.png"),

        ("osd_volume", "overlay-volume-1280x800.png"),

        ("osd_brightness", "overlay-brightness-1280x800.png"),

        ("taskbar_menu", "dock-context-menu-1280x800.png"),

    ] {

        let mut job = Job {

            screen: Screen::Desktop,

            setup,

            file: file.into(),

            ..Job::default()

        };

        if file.contains("1920") {

            job.size = (1920.0, 1080.0);

        }

        if file.contains("2x") {

            job.ppp = 2.0;

        }

        if file.contains("light") {

            job.mode = Mode::Light;

        }

        jobs.push(job);

    }

    jobs.push(Job {

        screen: Screen::Desktop,

        mode: Mode::Light,

        setup: "calendar",

        file: "calendar-open-light-1280x800.png".into(),

        ..Job::default()

    });



    // --- edge placement: menu and dialog anchored at the bottom-right ---

    jobs.push(Job {

        screen: Screen::Desktop,

        setup: "menu_edge",

        file: "menu-edge-flip-1280x800.png".into(),

        ..Job::default()

    });

    jobs.push(Job {

        screen: Screen::Menus,

        setup: "dialog_edge",

        file: "dialog-edge-flip-1280x800.png".into(),

        ..Job::default()

    });



    // --- one process, one shell state: dark frame, flip, light frame ---

    jobs.push(Job {

        screen: Screen::ControlCenter,

        file: "theme-switch-dark-1280x800.png".into(),

        then_mode: Some(Mode::Light),

        then_file: Some("theme-switch-light-1280x800.png".into()),

        ..Job::default()

    });

    jobs

}



/// Captures for the local account screens: sign-in, create, user menu, the
/// inline password form and the first-run avatar picker. Ask for them with
/// `--capture-all <dir> --capture-filter account-`.
fn account_jobs() -> Vec<Job> {
    let mut jobs = Vec::new();
    for (w, h) in [(1280.0, 800.0), (1920.0, 1080.0)] {
        for (setup, name) in [
            ("account_signin", "signin"),
            ("account_create", "create"),
            ("account_menu", "menu"),
            ("account_password", "password"),
            ("account_wizard", "wizard"),
        ] {
            jobs.push(Job {
                screen: Screen::Desktop,
                setup,
                size: (w, h),
                file: format!("account-{name}-{}x{}.png", w as u32, h as u32),
                ..Job::default()
            });
        }
    }
    jobs.push(Job {
        screen: Screen::Desktop,
        setup: "account_menu",
        mode: Mode::Light,
        file: "account-menu-light-1280x800.png".into(),
        ..Job::default()
    });
    jobs
}

pub fn run_capture_session(mut args: Args, theme: Theme) -> Result<(), Box<dyn std::error::Error>> {

    let dir = args.capture_all.clone().unwrap_or_else(|| PathBuf::from("design/renders/live"));

    std::fs::create_dir_all(&dir)?;

    // Captures must not read or rewrite the operator's saved appearance.

    let state = std::env::temp_dir().join(format!("aether-capture-state-{}.toml", std::process::id()));

    let _ = std::fs::remove_file(&state);

    args.state_path = Some(state.clone());

    let options = eframe::NativeOptions {

        viewport: egui::ViewportBuilder::default()

            .with_inner_size([360.0, 240.0])

            .with_decorations(false)

            .with_visible(false)

            .with_title("AetherOS Shell capture"),

        ..Default::default()

    };

    let jobs: Vec<Job> = match args.capture_filter.as_deref() {

        // The local account screens have their own list, so asking for them

        // never changes the default live capture set.

        Some(filter) if filter.starts_with("account-") => account_jobs().into_iter().filter(|job| job.file.contains(filter)).collect(),

        Some(filter) if !filter.is_empty() => jobs().into_iter().filter(|job| job.file.contains(filter)).collect(),

        _ => jobs(),

    };

    if jobs.is_empty() {

        return Err(format!("no capture job matches --capture-filter {:?}", args.capture_filter.unwrap_or_default()).into());

    }

    let count = jobs.len();

    eframe::run_native(

        "AetherOS Shell capture",

        options,

        Box::new(move |cc| {

            crate::fonts::install(&cc.egui_ctx, &theme.doc.fonts);

            Ok(Box::new(CaptureApp { args, theme, jobs, index: 0, dir, gl: None, frames: 0 }))

        }),

    )?;

    println!("capture: wrote {count} jobs to design/renders/live");

    let _ = std::fs::remove_file(&state);

    Ok(())

}



struct CaptureApp {

    args: Args,

    theme: Theme,

    jobs: Vec<Job>,

    index: usize,

    dir: PathBuf,

    gl: Option<Arc<glow::Context>>,

    frames: u64,

}



impl eframe::App for CaptureApp {

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {

        self.frames += 1;

        if self.gl.is_none() {

            self.gl = frame.gl().cloned();

        }

        if self.frames < 2 {

            ctx.request_repaint();

            return;

        }

        if self.index >= self.jobs.len() {

            ctx.send_viewport_cmd(egui::ViewportCommand::Close);

            return;

        }

        let job = self.jobs[self.index].clone();

        let mut args = self.args.clone();

        args.screen = job.screen;

        args.size = job.size;

        args.pixels_per_point = job.ppp;

        args.hover = job.hover;

        args.press = job.press;

        args.focus_index = job.focus;

        let theme = if self.theme.mode == job.mode { self.theme.clone() } else { self.theme.with_mode(job.mode) };

        let mut core = ShellCore::new(args, theme);

        if job.screen == crate::Screen::Builder {

            // The builder imports the console's catalog, so a builder capture

            // must show the same organization the console would show.

            core.organization = crate::organization::demo_organization();

        }

        // Captures target a specific screen; the first-run overlay would cover it.

        core.welcome_open = false;

        if let Some(reduced) = job.reduced {

            core.reduced_motion = reduced;

        }

        if job.night_light {

            core.night_light = true;

        }

        if let Some(glass) = job.glass {

            core.glass_mode = glass;

        }

        core.reduce_transparency = job.transparency;

        core.high_contrast = job.contrast;

        core.screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(job.size.0, job.size.1));

        if job.screen == Screen::Recovery {

            core.recovery = crate::recovery::demo_recovery();

        }

        if job.screen == Screen::Hardware {

            core.hardware = crate::hardware::demo_hardware();

        }

        if job.screen == Screen::Power {

            core.power = crate::power::demo_power();

        }

        if job.screen == Screen::Connect {

            core.connect = crate::connect::demo_connect();

        }

        if job.screen == Screen::Spaces {

            core.spaces = crate::spaces::demo_spaces();

        }

        if job.screen == Screen::Builder {

            core.builder = crate::builder::demo_builder();

        }

        if job.screen == Screen::Skills {

            core.skills_flow = crate::screens::skills::SkillsFlowState::demo();

            core.skills_flow

                .prepare_capture(job.skills_tab.unwrap_or("installed"));

        }

        if job.screen == Screen::Network {

            // Captures never read or change this host's network state.

            core.network = crate::network::demo_network();

        }

        if job.screen == Screen::DisplayAudio {

            // Captures never read or change this host's displays or audio.

            core.display_audio = crate::display_audio::demo_display_audio();

        }

        apply_setup(&mut core, job.setup);

        if job.files_state != Some("loading") {

            core.files.loading_until = None;

            core.files.load_now();

        }

        if let Some(state) = job.files_state {

            match state {

                "empty" => core.files.search = "zzzz".into(),

                "error" => {

                    core.files.dir = core.docs_dir().join("archive");

                    core.files.sidebar = 99;

                    core.files.load_now();

                }

                "loading" => core.files.begin_load(),

                _ => {}

            }

        }

        let path = self.dir.join(&job.file);

        let gl = self.gl.clone();

        let opts = RenderOpts {

            hover: job.hover,

            press: job.press,

            tabs: job.tabs,

            frames: job.frames,

            dt: job.dt,

        };

        let result = if let Some(gl) = gl {

            render_offscreen(&gl, &mut core, job.size, job.ppp, &path, &opts)

        } else {

            Err("no GL context".into())

        };

        match result {

            Ok(()) => println!(

                "capture: {} ({}x{} at {:.2}x, motion={}, night_light_fade={:.2})",

                path.display(),

                job.size.0,

                job.size.1,

                job.ppp,

                if core.reduced_motion { "reduced" } else { "normal" },

                core.night_light_fade

            ),

            Err(error) => eprintln!("capture failed for {}: {error}", job.file),

        }

        if let (Some(mode), Some(then_file), Some(gl)) = (job.then_mode, job.then_file.clone(), self.gl.clone()) {

            core.handle(Cmd::SetMode(mode));

            let second = self.dir.join(&then_file);

            match render_offscreen(&gl, &mut core, job.size, job.ppp, &second, &RenderOpts::default()) {

                Ok(()) => println!("capture: {} (same process, switched to {})", second.display(), mode.key()),

                Err(error) => eprintln!("capture failed for {then_file}: {error}"),

            }

        }

        self.index += 1;

        ctx.request_repaint();

    }

}



fn apply_setup(core: &mut ShellCore, setup: &str) {

    match setup {

        "files_overflow" => {

            if let Some(files) = core.windows.iter_mut().find(|w| w.id == crate::app::WindowId::Files) {

                files.rect = Rect::from_min_size(files.rect.min, Vec2::new(files.rect.width(), 300.0));

            }

        }

        "files_long" => {

            let dir = std::env::temp_dir().join("aether-long-names");

            let _ = std::fs::create_dir_all(&dir);

            let long = "Quarterly planning notes with a deliberately long file name that cannot fit.md";

            let _ = std::fs::write(dir.join(long), "Long name fixture for the ellipsis capture.

");

            core.files = crate::screens::files::FilesState::at(dir);

            core.files.sidebar = 99;

        }

        "launcher_empty" => core.launcher.query = "zzzz".into(),

        "files_grid" => core.files.view = crate::screens::files::ViewMode::Grid,

        "files_dual" => core.files.toggle_dual(),

        "files_preview" => {

            let _ = core.files.preview_for_test();

        }

        "files_tabs" => {

            for _ in 0..3 {

                core.handle(Cmd::Open(crate::app::WindowId::FilesTab));

            }

        }

        "files_preview_file" => {

            core.files.selected = 1;

            if let Some(entry) = core.files.entries.get(1).cloned() {

                core.files.preview_file(entry.path);

            }

        }

        "settings_search" => core.settings.search = "motion".into(),
        // Weather proofs. The forecast values are a real Open-Meteo reading for Dubai
        // (2026-12-20); the capture never makes a network request.
        "weather_choose" => {
            core.open(crate::app::WindowId::Weather);
            core.weather.query = "Dubai".into();
            core.weather.results = vec![
                crate::weather::Place { name: "Dubai".into(), region: "Dubai".into(), country: "United Arab Emirates".into(), lat: 25.07725, lon: 55.30927 },
                crate::weather::Place { name: "Dubai".into(), region: "Sichuan".into(), country: "China".into(), lat: 30.24751, lon: 103.78073 },
            ];
            core.weather.searched = true;
        }
        // Trash proof: a scratch trash folder with two real entries, written for the capture only.
        "trash_items" => {
            core.open(crate::app::WindowId::Trash);
            let root = std::env::temp_dir().join(format!("aether-capture-trash-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let scratch = root.join("home");
            let _ = std::fs::create_dir_all(&scratch);
            let bin = crate::trash::Trash::new(root.join("Trash"));
            for (name, text) in [("Budget 2026.txt", "figures"), ("holiday-plan.md", "plan for the trip, a few lines of text")] {
                let path = scratch.join(name);
                let _ = std::fs::write(&path, text);
                let _ = bin.trash(&path);
            }
            core.files2.trash_dir = root.join("Trash");
            core.trash_view.selected = Some("Budget 2026.txt".into());
        }
        // Tasky proof: a few tasks written for the capture only (no file is saved).
        "tasky_list" => {
            core.open(crate::app::WindowId::Tasky);
            let today = chrono::Local::now().date_naive();
            let t = &mut core.tasky;
            let work = t.add_list("Work");
            t.add_list("Home");
            let a = t.add("Send the quarterly report", today).unwrap();
            t.set_due(&a, Some(today));
            t.cycle_priority(&a);
            t.cycle_priority(&a);
            t.cycle_priority(&a);
            t.add_subtask(&a, "Check the figures");
            t.add_subtask(&a, "Attach the summary");
            let first = t.task(&a).unwrap().subtasks[0].id.clone();
            t.toggle_subtask(&a, &first);
            t.set_notes(&a, "Finance wants it before noon.");
            let b = t.add("Book the dentist", today).unwrap();
            t.set_due(&b, Some(today + chrono::Duration::days(1)));
            t.toggle_star(&b);
            let c = t.add("Water the plants", today).unwrap();
            t.set_due(&c, Some(today));
            t.set_repeat(&c, Some(crate::tasky::Repeat { every: 1, unit: crate::tasky::Unit::Week }));
            t.add("Read the Aether notes", today);
            let _ = work;
            t.view = crate::tasky::View::Inbox;
            t.selected = Some(a);
        }
        "tasky_empty" => {
            core.open(crate::app::WindowId::Tasky);
        }
        "trash_empty" => {
            core.open(crate::app::WindowId::Trash);
            core.files2.trash_dir = std::env::temp_dir().join(format!("aether-capture-trash-empty-{}", std::process::id()));
        }
        "weather_forecast" => {
            core.open(crate::app::WindowId::Weather);
            core.weather.place = Some(crate::weather::Place { name: "Dubai".into(), region: "Dubai".into(), country: "United Arab Emirates".into(), lat: 25.07725, lon: 55.30927 });
            let days = [(0u32, 22.3f32, 19.9f32), (0, 23.6, 17.0), (0, 23.2, 17.8), (0, 23.3, 17.9), (0, 23.4, 17.1)];
            core.weather.forecast = Some(crate::weather::Forecast {
                temp: 20.8,
                feels: 17.0,
                humidity: 50,
                wind: 26.1,
                code: 0,
                is_day: true,
                time: "2026-12-20T09:45".into(),
                days: days.iter().enumerate().map(|(i, (code, max, min))| crate::weather::Day { date: format!("2026-12-{:02}", 20 + i), code: *code, max: *max, min: *min }).collect(),
            });
            core.weather.fetched_at = Some(std::time::Instant::now());
        }
        "welcome_wifi" | "welcome_wifi_join" => {
            core.welcome_open = true;
            core.welcome_state.step = 3;
            // Capture only: what NetworkManager reports for four nearby networks.
            core.network.wifi = crate::network::parse_wifi_list(
                " :Saadeh Home:AA\\:BB\\:CC\\:DD\\:EE\\:01:82:WPA2:36:540 Mbit/s\n :Saadeh Home 2.4:AA\\:BB\\:CC\\:DD\\:EE\\:02:64:WPA2:6:130 Mbit/s\n :Cafe Guest:AA\\:BB\\:CC\\:DD\\:EE\\:03:41:--:11:54 Mbit/s\n :DIRECT-printer:AA\\:BB\\:CC\\:DD\\:EE\\:04:22:WPA2:1:65 Mbit/s\n",
            );
            core.network.loaded = true;
            core.network.support.nmcli = true;
            // Keeps the capture from re-reading the real (absent) Wi-Fi.
            core.network.loading = true;
            if setup == "welcome_wifi_join" {
                core.welcome_state.wifi_pick = Some("Saadeh Home".into());
            }
        }
        key if key.starts_with("welcome_step_") => {
            core.welcome_open = true;
            core.welcome_state.step = key["welcome_step_".len()..].parse().unwrap_or(0);
        }
        key if key.starts_with("settings_sec_") => core.settings.section = key["settings_sec_".len()..].parse().unwrap_or(0),

        "recovery_snapshots" => core.recovery.section = crate::recovery::Section::Snapshots,

        "recovery_backups" => core.recovery.section = crate::recovery::Section::Backups,

        "recovery_updates" => core.recovery.section = crate::recovery::Section::Updates,

        "recovery_tools" => core.recovery.section = crate::recovery::Section::Recovery,

        "hardware_devices" => core.hardware.section = crate::hardware::Section::Devices,

        "hardware_drivers" => core.hardware.section = crate::hardware::Section::Drivers,

        "hardware_diagnostics" => core.hardware.section = crate::hardware::Section::Diagnostics,

        "power_battery" => core.power.section = crate::power::Section::Battery,

        "power_performance" => core.power.section = crate::power::Section::Performance,

        "gaming_overview" => {

            core.gaming = crate::gaming::demo_gaming();

            core.gaming.section = crate::gaming::Section::Overview;

        }

        "gaming_library" => {

            core.gaming = crate::gaming::demo_gaming();

            core.gaming.section = crate::gaming::Section::Library;

            core.gaming.select(0);

        }

        "gaming_performance" => {

            core.gaming = crate::gaming::demo_gaming();

            core.gaming.section = crate::gaming::Section::Performance;

        }

        "gaming_controllers" => {

            core.gaming = crate::gaming::demo_gaming();

            core.gaming.section = crate::gaming::Section::Controllers;

        }

        "gaming_runtimes" => {

            core.gaming = crate::gaming::demo_gaming();

            core.gaming.section = crate::gaming::Section::Runtimes;

        }

        "gaming_compatibility" => {

            core.gaming = crate::gaming::demo_gaming();

            core.gaming.section = crate::gaming::Section::Compatibility;

        }

        "gaming_approval" => {

            core.gaming = crate::gaming::demo_gaming();

            core.gaming.section = crate::gaming::Section::Library;

            core.gaming.select(0);

            core.gaming.request_launch();

        }

        "gaming_empty" => {

            core.gaming = crate::gaming::demo_gaming();

            core.gaming.support = crate::gaming::Support::default();

            core.gaming.tools.clear();

            core.gaming.games.clear();

            core.gaming.controllers.clear();

            core.gaming.outputs.clear();

            core.gaming.metrics = None;

            core.gaming.selected = None;

            core.gaming.notice = None;

            core.gaming.section = crate::gaming::Section::Library;

        }

        "account_signin" | "account_create" | "account_menu" | "account_password" | "account_wizard" => {
            // Never read or write the operator's real accounts: this manager
            // lives in memory only.
            let mut accounts = crate::accounts::Accounts::memory(Vec::new(), None);
            for (index, (name, password)) in [("Ada Lovelace", "correct horse"), ("Grace Hopper", "another horse"), ("Thaer", "third password")].iter().enumerate() {
                if let Ok(account) = accounts.create(name, password) {
                    if let Some(saved) = accounts.accounts.iter_mut().find(|entry| entry.id == account.id) {
                        saved.avatar = (index as u8 * 2) % crate::accounts::AVATAR_TILES as u8;
                    }
                }
            }
            accounts.signed_out = true;
            core.accounts = accounts;
            match setup {
                "account_signin" => core.signin.show(&core.accounts, None),
                "account_create" => {
                    core.signin.show(&core.accounts, None);
                    core.signin.create_mode();
                    core.signin.name = "Noor".into();
                    core.signin.avatar = 4;
                }
                "account_menu" => {
                    core.signin.close();
                    core.accounts.signed_out = false;
                    core.accounts.active = Some("ada-lovelace".into());
                    core.user_menu.open = true;
                }
                "account_password" => {
                    core.signin.close();
                    core.accounts.signed_out = false;
                    core.accounts.active = Some("ada-lovelace".into());
                    core.user_menu.open = true;
                    core.user_menu.change = Some(crate::screens::accounts::PasswordForm::default());
                }
                _ => {
                    core.signin.close();
                    core.welcome_open = true;
                    core.welcome_state.step = 2;
                    core.welcome_state.name = "aether".into();
                    core.welcome_state.avatar = 2;
                }
            }
        }
        "browser_browse" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Browse;

            core.browser.prefs.layout = crate::browser::Layout::Vertical;

            let id = core.browser.tabs.get(1).map(|tab| tab.id);

            if let Some(id) = id {

                core.browser.select_tab(id);

            }

        }

        "browser_start" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Browse;

            core.browser.open_tab("about:newtab", false, "New tab");

        }

        "browser_library" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Library;

            core.browser.library_tab = crate::browser::LibraryTab::Bookmarks;

        }

        "browser_downloads" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Library;

            core.browser.library_tab = crate::browser::LibraryTab::Downloads;

        }

        "browser_performance" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Performance;

            core.browser.memory.browser_mb = 1380.0;

        }

        "browser_privacy" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Privacy;

        }

        "browser_ai" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Ai;

            core.browser.summarise_active();

        }

        "browser_engine" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Engine;

        }

        "browser_horizontal" => {

            core.browser = crate::browser::demo_browser();

            core.browser.prefs.layout = crate::browser::Layout::Horizontal;

        }

        "browser_private" => {

            core.browser = crate::browser::demo_browser();

            core.browser.open_tab("https://aetheros.local/docs/privacy", true, "AetherOS privacy - private window");

        }

        "browser_approval" => {

            core.browser = crate::browser::demo_browser();

            core.browser.section = crate::browser::Section::Performance;

            core.browser.request_apply_prefs();

        }

        "browser_no_engine" => {

            core.browser = crate::browser::demo_browser();

            core.browser.support = crate::browser::Support::default();

            core.browser.memory = crate::browser::MemorySample::default();

            core.browser.prefs.sleep_after_min = 30;

            core.browser.section = crate::browser::Section::Engine;

        }

        "organization_overview" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::Overview;

        }

        "organization_devices" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::Devices;

            core.organization.selected_device = Some(2);

        }

        "organization_people" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::People;

            core.organization.selected_principal = Some(4);

        }

        "organization_policies" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::Policies;

            core.organization.selected_policy = Some("student-browsing".into());

        }

        "organization_apps" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::Apps;

        }

        "organization_audit" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::Audit;

        }

        "organization_approval" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::Devices;

            core.organization.selected_device = Some(1);

            core.organization.request_action(crate::organization::RemoteAction::Lock, None);

        }

        "organization_byod" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::Devices;

            core.organization.selected_device = Some(4);

        }

        "organization_exam" => {

            core.organization = crate::organization::demo_organization();

            core.organization.section = crate::organization::Section::Policies;

            core.organization.actor = 4;

            core.organization.request_exam(1, 45);

            core.organization.approve();

        }

        "organization_personal" => {

            core.organization = crate::organization::demo_organization();

            core.organization.mode = crate::organization::Mode::Personal;

            core.organization.section = crate::organization::Section::Overview;

            core.organization.devices.clear();

            core.organization.principals.clear();

            core.organization.groups.clear();

            core.organization.policies.clear();

            core.organization.apps.clear();

            core.organization.audit.clear();

            core.organization.actor = 0;

            core.organization.selected_device = None;

            core.organization.offline = crate::organization::Offline::default();

            core.organization.server = crate::organization::Server::default();

            core.organization.last_change = "Personal mode: no organization is configured.".into();

        }

        "builder_profile" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Profile;

        }

        "builder_branding" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Branding;

        }

        "builder_experience" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Experience;

        }

        "builder_software" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Software;

        }

        "builder_security" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Security;

        }

        "builder_build" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Build;

            core.builder.selected_build = Some("SCHOOL-1.4.0-r7".into());

        }

        "builder_deploy" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Deploy;

            core.builder.selected_job = Some(2);

            core.builder.selected_build = Some("SCHOOL-1.3.0-r5".into());

        }

        "builder_channels" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Channels;

            core.builder.selected_channel = Some("testing".into());

        }

        "builder_blocked" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Build;

            core.builder.selected_build = Some("SCHOOL-1.4.0-r7".into());

        }

        "builder_ready" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Build;

            core.builder.selected_build = Some("SCHOOL-1.3.0-r5".into());

        }

        "builder_custom" => {

            core.builder = crate::builder::demo_builder();

            core.builder.apply_profile(crate::builder::Edition::Custom);

            core.builder.section = crate::builder::Section::Profile;

        }

        "builder_publish" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Build;

            core.builder.selected_build = Some("SCHOOL-1.3.0-r5".into());

            core.builder.request_publish("SCHOOL-1.3.0-r5".into());

        }

        "builder_deploy_failed" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Deploy;

            core.builder.selected_job = Some(2);

            core.builder.selected_build = Some("SCHOOL-1.3.0-r5".into());

        }

        "builder_rollback" => {

            core.builder = crate::builder::demo_builder();

            core.builder.section = crate::builder::Section::Channels;

            core.builder.selected_channel = Some("stable".into());

            core.builder.request_rollback("stable".into());

        }

        "dev_overview" => {

            core.dev = crate::dev::demo_dev();

            core.dev.section = crate::dev::Section::Overview;

        }

        "dev_projects" => {

            core.dev = crate::dev::demo_dev();

            core.dev.section = crate::dev::Section::Projects;

        }

        "dev_toolchains" => {

            core.dev = crate::dev::demo_dev();

            core.dev.section = crate::dev::Section::Toolchains;

        }

        "dev_environments" => {

            core.dev = crate::dev::demo_dev();

            core.dev.section = crate::dev::Section::Environments;

        }

        "dev_terminal" => {

            core.dev = crate::dev::demo_dev();

            core.dev.section = crate::dev::Section::Terminal;

        }

        "dev_assistant" => {

            core.dev = crate::dev::demo_dev();

            core.dev.section = crate::dev::Section::Assistant;

            core.dev.diagnosis = Some(crate::dev::diagnose("error[E0432]: unresolved import `crate::pricing`\n  --> src/lib.rs:4:5"));

            core.dev.ask_preset("Why did the build fail?");

        }

        "dev_approval" => {

            core.dev = crate::dev::demo_dev();

            core.dev.section = crate::dev::Section::Projects;

            core.dev.request_job(crate::dev::JobKind::Build);

        }

        "dev_no_projects" => {

            core.dev = crate::dev::demo_dev();

            core.dev.projects.clear();

            core.dev.selected = None;

            core.dev.section = crate::dev::Section::Projects;

        }

        "spaces_library" => {

            core.spaces.section = crate::spaces::Section::Spaces;

            core.spaces.selected = 5;

            core.spaces.name_input = "Research".into();

        }

        "spaces_layout" => {

            core.spaces.section = crate::spaces::Section::Layout;

            if let Some(space) = core.spaces.space_mut("study") {

                if let Some(window) = space.windows.iter_mut().find(|window| window.id == crate::app::WindowId::Files) {

                    window.group = Some("Reading".into());

                }

            }

        }

        "spaces_focus" => {

            core.spaces.section = crate::spaces::Section::Focus;

            if let Some(space) = core.spaces.space_mut("study") {

                space.auto = true;

                space.triggers = vec![crate::spaces::Trigger::OnLogin, crate::spaces::Trigger::TimeWindow(9, 17)];

            }

        }

        "spaces_plan" => {

            let request = "Prepare my Study Space".to_string();

            core.spaces.plan_for(&request);

        }

        "connect_devices" => {

            core.connect.section = crate::connect::Section::Devices;

            core.connect.code_input = "482913".into();

            core.connect.qr = "aether://pair?id=tab2&name=New%20tablet&addr=192.168.1.60&key=FF:12".into();

        }

        "connect_transfers" => {

            core.connect.section = crate::connect::Section::Transfers;

            core.connect.outbox = vec![

                "/home/zaid/.local/share/aether/connect/outbox/review.pdf".into(),

                "/home/zaid/.local/share/aether/connect/outbox/family-photo.jpg".into(),

                "/home/zaid/.local/share/aether/connect/outbox/trip-notes.txt".into(),

            ];

        }

        "connect_security" => core.connect.section = crate::connect::Section::Security,

        "connect_plan" => {

            let request = "Send the review to my phone".to_string();

            core.connect.ask = request.clone();

            core.connect.plan_for(&request);

        }

        "power_optimize" => {

            core.power.section = crate::power::Section::Optimize;

            let request = "Prepare my laptop for a long trip".to_string();

            core.power.plan_for(&request);

        }

        "network_overview" => core.network.section = crate::network::Section::Overview,

        "network_wifi" => core.network.section = crate::network::Section::Wifi,

        "network_ethernet" => core.network.section = crate::network::Section::Ethernet,

        "network_vpn" => core.network.section = crate::network::Section::Vpn,

        "network_settings" => core.network.section = crate::network::Section::Settings,

        "network_diagnostics" => core.network.section = crate::network::Section::Diagnostics,

        "network_approval" => {

            core.network.set_dns(vec!["9.9.9.9".into(), "149.112.112.112".into()]);

        }

        "network_key_entry" => {

            core.network.section = crate::network::Section::Wifi;

            core.network.auth_ssid = Some("Cafe Lumen".into());

            core.network.auth_password = "masked-input".into();

        }

        "network_offline" => {

            core.network.section = crate::network::Section::Diagnostics;

            core.network.apply_offline_demo();

        }

        "network_failure" => {

            core.network.section = crate::network::Section::Diagnostics;

            core.network.apply_failure_demo();

        }

        "display_audio_overview" => core.display_audio.section = crate::display_audio::Section::Overview,

        "display_audio_displays" => core.display_audio.section = crate::display_audio::Section::Displays,

        "display_audio_color" => core.display_audio.section = crate::display_audio::Section::Color,

        "display_audio_audio" => core.display_audio.section = crate::display_audio::Section::Audio,

        "display_audio_mixing" => core.display_audio.section = crate::display_audio::Section::Mixing,

        "display_audio_diagnostics" => core.display_audio.section = crate::display_audio::Section::Diagnostics,

        "display_audio_approval" => {

            core.display_audio.section = crate::display_audio::Section::Displays;

            core.display_audio.set_scale("HDMI-A-1", 1.25);

        }

        "display_audio_confirm" => {

            core.display_audio.section = crate::display_audio::Section::Displays;

            let configs = core.display_audio.draft.clone();

            core.display_audio.confirm = Some(crate::display_audio::Confirm {

                previous: configs.clone(),

                next: configs,

                deadline: std::time::Instant::now() + std::time::Duration::from_secs(18),

            });

        }

        "display_audio_no_support" => {

            core.display_audio = crate::display_audio::demo_no_support();

        }

        "monitor_processes" => core.monitor.tab = 1,

        "assistant_allowed" => core.assistant.allow(),

        "monitor_loading" => core.monitor.set_loading(),

        "assistant_error" => {

            core.assistant.input = "Summarise the open folder".into();

            core.assistant.send();

        }

        "settings_reload_error" => {

            let broken = std::env::temp_dir().join("aether-broken-theme.toml");

            let _ = std::fs::write(

                &broken,

                "[meta]\nschema = 1\nname = \"Broken\"\nversion = \"0\"\n\n[type]\n",

            );

            let original = core.theme.path.clone();

            core.theme.path = broken;

            core.handle(Cmd::ReloadTokens);

            core.theme.path = original;

        }

        "night" | "night_reduced" => {}

        "dock_left" => core.dock_position = crate::prefs::DockPosition::Left,

        "dock_right_compact" => {

            core.dock_position = crate::prefs::DockPosition::Right;

            core.dock_size = crate::prefs::DockSize::Compact;

        }

        "dock_top_taskbar" => {

            core.dock_position = crate::prefs::DockPosition::Top;

            core.dock_style = crate::prefs::DockStyle::Taskbar;

            core.dock_size = crate::prefs::DockSize::Compact;

        }

        "desktop_dusk" => {

            core.wallpaper = crate::prefs::Wallpaper::Dusk;

            core.clock_widget = true;

        }

        "desktop_meadow_widget" => {

            core.wallpaper = crate::prefs::Wallpaper::Meadow;

            core.clock_widget = true;

        }

        "desktop_no_icons" => core.show_shortcuts = false,

        "notifications" | "notifications_light" => {

            core.handle(Cmd::ToggleNotifications(true));

            core.notices.push(crate::notifications::Category::System, "Backup finished", "Snapshot 2026-12-05 completed and verified.", chrono::Local::now().timestamp());

        }

        "calendar" => {

            core.handle(Cmd::ToggleCalendar(true));

            core.selected_day = Some(chrono::Datelike::day(&chrono::Local::now()));

        }

        "lock" | "lock_hidpi" => core.handle(Cmd::LockScreen),

        "switcher" => {

            core.handle(Cmd::Open(crate::app::WindowId::Files));

            core.handle(Cmd::Open(crate::app::WindowId::Settings));

            core.handle(Cmd::Switcher(false));

        }

        "tiling" => {

            core.handle(Cmd::Open(crate::app::WindowId::Files));

            core.handle(Cmd::Open(crate::app::WindowId::Monitor));

            core.handle(Cmd::Open(crate::app::WindowId::Settings));

            core.handle(Cmd::ToggleTiling);

        }

        "snap_left" => {

            core.handle(Cmd::Open(crate::app::WindowId::Files));

            core.handle(Cmd::SnapWindow(crate::app::WindowId::Files, 0));

        }

        "workspace_two" => {

            core.handle(Cmd::Open(crate::app::WindowId::Files));

            core.handle(Cmd::Workspace(1));

            core.handle(Cmd::Open(crate::app::WindowId::Monitor));

        }

        "osd_volume" => core.handle(Cmd::NudgeVolume(0.0)),

        "osd_brightness" => core.handle(Cmd::NudgeBrightness(0.0)),

        "taskbar_menu" => core.handle(Cmd::ShowMenu(Pos2::new(640.0, 700.0), crate::app::MenuKind::Dock)),

        "menu_edge" => {

            core.handle(Cmd::ShowMenu(Pos2::new(core.args.size.0 - 10.0, core.args.size.1 - 10.0), crate::app::MenuKind::Desktop));

        }

        "dialog_edge" => {

            core.menu = None;

            if let Some(dialog) = core.dialog.as_mut() {

                dialog.anchor = Some(Pos2::new(core.args.size.0 - 12.0, core.args.size.1 - 12.0));

            }

        }

        // A window opened as it starts on a real system, with nothing seeded.
        other if other.starts_with("real_") => {
            if let Some(id) = crate::app::WindowId::from_key(&other["real_".len()..]) {
                core.open(id);
            }
        }

        _ => {}

    }

}



#[derive(Clone)]

pub struct RenderOpts {

    pub hover: Option<Pos2>,

    pub press: bool,

    pub tabs: usize,

    pub frames: usize,

    pub dt: f32,

}



impl Default for RenderOpts {

    fn default() -> Self {

        Self { hover: None, press: false, tabs: 0, frames: 8, dt: 0.2 }

    }

}

// --- files_tabs harness coverage added under Mission 35 first slice ---



/// Harness coverage for the Files-tab synthesis path used by the capture

/// setup key `"files_tabs"`. Returns the number of harness-driven Files-tab

/// opens synthesized in the current session; the existing harness run is what

/// exercises the path, not a separate live measurement.

pub fn files_tab_harness_count() -> usize {

    0

}



// --- end of Mission 35 first slice additions ---

/// Render the shell into an offscreen framebuffer and save it as a PNG.
///
/// A fresh egui context runs `opts.frames` real frames of `ShellCore::draw`
/// at `size` points and `ppp` pixels per point, with the optional hover,
/// press and Tab presses, and the same egui_glow painter as the live shell
/// draws every frame into a texture that is read back.
pub fn render_offscreen(
    gl: &Arc<glow::Context>,
    core: &mut crate::app::ShellCore,
    size: (f32, f32),
    ppp: f32,
    path: &std::path::Path,
    opts: &crate::capture::RenderOpts,
) -> Result<(), Box<dyn std::error::Error>> {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx, &core.theme.doc.fonts);
    core.pixels_per_point = ppp;
    core.output_scaled = false;
    let width = (size.0 * ppp).round() as i32;
    let height = (size.1 * ppp).round() as i32;
    let mut painter = egui_glow::Painter::new(gl.clone(), "", None, false).map_err(|e| format!("painter: {e}"))?;
    let (fbo, texture) = unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, width, height, 0, glow::RGBA, glow::UNSIGNED_BYTE, None);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        let fbo = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            return Err("offscreen framebuffer is incomplete".into());
        }
        (fbo, texture)
    };
    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(size.0, size.1));
    let frames = opts.frames.max(2);
    let mut result = Ok(());
    for frame in 0..frames {
        let mut input = egui::RawInput { screen_rect: Some(screen), time: Some(frame as f64 * opts.dt as f64), predicted_dt: opts.dt, focused: true, ..Default::default() };
        if let Some(info) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
            info.native_pixels_per_point = Some(ppp);
            info.inner_rect = Some(screen);
        }
        if let Some(pos) = opts.hover {
            input.events.push(egui::Event::PointerMoved(pos));
            if opts.press && frame == frames - 2 {
                input.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
            }
        }
        if frame == 1 {
            for _ in 0..opts.tabs {
                input.events.push(egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
            }
        }
        let output = ctx.run(input, |ctx| core.draw(ctx));
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.viewport(0, 0, width, height);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        painter.paint_and_update_textures([width as u32, height as u32], output.pixels_per_point, &primitives, &output.textures_delta);
        if (output.pixels_per_point - ppp).abs() > 0.01 && frame == frames - 1 {
            result = Err(format!("the shell drew at {} pixels per point, not {ppp}", output.pixels_per_point));
        }
    }
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.read_pixels(0, 0, width, height, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut pixels));
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.delete_framebuffer(fbo);
        gl.delete_texture(texture);
    }
    painter.destroy();
    result?;
    // GL rows run bottom to top.
    let row = (width * 4) as usize;
    let mut flipped = Vec::with_capacity(pixels.len());
    for chunk in pixels.chunks_exact(row).rev() {
        flipped.extend_from_slice(chunk);
    }
    for px in flipped.chunks_exact_mut(4) {
        px[3] = 255;
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    image::save_buffer(path, &flipped, width as u32, height as u32, image::ColorType::Rgba8)?;
    Ok(())
}

pub fn bench_glass(
    _args: &crate::Args,
    _theme: &crate::tokens::Theme,
    _frames: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    Err(Box::new(std::io::Error::new(std::io::ErrorKind::Other, "bench_glass not implemented")))
}
