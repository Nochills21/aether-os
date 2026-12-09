//! Serializable instant helpers for the skills module.
//!
//! SkillsLibrary, Workflow and ExecutionRecord round-trip through JSON, so the
//! shell needs a serializable/reversible instant instead of std::time::Instant.
//! This module owns that serialization impl so the rest of skills.rs can reuse it
//! without conflicting trait implementations.

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize, Serializer};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instant(pub DateTime<Utc>);

impl Serialize for Instant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // RFC 3339 with an explicit `Z` offset, so the value is also what
        // `parse_from_rfc3339` expects on the way back in.
        serializer.serialize_str(&self.0.to_rfc3339_opts(SecondsFormat::Nanos, true))
    }
}

impl<'de> Deserialize<'de> for Instant {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        let parsed = DateTime::parse_from_rfc3339(&s)
            .map_err(serde::de::Error::custom)?
            .with_timezone(&Utc);
        Ok(Instant(parsed))
    }
}

impl Instant {
    pub fn now() -> Self {
        Instant(Utc::now())
    }

    /// Build an instant from a Unix timestamp, which keeps scheduler tests
    /// deterministic without touching the wall clock.
    pub fn from_unix_seconds(seconds: i64) -> Self {
        Instant(DateTime::from_timestamp(seconds, 0).expect("timestamp in range"))
    }

    pub fn duration_since_epoch(&self) -> chrono::Duration {
        self.0 - chrono::DateTime::<Utc>::from_timestamp(0, 0).expect("epoch instant unavailable")
    }
}

impl From<chrono::DateTime<Utc>> for Instant {
    fn from(dt: chrono::DateTime<Utc>) -> Self {
        Instant(dt)
    }
}

impl From<Instant> for chrono::DateTime<Utc> {
    fn from(instant: Instant) -> Self {
        instant.0
    }
}
