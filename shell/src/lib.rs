//! AetherOS shell library surface.
//!
//! Only self-contained modules live here so `shell/tests/` can import them as
//! `aether_shell::<module>`. The UI modules in `src/main.rs` reference the
//! binary's own `Args`/`Screen` and are therefore compiled by the binary crate
//! only.

// Lets modules inside this library name the crate the same way the binary does,
// so the organization engine binds to the real Capability Broker in both builds.
extern crate self as aether_shell;

pub mod a11y;
pub mod accounts;
pub mod ai_client;
pub mod apps;
pub mod compositor;
pub mod a11y_tree;
pub mod activity;
pub mod audio_center;
pub mod backlight;
pub mod night_light;
pub mod automations;
pub mod branding;
pub mod capture_studio;
pub mod clipboard;
pub mod devconsole;
pub mod displays;
pub mod memory;
pub mod modules;
pub mod fileops;
pub mod trash;
pub mod focus;
pub mod hardware_compat;
pub mod health;
pub mod integration;
pub mod intel;
pub mod library;
pub mod privacy;
pub mod profiles;
pub mod sdk;
pub mod theme_studio;
pub mod tokens;
pub mod updates;
pub mod widgets_system;
pub mod browser;
pub mod calendar;
pub mod groups;
pub mod notifications;
pub mod observability;
pub mod palette;
pub mod redesign;
pub mod session;
pub mod shortcuts;
pub mod terminal;
pub mod windows;
pub mod workspaces;
pub mod builder;
pub mod dev;
pub mod display_audio;
pub mod gaming;
pub mod management;
pub mod network;
pub mod organization;
pub mod security;
pub mod skills;
pub mod store;
pub mod tasky;
