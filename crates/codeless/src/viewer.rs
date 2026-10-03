//! The viewer: `codeless FILE` on a terminal.
//!
//! 1. The capabilities come from the overrides and the environment
//!    (`term.caps`); the glyph set follows their Unicode level.
//! 2. The session has core's, the terminal's and the view's commands.
//!    The document is opened into the view before the terminal is
//!    touched, so a file that cannot be read is reported on a terminal
//!    left as it was, like `codeless render` reports it.
//! 3. The terminal is entered, the input thread started (a resize
//!    since the size was read is then caught up with) and every
//!    resume from a suspend made a full redraw; then the event loop
//!    runs until the session is closed (`q`, or `session.close`).
//! 4. The terminal is left. A panic, `SIGTERM` or `SIGHUP` restores it
//!    through the same routine (`codeless_term::lifecycle`).

use std::io;

use codeless_core::wire::encode;
use codeless_layout::Glyphs;
use codeless_platform::tty::Size as TtySize;
use codeless_term::suspend;
use codeless_term::{Unicode, lifecycle};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing, input};

use crate::term_commands;

/// Views the file at `path`; returns the exit status: 0 when the viewer
/// was quit, 1 when the file could not be opened (the error object goes
/// to stderr as JSON).
pub fn run(path: &str) -> io::Result<i32> {
    let caps = term_commands::caps().caps;
    let glyphs = match caps.unicode {
        Unicode::Ascii => Glyphs::Ascii,
        Unicode::Utf8 => Glyphs::Unicode,
    };
    let size = codeless_platform::tty::size()?;
    let mut event_loop = EventLoop::new(
        term_commands::session(),
        Client::terminal(caps),
        Size {
            width: size.cols,
            height: size.rows,
        },
    );
    if let Err(error) = event_loop.open(path, glyphs) {
        crate::write_text(&mut io::stderr(), &(encode(&error) + "\n"))?;
        return Ok(1);
    }
    lifecycle::enter()?;
    let shown = show(event_loop, size);
    suspend::set_redraw(None);
    let left = lifecycle::leave();
    shown.and(left).map(|()| 0)
}

/// Runs `event_loop`, laid out for the terminal size `read` at start,
/// on the entered terminal until the session closes. A resize before
/// the input thread listened is caught by reading the size again once
/// it does.
fn show(event_loop: EventLoop, read: TtySize) -> io::Result<()> {
    input::spawn(event_loop.sender())?;
    let now = codeless_platform::tty::size()?;
    if now != read {
        let _ = event_loop.sender().send(Event::Resize(Size {
            width: now.cols,
            height: now.rows,
        }));
    }
    event_loop.redraw_on_resume();
    event_loop.run().map(drop)
}
