//! Moving the column cursor: the targets `char`, `word`, `word_end`,
//! `row`, `line_start`, `line_end`, `find` and `till` of `view.goto`.
//!
//! The cursor moves over the places of the layout ([`crate::column`]),
//! in the order they are drawn: along a layout line, then to the next
//! line that has a place, so a blank line, a rule and a frame row are
//! stepped over (`row` is the exception: it stops on blank lines), and
//! markup that is not drawn, a gutter and a table's bars are never
//! stepped on. A motion reads the layout lines it crosses and no others,
//! and of a run of table rows without text only its ends.
//!
//! * **What a place shows** is the character drawn in its first cell,
//!   read from the line's runs: it is what `find` and `till` compare
//!   with and what makes a word, so an entity counts as the character
//!   it is drawn as.
//! * **Words.** A run of alphanumeric characters and `_` is a word
//!   ([`is_word_char`], as a double click has it), a run of other
//!   characters that are not spaces is one too, and spaces separate.
//!   Two places next to one another are of one word when they are of
//!   one kind and nothing lies between them: on one layout line no
//!   column (the padding and the bar between two cells of a table do),
//!   on two no white space in the source (a word too long for a row is
//!   one word; two words wrapped at their space are two).
//! * **The row.** `line_start`, `line_end`, `find` and `till` stay on
//!   the row the cursor is drawn on: a line, when selecting, is a row
//!   as drawn (`docs/decisions.md`, P48), whatever piece of a source
//!   line or of two joined ones it shows.
//! * **Rows.** `row` goes to the row drawn below or above that the
//!   cursor may stand on ([`DocView::stands`]): one with a place, or
//!   an empty line, every blank line of the layout included (P53); a
//!   frame row and a rule are stepped over. The
//!   cursor keeps its sticky column, so it is on the place of the new
//!   row at that column ([`DocView::column_place`]).
//! * **Nowhere to go.** A motion that finds no place leaves the cursor
//!   where it is and is no error; `char`, `word`, `word_end` and `row`
//!   with a count go as far as there is, `find` and `till` only to the
//!   occurrence asked for. From a line with no place `char`, `word` and
//!   `word_end` go on to the nearest line that has one; `line_start`,
//!   `line_end`, `find` and `till` stay.
//! * **Afterwards** the cursor's offset is that of the place it landed
//!   on, which is its sticky column too (`row` keeps the one it had),
//!   and the viewport is scrolled only when the cursor's row would be
//!   outside it, and then by what brings that row to its nearest edge:
//!   in the mode the cursor moves and the text stays.
//! * **The window.** A motion counts layout lines over the whole
//!   document: a line it reaches that the window does not hold slides
//!   the window to it ([`DocView::reach`]), so a motion across the
//!   window's edge lands where it lands in the whole layout, and the
//!   window is put around the screen again when it has landed.
//! * **Rows of a table without text** have no place, and there may be very
//!   many of them. In a table that is cut into pieces a motion from place to
//!   place does not go over their lines but from the first of them to the last
//!   ([`DocView::over_rows_without_text`]), and on from there: the window
//!   slides to the next row with text, or to the line after the table, or not
//!   at all where the document ends. `row` stops on each of them.
//! * **In the record view** the lines are the record's lines drawn and
//!   the places their value places ([`crate::record::value_places`]):
//!   a label, the separator and the padding are stepped over as a
//!   table's bars are, two places on lines of two fields are never of
//!   one word, and a motion stops at the first and the last line
//!   drawn. It moves neither the cursor line nor the viewport: the row
//!   shown stays.

use std::sync::Arc;

use pathlamp_core::command::Error;
use pathlamp_layout::{Line, LineUnit};
use ratatui::text::Span;
use unicode_segmentation::UnicodeSegmentation;

use crate::column::Place;
use crate::motion::Direction;
use crate::record::value_places;
use crate::selection::is_word_char;
use crate::view::{DocView, RecordRow};

/// Which way a motion goes and how many times.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Steps {
    forward: bool,
    count: u64,
}

impl Steps {
    /// `count` steps in `direction`; a negative count goes the other
    /// way, as it does for the block and heading motions.
    pub(crate) fn new(direction: Direction, count: i64) -> Self {
        Steps {
            forward: matches!(direction, Direction::Next) == (count >= 0),
            count: count.unsigned_abs(),
        }
    }

    /// Where `once` lands when it is done `count` times, or as many
    /// times as it lands anywhere; `None` when it never does.
    fn repeat<T>(self, mut once: impl FnMut() -> Option<T>) -> Option<T> {
        (0..self.count).map_while(|_| once()).last()
    }
}

/// A motion of the column cursor.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ColumnMotion {
    /// To the next or previous place.
    Char(Steps),
    /// To the start of the next or previous word.
    Word(Steps),
    /// To the end of this or the next word, or of the previous one.
    WordEnd(Steps),
    /// To the first place of the row.
    LineStart,
    /// To the last place of the row.
    LineEnd,
    /// Onto an occurrence of the character on the row.
    Find(char, Steps),
    /// To the place just before an occurrence of the character.
    Till(char, Steps),
}

/// A place and what it shows.
#[derive(Debug, Clone, Copy)]
struct Spot {
    /// The layout line, counted over the whole document.
    index: usize,
    unit: LineUnit,
    /// The character drawn in the place's first cell; `None` for a picture
    /// within the line.
    shown: Option<char>,
}

/// What a character is to the word motions.
#[derive(PartialEq, Eq)]
enum Kind {
    Space,
    Word,
    Other,
}

/// A picture is a word, or a part of the one it is in.
fn kind(shown: Option<char>) -> Kind {
    let Some(c) = shown else {
        return Kind::Word;
    };
    if c.is_whitespace() {
        Kind::Space
    } else if is_word_char(c) {
        Kind::Word
    } else {
        Kind::Other
    }
}

/// `places` of `line`, the layout line `index`, in column order, each
/// with the character the line draws at its column.
fn spots_of(line: &Line, places: impl Iterator<Item = LineUnit>, index: usize) -> Vec<Spot> {
    let mut col = 0;
    let mut drawn = line
        .runs
        .iter()
        .flat_map(|run| run.text.graphemes(true))
        .filter_map(|cluster| {
            let at = col;
            col += Span::raw(cluster).width();
            (col > at).then_some((at, cluster))
        });
    places
        .filter_map(|unit| {
            let (_, cluster) = drawn.find(|&(at, _)| at == unit.col)?;
            let is_picture = line.inline.iter().any(|picture| picture.col == unit.col);
            let shown = cluster.chars().next().filter(|_| !is_picture);
            Some(Spot { index, unit, shown })
        })
        .collect()
}

/// The record a walk goes over, and how many of its lines are drawn.
struct Record {
    record: Arc<RecordRow>,
    drawn: usize,
}

impl Record {
    /// The value places of record line `index`, none past the lines
    /// drawn.
    fn spots(&self, index: usize) -> Vec<Spot> {
        let layout = &self.record.layout;
        if index >= self.drawn {
            return Vec::new();
        }
        spots_of(&layout.lines[index], value_places(layout, index), index)
    }

    /// Whether record lines `a` and `b` show one field: a field's lines
    /// all end their source where its cell does.
    fn one_field(&self, a: usize, b: usize) -> bool {
        let lines = &self.record.layout.lines;
        lines[a].source.end.offset == lines[b].source.end.offset
    }
}

impl DocView {
    /// The places of global layout line `index` in column order, each
    /// with the character the line draws at its column; the window
    /// slides to the line if it does not hold it.
    fn spots(&mut self, index: usize) -> Vec<Spot> {
        let Some(local) = self.reach(index) else {
            return Vec::new();
        };
        spots_of(&self.layout.lines[local], self.places(local), index)
    }

    /// Whether two places, `first` drawn before `second` with no place
    /// between them, are of one word (see the module docs).
    fn one_word(&self, first: Spot, second: Spot) -> bool {
        let same = kind(first.shown) == kind(second.shown);
        let apart = if first.index == second.index {
            first.unit.col + first.unit.width != second.unit.col
        } else {
            let (low, high) = (
                first.unit.offset.min(second.unit.offset),
                first.unit.offset.max(second.unit.offset),
            );
            self.text
                .as_ref()
                .and_then(|source| source.text().get(low..high))
                .is_none_or(|between| between.contains(char::is_whitespace))
        };
        same && kind(first.shown) != Kind::Space && !apart
    }

    /// Where the column cursor stands. Error 1002 (view.no_column)
    /// while it is off.
    fn column_on_place(&self) -> Result<Place, Error> {
        self.column_place().ok_or_else(|| {
            Error::nothing_to_do(
                "view.no_column",
                "the column cursor is off: `view.column` turns it on",
            )
        })
    }

    /// Moves the column cursor by `motion` and scrolls the viewport of
    /// `rows` rows only if its row would be outside it. A motion with
    /// nowhere to go moves nothing. Error 1002 (view.no_column) while
    /// the column cursor is off.
    pub(crate) fn move_column(&mut self, motion: ColumnMotion, rows: usize) -> Result<(), Error> {
        let place = self.column_on_place()?;
        if let Some(found) = self.settle_in_record() {
            let drawn = found.record.layout.lines.len().min(rows);
            let record = Record {
                record: found.record,
                drawn,
            };
            let mut walk = Walk::in_record(self, record, found.line, found.unit.offset);
            if let Some(spot) = walk.go(motion) {
                self.column = Some(spot.unit.offset);
                self.record_line = Some((found.key, spot.index));
            }
            return Ok(());
        }
        let (top, cursor) = (self.global_top(), self.global_cursor());
        let landed = Walk::start(self, place.offset).go(motion);
        match landed {
            Some(spot) => {
                self.column = Some(spot.unit.offset);
                self.reveal_at(top, spot.index, rows, 0);
            }
            None => self.place(top, cursor),
        }
        Ok(())
    }

    /// Moves the column cursor `steps` rows it may stand on down or up,
    /// or as many as there are, and scrolls the viewport of `rows` rows
    /// only if its row would be outside it. The offset kept stays, and
    /// with it the sticky column. Error 1002 (view.no_column) while the
    /// column cursor is off.
    pub(crate) fn move_rows(&mut self, steps: Steps, rows: usize) -> Result<(), Error> {
        self.column_on_place()?;
        if let Some(found) = self.settle_in_record() {
            let layout = &found.record.layout;
            let drawn = layout.lines.len().min(rows);
            let stands = |index: &usize| value_places(layout, *index).next().is_some();
            let mut at = found.line;
            let landed = steps.repeat(|| {
                let found = if steps.forward {
                    (at + 1..drawn).find(stands)
                } else {
                    (0..at).rev().find(stands)
                }?;
                at = found;
                Some(found)
            });
            if let Some(line) = landed {
                self.record_line = Some((found.key, line));
            }
            return Ok(());
        }
        let (top, cursor) = (self.global_top(), self.global_cursor());
        let mut at = cursor;
        let landed = steps.repeat(|| {
            let found = self.row_from(at, steps.forward)?;
            at = found;
            Some(found)
        });
        match landed {
            Some(index) => self.reveal_at(top, index, rows, 0),
            None => self.place(top, cursor),
        }
        Ok(())
    }

    /// The nearest global layout line after `from` (`forward`) or before
    /// it that the column cursor may stand on ([`DocView::stands`]),
    /// sliding the window over the lines between; `None` when there is
    /// none.
    fn row_from(&mut self, from: usize, forward: bool) -> Option<usize> {
        let mut index = from;
        loop {
            index = if forward {
                index.checked_add(1)?
            } else {
                index.checked_sub(1)?
            };
            let local = self.reach(index)?;
            if self.stands(local) {
                return Some(index);
            }
        }
    }
}

/// A walk over the places of a view, from the column cursor. It slides
/// the view's window as it goes: its lines are global.
struct Walk<'a> {
    view: &'a mut DocView,
    /// The record the walk goes over instead of the view's layout, in
    /// the record view.
    record: Option<Record>,
    /// The layout line the walk is on, counted over the whole document.
    index: usize,
    /// The places of that line; none on a line that has no place.
    row: Vec<Spot>,
    /// Where the walk is in `row`.
    at: usize,
}

impl<'a> Walk<'a> {
    /// A walk that starts on the place of the cursor line that shows
    /// `offset`, or on the cursor line itself when it has no place.
    fn start(view: &'a mut DocView, offset: usize) -> Self {
        let index = view.global_cursor();
        let row = view.spots(index);
        let at = row.iter().position(|spot| spot.unit.offset == offset);
        Walk {
            view,
            record: None,
            index,
            row,
            at: at.unwrap_or(0),
        }
    }

    /// A walk over `record`'s lines drawn that starts on the value place
    /// of record line `index` that shows `offset`.
    fn in_record(view: &'a mut DocView, record: Record, index: usize, offset: usize) -> Self {
        let row = record.spots(index);
        let at = row.iter().position(|spot| spot.unit.offset == offset);
        Walk {
            view,
            record: Some(record),
            index,
            row,
            at: at.unwrap_or(0),
        }
    }

    /// Where `motion` takes the walk; `None` when it has nowhere to go.
    fn go(&mut self, motion: ColumnMotion) -> Option<Spot> {
        match motion {
            ColumnMotion::Char(steps) => steps.repeat(|| self.step(steps.forward)),
            ColumnMotion::Word(steps) if steps.forward => steps.repeat(|| self.word_edge(true)),
            ColumnMotion::Word(steps) => steps.repeat(|| self.far_edge(false)),
            ColumnMotion::WordEnd(steps) if steps.forward => steps.repeat(|| self.far_edge(true)),
            ColumnMotion::WordEnd(steps) => steps.repeat(|| self.word_edge(false)),
            ColumnMotion::LineStart => self.row_edge(false),
            ColumnMotion::LineEnd => self.row_edge(true),
            ColumnMotion::Find(c, steps) => self.occurrence(c, steps).map(|(on, _)| on),
            ColumnMotion::Till(c, steps) => self.occurrence(c, steps).map(|(_, by)| by),
        }
    }

    /// The places of line `index`: the view's global layout line, or
    /// the record's line; and whether there are no lines past it.
    fn spots(&mut self, index: usize) -> (Vec<Spot>, bool) {
        match &self.record {
            Some(record) => (record.spots(index), index >= record.drawn),
            None => {
                let row = self.view.spots(index);
                let past = row.is_empty() && self.view.lines_upto(index) <= index;
                (row, past)
            }
        }
    }

    /// The place the walk is on; `None` on a line that has no place.
    fn here(&self) -> Option<Spot> {
        self.row.get(self.at).copied()
    }

    /// Goes to the next place of the row (`forward`) or the previous
    /// one. `None`, and the walk stays, at the row's end.
    fn along(&mut self, forward: bool) -> Option<Spot> {
        let at = if forward {
            self.at.checked_add(1)
        } else {
            self.at.checked_sub(1)
        }?;
        let spot = *self.row.get(at)?;
        self.at = at;
        Some(spot)
    }

    /// Goes to the next place (`forward`) or the previous one: on the
    /// line, or else the first of the nearest line after it that has
    /// one, or the last of the nearest before it. `None`, and the walk
    /// stays, when there is none.
    fn step(&mut self, forward: bool) -> Option<Spot> {
        if let Some(spot) = self.along(forward) {
            return Some(spot);
        }
        let mut index = self.index;
        loop {
            index = if forward {
                index.checked_add(1)?
            } else {
                index.checked_sub(1)?
            };
            let (row, past) = self.spots(index);
            if past {
                return None;
            }
            if let Some(last) = row.len().checked_sub(1) {
                self.at = if forward { 0 } else { last };
                self.index = index;
                self.row = row;
                return self.here();
            }
            if self.record.is_none() {
                index = self.view.over_rows_without_text(index, forward);
            }
        }
    }

    /// Whether `from` and `to`, the place the walk came to from it, are
    /// of one word.
    fn one_word(&self, from: Spot, to: Spot, forward: bool) -> bool {
        let fields = self
            .record
            .as_ref()
            .is_some_and(|record| !record.one_field(from.index, to.index));
        if fields {
            false
        } else if forward {
            self.view.one_word(from, to)
        } else {
            self.view.one_word(to, from)
        }
    }

    /// Goes to the nearest edge of a word that faces the walk: the
    /// start of the next word (`forward`), or the end of the previous
    /// one. `None` when there is no word that way.
    fn word_edge(&mut self, forward: bool) -> Option<Spot> {
        let mut from = self.here();
        loop {
            let to = self.step(forward)?;
            let inside = from.is_some_and(|from| self.one_word(from, to, forward));
            if kind(to.shown) != Kind::Space && !inside {
                return Some(to);
            }
            from = Some(to);
        }
    }

    /// Goes to the far edge of the word the next place is in, over the
    /// spaces before it: the end of this word or the next (`forward`),
    /// or the start of this word or the previous. `None` when there is
    /// no word that way.
    fn far_edge(&mut self, forward: bool) -> Option<Spot> {
        let mut edge = self.step(forward)?;
        while kind(edge.shown) == Kind::Space {
            edge = self.step(forward)?;
        }
        while let Some(to) = self.step(forward) {
            if !self.one_word(edge, to, forward) {
                self.step(!forward);
                break;
            }
            edge = to;
        }
        Some(edge)
    }

    /// Goes to the last place of the row (`forward`) or the first.
    /// `None` on a line that has no place.
    fn row_edge(&mut self, forward: bool) -> Option<Spot> {
        let last = self.row.len().checked_sub(1)?;
        self.at = if forward { last } else { 0 };
        self.here()
    }

    /// Looks for the `steps.count`th place of the row after the walk's
    /// (`steps.forward`), or before it, that shows `c`: that place, and
    /// the one the walk came to it from. `None` when there are not that
    /// many, and on a line that has no place.
    fn occurrence(&mut self, c: char, steps: Steps) -> Option<(Spot, Spot)> {
        let mut from = self.here()?;
        let mut left = steps.count.checked_sub(1)?;
        loop {
            let to = self.along(steps.forward)?;
            if to.shown == Some(c) {
                match left.checked_sub(1) {
                    Some(fewer) => left = fewer,
                    None => return Some((to, from)),
                }
            }
            from = to;
        }
    }
}
