//! The duration a declaration's `timeout` gives: an integer and a unit,
//! with no space between them.

use std::time::Duration;

/// Why a `timeout` is not a duration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurationError(pub String);

impl std::fmt::Display for DurationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DurationError {}

/// The duration `text` writes: digits, then `ms`, `s` or `m`.
pub fn parse_duration(text: &str) -> Result<Duration, DurationError> {
    let _ = text;
    todo!()
}
