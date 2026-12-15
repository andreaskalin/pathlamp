//! The window title (OSC 2) and xterm's title stack.
//!
//! STUB (session-title, red step): the signatures only. The story
//! `plan/ext/milestone-3-send-to-terminal/session-title.md` and the
//! tests `tests/title.rs` and `tests/title_stack.rs` say what they do.

use std::io;

/// The OSC 2 sequence that sets the window title to `text`: sanitised
/// (no control character, nothing that could end the sequence) and
/// bounded.
pub fn sequence(_text: &str) -> String {
    String::new()
}

/// Decides, before the terminal is entered, whether this session writes
/// a window title and touches the title stack.
pub fn allow(_allowed: bool) {}

/// Sets the window title on the entered terminal when it changes.
pub fn set(_text: &str) -> io::Result<()> {
    Ok(())
}
