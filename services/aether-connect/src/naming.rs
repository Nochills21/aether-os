//! Names, capability names, pairing codes and digests.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

/// Capabilities in the order the shell and the protocol use.
pub const CAPABILITIES: [&str; 8] = [
    "clipboard",
    "notifications",
    "battery",
    "files",
    "links",
    "media",
    "controls",
    "messages",
];

pub fn normalize_cap(name: &str) -> Option<&'static str> {
    let lower = name.trim().to_ascii_lowercase();
    CAPABILITIES.iter().copied().find(|cap| *cap == lower)
}

pub fn canonical_enabled(enabled: &[String]) -> Vec<String> {
    CAPABILITIES
        .iter()
        .filter(|cap| enabled.iter().any(|item| item == **cap))
        .map(|cap| cap.to_string())
        .collect()
}

/// After pairing only file transfer and battery status are on.
pub fn default_enabled() -> Vec<String> {
    vec!["battery".to_string(), "files".to_string()]
}

/// Device ids become file names in the key store, so they are restricted.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && id != "."
        && id != ".."
        && !id.contains("..")
}

/// A transfer file name must be one plain basename. No separators, no parent
/// directory segments, no control characters and no hidden part files.
pub fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && !name.contains("..")
        && name.trim() == name
}

pub fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            let high = hex_digit(bytes[index + 1])?;
            let low = hex_digit(bytes[index + 2])?;
            out.push(high * 16 + low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn parse_kv(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for token in text.split_whitespace() {
        if let Some((key, value)) = token.split_once('=') {
            map.insert(key.to_string(), value.to_string());
        }
    }
    map
}

/// Both ends derive the same six digits from the finished Noise handshake
/// hash and both static keys, so no code travels in the clear.
pub fn pairing_code(handshake_hash: &[u8], initiator_pub: &[u8], responder_pub: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"aether-connect pairing code v1");
    hasher.update(handshake_hash);
    hasher.update(initiator_pub);
    hasher.update(responder_pub);
    let digest = hasher.finalize();
    let value = u64::from_be_bytes(digest[..8].try_into().expect("digest is long enough")) % 1_000_000;
    format!("{value:06}")
}

pub fn pairing_code_valid(code: &str) -> bool {
    code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn fingerprint(public_key: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"aether-connect fingerprint v1");
    hasher.update(public_key);
    let digest = hasher.finalize();
    digest[..8]
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

pub fn sha256_bytes(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Compare two SHA-256 hex digests. Both must be 64 hex characters.
pub fn digest_matches(left: &str, right: &str) -> bool {
    let left = left.trim().to_ascii_lowercase();
    let right = right.trim().to_ascii_lowercase();
    if left.len() != 64 || right.len() != 64 {
        return false;
    }
    constant_time_eq(&left, &right)
}

pub fn constant_time_eq(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.bytes().zip(right.bytes()) {
        diff |= a ^ b;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_code_is_six_digits_and_depends_on_the_handshake() {
        let hash = [7u8; 32];
        let initiator = [1u8; 32];
        let responder = [2u8; 32];
        let first = pairing_code(&hash, &initiator, &responder);
        let second = pairing_code(&hash, &initiator, &responder);
        assert_eq!(first, second);
        assert!(pairing_code_valid(&first), "code was {first}");
        assert_ne!(first, pairing_code(&[8u8; 32], &initiator, &responder));
        assert_ne!(first, pairing_code(&hash, &responder, &initiator));
    }

    #[test]
    fn pairing_code_validation_rejects_bad_codes() {
        assert!(pairing_code_valid("000000"));
        assert!(pairing_code_valid("482913"));
        for bad in ["", "12345", "1234567", "12a456", " 12345"] {
            assert!(!pairing_code_valid(bad), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn path_traversal_names_are_rejected() {
        for good in ["review.pdf", "family-photo.jpg", "trip notes.txt", "archive.tar.gz"] {
            assert!(is_safe_name(good), "{good} should be allowed");
        }
        for bad in [
            "",
            ".",
            "..",
            "../secret",
            "dir/file",
            "dir\\file",
            "/etc/passwd",
            "..\\windows",
            "a..b",
            ".hidden",
            "bad\0name",
            "trailing ",
        ] {
            assert!(!is_safe_name(bad), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn device_ids_cannot_escape_the_key_store() {
        for good in ["phone", "studio-1", "aether_abc123", "ipad.local"] {
            assert!(is_valid_id(good), "{good} should be allowed");
        }
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", ".hidden", "has space", "a..b"] {
            assert!(!is_valid_id(bad), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn percent_encoding_round_trips_names() {
        let name = "Pixel 8 (Zaid) 100%";
        let encoded = percent_encode(name);
        assert_eq!(encoded, "Pixel%208%20%28Zaid%29%20100%25");
        assert_eq!(percent_decode(&encoded).as_deref(), Some(name));
        assert_eq!(percent_decode("bad%2"), None);
        assert_eq!(percent_decode("bad%zz"), None);
    }

    #[test]
    fn digest_comparison_detects_mismatch_and_bad_shapes() {
        let digest = sha256_bytes(b"hello");
        assert!(digest_matches(&digest, &digest));
        assert!(digest_matches(&digest.to_ascii_uppercase(), &digest));
        assert!(!digest_matches(&digest, &sha256_bytes(b"hello!")));
        assert!(!digest_matches("", &digest));
        assert!(!digest_matches("abcd", "abcd"));
    }

    #[test]
    fn capabilities_have_a_fixed_order_and_defaults() {
        assert_eq!(normalize_cap("Files"), Some("files"));
        assert_eq!(normalize_cap("controls"), Some("controls"));
        assert_eq!(normalize_cap("wallet"), None);
        assert_eq!(default_enabled(), vec!["battery".to_string(), "files".to_string()]);
        let enabled = vec!["files".to_string(), "clipboard".to_string()];
        assert_eq!(canonical_enabled(&enabled), vec!["clipboard".to_string(), "files".to_string()]);
    }

    #[test]
    fn fingerprint_is_derived_from_the_public_key() {
        let key = [9u8; 32];
        let fp = fingerprint(&key);
        assert_eq!(fp.len(), 23);
        assert!(fp.split(':').all(|part| part.len() == 2));
        assert_ne!(fp, fingerprint(&[10u8; 32]));
    }
}
