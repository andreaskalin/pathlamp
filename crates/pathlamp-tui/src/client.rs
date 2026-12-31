//! Clients: where the view's frames go.
//!
//! A [`Client`] is given each new frame as a [`Screen`], a ratatui
//! buffer and the link of each cell, and turns it into
//! `pathlamp_term::frame` calls: on a full redraw the screen is cleared
//! and every cell written; otherwise only the cells that differ from
//! the frame shown before, from ratatui's diff, and those whose link
//! changed. Cells are grouped into
//! runs of one style and one link on one row, one
//! [`Frame::put`](pathlamp_term::frame::Frame::put) each, or one
//! [`Frame::put_link`](pathlamp_term::frame::Frame::put_link) for a
//! link's. The synchronised-output brackets, style degradation, whether
//! a link is a hyperlink and the escape bytes themselves are
//! `pathlamp-term`'s. A client whose terminal has no hyperlinks
//! (`caps.osc8`) groups cells by style alone and writes no link.
//!
//! Each frame has the whole list of the pictures its screen shows
//! ([`Frame::pictures`](pathlamp_term::frame::Frame::pictures)), and is
//! written when only that has changed. The pictures themselves are sent
//! between the frames (`Client::send`). A client whose terminal shows no
//! pictures draws as if there were none.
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
//!   testable without a terminal, and what headless mode shows. It has a
//!   picture engine of its own, which goes by the client's clock.

use std::collections::BTreeSet;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use pathlamp_term::frame::{self, Frame};
use pathlamp_term::mouse::{self, Reporting};
use pathlamp_term::pictures::{self, Next};
use pathlamp_term::query::Rgb;
use pathlamp_term::{Background, Caps, CellSize, ColorDepth, degrade, title};
use pathlamp_theme::Style as ThemeStyle;
use ratatui::buffer::{Buffer, Cell, CellDiffOption, CellWidth};

use crate::Size;
use crate::formulas::Terminal;
use crate::screen::Screen;
use crate::style::theme_style;

/// One redraw of the virtual client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redraw {
    /// Whether the screen was cleared and every cell written.
    pub full: bool,
    /// The rows written to.
    pub lines: BTreeSet<u16>,
    /// The bytes a terminal would have been sent.
    pub bytes: Vec<u8>,
    /// The bytes it would have been sent after them and before the next
    /// redraw, by [`FrontEnd::between_frames`](pathlamp_core::runtime::FrontEnd::between_frames).
    pub sent: Vec<u8>,
}

/// What a virtual client takes for the time: it stands still until it is
/// moved on. A clone is the same clock.
#[derive(Debug, Clone)]
pub struct VirtualClock {
    started: Instant,
    /// In nanoseconds.
    passed: Arc<AtomicU64>,
}

impl VirtualClock {
    fn new() -> VirtualClock {
        VirtualClock {
            started: Instant::now(),
            passed: Arc::default(),
        }
    }

    /// Moves the clock on by `by`.
    pub fn advance(&self, by: Duration) {
        let by = u64::try_from(by.as_nanos()).unwrap_or(u64::MAX);
        self.passed.fetch_add(by, Ordering::Relaxed);
    }

    /// What time it is.
    pub fn now(&self) -> Instant {
        self.started + self.passed()
    }

    fn passed(&self) -> Duration {
        Duration::from_nanos(self.passed.load(Ordering::Relaxed))
    }
}

/// How many of its most recent redraws the virtual client keeps.
pub const REDRAW_RECORD_BOUND: usize = 256;

/// The virtual client's redraws: the latest ones and how many in all.
#[derive(Default)]
struct Record {
    kept: Vec<Redraw>,
    made: usize,
    titles: Vec<String>,
    /// What a terminal would have of the pictures.
    pictures: pictures::Engine,
}

impl Record {
    fn push(&mut self, redraw: Redraw) {
        if self.kept.len() == REDRAW_RECORD_BOUND {
            self.kept.remove(0);
        }
        self.kept.push(redraw);
        self.made += 1;
    }
}

enum Output {
    Terminal,
    Virtual(Box<Record>),
}

/// The last left click, for counting a multi-click.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LastClick {
    /// When it happened, by the client's clock.
    pub(crate) at: Duration,
    /// The cell, as the gesture has it.
    pub(crate) cell: (u16, u16),
    /// Which click of a multi-click it was: 1, 2 or 3.
    pub(crate) count: u8,
}

/// A front-end showing the view; see the module documentation.
pub struct Client {
    caps: Caps,
    /// The colour of text without one, once the terminal has told it.
    foreground: Option<Rgb>,
    /// The background [`Client::background_change`] last reported, or
    /// the one the client was made with. Kept apart from `caps`, which
    /// every frame refreshes, so that a frame never swallows a change.
    background: Background,
    output: Output,
    /// The frame on the screen, or `None` when nothing may be assumed
    /// about the screen.
    shown: Option<Screen>,
    /// The size of a cell in that frame, as far as pictures go.
    shown_cell: Option<CellSize>,
    /// Whether the virtual client's mouse reports; see
    /// [`Client::set_virtual_mouse`].
    virtual_mouse: bool,
    /// What the virtual client's clock says: it stands still until
    /// [`Client::advance_clock`].
    virtual_clock: VirtualClock,
    /// When the client was made: the terminal client's clock counts
    /// from here.
    started: Instant,
    /// The last left click while the next one may still be part of its
    /// multi-click.
    pub(crate) last_click: Option<LastClick>,
    /// The cell a triple click that is being dragged on was pressed at.
    pub(crate) row_drag: Option<(u16, u16)>,
    /// Whether the terminal has told of the focus since the start.
    pub(crate) tells_focus: bool,
    /// Whether the press that is held brought the focus back.
    pub(crate) brings_focus: bool,
}

impl Client {
    /// The terminal client: draws on standard output.
    pub fn terminal(caps: Caps) -> Client {
        Client {
            background: caps.background,
            caps,
            foreground: None,
            output: Output::Terminal,
            shown: None,
            shown_cell: None,
            virtual_mouse: true,
            virtual_clock: VirtualClock::new(),
            started: Instant::now(),
            last_click: None,
            row_drag: None,
            tells_focus: false,
            brings_focus: false,
        }
    }

    /// The virtual client: draws into memory and records its latest redraws.
    pub fn new_virtual(caps: Caps) -> Client {
        Client {
            background: caps.background,
            caps,
            foreground: None,
            output: Output::Virtual(Box::default()),
            shown: None,
            shown_cell: None,
            virtual_mouse: true,
            virtual_clock: VirtualClock::new(),
            started: Instant::now(),
            last_click: None,
            row_drag: None,
            tells_focus: false,
            brings_focus: false,
        }
    }

    /// Sets whether the virtual client's mouse is reporting, as
    /// `term.mouse` does on a terminal. It starts on; a client whose
    /// capabilities have no mouse is unavailable whatever is set.
    pub fn set_virtual_mouse(&mut self, on: bool) {
        self.virtual_mouse = on;
    }

    /// Has the virtual client's terminal be one of `caps`, whose text without
    /// a colour is in `foreground`, or that does not tell. What the terminal
    /// client learns by an answer: a `view.redraw` is to follow, and the view
    /// is told of another background by its owner
    /// ([`ViewState::set_background`](crate::ViewState::set_background)).
    pub fn set_virtual_terminal(&mut self, caps: Caps, foreground: Option<Rgb>) {
        self.caps = caps;
        self.foreground = foreground;
    }

    /// The colour of text without one, once the terminal has told it.
    pub fn foreground(&self) -> Option<Rgb> {
        self.foreground
    }

    /// Moves the virtual client's clock on by `by`. The terminal
    /// client's clock is the real one.
    pub fn advance_clock(&mut self, by: Duration) {
        self.virtual_clock.advance(by);
    }

    /// The clock [`Client::advance_clock`] moves on.
    pub fn virtual_clock(&self) -> VirtualClock {
        self.virtual_clock.clone()
    }

    /// The client's clock: time since it was made for the terminal
    /// client, and what [`Client::advance_clock`] has made it for the
    /// virtual one.
    pub(crate) fn now(&self) -> Duration {
        match self.output {
            Output::Terminal => self.started.elapsed(),
            Output::Virtual(_) => self.virtual_clock.passed(),
        }
    }

    /// What the mouse is doing, for the status line: the terminal's own
    /// state for the terminal client, the set state for the virtual one.
    pub(crate) fn mouse(&self) -> Reporting {
        match self.output {
            Output::Terminal => mouse::state(),
            Output::Virtual(_) if !self.caps.mouse => Reporting::Unavailable,
            Output::Virtual(_) if self.virtual_mouse => Reporting::On,
            Output::Virtual(_) => Reporting::Off,
        }
    }

    /// Takes what the terminal has answered: replies to queries upgrade the
    /// capabilities while the client runs. Returns the background when a
    /// reply changed it since the client last looked (or was made); `None`
    /// otherwise, and always for the virtual client.
    pub fn background_change(&mut self) -> Option<Background> {
        if !matches!(self.output, Output::Terminal) {
            return None;
        }
        let caps = pathlamp_term::query::caps()?;
        let changed = caps.background != self.background;
        self.background = caps.background;
        self.caps = caps;
        self.foreground = pathlamp_term::query::foreground();
        changed.then_some(self.background)
    }

    /// What pictures are made for on this client's terminal.
    pub(crate) fn picture_terminal(&self) -> Terminal {
        Terminal {
            cell: self.caps.picture_cell(),
            foreground: self.foreground,
            background: self.caps.background,
            coloured: self.coloured(),
        }
    }

    /// Whether the client draws colour at all: not with `--color never`,
    /// under `NO_COLOR`, or on a terminal without colour.
    pub(crate) fn coloured(&self) -> bool {
        self.caps.color != ColorDepth::None
    }

    /// The number of redraws made so far; always 0 for the terminal
    /// client.
    pub fn redraw_count(&self) -> usize {
        match &self.output {
            Output::Terminal => 0,
            Output::Virtual(record) => record.made,
        }
    }

    /// The latest redraws, oldest first, at most `REDRAW_RECORD_BOUND`
    /// of them; always empty for the terminal client.
    pub fn redraws(&self) -> &[Redraw] {
        match &self.output {
            Output::Terminal => &[],
            Output::Virtual(record) => &record.kept,
        }
    }

    /// The window titles the virtual client wrote, oldest first, each
    /// as the bytes a terminal would have been sent; always empty for
    /// the terminal client.
    pub fn titles(&self) -> &[String] {
        match &self.output {
            Output::Terminal => &[],
            Output::Virtual(record) => &record.titles,
        }
    }

    /// Sets the window title to `text` when it differs from the last
    /// one set; nothing for a terminal that does not claim a title
    /// (`caps.title`). The terminal client leaves the rest to
    /// [`pathlamp_term::title`], which also knows whether the session
    /// writes a title at all.
    pub(crate) fn set_title(&mut self, text: &str) -> io::Result<()> {
        if !self.caps.title {
            return Ok(());
        }
        match &mut self.output {
            Output::Terminal => title::set(text),
            Output::Virtual(record) => {
                let sequence = title::sequence(text);
                if record.titles.last() != Some(&sequence) {
                    record.titles.push(sequence);
                }
                Ok(())
            }
        }
    }

    /// The style the cell at column `x` of row `y` is drawn in: its
    /// style in the frame on the screen, degraded to the client's
    /// `Caps` as `pathlamp_term::frame` degrades it. `None` when nothing
    /// is known to be on the screen, or the cell is outside it.
    pub fn style_at(&self, x: u16, y: u16) -> Option<ThemeStyle> {
        let cell = self.shown.as_ref()?.buffer.cell((x, y))?;
        Some(degrade(&theme_style(cell), &self.caps).style)
    }

    /// The size this client has now. The terminal client asks the
    /// terminal, never a size it was told earlier: resize events queue,
    /// and after several quick resizes an event's size is already
    /// stale. `told` is the size of the event, or the one attached, and
    /// stands in when the terminal cannot be asked (and for the virtual
    /// client, which has no terminal); a size of zero is not an answer.
    pub fn current_size(&self, told: Size) -> Size {
        match self.output {
            Output::Terminal => pathlamp_term::size()
                .ok()
                .filter(|size| size.cols > 0 && size.rows > 0)
                .map_or(told, |size| Size {
                    width: size.cols,
                    height: size.rows,
                }),
            Output::Virtual(_) => told,
        }
    }

    /// Shows `next`. `full` asks for a full redraw, as after a resume;
    /// it is also one when nothing was shown before or the size changed.
    /// A frame without changes writes nothing.
    pub fn present(&mut self, next: impl Into<Screen>, full: bool) -> io::Result<()> {
        let mut next = next.into();
        let cell = self.caps.picture_cell();
        if cell.is_none() {
            next.drop_pictures();
        }
        let is_same_cell = std::mem::replace(&mut self.shown_cell, cell) == cell;
        // Without hyperlinks in the terminal no run is a link's: cells
        // are grouped by style alone, as a buffer's are.
        let linked = self.caps.osc8;
        let shown = self
            .shown
            .take()
            .filter(|shown| shown.buffer.area == next.buffer.area);
        let had = shown.as_ref().map_or(&[][..], Screen::pictures);
        let same_pictures = had == next.pictures() && (is_same_cell || had.is_empty());
        let (full, runs) = match shown {
            Some(shown) if !full => (false, runs(changed(&shown, &next), &next, linked)),
            _ => (true, runs(all_cells(&next.buffer), &next, linked)),
        };
        if runs.is_empty() && same_pictures {
            self.shown = Some(next);
            return Ok(());
        }
        let paint = |frame: &mut Frame<'_>| {
            if full {
                frame.clear()?;
            }
            runs.iter().try_for_each(|run| match &run.link {
                Some(uri) => frame.put_link(run.x, run.y, &run.text, &run.style, uri),
                None => frame.put(run.x, run.y, &run.text, &run.style),
            })?;
            // Every frame has to say which it shows.
            frame.pictures(next.pictures())
        };
        let drawn = match &mut self.output {
            Output::Terminal => frame::draw_terminal(&self.caps, paint)?,
            Output::Virtual(record) => {
                let mut bytes = Vec::new();
                let now = self.virtual_clock.now();
                frame::draw_with_pictures(
                    &mut bytes,
                    &self.caps,
                    &mut record.pictures,
                    now,
                    paint,
                )?;
                record.push(Redraw {
                    full,
                    lines: runs.iter().map(|run| run.y).collect(),
                    bytes,
                    sent: Vec::new(),
                });
                true
            }
        };
        self.shown = drawn.then_some(next);
        Ok(())
    }

    /// Sends some of the pictures that the terminal lacks, and says when it
    /// wants to go on ([`pathlamp_term::pictures`]). What the virtual
    /// client sends belongs to its last redraw.
    pub(crate) fn send(&mut self) -> io::Result<Next> {
        match &mut self.output {
            Output::Terminal => pictures::send(),
            Output::Virtual(record) => match record.kept.last_mut() {
                Some(redraw) => {
                    let now = || self.virtual_clock.now();
                    record.pictures.send(&mut redraw.sent, &now)
                }
                None => Ok(Next::Idle),
            },
        }
    }
}

/// Text in one style, all of one link or of none, from a cell onwards
/// on its row.
struct Run {
    x: u16,
    y: u16,
    text: String,
    style: ThemeStyle,
    /// The candidate URI of the link the text belongs to.
    link: Option<String>,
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

/// The cells of `next` to draw over `shown`: those ratatui's diff finds
/// changed, and those whose link is another, has gone or has come
/// though the cell itself is as it was, so the terminal never keeps a
/// hyperlink the screen no longer has. In row order.
///
/// Which cells these are does not depend on the terminal: a client
/// without hyperlinks draws the same cells, the second kind for
/// nothing, so that a redraw is the same text whatever `caps.osc8` is.
fn changed<'a>(shown: &Screen, next: &'a Screen) -> Vec<(u16, u16, &'a Cell)> {
    let mut cells = shown.buffer.diff(&next.buffer);
    let found: BTreeSet<(u16, u16)> = cells.iter().map(|(x, y, _)| (*y, *x)).collect();
    cells.extend(all_cells(&next.buffer).into_iter().filter(|(x, y, _)| {
        shown.link_at(*x, *y) != next.link_at(*x, *y) && !found.contains(&(*y, *x))
    }));
    cells.sort_by_key(|(x, y, _)| (*y, *x));
    cells
}

/// Groups cells of `screen`, in row order, into runs: a cell joins the
/// run before it when it is on the same row, directly after it, in the
/// same style and, when `linked`, of the same link. A run therefore
/// never reaches past the end of a row, and neither does the hyperlink
/// it is written as. Without `linked` no run has a link.
fn runs(cells: Vec<(u16, u16, &Cell)>, screen: &Screen, linked: bool) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut next_x = 0;
    for (x, y, cell) in cells {
        let style = theme_style(cell);
        let link = screen.link_at(x, y).filter(|_| linked);
        match runs.last_mut() {
            Some(run)
                if run.y == y
                    && x == next_x
                    && run.style == style
                    && run.link.as_deref() == link =>
            {
                run.text.push_str(cell.symbol());
            }
            _ => runs.push(Run {
                x,
                y,
                text: cell.symbol().to_owned(),
                style,
                link: link.map(str::to_owned),
            }),
        }
        next_x = x.saturating_add(cell_width(cell));
    }
    runs
}

fn cell_width(cell: &Cell) -> u16 {
    cell.cell_width().max(1)
}

#[cfg(test)]
mod tests {
    use pathlamp_term::pictures::{Part, Picture, Placement};
    use pathlamp_term::{Images, Overrides, detect};
    use ratatui::layout::Rect;

    use super::*;

    /// A client of a terminal with cells of 10 by 20 pixels.
    fn client() -> Client {
        let mut caps = detect(&|_| None, &Overrides::default()).caps;
        caps.images = Images::Kitty;
        caps.cell_size = Some(CellSize {
            width: 10,
            height: 20,
        });
        Client::new_virtual(caps)
    }

    /// A blank screen with a picture of 40 by 40 pixels, two cells by two of
    /// it at the top left.
    fn screen() -> Screen {
        let mut screen = Screen::empty(Rect::new(0, 0, 8, 4));
        screen.show_picture(Placement {
            picture: Picture::new(vec![7; 100], 40, 40),
            x: 0,
            y: 0,
            part: Part {
                x: 0,
                y: 0,
                cols: 2,
                rows: 2,
            },
        });
        screen
    }

    fn last(client: &Client) -> String {
        String::from_utf8(client.redraws().last().unwrap().bytes.clone()).unwrap()
    }

    /// The font has changed, and nothing else: the same cells of the picture
    /// are other pixels of it.
    #[test]
    fn the_same_pictures_in_cells_of_another_size_are_placed_anew() {
        let mut client = client();
        let screen = screen();
        client.present(screen.clone(), true).unwrap();
        client.send().unwrap();
        client.caps.cell_size = Some(CellSize {
            width: 20,
            height: 20,
        });
        client.present(screen, false).unwrap();
        assert_eq!(client.redraw_count(), 2);
        assert!(last(&client).contains("w=40,h=40,c=2,r=2"));
    }

    /// The terminal has answered after the first frame.
    #[test]
    fn a_picture_shown_before_the_cell_size_was_known_comes_once_it_is() {
        let mut client = client();
        let cell_size = client.caps.cell_size.take();
        let screen = screen();
        client.present(screen.clone(), true).unwrap();
        assert_eq!(client.send().unwrap(), Next::Idle);
        client.caps.cell_size = cell_size;
        client.present(screen, false).unwrap();
        client.send().unwrap();
        assert!(client.redraws().last().unwrap().sent.starts_with(b"\x1b_G"));
    }
}
