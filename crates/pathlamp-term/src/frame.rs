//! Drawing frames: the one way a client puts cells on the screen.
//!
//! A client computes what the screen should show (pathlamp-tui does it
//! with a ratatui buffer) and hands the changed cells to a [`Frame`]:
//! [`Frame::put`] writes a run of text in one style at a cell,
//! [`Frame::clear`] erases the screen. [`draw`] brackets the whole frame:
//!
//! * with synchronised output (DECSET/DECRST mode 2026) when
//!   `caps.synchronized_output` is set, so the terminal shows the frame
//!   at once rather than half-drawn (research, section 9: brackets are
//!   frame boundaries); without it the frame is a plain redraw;
//! * ending with attributes reset and the output flushed.
//!
//! Every style is degraded to `Caps` here, whatever the caller did
//! already ([`degrade`] is idempotent), and set with one SGR sequence
//! from the parameters [`crate::sgr`] builds for `pathlamp render`: a
//! named colour is `30`–`37` or `90`–`97` at every depth, and only an
//! indexed one is `38;5;N`. Every control character in
//! the text is replaced by U+FFFD before it is written: the text is
//! meant to arrive sanitised, and this is the last line of defence, so
//! a viewed file can never send an escape sequence to the terminal.
//!
//! [`Frame::put_link`] is [`Frame::put`] with the text a hyperlink
//! (OSC 8, [`crate::hyperlink`]). A frame holds no open hyperlink
//! between two calls: the opener, the text and the closer are written
//! together or not at all, so no cursor move, no clearing and no end of
//! a frame can come while one is open.
//!
//! [`draw_terminal`] draws on standard output while holding the
//! terminal lock of [`crate::lifecycle`], so a frame never interleaves
//! with suspending, resuming or restoring, and draws nothing while the
//! terminal is not entered (suspended, or given back). Before the first
//! frame it draws, it sends the query batch [`crate::query::arm`]
//! armed, and before the first one after a resize the question for the
//! cell size, under the same lock.

use std::io::{self, Write};
use std::time::Instant;

use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Attribute, Print, SetAttribute};
use crossterm::terminal::{BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate};
use pathlamp_theme::Style;

use crate::output::Patient;
use crate::pictures::{Engine, Painted, Placement};
use crate::{Caps, degrade, hyperlink, lifecycle, output, query, sgr};

/// A frame being drawn; see the module documentation.
pub struct Frame<'w> {
    out: &'w mut dyn Write,
    caps: &'w Caps,
    painted: Painted,
    /// The buffer of the next run.
    scratch: Vec<u8>,
}

impl Frame<'_> {
    /// Erases the whole screen.
    pub fn clear(&mut self) -> io::Result<()> {
        self.painted.cleared = true;
        self.painted.run.clear();
        queue!(
            &mut self.out,
            SetAttribute(Attribute::Reset),
            Clear(ClearType::All)
        )
    }

    /// Writes `text` in `style`, degraded to the frame's `Caps`, starting
    /// at column `x` of row `y` (both zero-based). Control characters in
    /// `text` are written as U+FFFD. When the terminal lacks
    /// strikethrough, the text is wrapped in `~...~` instead.
    pub fn put(&mut self, x: u16, y: u16, text: &str, style: &Style) -> io::Result<()> {
        self.put_run(x, y, text, style, None)
    }

    /// As [`Frame::put`], with the text a hyperlink to `uri` when the
    /// terminal has hyperlinks and `uri` may be one
    /// ([`crate::hyperlink`]); exactly [`Frame::put`] otherwise. The
    /// hyperlink is closed after the text: it never reaches past this
    /// run.
    pub fn put_link(
        &mut self,
        x: u16,
        y: u16,
        text: &str,
        style: &Style,
        uri: &str,
    ) -> io::Result<()> {
        self.put_run(x, y, text, style, Some(uri))
    }

    /// The pictures this frame shows, all of them: one that the frame
    /// before showed and this list lacks is taken away, and a frame that
    /// does not call this shows none. Writes nothing when the frame's
    /// `Caps` have no pictures or no cell size. See [`crate::pictures`].
    pub fn pictures(&mut self, shown: &[Placement]) -> io::Result<()> {
        self.painted.shown = shown.to_vec();
        Ok(())
    }

    /// The one writer of text. A hyperlink's opener, the text and its
    /// closer are one string in one write, after the cursor has moved
    /// and the style is set: nothing a frame writes can come between
    /// them, and nothing is open when this returns.
    fn put_run(
        &mut self,
        x: u16,
        y: u16,
        text: &str,
        style: &Style,
        uri: Option<&str>,
    ) -> io::Result<()> {
        let degraded = degrade(style, self.caps);
        let text = sgr::printable_run(text, degraded.decoration);
        let mut run = std::mem::take(&mut self.scratch);
        run.clear();
        queue!(run, MoveTo(x, y), SetAttribute(Attribute::Reset))?;
        set_style(&mut run, &degraded.style)?;
        queue!(run, Print(hyperlink::enclose(&text, uri, self.caps)))?;
        self.out.write_all(&run)?;
        // Kept, to be written again after a new picture, unless it shows
        // nothing.
        if !text.is_empty() {
            std::mem::swap(&mut self.painted.run, &mut run);
        }
        self.scratch = run;
        Ok(())
    }
}

/// Draws one frame on `out`: `paint` puts its cells, and the frame is
/// bracketed with synchronised output when `caps` allows, then ends
/// with attributes reset and `out` flushed.
pub fn draw<W: Write>(
    out: &mut W,
    caps: &Caps,
    paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>,
) -> io::Result<()> {
    draw_then(out, caps, paint, |_| Vec::new())
}

/// The one way a frame is drawn; `finish` gives what is still to be
/// written before a frame that could be painted is closed.
fn draw_then<W: Write>(
    out: &mut W,
    caps: &Caps,
    paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>,
    finish: impl FnOnce(Painted) -> Vec<u8>,
) -> io::Result<()> {
    if caps.synchronized_output {
        queue!(out, BeginSynchronizedUpdate)?;
    }
    let mut frame = Frame {
        out,
        caps,
        painted: Painted::default(),
        scratch: Vec::new(),
    };
    let painted = paint(&mut frame).map(|()| frame.painted);
    let painted = painted.and_then(|painted| out.write_all(&finish(painted)));
    // The frame is closed even when painting failed part way, so the
    // terminal never stays in a synchronised update.
    queue!(out, SetAttribute(Attribute::Reset))?;
    if caps.synchronized_output {
        queue!(out, EndSynchronizedUpdate)?;
    }
    out.flush()?;
    painted
}

/// Draws one frame, as [`draw`], for a terminal whose pictures are
/// `pictures`: what the frame's list ([`Frame::pictures`]) changes is
/// written before the frame is closed. [`draw`] itself knows of no
/// terminal, and shows no pictures.
pub fn draw_with_pictures<W: Write>(
    out: &mut W,
    caps: &Caps,
    pictures: &mut Engine,
    now: Instant,
    paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>,
) -> io::Result<()> {
    let cell = caps.picture_cell();
    let drawn = pictures.recover(out).and_then(|()| {
        draw_then(out, caps, paint, |painted| {
            pictures.frame(painted, cell, now)
        })
    });
    pictures.wrote(drawn.is_ok());
    drawn
}

/// Draws one frame on standard output, as [`draw_with_pictures`], holding
/// the terminal lock, after sending an armed query batch: a terminal may
/// print the letters of a query it does not know, and the first frame,
/// which begins by erasing the screen, wipes them. Returns `false`,
/// without calling `paint`, when the terminal is not entered: there is
/// no screen to draw on, and the client redraws everything on resume.
pub fn draw_terminal(
    caps: &Caps,
    paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>,
) -> io::Result<bool> {
    let mut state = lifecycle::lock();
    if !state.entered {
        return Ok(false);
    }
    let mut out = UntilTheEnd(output::stdout());
    draw_asking(
        &mut out,
        caps,
        &mut state.pictures,
        query::send_armed,
        paint,
    )?;
    Ok(true)
}

/// Draws a frame after what `ask` writes.
pub(crate) fn draw_asking<W: Write>(
    out: &mut W,
    caps: &Caps,
    pictures: &mut Engine,
    ask: impl FnOnce(&mut W) -> io::Result<()>,
    paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>,
) -> io::Result<()> {
    // First, or the question would be taken for a part of it.
    let asked = pictures.recover(out).and_then(|()| ask(out));
    if asked.is_err() {
        pictures.wrote(false);
        return asked;
    }
    draw_with_pictures(out, caps, pictures, Instant::now(), paint)
}

/// Writes to the terminal until the process is ending, by a signal or a
/// panic. A frame, or a turn of sending pictures, can be cut off then: the
/// terminal was forced back past the lock it holds, and the rest of it
/// would come on the shell's screen. That can also happen while this waits
/// for the terminal to have room, for which what gives it back waits too.
pub(crate) struct UntilTheEnd<W>(pub(crate) Patient<W>);

impl<W: Write> Write for UntilTheEnd<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if lifecycle::no_longer_ours() {
            return Ok(bytes.len());
        }
        self.0.make_room(bytes)?;
        if lifecycle::no_longer_ours() {
            return Ok(bytes.len());
        }
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        if lifecycle::no_longer_ours() {
            return Ok(());
        }
        self.0.flush()
    }
}

/// One SGR sequence for `style`, built by [`sgr`]'s parameter builder,
/// so the screen and `pathlamp render` set a style with the same bytes;
/// nothing for the plain style.
fn set_style(mut out: &mut dyn Write, style: &Style) -> io::Result<()> {
    let parameters = sgr::parameters(style);
    if parameters.is_empty() {
        return Ok(());
    }
    queue!(&mut out, Print(format!("\x1b[{}m", parameters.join(";"))))
}
