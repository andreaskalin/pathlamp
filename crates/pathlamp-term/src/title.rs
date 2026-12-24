//! The window title (OSC 2) and xterm's title stack.
//!
//! A session that writes a title says so before the terminal is
//! entered ([`allow`], as [`crate::mouse::allow`] does for the mouse).
//! Entering and resuming then push the reader's own title on xterm's
//! title stack (`CSI 22 ; 2 t`) and write the last title set again;
//! the one restore routine of [`crate::lifecycle`], which every exit
//! and every suspend goes through, pops the stack (`CSI 23 ; 2 t`). A
//! Windows console has no title stack, so there the title is read when
//! the terminal is taken over, and set again
//! ([`pathlamp_platform::tty::console_title`]). Any other terminal
//! without a title stack keeps pathlamp's last title.
//!
//! [`set`] writes a title only when it differs from the last one set.
//! The text is sanitised as one row, so that a file name in it can
//! neither end the sequence nor start another, and cut to [`BOUND`]
//! bytes.

use std::io;

use pathlamp_text::sanitise_line;

use crate::{lifecycle, mouse};

/// Pushes the window title on xterm's title stack.
pub(crate) const PUSH: &str = "\x1b[22;2t";

/// Pops the window title off xterm's title stack.
pub(crate) const POP: &str = "\x1b[23;2t";

/// The most bytes of text a title sequence holds.
pub const BOUND: usize = 256;

/// The OSC 2 sequence that sets the window title to `text`: sanitised
/// (no control character, nothing that could end the sequence), cut to
/// [`BOUND`] bytes on a character boundary, and ended by ST.
pub fn sequence(text: &str) -> String {
    let mut text = sanitise_line(text);
    let mut end = text.len().min(BOUND);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    format!("\x1b]2;{text}\x1b\\")
}

/// Decides, before the terminal is entered, whether this session writes
/// a window title and touches the title stack. Neither happens until
/// this is called with `true`.
pub fn allow(allowed: bool) {
    lifecycle::lock().title_allowed = allowed;
}

/// Sets the window title when it changes: nothing is written when it
/// is the same as the last one set, when the session writes no title
/// ([`allow`]), or while no terminal is entered; in the last case it is
/// written when the terminal is taken over again.
pub fn set(text: &str) -> io::Result<()> {
    let mut state = lifecycle::lock();
    if !state.title_allowed {
        return Ok(());
    }
    let sequence = sequence(text);
    if state.title.as_deref() == Some(sequence.as_str()) {
        return Ok(());
    }
    if state.entered {
        mouse::write(Some(&sequence))?;
    }
    state.title = Some(sequence);
    Ok(())
}
