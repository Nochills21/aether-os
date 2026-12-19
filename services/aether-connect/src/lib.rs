//! Aether Connect service library.
//!
//! The service is a set of short-lived commands with one listener mode
//! (`listen`, one or more sessions). Discovery stays on the local link,
//! pairing uses Noise IK through the `snow` crate and a random six-digit code
//! shown only on the listening device, and files are streamed with a SHA-256
//! digest check.
//! No custom cryptography is used and received files are never executed.

pub mod discovery;
pub mod link;
pub mod naming;
pub mod server;
pub mod state;
pub mod transfer;
pub mod transport;

pub use link::is_on_link;
pub use naming::{
    canonical_enabled, constant_time_eq, digest_matches, fingerprint, is_safe_name, is_valid_id,
    new_pairing_code, normalize_cap, pairing_code_valid, parse_kv, percent_decode,
    percent_encode, CAPABILITIES,
};
pub use state::{DeviceRecord, Identity, Paths, PendingPair};

/// Exit code that says the command was cancelled (matches the shell's pause
/// and cancel handling for streamed transfers).
pub const EXIT_CANCELLED: i32 = 130;
