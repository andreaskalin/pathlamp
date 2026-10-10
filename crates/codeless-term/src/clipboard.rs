//! Copying through the terminal: OSC 52, `ESC ] 52 ; c ; <base64> ESC \`.
//!
//! The selection parameter is always the explicit `c`: mosh drops an
//! empty one, so it is never left out. The payload is standard base64
//! with padding, so whatever the text holds, control characters
//! included, the bytes between the introducer and the terminator are
//! base64 characters and nothing else. Text is a `&str`, valid UTF-8
//! already; raw bytes have no way in.
//!
//! One sequence carries at most [`MAX_PAYLOAD`] bytes of base64, the
//! xterm convention. [`copy`] refuses larger text, or cuts it at a
//! character boundary when asked to.
//!
//! This module only emits OSC 52. Whether OSC 52 or another mechanism is
//! used for a copy is not decided here.
//!
//! With a terminal entered the sequence is written to standard output,
//! under the terminal lock so that it never lands inside a frame. With
//! none (a headless session, `codeless run`) there is nowhere to send
//! it: it is kept as [`unsent`], what a terminal would have received.

use std::fmt;
use std::io::{self, Write};
use std::sync::Mutex;

use crate::lifecycle;

/// The most base64 bytes one sequence may carry, the xterm convention.
pub const MAX_PAYLOAD: usize = 100_000;

/// Bytes kept free below [`MAX_PAYLOAD`] for the framing of the
/// sequence.
const SLACK: usize = 8;

/// The most text one sequence may carry: the largest whole number of
/// three-byte groups whose base64 fits in [`MAX_PAYLOAD`] less the
/// slack, 74 994 bytes (99 992 bytes of base64).
pub const MAX_TEXT: usize = (MAX_PAYLOAD - SLACK) / 4 * 3;

const INTRODUCER: &str = "\x1b]52;c;";
const TERMINATOR: &str = "\x1b\\";
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Why [`copy`] sent nothing.
#[derive(Debug)]
pub enum ClipError {
    /// The text is above [`MAX_TEXT`] and truncating was not asked for.
    TooLarge { len: usize, max: usize },
    /// No terminal is entered: there is nowhere to send the sequence.
    NotEntered,
    /// Writing to the terminal failed.
    Io(io::Error),
}

impl fmt::Display for ClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClipError::TooLarge { len, max } => write!(
                f,
                "the text is {len} bytes and one copy takes at most {max}; \
                 pass truncate=true to copy the first {max}"
            ),
            ClipError::NotEntered => f.write_str("stub"),
            ClipError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ClipError {}

impl PartialEq for ClipError {
    fn eq(&self, other: &ClipError) -> bool {
        match (self, other) {
            (
                ClipError::TooLarge { len, max },
                ClipError::TooLarge {
                    len: other_len,
                    max: other_max,
                },
            ) => len == other_len && max == other_max,
            _ => false,
        }
    }
}

/// What a successful [`copy`] sent.
#[derive(Debug, PartialEq, Eq)]
pub struct Copied {
    /// Bytes of text sent.
    pub bytes: usize,
    /// Whether the text was cut to fit.
    pub truncated: bool,
}

/// Standard base64 (RFC 4648 section 4), with padding.
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The OSC 52 sequence that sets the clipboard to `text`.
pub fn sequence(text: &str) -> String {
    format!("{INTRODUCER}{}{TERMINATOR}", encode(text.as_bytes()))
}

/// The part of `text` one sequence can carry: all of it when it fits;
/// otherwise, with `truncate`, the longest prefix of at most
/// [`MAX_TEXT`] bytes that ends on a character boundary, and without it
/// an error.
pub fn fit(text: &str, truncate: bool) -> Result<&str, ClipError> {
    if text.len() <= MAX_TEXT {
        return Ok(text);
    }
    if !truncate {
        return Err(ClipError::TooLarge {
            len: text.len(),
            max: MAX_TEXT,
        });
    }
    let mut end = MAX_TEXT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    Ok(&text[..end])
}

static UNSENT: Mutex<Option<String>> = Mutex::new(None);

/// Sends `text` to the terminal, cut to fit when `truncate` is set;
/// nothing is sent when it is refused. See the module documentation for
/// where the sequence goes when no terminal is entered.
pub fn copy(text: &str, truncate: bool) -> Result<Copied, ClipError> {
    let sent = fit(text, truncate)?;
    let sequence = sequence(sent);
    let state = lifecycle::lock();
    if state.entered {
        let mut stdout = io::stdout().lock();
        stdout
            .write_all(sequence.as_bytes())
            .and_then(|()| stdout.flush())
            .map_err(ClipError::Io)?;
    } else {
        *UNSENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(sequence);
    }
    drop(state);
    Ok(Copied {
        bytes: sent.len(),
        truncated: sent.len() < text.len(),
    })
}

/// The last sequence no terminal received, because none was entered.
pub fn unsent() -> Option<String> {
    UNSENT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
