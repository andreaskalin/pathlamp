//! Copying through the terminal with OSC 52.

use std::fmt;

/// The most base64 bytes one sequence may carry, the xterm convention.
pub const MAX_PAYLOAD: usize = 100_000;

/// The most text one sequence may carry.
pub const MAX_TEXT: usize = 74_994;

/// Why [`copy`] sent nothing.
#[derive(Debug, PartialEq, Eq)]
pub enum ClipError {
    /// The text is above [`MAX_TEXT`] and truncating was not asked for.
    TooLarge { len: usize, max: usize },
}

impl fmt::Display for ClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ClipError {}

/// What a successful [`copy`] sent.
#[derive(Debug, PartialEq, Eq)]
pub struct Copied {
    pub bytes: usize,
    pub truncated: bool,
}

/// Standard base64 (RFC 4648 section 4), with padding.
pub fn encode(_bytes: &[u8]) -> String {
    todo!()
}

/// The OSC 52 sequence that sets the clipboard to `text`.
pub fn sequence(_text: &str) -> String {
    todo!()
}

/// The part of `text` one sequence can carry.
pub fn fit(_text: &str, _truncate: bool) -> Result<&str, ClipError> {
    todo!()
}

/// Sends `text` to the terminal.
pub fn copy(_text: &str, _truncate: bool) -> Result<Copied, ClipError> {
    todo!()
}

/// The last sequence no terminal received, because none was entered.
pub fn unsent() -> Option<String> {
    todo!()
}
