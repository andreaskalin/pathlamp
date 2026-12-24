//! The place a location holds, told to the session and shown again.
//!
//! A location is a source line, and the screen begins and the cursor stands
//! on rows: a line that wraps has several. So the view tells the session two
//! rows with the lines (`nav.update`, [`Rows`]): the rows of the top line
//! above the screen, and the cursor's row on it. The core keeps them with
//! the location and in the history, and `nav.back`, `nav.forward` and
//! `nav.jump` bring them back.
//!
//! * In the layout they were counted in they are exact, and the screen is
//!   the one left ([`DocView::show_left`]).
//! * In any other (another width, other options, another text) they are
//!   hints: the cursor's row is used only while it shows the location's
//!   line, and the cursor is always on that line, and on the screen.
//! * In the cursor mode the character says which row the cursor is on, in
//!   every layout. No cursor's row is told then, which is also how such a
//!   place is known: the mode, which a jump leaves, begins on that
//!   character again ([`DocView::character_left`]).
//!
//! The numbers do not say what layout they were counted in. The view
//! remembers the screen each place was left on ([`Screens`]), by the numbers
//! themselves, not by the history entry, which moves. On one of that size,
//! laid out for the same options, the place is shown as it was, also with
//! the top past the last full screen, where a step to a heading may put it.
//! Come back to on another (the history pane is open, say), it is shown as
//! it was once the screen is like that again, if the view still stands there
//! ([`crate::held::HeldPlace`]).

use serde_json::{Value, json};

use crate::held::Shape;
use crate::view::{DocView, Position, ViewState};

/// Where the screen begins and the cursor stands, as a location holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rows {
    pub(crate) top_line: usize,
    /// The rows of the top line above the screen.
    pub(crate) top_row: usize,
    /// The cursor's row on the screen; `None` while the character of the
    /// cursor mode says it.
    pub(crate) cursor_row: Option<usize>,
}

impl Position {
    /// The parameters of `nav.update` for the view alone, without the
    /// cursor's place in the text.
    pub(crate) fn rows_params(self) -> Value {
        let Rows {
            top_line,
            top_row,
            cursor_row,
        } = self.rows;
        let mut params = json!({
            "top_line": top_line, "hscroll": self.hscroll, "top_row": top_row,
        });
        if let Some(row) = cursor_row {
            params["cursor_row"] = json!(row);
        }
        params
    }

    /// The parameters of `nav.update`: the offset alone says where
    /// the cursor is when there is one, since its line need not be the
    /// one the cursor's layout line starts on.
    pub(crate) fn params(self) -> Value {
        let mut params = self.rows_params();
        match self.offset {
            Some(offset) => params["offset"] = json!(offset),
            None => params["line"] = json!(self.line),
        }
        params
    }

    /// This position as told to a session that was not told its rows.
    pub(crate) fn rows_untold(self) -> Position {
        let rows = Rows {
            top_row: usize::MAX,
            ..self.rows
        };
        Position { rows, ..self }
    }

    /// Whether both have the cursor and the top on the same source lines, in
    /// whatever rows.
    pub(crate) fn same_lines(self, other: Position) -> bool {
        let rows = other.rows;
        let top_line = self.rows.top_line;
        Position { rows, ..self } == other && top_line == rows.top_line
    }
}

/// A place that was left, and the screen it was left on: what its lines were
/// laid out for, and how many rows it had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LeftOn {
    rows: Rows,
    shape: Shape,
    height: usize,
}

/// The screens that the last places were left on, each with the
/// path of its document.
#[derive(Default)]
pub(crate) struct Screens(Vec<(String, LeftOn)>);

/// How many places are remembered: more than a reader goes back to.
const PLACES: usize = 1000;

impl Screens {
    fn note(&mut self, left: (String, LeftOn)) {
        self.0.retain(|known| *known != left);
        if self.0.len() >= PLACES {
            self.0.remove(0);
        }
        self.0.push(left);
    }
}

impl ViewState {
    /// Remembers the screen the active view shows its place on, before it
    /// shows another.
    pub(crate) fn note_screen(&mut self) {
        let shown = self.active();
        let left = self.active_rows().ok().and_then(|rows| shown.leaves(rows));
        if let Some(left) = shown.path.clone().zip(left) {
            self.screens.note(left);
        }
    }

    /// The screens that the place at `at`, in the document the active view
    /// shows, was left on, the last one first.
    pub(crate) fn left_on(&self, at: Rows) -> Vec<LeftOn> {
        let path = self.active().path.as_ref();
        let of_it = |(of, left): &&(String, LeftOn)| left.rows == at && Some(of) == path;
        let known = self.screens.0.iter().rev();
        known.filter(of_it).map(|(_, left)| *left).collect()
    }
}

impl DocView {
    /// The place shown and its screen of `rows` rows, to be left.
    pub(crate) fn leaves(&self, rows: usize) -> Option<LeftOn> {
        Some(LeftOn {
            rows: self.position()?.rows,
            shape: self.shape(),
            height: rows,
        })
    }

    /// The rows of [`DocView::position`], with the cursor `on_character` of
    /// the cursor mode or not.
    pub(crate) fn rows_shown(&self, on_character: bool) -> Rows {
        let row = self.cursor.checked_sub(self.top);
        Rows {
            top_line: self.top_source_line(),
            top_row: self.rows_above_top(),
            cursor_row: row.filter(|_| !on_character),
        }
    }

    /// Shows a place that was left: the cursor at `offset` of source line
    /// `line`, the screen as `at` says where that holds here (see the module
    /// documentation). `left` are the screens it was left on, when known, the
    /// last one first.
    pub(crate) fn show_left(
        &mut self,
        line: usize,
        offset: usize,
        at: Rows,
        left: &[LeftOn],
        rows: usize,
    ) {
        let mut screens = left.iter();
        let shown = screens.position(|&left| self.show_as_left(line, offset, left, rows));
        if shown.is_none() {
            let (top, cursor) = self.find_rows(line, offset, at);
            let cursor = cursor.unwrap_or_else(|| self.locate_holding(line, offset));
            self.reveal_at(top, cursor, rows, 0);
            self.settle(rows);
            self.stand_at(offset, at);
        }
        if let Some(&left) = left.first().filter(|_| shown != Some(0)) {
            let place = self.place_to_keep(Some(line));
            let place = place.map(|place| place.left_on((line, offset), left));
            self.held = place.map(|place| (self.anchor(), place));
        }
    }

    /// Shows the place `left`, at `offset` of source line `line`, as it was,
    /// if the screen of `rows` rows is as the one it was left on. Whether it
    /// did.
    pub(crate) fn show_as_left(
        &mut self,
        line: usize,
        offset: usize,
        left: LeftOn,
        rows: usize,
    ) -> bool {
        if (left.shape, left.height) != (self.shape(), rows) {
            return false;
        }
        let (top, cursor) = self.find_rows(line, offset, left.rows);
        let on_screen = |row: &usize| (top..top.saturating_add(rows)).contains(row);
        let Some(cursor) = cursor.filter(on_screen) else {
            return false;
        };
        self.place(top, cursor);
        self.stand_at(offset, left.rows);
        true
    }

    /// The layout lines of the top and of the cursor that `at` says for a
    /// cursor at `offset` of source line `line`; none for the cursor when
    /// the row it says does not show the line.
    fn find_rows(&mut self, line: usize, offset: usize, at: Rows) -> (usize, Option<usize>) {
        if self.hscroll > 0 {
            self.hscroll = self.hscroll.min(self.max_hscroll());
        }
        let first = self.locate_from(at.top_line);
        let top = self.row_of_line(first, at.top_line, at.top_row.cast_signed());
        let Some(row) = at.cursor_row else {
            return (top, Some(self.row_of_text(line, offset, 0, true)));
        };
        let row = top.saturating_add(row);
        let here = self.reach(row);
        let shows = here.is_some_and(|here| self.row_shows(here, line));
        (top, shows.then_some(row))
    }

    /// Has the cursor, on its row, placed at `offset`: on the character the
    /// cursor mode ended on, when `at` has no row for it.
    fn stand_at(&mut self, offset: usize, at: Rows) {
        self.held = None;
        self.placed = Some((self.global_cursor(), offset));
        if at.cursor_row.is_none() && self.column.is_none() {
            self.column = Some(offset);
            self.end_column();
        }
    }

    /// The character the cursor mode ended on, while the view stands on it
    /// still: where the mode begins again.
    pub(crate) fn character_left(&self) -> Option<usize> {
        self.standing()?.character_left()
    }
}
