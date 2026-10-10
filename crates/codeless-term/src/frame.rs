//! Drawing frames: the one way a client puts cells on the screen.
//!
//! A client computes what the screen should show (codeless-tui does it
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
//! already ([`degrade`] is idempotent), and every control character in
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
//! terminal is not entered (suspended, or given back). After the first
//! frame it draws, it sends the query batch [`crate::query::arm`]
//! armed, under the same lock.

use std::io::{self, Write};

use codeless_theme::{Color, Style, Underline};
use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Attribute, Color as TermColor, Print, SetAttribute, SetForegroundColor};
use crossterm::terminal::{BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate};

use crate::{Caps, Decoration, degrade, hyperlink, lifecycle, query};

/// A frame being drawn; see the module documentation.
pub struct Frame<'w> {
    out: &'w mut dyn Write,
    caps: &'w Caps,
}

impl Frame<'_> {
    /// Erases the whole screen.
    pub fn clear(&mut self) -> io::Result<()> {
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
        queue!(&mut self.out, MoveTo(x, y), SetAttribute(Attribute::Reset))?;
        set_style(&mut *self.out, &degraded.style)?;
        let text: String = text
            .chars()
            .map(|c| if c.is_control() { '\u{fffd}' } else { c })
            .collect();
        let text = match degraded.decoration {
            Decoration::None => text,
            Decoration::Tilde => format!("~{text}~"),
        };
        queue!(
            &mut self.out,
            Print(hyperlink::enclose(&text, uri, self.caps))
        )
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
    if caps.synchronized_output {
        queue!(out, BeginSynchronizedUpdate)?;
    }
    let painted = paint(&mut Frame { out, caps });
    // The frame is closed even when painting failed part way, so the
    // terminal never stays in a synchronised update.
    queue!(out, SetAttribute(Attribute::Reset))?;
    if caps.synchronized_output {
        queue!(out, EndSynchronizedUpdate)?;
    }
    out.flush()?;
    painted
}

/// Draws one frame on standard output, as [`draw`], holding the
/// terminal lock, then sends an armed query batch. Returns `false`,
/// without calling `paint`, when the terminal is not entered: there is
/// no screen to draw on, and the client redraws everything on resume.
pub fn draw_terminal(
    caps: &Caps,
    paint: impl FnOnce(&mut Frame<'_>) -> io::Result<()>,
) -> io::Result<bool> {
    let state = lifecycle::lock();
    if !state.entered {
        return Ok(false);
    }
    let mut out = io::stdout().lock();
    draw(&mut out, caps, paint)?;
    query::send_armed(&mut out)?;
    Ok(true)
}

fn set_style(mut out: &mut dyn Write, style: &Style) -> io::Result<()> {
    if let Some(color) = style.fg {
        queue!(&mut out, SetForegroundColor(term_color(color)))?;
    }
    if style.bold {
        queue!(&mut out, SetAttribute(Attribute::Bold))?;
    }
    if style.italic {
        queue!(&mut out, SetAttribute(Attribute::Italic))?;
    }
    match style.underline {
        Underline::None => {}
        Underline::Single => queue!(&mut out, SetAttribute(Attribute::Underlined))?,
        Underline::Curly => queue!(&mut out, SetAttribute(Attribute::Undercurled))?,
    }
    if style.strikethrough {
        queue!(&mut out, SetAttribute(Attribute::CrossedOut))?;
    }
    if style.reverse {
        queue!(&mut out, SetAttribute(Attribute::Reverse))?;
    }
    Ok(())
}

/// The theme's colour names are the ANSI ones; crossterm calls the
/// normal ones `Dark*` (and white `Grey`) and the bright ones plain.
fn term_color(color: Color) -> TermColor {
    match color {
        Color::Black => TermColor::Black,
        Color::Red => TermColor::DarkRed,
        Color::Green => TermColor::DarkGreen,
        Color::Yellow => TermColor::DarkYellow,
        Color::Blue => TermColor::DarkBlue,
        Color::Magenta => TermColor::DarkMagenta,
        Color::Cyan => TermColor::DarkCyan,
        Color::White => TermColor::Grey,
        Color::BrightBlack => TermColor::DarkGrey,
        Color::BrightRed => TermColor::Red,
        Color::BrightGreen => TermColor::Green,
        Color::BrightYellow => TermColor::Yellow,
        Color::BrightBlue => TermColor::Blue,
        Color::BrightMagenta => TermColor::Magenta,
        Color::BrightCyan => TermColor::Cyan,
        Color::BrightWhite => TermColor::White,
        Color::Indexed(n) => TermColor::AnsiValue(n),
        Color::Rgb(r, g, b) => TermColor::Rgb { r, g, b },
    }
}
