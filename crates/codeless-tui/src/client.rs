//! Clients: where the view's frames go.
//!
//! A [`Client`] is given each new frame as a ratatui [`Buffer`] and
//! turns it into `codeless_term::frame` calls: on a full redraw the
//! screen is cleared and every cell written; otherwise only the cells
//! that differ from the frame shown before, from ratatui's diff. Cells
//! are grouped into runs of one style on one row, one
//! [`Frame::put`](codeless_term::frame::Frame::put) each. The
//! synchronised-output brackets, style degradation and the escape bytes
//! themselves are `codeless-term`'s.
//!
//! The two kinds of client share all of that and differ only in where
//! the bytes go:
//!
//! * the terminal client ([`Client::terminal`]) draws on standard output
//!   under the terminal lock, and draws nothing while the terminal is
//!   not entered, forgetting what it showed so that the next frame is a
//!   full redraw;
//! * the virtual client ([`Client::new_virtual`]) draws into memory and
//!   records every redraw as a [`Redraw`], which is what makes the loop
//!   testable without a terminal, and what headless mode shows.

use std::collections::BTreeSet;
use std::io;

use codeless_term::Caps;
use codeless_term::frame::{self, Frame};
use codeless_theme::{Color as ThemeColor, Style as ThemeStyle, Underline};
use ratatui::buffer::{Buffer, Cell, CellDiffOption, CellWidth};
use ratatui::style::{Color, Modifier};

/// One redraw of the virtual client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redraw {
    /// Whether the screen was cleared and every cell written.
    pub full: bool,
    /// The rows written to.
    pub lines: BTreeSet<u16>,
    /// The bytes a terminal would have been sent.
    pub bytes: Vec<u8>,
}

enum Output {
    Terminal,
    Virtual(Vec<Redraw>),
}

/// A front-end showing the view; see the module documentation.
pub struct Client {
    caps: Caps,
    output: Output,
    /// The frame on the screen, or `None` when nothing may be assumed
    /// about the screen.
    shown: Option<Buffer>,
}

impl Client {
    /// The terminal client: draws on standard output.
    pub fn terminal(caps: Caps) -> Client {
        Client {
            caps,
            output: Output::Terminal,
            shown: None,
        }
    }

    /// The virtual client: draws into memory and records every redraw.
    pub fn new_virtual(caps: Caps) -> Client {
        Client {
            caps,
            output: Output::Virtual(Vec::new()),
            shown: None,
        }
    }

    /// Every redraw so far, oldest first; always empty for the terminal
    /// client.
    pub fn redraws(&self) -> &[Redraw] {
        match &self.output {
            Output::Terminal => &[],
            Output::Virtual(redraws) => redraws,
        }
    }

    /// Shows `next`. `full` asks for a full redraw, as after a resume;
    /// it is also one when nothing was shown before or the size changed.
    /// A frame without changes writes nothing.
    pub fn present(&mut self, next: Buffer, full: bool) -> io::Result<()> {
        let shown = self.shown.take().filter(|shown| shown.area == next.area);
        let (full, runs) = match shown {
            Some(shown) if !full => (false, runs(shown.diff(&next))),
            _ => (true, runs(all_cells(&next))),
        };
        if runs.is_empty() {
            self.shown = Some(next);
            return Ok(());
        }
        let paint = |frame: &mut Frame<'_>| {
            if full {
                frame.clear()?;
            }
            runs.iter()
                .try_for_each(|run| frame.put(run.x, run.y, &run.text, &run.style))
        };
        let drawn = match &mut self.output {
            Output::Terminal => frame::draw_terminal(&self.caps, paint)?,
            Output::Virtual(redraws) => {
                let mut bytes = Vec::new();
                frame::draw(&mut bytes, &self.caps, paint)?;
                redraws.push(Redraw {
                    full,
                    lines: runs.iter().map(|run| run.y).collect(),
                    bytes,
                });
                true
            }
        };
        self.shown = drawn.then_some(next);
        Ok(())
    }
}

/// Text in one style, from a cell onwards on its row.
struct Run {
    x: u16,
    y: u16,
    text: String,
    style: ThemeStyle,
}

/// Every cell a terminal is sent for `buffer`, row by row, leaving out
/// the cells a wide character covers, as ratatui's diff does.
fn all_cells(buffer: &Buffer) -> Vec<(u16, u16, &Cell)> {
    let area = buffer.area;
    let mut cells = Vec::new();
    for y in area.top()..area.bottom() {
        let mut x = area.left();
        while x < area.right() {
            let cell = &buffer[(x, y)];
            if cell.diff_option != CellDiffOption::Skip {
                cells.push((x, y, cell));
            }
            x = x.saturating_add(cell_width(cell));
        }
    }
    cells
}

/// Groups cells, in row order, into runs: a cell joins the run before
/// it when it is on the same row, directly after it, in the same style.
fn runs(cells: Vec<(u16, u16, &Cell)>) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut next_x = 0;
    for (x, y, cell) in cells {
        let style = theme_style(cell);
        match runs.last_mut() {
            Some(run) if run.y == y && x == next_x && run.style == style => {
                run.text.push_str(cell.symbol());
            }
            _ => runs.push(Run {
                x,
                y,
                text: cell.symbol().to_owned(),
                style,
            }),
        }
        next_x = x.saturating_add(cell_width(cell));
    }
    runs
}

fn cell_width(cell: &Cell) -> u16 {
    cell.cell_width().max(1)
}

/// A cell's style as the abstract style `codeless-term` degrades and
/// draws. The theme has no background, so the cell's is not carried.
fn theme_style(cell: &Cell) -> ThemeStyle {
    let modifier = cell.modifier;
    ThemeStyle {
        fg: theme_color(cell.fg),
        bold: modifier.contains(Modifier::BOLD),
        italic: modifier.contains(Modifier::ITALIC),
        underline: if modifier.contains(Modifier::UNDERLINED) {
            Underline::Single
        } else {
            Underline::None
        },
        strikethrough: modifier.contains(Modifier::CROSSED_OUT),
    }
}

/// ratatui's colour names are the ANSI ones, with the bright colours
/// called `Light*` (bright black `DarkGray`, white `Gray`, bright white
/// `White`).
fn theme_color(color: Color) -> Option<ThemeColor> {
    Some(match color {
        Color::Reset => return None,
        Color::Black => ThemeColor::Black,
        Color::Red => ThemeColor::Red,
        Color::Green => ThemeColor::Green,
        Color::Yellow => ThemeColor::Yellow,
        Color::Blue => ThemeColor::Blue,
        Color::Magenta => ThemeColor::Magenta,
        Color::Cyan => ThemeColor::Cyan,
        Color::Gray => ThemeColor::White,
        Color::DarkGray => ThemeColor::BrightBlack,
        Color::LightRed => ThemeColor::BrightRed,
        Color::LightGreen => ThemeColor::BrightGreen,
        Color::LightYellow => ThemeColor::BrightYellow,
        Color::LightBlue => ThemeColor::BrightBlue,
        Color::LightMagenta => ThemeColor::BrightMagenta,
        Color::LightCyan => ThemeColor::BrightCyan,
        Color::White => ThemeColor::BrightWhite,
        Color::Indexed(n) => ThemeColor::Indexed(n),
        Color::Rgb(r, g, b) => ThemeColor::Rgb(r, g, b),
    })
}
