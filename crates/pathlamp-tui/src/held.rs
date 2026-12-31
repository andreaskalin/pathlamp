//! The place kept over a new layout of the same text.
//!
//! A document is laid out again when an option changes, when change
//! marks take or give back their columns, when it is shown formatted by
//! a job that ended after a reload, when a block or the lines start or
//! stop wrapping, and when it is reloaded. None of these is a motion of
//! the reader, so none may move the place: the text the cursor is on and
//! the row of the screen it is on. There is one way to keep it:
//!
//! * [`DocView::place_to_keep`] takes the place from the old layout, as a
//!   [`HeldPlace`]: rows counted from a source line, and the text the
//!   cursor's row shows;
//! * [`DocView::show_held`] finds it in the new layout. Where the lines
//!   are laid out in the same [`Shape`] the rows are counted, else the
//!   row is the one that shows the same text;
//! * the place stays held ([`DocView::held`]) with where the view stood
//!   then ([`Anchor`]). While the view still stands there, the next new
//!   layout keeps that place, not the one read off the rows between: a
//!   row of another width starts at other text, so places taken from one
//!   layout after the other would drift. Any motion of the reader moves
//!   the view off its anchor, and a jump ends the place, also one to
//!   where the view stands.

use pathlamp_core::Drawable;
use pathlamp_nav::{ReAnchor, Stage};
use pathlamp_text::Pos;

use crate::line_source::Lines;
use crate::place::LeftOn;
use crate::view::DocView;
use crate::window::drawing_rows;

/// Where a view stands: its cursor and top layout lines (counted in the
/// whole layout), its horizontal scroll, the offset of its column cursor (in
/// the record view with the line of the record it is on) and the one the
/// cursor was placed at in its row, which says what line of a row of several
/// it is on. A motion of the reader changes one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Anchor {
    cursor: usize,
    top: usize,
    hscroll: usize,
    column: Option<usize>,
    record_line: Option<usize>,
    placed: Option<usize>,
}

/// What decides where the lines of a text break into rows: in two
/// layouts of the same shape a line has the same rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shape {
    width: usize,
    tab_width: usize,
    wrap_lines: bool,
    join_lines: bool,
    code_line_numbers: bool,
    formatted: bool,
    /// Markdown as it is written, which has other rows than rendered.
    written: bool,
    /// [`DocView::block_mode_changes`].
    block_modes: usize,
    /// The blocks a search has open ([`crate::opened::Opened::mark`]).
    opened: u64,
}

impl Shape {
    /// The mark of the blocks that are open.
    pub(crate) fn opened(self) -> u64 {
        self.opened
    }

    /// This shape with the blocks open that `opened` is the mark of. Only
    /// markdown has any, whose rows are the same whether lines wrap or not.
    pub(crate) fn with_opened(self, opened: u64) -> Shape {
        Shape {
            opened,
            wrap_lines: true,
            ..self
        }
    }
}

impl Shape {
    /// Whether the two are of the same view of a document that has two
    /// (`view.format`): a column of one is not that of the other.
    fn same_view(&self, other: &Shape) -> bool {
        (self.formatted, self.written) == (other.formatted, other.written)
    }
}

/// Where the cursor stood in a view before a new layout: its row, counted
/// from the one that shows the start of a source line
/// ([`DocView::row_starting`]), and its row on the screen. After a reload
/// the line is found again in the new text, so nothing above it counts.
/// The row is negative on a blank row above the line's block, and on one of a
/// table row that shows the line in a cell beside the one it starts in. In a
/// layout of another [`Shape`], where the line breaks at other places,
/// the row is the one that shows the same text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) row: isize,
    /// Whether that is a line of a table row.
    of_record: bool,
    /// How far into the line the text the cursor is on starts, in bytes:
    /// the column cursor's character, or the offset the cursor was
    /// placed at, or the start of its row.
    at: usize,
    /// The rows above the cursor's that start at `at` as well (of a table
    /// row, those that draw nothing).
    within: usize,
    /// The row of its block's drawing the cursor is on; also after a reload
    /// that shows the source until it is drawn again.
    pub(crate) drawn: Option<DrawnRow>,
    shape: Shape,
    /// The lines from the line counted from to the one the view says the
    /// cursor is on ([`DocView::cursor_source_line`]): not 0 on a table's
    /// divider, which shows the line above and the line below as well.
    shown: isize,
    pub(crate) screen_row: usize,
    /// The rows from the top of the screen down to a cursor that the wheel
    /// left off it ([`DocView::cursor_left`]), negative above it: the screen
    /// goes on that far from the cursor. `None` for a cursor on the screen.
    left_at: Option<isize>,
    /// The column cursor's offset ([`DocView::column`]); `None` also once
    /// the cursor mode has ended on the place
    /// ([`DocView::end_column`]).
    column: Option<usize>,
    /// Whether the column cursor is on a character, or was when the mode
    /// ended: that is then the text the cursor is on.
    pub(crate) on_character: bool,
    /// The horizontal scroll the reader chose; the view has less of it
    /// where the lines reach less far.
    hscroll: usize,
}

/// A row of a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DrawnRow {
    /// Counted from 0.
    row: usize,
    /// What the drawing is of.
    of: Drawable,
}

/// What became of the character the cursor was on in a reload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Character {
    /// It is at this offset.
    At(usize),
    /// It is gone from its line, which was changed.
    Changed,
    /// Its line is gone too.
    Gone,
}

impl Character {
    /// What became of the one at `offset` in the reload `places` is of.
    pub(crate) fn of(places: &ReAnchor, offset: usize) -> Character {
        match (places.character(offset), places.place(offset)) {
            (Some(at), _) => Character::At(at),
            (None, (_, Stage::Snippet)) => Character::Changed,
            _ => Character::Gone,
        }
    }

    /// What became of it when the text was reloaded once more.
    pub(crate) fn after(self, places: &ReAnchor) -> Character {
        match self {
            Character::At(offset) => Character::of(places, offset),
            gone => gone,
        }
    }
}

/// A [`Held`] with the source line its rows are counted from, and the
/// offset the cursor is placed at: the column cursor's character, a
/// search match or the start of the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HeldPlace {
    pub(crate) held: Held,
    pub(crate) line: usize,
    offset: Option<usize>,
    /// Whether the view stands where a line typed in the search prompt
    /// left it ([`DocView::typed`]), and so it does in the new layout.
    typed: bool,
    /// The line and offset of the place and the screen it was left on, while
    /// it is to be shown as it was there ([`crate::place`]).
    pub(crate) left: Option<((usize, usize), LeftOn)>,
    /// The character the cursor mode was on when the place was left: the
    /// mode begins on it when it is turned on here.
    pub(crate) begins_at: Option<usize>,
    /// Whether the view stands where a switch of a markdown document put it
    /// ([`DocView::switched`]), and so it does in the new layout.
    switched: bool,
}

impl Held {
    /// The top of a screen of `rows` rows with the cursor on global line
    /// `cursor`: that has it on `screen_row`, or as far off the screen as the
    /// wheel left it.
    fn top_for(&self, cursor: usize, screen_row: usize, rows: usize) -> usize {
        match self.left_at {
            Some(below) => cursor.saturating_add_signed(-below),
            None => cursor.saturating_sub(screen_row.min(rows.saturating_sub(1))),
        }
    }

    pub(crate) fn hscroll(&self) -> usize {
        self.hscroll
    }

    /// This place on the text `at` bytes into the line, when that is in the
    /// cursor's row, which ends at `end`; else on the text it is on.
    pub(crate) fn on_text(self, at: usize, end: usize) -> Held {
        if !(self.at..end).contains(&at) {
            return self;
        }
        Held {
            at,
            within: 0,
            ..self
        }
    }
}

impl HeldPlace {
    /// This place, left at line and offset `at` on another screen, `left`.
    pub(crate) fn left_on(self, at: (usize, usize), left: LeftOn) -> Self {
        HeldPlace {
            left: Some((at, left)),
            ..self
        }
    }

    /// This place with another horizontal scroll.
    pub(crate) fn scrolled_to(self, hscroll: usize) -> Self {
        let held = Held {
            hscroll,
            ..self.held
        };
        HeldPlace { held, ..self }
    }

    /// The horizontal scroll to lay out and show the place with.
    pub(crate) fn hscroll(&self) -> usize {
        self.held.hscroll
    }

    /// The character of the cursor mode, when it is on one, or ended there.
    pub(crate) fn on_character(&self) -> Option<usize> {
        self.offset.filter(|_| self.held.on_character)
    }

    /// Whether the cursor mode was on.
    pub(crate) fn has_column(&self) -> bool {
        self.held.column.is_some()
    }
}

impl Anchor {
    pub(crate) fn hscroll(&self) -> usize {
        self.hscroll
    }
}

impl DocView {
    /// Where the view stands now.
    pub(crate) fn anchor(&self) -> Anchor {
        Anchor {
            cursor: self.global_cursor(),
            top: self.global_top(),
            hscroll: self.hscroll,
            column: self.column,
            record_line: self.line_in_record(),
            placed: self.placed_in_row(),
        }
    }

    pub(crate) fn shape(&self) -> Shape {
        Shape {
            width: self.text_width,
            tab_width: self.tab_width(),
            wrap_lines: !self.chops(),
            join_lines: self.options.join_lines,
            code_line_numbers: self.options.code_line_numbers,
            formatted: self.options.format.is_some(),
            written: self.written,
            block_modes: self.block_mode_changes,
            opened: self.opened.mark(),
        }
    }

    /// Whether a place left in a layout of `shape` was left in the view of
    /// the document shown now, or to be shown once its plan is made: what
    /// it was scrolled sideways says nothing in the other.
    pub(crate) fn is_view_of(&self, shape: &Shape) -> bool {
        let shown = Shape {
            formatted: self.options.format.is_some() || self.format_pending.is_some(),
            ..self.shape()
        };
        shown.same_view(shape)
    }

    /// The place held since the last new layout, while the view still
    /// stands where that put it.
    pub(crate) fn standing(&self) -> Option<HeldPlace> {
        let (anchor, place) = self.held?;
        (anchor == self.anchor()).then_some(place)
    }

    /// The place to keep over a new layout of the text shown: the one
    /// held since the last, or where the cursor is now, counted from
    /// source line `line` (the cursor's own when `None`). Taken before
    /// anything the layout is made from changes. `None` without a layout.
    pub(crate) fn place_to_keep(&mut self, line: Option<usize>) -> Option<HeldPlace> {
        let (typed, switched) = (self.stands_typed(), self.stands_switched());
        if let Some(place) = self.standing() {
            return Some(HeldPlace {
                typed,
                switched,
                ..place
            });
        }
        let line = match line {
            Some(line) => line,
            None => self.told_line(self.position()?),
        };
        let character = self.column_place().filter(|place| place.drawn);
        let offset = character.map_or(self.placed_in_row(), |place| Some(place.offset));
        let held = self.held_place(line)?;
        Some(HeldPlace {
            held,
            line,
            offset,
            typed,
            left: None,
            begins_at: None,
            switched,
        })
    }

    /// Has the place held, while the view stands on it, stay so through
    /// `change`, which is no motion of the reader.
    pub(crate) fn standing_through(&mut self, change: impl FnOnce(&mut DocView)) {
        let standing = self.standing();
        change(self);
        if let Some(place) = standing {
            self.held = Some((self.anchor(), place));
        }
    }

    /// Puts the view back on `place` in a new layout of the same text, in
    /// `rows` rows, scrolled sideways as far as it is now and still can,
    /// and keeps it held.
    pub(crate) fn show_again(&mut self, place: HeldPlace, rows: usize) {
        let HeldPlace {
            held, line, offset, ..
        } = place;
        if let Some(((line, offset), left)) = place.left
            && self.show_as_left(line, offset, left, rows)
        {
            return;
        }
        let hscroll = self.hscroll;
        self.show_held(line, offset, held, rows);
        self.column = if held.on_character && held.shape != self.shape() {
            held.column.and(offset)
        } else {
            held.column
        };
        let held = Held { hscroll, ..held };
        self.held = Some((self.anchor(), HeldPlace { held, ..place }));
        // A sideways scroll is the reader's own motion.
        let scrolled = hscroll != place.held.hscroll;
        self.still_typed(place.typed && !scrolled);
        if place.switched && !scrolled {
            self.switched = Some(self.anchor());
        }
    }

    /// Whether the view stands where a switch of a markdown document put it,
    /// also over the new layouts since.
    pub(crate) fn stands_switched(&self) -> bool {
        self.switched == Some(self.anchor())
    }

    /// Puts the view where it stood, `anchor`, in the same layout, scrolled
    /// sideways as it is. Whether the layout has those rows.
    pub(crate) fn stand(&mut self, anchor: Anchor) -> bool {
        let last = anchor.cursor.max(anchor.top);
        if self.lines_upto(last) <= last {
            return false;
        }
        self.place(anchor.top, anchor.cursor);
        self.column = anchor.column;
        self.placed = anchor.placed.map(|offset| (anchor.cursor, offset));
        true
    }

    /// Whether the view stands where a line typed in the search prompt
    /// left it, also over the new layouts since.
    pub(crate) fn stands_typed(&self) -> bool {
        self.typed
            .is_some_and(|typed| typed.anchor == self.anchor())
    }

    /// Has the view stand where a typed line left it, now that it was moved
    /// by no motion of the reader, if it did before (`typed`).
    pub(crate) fn still_typed(&mut self, typed: bool) {
        let anchor = self.anchor();
        if let Some(left) = self.typed.as_mut().filter(|_| typed) {
            left.moved |= left.anchor != anchor;
            left.anchor = anchor;
        }
    }

    /// Puts the view on `held` in the text of a reload, as
    /// [`Self::show_again`] does in the same text, and keeps it held:
    /// `pos` is where the cursor was found again, and `line` the line
    /// `held` is counted from. The column cursor, while it is on, goes to
    /// the character at `pos` if it was `on_character`; on a row that
    /// draws none (a blank one, a table's divider), the row is the place.
    /// The screen goes with the character, when that is what is at `pos`.
    /// When it is gone, `pos` is only the nearest to it, and the screen
    /// stays if that is on it. `was` is the line `held` was counted from in
    /// the old text and what became of the character, asked only when it
    /// matters. The screen that stays is counted from `line`, or from the
    /// line with the old number when the line is gone and `pos` is
    /// elsewhere (at a heading).
    /// Returns the place in the new text.
    pub(crate) fn show_reloaded(
        &mut self,
        held: Held,
        line: usize,
        pos: Pos,
        on_character: bool,
        was: (usize, impl FnOnce(&DocView) -> Character),
        rows: usize,
    ) -> HeldPlace {
        let hscroll = self.hscroll;
        let has_row = self.show_held(line, Some(pos.offset), held, rows);
        // A line that has become blank and has no row has no character.
        let on_character = on_character && !self.is_beside_blank(pos.line);
        let counted = self.global_cursor();
        let same_shape = held.shape == self.shape();
        let was_drawn = held.drawn;
        let mut screen_row = held.screen_row;
        if self.column.is_some() {
            if on_character {
                // The character may be on another row than the one counted.
                self.place_column(pos.line, pos.col);
                let cursor = self.row_in_drawing(self.global_cursor(), held.drawn);
                self.cursor = cursor - self.base;
                let (old_line, character) = was;
                let stays = has_row && cursor == counted && line == old_line;
                let moved = same_shape && !stays;
                let from = moved.then(|| character(self)).and_then(|now| match now {
                    Character::At(at) if at == pos.offset => None,
                    Character::Gone => Some(old_line),
                    _ => Some(line),
                });
                let top = from
                    .map(|line| self.top_held(line, held))
                    .filter(|&top| (top..top + rows).contains(&cursor));
                if let Some(top) = top {
                    screen_row = cursor - top;
                }
                self.settle_at(held.top_for(cursor, screen_row, rows), cursor, rows);
            } else {
                self.column = Some(pos.offset);
            }
        }
        let on_character = on_character && self.column.is_some();
        let offset = self.column.filter(|_| on_character).or(Some(pos.offset));
        let stayed = self.global_cursor() == counted;
        // The line may break into other rows than it did, so a row counted
        // in the old text is another text in the new. The place is taken
        // anew only then: far down a long line that costs.
        let counts = if on_character {
            same_shape && has_row && stayed
        } else {
            !same_shape || self.on_row_shown(line, held)
        };
        // Its row is kept for a block that shows its source until it is
        // drawn again; of one that is gone it says nothing.
        let drawn = self
            .drawn_row()
            .or(was_drawn.filter(|was| self.as_drawn(was.row) == Some(*was)));
        let gone = was_drawn.is_some() && drawn.is_none();
        let now = (!counts || gone).then(|| self.held_place(line)).flatten();
        let held = match now {
            Some(now) if gone => now,
            // The character's row, on the row of the screen it had before,
            // or has where the screen stayed.
            Some(now) if on_character => Held { screen_row, ..now },
            // The row counted, with its own text.
            Some(now) if now.row == held.row => Held {
                at: now.at,
                within: now.within,
                ..held
            },
            _ if on_character => Held {
                at: self.offset_in(line, offset).unwrap_or(held.at),
                screen_row,
                ..held
            },
            _ => held,
        };
        let held = Held {
            drawn,
            column: self.column,
            on_character,
            hscroll,
            ..held
        };
        let place = HeldPlace {
            held,
            line,
            offset,
            typed: false,
            left: None,
            begins_at: None,
            switched: false,
        };
        self.held = Some((self.anchor(), place));
        place
    }

    /// The row at the top of the screen when `held`, counted from source
    /// line `line`, was on its row of it.
    fn top_held(&mut self, line: usize, held: Held) -> usize {
        let above = held.row - held.screen_row.cast_signed();
        self.row_started(line).saturating_add_signed(above)
    }

    /// Takes the column cursor off and leaves the view on the place it
    /// shows: the cursor is the row with the text the column cursor was
    /// on, also in the next new layout. On a row that draws none it is at
    /// the start of the line the column cursor was on.
    pub(crate) fn end_column(&mut self) {
        let Some(at) = self.column_place() else {
            return;
        };
        let place = self.place_to_keep(None);
        self.column = None;
        let Some(mut place) = place else { return };
        place.held.column = None;
        if !place.held.on_character {
            place.offset = Some(at.offset);
            place.held.shown = at.line.cast_signed() - place.line.cast_signed();
        }
        self.placed = place.offset.map(|offset| (self.global_cursor(), offset));
        self.held = Some((self.anchor(), place));
    }

    /// How far into source line `line` the text at `offset` is, in bytes.
    pub(crate) fn offset_in(&self, line: usize, offset: Option<usize>) -> Option<usize> {
        let start = self.text.as_ref()?.line_text(line)?.start;
        Some(offset?.saturating_sub(start))
    }

    /// Whether the text of `held`, counted from source line `line`, is on
    /// the cursor's row.
    fn on_row_shown(&self, line: usize, held: Held) -> bool {
        let start = |row: usize| self.line_source(row).map(|shown| shown.bytes.start);
        let text = self.text.as_ref().and_then(|text| text.line_text(line));
        let shown = line.saturating_add_signed(held.shown);
        text.and_then(|text| self.lines()?.showing(shown, text.start + held.at))
            .is_some_and(|row| start(row) == start(self.cursor))
    }

    /// Scrolls to `offset` sideways without a new layout: the place held
    /// is the same.
    pub(crate) fn scroll_held(&mut self, offset: usize) {
        let standing = self.standing();
        self.hscroll = offset;
        if let Some(mut place) = standing {
            place.held.hscroll = offset;
            self.held = Some((self.anchor(), place));
        }
    }

    /// The place the cursor holds on the screen and from source line
    /// `line`, to be kept over a new layout ([`Self::show_held`]); `None`
    /// without a layout.
    pub(crate) fn held_place(&mut self, line: usize) -> Option<Held> {
        let shown = self.cursor_source_line()?;
        let cursor = self.global_cursor();
        let starts = |row: usize| self.line_source(row).map(|shown| shown.bytes.start);
        let start = starts(self.cursor)?;
        let character = self.column_place().filter(|place| place.drawn);
        let text = character
            .map(|place| place.offset)
            .or(self.placed_in_row())
            .unwrap_or(start);
        let above = (0..self.cursor).rev();
        let within = above.take_while(|&row| starts(row) == Some(text)).count();
        let line_start = self.text.as_ref().and_then(|text| text.line_text(line));
        let screen_row = self.cursor.saturating_sub(self.top);
        let first = self.row_started(line);
        Some(Held {
            row: cursor.cast_signed() - first.cast_signed(),
            of_record: self.cursor_is_of_record(),
            at: text.saturating_sub(line_start.map_or(text, |line| line.start)),
            within,
            drawn: self.drawn_row(),
            shape: self.shape(),
            shown: shown.cast_signed() - line.cast_signed(),
            screen_row,
            left_at: self.cursor_left().then(|| {
                let cursor = self.global_cursor().cast_signed();
                cursor - self.global_top().cast_signed()
            }),
            column: self.column,
            on_character: character.is_some(),
            hscroll: self.hscroll,
        })
    }

    /// The row of a drawing the cursor is on; `None` on any other.
    fn drawn_row(&self) -> Option<DrawnRow> {
        let rows = drawing_rows(&self.layout, self.cursor)?;
        self.as_drawn(self.cursor - rows.start)
    }

    /// Row `row`, from 0, of the drawing of what the cursor is on, drawn now or
    /// not; `None` on what is never drawn.
    pub(crate) fn as_drawn(&self, row: usize) -> Option<DrawnRow> {
        let (_, of) = self.drawable_at_cursor()?;
        Some(DrawnRow { row, of })
    }

    /// Global line `row`, or when it is of a drawing the row `drawn` of that,
    /// as far as it has so many: which of its rows shows a place in
    /// the code cannot be told from the source.
    pub(crate) fn row_in_drawing(&self, row: usize, drawn: Option<DrawnRow>) -> usize {
        let at = row.checked_sub(self.base);
        let rows = at.and_then(|at| drawing_rows(&self.layout, at));
        rows.map_or(row, |rows| {
            self.base + (rows.start + drawn.map_or(0, |drawn| drawn.row)).min(rows.end - 1)
        })
    }

    /// Puts the cursor on the row of source line `line` that `held` has it
    /// on, on the same row of the screen where the document allows it;
    /// the cursor is never moved to fit the top. `offset` is the one the
    /// cursor is placed at, the column cursor's character when it is on
    /// one. Returns whether the line has the row counted; else the cursor
    /// is on the nearest it has.
    pub(crate) fn show_held(
        &mut self,
        line: usize,
        offset: Option<usize>,
        held: Held,
        rows: usize,
    ) -> bool {
        let shown = line.saturating_add_signed(held.shown);
        let source = |line| self.text.as_ref().and_then(|text| text.line_text(line));
        let text = source(line).map(|start| {
            let end = source(shown).map_or(start.end, |shown| shown.end);
            let at = offset.filter(|_| held.on_character);
            at.unwrap_or(start.start + held.at)
                .min(end.max(start.start))
        });
        let start = source(shown).map(|text| text.start);
        // A layout with no rows (the directory pane's view while the pane
        // is closed) has no row to find a character in; the place is
        // still kept, to be shown when there are rows again.
        let other_rows = held.shape != self.shape() && (held.row > 0 || held.at > 0);
        // The rows of a table row above the one that its line starts on are
        // not blank ones to count.
        let above = held.row < 0 && held.of_record;
        let by_text = (other_rows || above) && held.shown >= 0 && !self.layout.lines.is_empty();
        let (cursor, has_row) = match text.filter(|_| by_text && (held.row >= 0 || above)) {
            Some(text) => {
                let row = self.row_of_text(shown, text, held.within, held.on_character);
                (row, true)
            }
            None => {
                let first = self.row_starting(line);
                let at = first - self.base;
                let has_none = |lines: Lines<'_>| lines.is_beside_blank(at, line);
                // The row of a drawing is none of the line's own, nor is that
                // of another line, where this one is blank now and has none.
                let none = held.drawn.is_some() || self.lines().is_some_and(has_none);
                let below = if none { 0 } else { held.row };
                let row = self.row_of_line(first, line, below);
                (row, row == first.saturating_add_signed(below))
            }
        };
        let cursor = self.row_in_drawing(cursor, held.drawn);
        self.hscroll = self.hscroll_within(self.hscroll);
        self.away = held.left_at.is_some();
        self.settle_at(held.top_for(cursor, held.screen_row, rows), cursor, rows);
        self.away = held.left_at.is_some();
        let placed = if held.shown == 0 { offset } else { start };
        let cursor = self.global_cursor();
        self.placed = placed.map(|offset| (cursor, offset));
        let of_record = self.cursor_is_of_record();
        if (by_text || of_record) && self.cursor_source_line() != Some(shown) {
            // The row starts on a line before: the text says which.
            self.placed = text.map(|text| (cursor, text));
        }
        has_row
    }

    /// Has the offset the cursor was placed at, if any, at the start of
    /// source line `line`, which the reader goes to: the row may be the
    /// one the cursor is on already, for another offset of the line.
    pub(crate) fn place_at_start_of(&mut self, line: usize) {
        let start = self.text.as_ref().and_then(|text| text.line_text(line));
        if let (Some((_, offset)), Some(start)) = (&mut self.placed, start) {
            *offset = start.start;
        }
    }

    /// Has the cursor, which a motion put on the row of a table that shows
    /// source line `line`, on that line also where the row starts with one
    /// before it. A paragraph's row goes by the line it starts with.
    pub(crate) fn place_on_line_of_row(&mut self, line: usize) {
        if !self.cursor_is_of_record() || self.cursor_source_line() == Some(line) {
            return;
        }
        let start = self.text.as_ref().and_then(|text| text.line_text(line));
        self.placed = start.map(|text| (self.global_cursor(), text.start));
    }

    /// [`Self::place_on_line_of_row`] for a line named by its number, whose
    /// row is the one of [`DocView::locate_named`]: a blank line without a row
    /// has that of another, and the cursor is on what that shows.
    pub(crate) fn place_on_named(&mut self, line: usize) {
        if self.is_beside_blank(line) {
            self.placed = None;
        } else {
            self.place_on_line_of_row(line);
        }
    }

    /// Whether the cursor is on a line of a table row, the rule left out.
    pub(crate) fn cursor_is_of_record(&self) -> bool {
        self.lines()
            .is_some_and(|lines| lines.is_of_record(self.cursor))
    }

    /// Has the cursor placed at the start of the last source line its row
    /// shows, when the row starts on a line before it (joined lines);
    /// else at no offset of the row.
    pub(crate) fn place_at_last_line_shown(&mut self) {
        let shown = self.layout.map.units(self.cursor).map(|unit| unit.offset);
        let start = shown.max().zip(self.text.as_ref()).and_then(|(at, text)| {
            let line = text.line_of(at..at);
            (line > self.line_source(self.cursor)?.line).then(|| text.line_text(line))?
        });
        self.placed = start.map(|line| (self.global_cursor(), line.start));
    }

    /// The offset the cursor was placed at ([`DocView::placed`]), while
    /// the cursor's row shows it.
    pub(crate) fn placed_in_row(&self) -> Option<usize> {
        let (global, offset) = self.placed?;
        let here = global == self.global_cursor() && self.lines()?.holds(self.cursor, offset);
        here.then_some(offset)
    }
}
