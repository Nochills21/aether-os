//! Management trust boundary: verify a signed policy envelope with a pinned
//! Ed25519 public key before the console records it as verified.
//!
//! This module verifies cryptography; it does not fetch envelopes, sign them or
//! contact a server. The signer and transport remain outside this build, so an
//! envelope still has to arrive by some other means (today: the console state on
//! the management host). What is proven here is that a policy marked verified
//! really was signed by the pinned key and has not been altered since.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ed25519_dalek::{Signature, VerifyingKey};
use serde::Serialize;

use crate::organization::{Mode, Policy};

/// Label recorded on a policy after this module verified it. It is deliberately
/// specific so an audit reader can tell local verification from a recorded
/// statement made elsewhere.
pub const VERIFIED_BY: &str = "Aether management client (Ed25519)";

/// Where the organization's public key is pinned. It sits beside the console
/// state so a host that runs one organization does not need a second setting.
pub fn key_path() -> PathBuf {
    let console = crate::organization::config_path();
    console
        .parent()
        .map(|parent| parent.join("management.pub"))
        .unwrap_or_else(|| PathBuf::from("management.pub"))
}

/// The exact bytes a signer must sign. Field order is fixed by the struct, maps
/// and target lists are ordered, and no signature or verification label is
/// included, so re-signing after a real policy change is the only way to make a
/// new envelope verify.
#[derive(Serialize)]
struct PolicyPayload<'a> {
    format: &'static str,
    id: &'a str,
    name: &'a str,
    mode: Mode,
    revision: u32,
    rules: &'a BTreeMap<String, String>,
    targets: Vec<u32>,
    expires_at: u64,
    revoked: bool,
    key_id: &'a str,
}

pub fn canonical_policy_payload(policy: &Policy) -> Vec<u8> {
    let mut targets = policy.targets.clone();
    targets.sort_unstable();
    serde_json::to_vec(&PolicyPayload {
        format: "aether-policy-v1",
        id: &policy.id,
        name: &policy.name,
        mode: policy.mode,
        revision: policy.revision,
        rules: &policy.rules,
        targets,
        expires_at: policy.expires_at,
        revoked: policy.revoked,
        key_id: &policy.key_id,
    })
    .unwrap_or_default()
}

/// A short, human-readable identifier for a pinned key, for audit entries.
/// This is a label, not a fingerprint relied on for trust decisions.
pub fn key_fingerprint(text: &str) -> String {
    let bytes = hex::decode(text.trim()).unwrap_or_default();
    hex::encode(&bytes[..bytes.len().min(8)])
}

pub fn decode_public_key(text: &str) -> Result<VerifyingKey, String> {
    let bytes = hex::decode(text.trim()).map_err(|_| "The pinned key is not hexadecimal.".to_string())?;
    let key: [u8; 32] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| "An Ed25519 public key is 32 bytes (64 hex characters).".to_string())?;
    VerifyingKey::from_bytes(&key).map_err(|_| "The pinned key is not a valid Ed25519 public key.".to_string())
}

/// Verify `policy.signature` over the canonical envelope with `key_text`.
/// A missing signature, malformed key or signature, or any change to the
/// envelope is a refusal with a reason; nothing is mutated here.
pub fn verify_policy(policy: &Policy, key_text: &str) -> Result<(), String> {
    let signature_hex = policy.signature.as_deref().ok_or("Policy is unsigned; there is nothing to verify.")?;
    let signature_bytes = hex::decode(signature_hex.trim())
        .map_err(|_| "The policy signature is not hexadecimal.".to_string())?;
    let signature: [u8; 64] = signature_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "An Ed25519 signature is 64 bytes (128 hex characters).".to_string())?;
    let key = decode_public_key(key_text)?;
    key.verify_strict(&canonical_policy_payload(policy), &Signature::from_bytes(&signature))
        .map_err(|_| "The policy signature does not match the pinned key and this envelope; nothing was applied.".to_string())
}
