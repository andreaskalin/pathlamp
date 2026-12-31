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
//! * In the cursor mode the character says which row the cursor is on, in
//!   every layout. No cursor's row is told then, and the mode, which a jump
//!   leaves, begins on that character again ([`DocView::character_left`]).
//!
//! The numbers do not say what layout they were counted in. The view
//! remembers the screen each place was left on ([`Screens`]), by the numbers
//! themselves, not by the history entry, which moves:
//!
//! * on one of that size, laid out for the same options, the place is shown
//!   as it was, also with the top past the last full screen, where a step to
//!   a heading may put it;
//! * on another (the history pane is open, say) it is shown as any place is
//!   in a new layout ([`crate::held`]): the text the cursor's row began
//!   with, or the match in it, on the same row of the screen; and as it was once the screen is
//!   like the one left again, if the view still stands there;
//! * when the screen is not known (a script told the place, the file has
//!   changed above it) the location's offset decides, unless it is only the
//!   start of its line: then the numbers are hints, used while the row they
//!   say shows the line.
//!
//! The cursor is on the location's line, and on the screen, whatever holds.

use serde_json::{Value, json};

use crate::held::{Held, Shape};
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

    /// Whether `held`, the session's location, is on the lines of this
    /// position, which the session was told, with its cursor on `line`: a
    /// script may have told another since.
    pub(crate) fn is_held(self, line: usize, held: &Value) -> bool {
        let view = &held["view"];
        let untold = view.is_null() || self.rows.top_row == usize::MAX;
        held["pos"]["line"] == line && (untold || view["top_line"] == self.rows.top_line)
    }

    /// This position as told to a session that was not told its rows.
    pub(crate) fn rows_untold(self) -> Position {
        let rows = Rows {
            top_row: usize::MAX,
            ..self.rows
        };
        Position { rows, ..self }
    }

    /// This position with the column cursor off, as it is once a jump or a
    /// pane has ended the cursor mode.
    pub(crate) fn without_character(self) -> Position {
        Position {
            offset: None,
            ..self
        }
    }

    /// Whether `now` has the cursor and the top on the source lines of this
    /// position, in whatever rows, and no other character to tell: the end
    /// of the cursor mode is no motion.
    pub(crate) fn same_lines(self, now: Position) -> bool {
        let lines = |at: Position| (at.line, at.rows.top_line, at.hscroll);
        lines(self) == lines(now) && (now.offset.is_none() || now.offset == self.offset)
    }

    /// Whether the session's place in its line, told at this position, holds
    /// at `now` too. It does until the cursor leaves the line, wherever in it
    /// the place came from (the cursor mode, a match, a script) and whatever
    /// else the screen shows. While the cursor mode is on the view has a
    /// character, and tells it.
    pub(crate) fn same_place(self, now: Position) -> bool {
        self.same_lines(now) || (now.offset.is_none() && self.line == now.line)
    }
}

/// A place that was left, and the screen it was left on: what its lines were
/// laid out for, and how many rows it had. `held` finds the text of its
/// cursor, on source line `line`, in another layout: the location's offset
/// (a match) when the row shows it, else the start of the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LeftOn {
    rows: Rows,
    shape: Shape,
    height: usize,
    line: usize,
    held: Held,
    /// How far into the line the cursor's row ends, in bytes.
    end: usize,
}

/// The screens that the last places were left on, each with the
/// path of its document.
#[derive(Default)]
pub(crate) struct Screens {
    places: Vec<(String, LeftOn)>,
    /// Whether the place the session has is among them.
    noted: bool,
}

/// How many places are remembered: more than a reader goes back to.
const PLACES: usize = 1000;

impl Screens {
    fn note(&mut self, left: (String, LeftOn)) {
        self.places.retain(|known| *known != left);
        if self.places.len() >= PLACES {
            self.places.remove(0);
        }
        self.places.push(left);
    }

    /// The session has another place now, in the layout shown.
    pub(crate) fn place_told(&mut self) {
        self.noted = false;
    }
}

impl LeftOn {
    /// The sideways scroll to show a location with that was kept with
    /// `hscroll` and left on one of `screens`, in the view `shown`: from the
    /// left edge when it was left in the other view of its document. As it
    /// was kept when that is not known.
    pub(crate) fn sideways(screens: &[LeftOn], hscroll: usize, shown: &DocView) -> usize {
        let mut of_it = screens.iter().filter(|left| left.held.hscroll() == hscroll);
        let known = of_it.clone().next().is_some();
        if known && !of_it.any(|left| shown.is_view_of(&left.shape)) {
            return 0;
        }
        hscroll
    }
}

impl ViewState {
    /// Whether the session, at location `here`, has the place it was told,
    /// and `position` leaves the cursor on it.
    pub(crate) fn is_told(&self, position: Position, here: &Value) -> bool {
        self.reported
            .is_some_and(|told| told.same_place(position) && told.is_held(self.session_line, here))
    }

    /// The parameters of `nav.update` for `position`, which the session, at
    /// location `here`, has been told from now on. Where in its line it has
    /// the cursor (at a match, say) stays while the view leaves the cursor
    /// there.
    pub(crate) fn place_to_tell(&mut self, position: Position, here: &Value) -> Value {
        let is_told = self.is_told(position, here);
        self.reported = Some(position);
        self.screens.place_told();
        if is_told {
            return position.rows_params();
        }
        self.session_line = self.active().told_line(position);
        position.params()
    }

    /// Has the session told of the place when source line `line`, which the
    /// reader named by its number, is blank and has the row of another: the
    /// cursor may have been there for a line that shows nothing, which the
    /// session is still on.
    pub(crate) fn tell_beside_blank(&mut self, line: usize) {
        if self.active().is_beside_blank(line) {
            self.reported = None;
        }
    }

    /// Remembers the screen the active view shows its place on, before it
    /// shows another or is laid out anew: the numbers the session has are of
    /// this layout, not of one made since.
    pub(crate) fn note_screen(&mut self) {
        if self.active().told().is_some() {
            // The screen the place was left on was noted when it was.
            return;
        }
        if std::mem::replace(&mut self.screens.noted, true) {
            return;
        }
        let line = self.session_line_now();
        let Some((line, rows)) = line.zip(self.active_rows().ok()) else {
            return;
        };
        let shown = self.active_mut();
        let left = shown.leaves(line, rows);
        if let Some(left) = shown.path.clone().zip(left) {
            self.screens.note(left);
        }
    }

    /// The screens that the place at `at` on source line `line`, in the
    /// document the active view shows, was left on, the last one first.
    pub(crate) fn left_on(&self, line: usize, at: Rows) -> Vec<LeftOn> {
        let path = self.active().path.as_ref();
        let of_it = |(of, left): &&(String, LeftOn)| {
            (left.line, left.rows) == (line, at) && Some(of) == path
        };
        let known = self.screens.places.iter().rev();
        known.filter(of_it).map(|(_, left)| *left).collect()
    }
}

impl DocView {
    /// The place shown, on source line `line`, and its screen of `rows`
    /// rows, to be left.
    pub(crate) fn leaves(&mut self, line: usize, rows: usize) -> Option<LeftOn> {
        // Of two long cells beside each other the row has a piece of each: the
        // text it starts with ends where the next row starts.
        let row = self.line_source(self.cursor)?.bytes;
        let next = self.line_source(self.cursor + 1);
        let next = next.filter(|next| next.bytes.start > row.start);
        let end = next.map_or(row.end, |next| row.end.min(next.bytes.start));
        let end = self.offset_in(line, Some(end))?;
        Some(LeftOn {
            end,
            rows: self.own_position()?.rows,
            shape: self.shape(),
            height: rows,
            line,
            held: self.held_place(line)?,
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
        let last = left.first().filter(|_| shown != Some(0));
        if let Some(last) = last.filter(|_| shown.is_none()) {
            let at = self.offset_in(line, Some(offset)).unwrap_or(0);
            let held = last.held.on_text(at, last.end);
            self.show_held(line, Some(offset), held, rows);
            self.stand_at(offset, last.held.on_character);
        } else if shown.is_none() {
            self.show_hinted(line, offset, at, rows);
        }
        if let Some(&left) = last {
            let place = self.place_to_keep(Some(line));
            let place = place.map(|place| place.left_on((line, offset), left));
            self.held = place.map(|place| (self.anchor(), place));
        }
    }

    /// [`Self::show_left`] of a place the screen of which is not known.
    fn show_hinted(&mut self, line: usize, offset: usize, at: Rows, rows: usize) {
        self.hscroll = self.hscroll_within(self.hscroll);
        let top = self.top_of(at);
        let in_line = self.offset_in(line, Some(offset)).unwrap_or(0) > 0;
        let hinted = at.cursor_row.filter(|_| !in_line);
        let hinted = hinted.and_then(|row| self.row_on(top, row, line));
        let drawn = self.row_drawing(offset);
        let cursor = hinted
            .or(drawn)
            .unwrap_or_else(|| self.locate_holding(line, offset));
        self.reveal_at(top, cursor, rows, 0);
        self.settle(rows);
        self.stand_at(
            offset,
            at.cursor_row.is_none() && in_line && drawn.is_some(),
        );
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
        self.hscroll = self.hscroll_within(self.hscroll);
        let top = self.top_of(left.rows);
        let cursor = match left.rows.cursor_row {
            Some(row) => self.row_on(top, row, line),
            None => {
                let row = self.row_drawing(offset);
                row.map(|row| self.row_in_drawing(row, left.held.drawn))
            }
        };
        let on_screen = |row: &usize| (top..top.saturating_add(rows)).contains(row);
        let Some(cursor) = cursor.filter(on_screen) else {
            return false;
        };
        self.place(top, cursor);
        self.stand_at(offset, left.held.on_character);
        true
    }

    /// The layout line of the top that `at` says.
    fn top_of(&mut self, at: Rows) -> usize {
        let first = self.locate_from(at.top_line);
        self.row_of_line(first, at.top_line, at.top_row.cast_signed())
    }

    /// The layout line `row` rows below `top`, if it shows source line
    /// `line`.
    fn row_on(&mut self, top: usize, row: usize, line: usize) -> Option<usize> {
        let row = top.saturating_add(row);
        let here = self.reach(row)?;
        self.row_shows(here, line).then_some(row)
    }

    /// The layout line that draws the character at `offset`; `None` when
    /// none does.
    fn row_drawing(&mut self, offset: usize) -> Option<usize> {
        self.hold_offset(offset);
        let row = self.layout.map.to_cell(offset)?.line;
        let drawn = self.places(row).any(|unit| unit.offset == offset);
        drawn.then_some(self.base + row)
    }

    /// Has the cursor, on its row, placed at `offset`: on the character the
    /// cursor mode ended on, when it did (`on_character`).
    fn stand_at(&mut self, offset: usize, on_character: bool) {
        self.held = None;
        self.placed = Some((self.global_cursor(), offset));
        if on_character && self.column.is_none() {
            self.column = Some(offset);
            self.come_back();
        }
    }

    /// Ends the cursor mode on a place come back to: it begins on its
    /// character again.
    pub(crate) fn come_back(&mut self) {
        self.end_column();
        if let Some((_, place)) = &mut self.held {
            place.begins_at = place.on_character();
        }
    }

    /// The character the cursor mode was on when the place shown was left,
    /// while the view stands on it still: the mode begins there, once.
    pub(crate) fn character_left(&mut self) -> Option<usize> {
        let at = self.standing()?.begins_at;
        if let Some((_, place)) = &mut self.held {
            place.begins_at = None;
        }
        at
    }
}
