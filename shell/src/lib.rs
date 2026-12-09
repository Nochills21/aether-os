//! AetherOS shell library surface.
//!
//! Only self-contained modules live here so `shell/tests/` can import them as
//! `aether_shell::<module>`. The UI modules in `src/main.rs` reference the
//! binary's own `Args`/`Screen` and are therefore compiled by the binary crate
//! only.

// Lets modules inside this library name the crate the same way the binary does,
// so the organization engine binds to the real Capability Broker in both builds.
extern crate self as aether_shell;

pub mod activity;
pub mod branding;
pub mod browser;
pub mod groups;
pub mod notifications;
pub mod palette;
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
