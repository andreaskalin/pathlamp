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

/// The duration `text` writes: digits, then `ms`, `s` or `m`, and more
/// than zero.
pub fn parse_duration(text: &str) -> Result<Duration, DurationError> {
    let refused = || {
        DurationError(format!(
            "`{text}` is not a duration: an integer above zero and a unit, `ms`, `s` or `m`, \
             with no space, such as \"200ms\", \"5s\" or \"1m\""
        ))
    };
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let (number, unit) = text.split_at(digits);
    let number: u64 = number.parse().map_err(|_| refused())?;
    let duration = match unit {
        "ms" => Some(Duration::from_millis(number)),
        "s" => Some(Duration::from_secs(number)),
        "m" => number.checked_mul(60).map(Duration::from_secs),
        _ => None,
    };
    duration.filter(|d| !d.is_zero()).ok_or_else(refused)
}
