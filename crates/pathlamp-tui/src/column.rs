//! The column cursor: `view.column`, where the cursor stands, and its
//! highlight.
//!
//! The column cursor is one character of the cursor line. Like the
//! selection it lives in source positions: the view keeps the source
//! offset it was last placed at ([`DocView::column`]), the start of a
//! unit the layout draws, and layout's position map says which cells
//! show it. So it is never on a gutter, a frame, a table's separator or
//! the space after a line, which show no source, nor on markup that is
//! not drawn.
//!
//! * **Places.** The cursor stands on a unit of the position map that is
//!   at least one cell wide, on a line that does not draw markup only
//!   ([`markup_only`]) and is not all rule: the cells of the top and
//!   the bottom of a code block's frame show the fence and those of a
//!   thematic break its dashes, and that is no text.
//! * **Sticky column.** The display column of the place the cursor was
//!   last put at is its column. When the cursor line moves, the cursor
//!   is on the unit of the new line at that column, or the nearest one
//!   left of it, or the first one: [`DocView::column_place`] reads it
//!   from the offset kept, the layout and the cursor line, so nothing
//!   has to follow the motions, and coming back to the line the cursor
//!   was put on finds it where it was. Laid out at another width the
//!   offset is the same character, at whatever column it has then.
//! * **Nothing drawn.** A line with no place (an empty line, a rule, a
//!   frame row) has no column: the cursor is at the start of its source
//!   line, column 1. On an empty line ([`DocView::empty_row`]), which
//!   is every blank line of the layout (P53) and the empty line of a
//!   code block or a quote, one cell is drawn as the cursor, where the
//!   line's text would start ([`DocView::empty_col`]), so that the
//!   cursor is seen wherever the motion by rows puts it; on a rule and
//!   a frame row, which that motion steps over, none is.
//! * **Columns** are counted in characters (Unicode scalar values) of
//!   the source line, from 1, as the selection counts them.
//!
//! * **The cursor mode** is the column cursor on while the document
//!   has the focus: the key context is `cursor` then
//!   ([`crate::selection::apply`]), `sel.start` anchors at the cursor
//!   (and turns it on if it is off, so it enters the mode too) and its
//!   motions move the selection's free end. It is left, the
//!   cursor off and the selection ended, by `view.column enabled=false`,
//!   by `sel.yank target=selection` once the text is copied, by a jump
//!   ([`crate::view::follow`]), and when a pane takes the focus
//!   ([`leave_unfocused`]). A search within the document keeps it
//!   ([`crate::search_mode`]), and so does a prompt that is open: its
//!   keys are its own, and what is run from it, or accepted in it, does
//!   to the mode what it does without a prompt. Left by anything but a
//!   jump, it leaves the session on its character
//!   ([`crate::view::Position::same_place`]), which a copy puts at the start
//!   of the selection first ([`crate::yank`]).
//!
//! * **In the record view** (`view.record`) it stands on the record's
//!   values only and is drawn on the record's cells: see
//!   [`crate::record`].
//!
//! The cursor belongs to the view that shows the session's current
//! document ([`ViewState::active`]), as the cursor line does; it is
//! drawn in the document area only, on the document or on the record
//! shown in its place.

use std::cmp::Ordering;
use std::ops::Range;

use pathlamp_core::command::{
    CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability,
};
use pathlamp_core::{Document, highlight_starting_in, highlight_starting_in_any};
use pathlamp_layout::{Layout, Line, LineUnit};
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::inline_pictures::column_at;
use crate::mouse::markup_only;
use crate::style::{cell_style, overlaid, theme_style};
use crate::view::{DocView, ViewState, run_width};
use crate::window::drawing_rows;

/// Where the column cursor stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    /// The source line, from 1.
    pub(crate) line: usize,
    /// The column on it, from 1, in characters.
    pub(crate) col: usize,
    /// The source offset: the start of the unit the cursor is on, or of
    /// the source line when the cursor line draws nothing.
    pub(crate) offset: usize,
    /// Whether the cursor is on a unit, which is drawn.
    pub(crate) drawn: bool,
}

/// The places of line `index` of `layout`, in column order: the units a
/// column cursor may stand on. A line that draws markup only has none,
/// and neither has a line that is all rule (a thematic break), whose
/// cells show the markup it stands for.
pub(crate) fn places_in(layout: &Layout, index: usize) -> impl Iterator<Item = LineUnit> + '_ {
    let text = layout
        .lines
        .get(index)
        .is_some_and(|line| !markup_only(line) && line.runs.iter().any(|run| run.class != "rule"));
    layout
        .map
        .units(index)
        .filter(move |unit| text && unit.width > 0)
}

/// The id and the source of the block of `document` with no blocks in it
/// that the offset `at` is in, at any depth; `None` in the space between two. The blocks are in
/// the order of the source, so a few of each level are looked at.
pub(crate) fn block_at(document: &Document, at: usize) -> Option<(&str, Range<usize>)> {
    let mut blocks = &document.blocks;
    loop {
        let after = blocks.partition_point(|block| block.source.start.offset <= at);
        let block = &blocks[after.checked_sub(1)?];
        let source = block.source.start.offset..block.source.end.offset;
        let within = at < source.end || at == source.start;
        if !within || block.children.is_empty() {
            return within.then_some((block.id.as_str(), source));
        }
        blocks = &block.children;
    }
}

impl DocView {
    /// The places of layout line `index`, in column order
    /// ([`places_in`]).
    pub(crate) fn places(&self, index: usize) -> impl Iterator<Item = LineUnit> + '_ {
        places_in(&self.layout, index)
    }

    /// Whether layout line `index` is an empty line: it has no place and
    /// is no frame row and no rule, and it either has no runs at all (a
    /// blank line of the layout, whether it stands for an empty source
    /// line or is put there between two blocks) or no other line shows
    /// the source line it stands for ([`DocView::stands_for`]): the
    /// empty line of a code block or of a quote.
    pub(crate) fn empty_row(&self, index: usize) -> bool {
        self.without_text(index)
            .is_some_and(|line| line.runs.is_empty() || !self.drawn_below(index))
    }

    /// Layout line `index` when it has no place and is no frame row and no
    /// rule.
    fn without_text(&self, index: usize) -> Option<&Line> {
        let line = self.layout.lines.get(index)?;
        let rule = !line.runs.is_empty() && line.runs.iter().all(|run| run.class == "rule");
        let marks = markup_only(line) || rule;
        (!marks && self.places(index).next().is_none()).then_some(line)
    }

    /// Whether layout line `index` is a spacer: a blank line the layout
    /// puts above a block, standing for the start of the source line the
    /// block below shows, and so for no line of its own.
    pub(crate) fn spacer(&self, index: usize) -> bool {
        let blank = self
            .layout
            .lines
            .get(index)
            .is_some_and(|line| line.runs.is_empty());
        blank && self.drawn_below(index)
    }

    /// Where the empty source line starts that layout line `index` shows;
    /// `None` for any other line, and for the space the layout puts between
    /// blocks or above a formatted line, also where it stands for an empty
    /// source line. No other line can show anything of an empty one, so none
    /// but the next is looked at.
    pub(crate) fn empty_line(&self, index: usize) -> Option<usize> {
        let stands_at = |index| {
            self.without_text(index)?;
            Some(self.stands_for(index)?.1)
        };
        let at = stands_at(index)?;
        let source = self.text.as_ref()?;
        let empty = at < source.text().len() && source.line_around(at).is_empty();
        let shown = empty && block_at(self.shown.as_deref()?, at).is_some();
        (shown && stands_at(index + 1) != Some(at)).then_some(at)
    }

    /// Whether a line below layout line `index` shows the source line it
    /// stands for ([`DocView::stands_for`]).
    fn drawn_below(&self, index: usize) -> bool {
        let found = || {
            let end = self.text.as_ref()?.line_end(self.stands_for(index)?.0)?;
            let lines = self.layout.map.drawn_below(index);
            let mut below = lines.filter_map(|i| self.places(i).next());
            Some(below.next().is_some_and(|unit| unit.offset < end))
        };
        found().unwrap_or(false)
    }

    /// The display column the cursor is drawn in on the empty line
    /// `index`. A line that draws nothing has it in its first column.
    /// One that draws its block's bars has it where the nearest line of
    /// the block that has a place starts its text (a code block's lines
    /// start after the frame and the gutter), else after the bars it
    /// starts with (a quote's).
    pub(crate) fn empty_col(&self, index: usize) -> usize {
        let lines = &self.layout.lines;
        let Some(line) = lines.get(index).filter(|line| !line.runs.is_empty()) else {
            return 0;
        };
        let of_block = |i: &usize| lines[*i].block == line.block;
        let map = &self.layout.map;
        let mut above = map.drawn_above(index).take_while(of_block);
        let mut below = map.drawn_below(index).take_while(of_block);
        let col = |i| self.places(i).next().map(|unit| unit.col);
        // Of the records of a long table, that may be outside the window.
        let outside = || self.col_beside_window(index);
        let text = above.find_map(col);
        let text = text.or_else(outside).or_else(|| below.find_map(col));
        text.unwrap_or_else(|| {
            let bars = line
                .runs
                .iter()
                .take_while(|run| matches!(run.class.as_str(), "code.frame" | "quote.bar"));
            bars.map(run_width).sum()
        })
    }

    /// The cell of `buffer` that stands for the text of the empty line
    /// `index` ([`DocView::empty_col`]), where the document starts at column
    /// `left`, `rows` rows from row 0; `None` when it is not on the screen.
    pub(crate) fn empty_cell<'b>(
        &self,
        buffer: &'b mut Buffer,
        left: u16,
        rows: u16,
        index: usize,
    ) -> Option<&'b mut ratatui::buffer::Cell> {
        let y = u16::try_from(index.checked_sub(self.top)?).ok()?;
        let x = u16::try_from(self.empty_col(index)).ok()?;
        let at = (left.saturating_add(x), y);
        (y < rows).then(|| buffer.cell_mut(at)).flatten()
    }

    /// Whether the column cursor may stand on layout line `index`, for
    /// the motion by rows: it has a place, or it is an empty line.
    pub(crate) fn stands(&self, index: usize) -> bool {
        self.places(index).next().is_some() || self.empty_row(index)
    }

    /// The place of layout line `index` at display column `col`, or the
    /// nearest one left of it, or the first one; `None` for a line that
    /// has no place.
    fn place_at(&self, index: usize, col: usize) -> Option<LineUnit> {
        let mut places = self.places(index);
        let first = places.next()?;
        Some(
            places
                .take_while(|unit| unit.col <= col)
                .last()
                .unwrap_or(first),
        )
    }

    /// The display column of the place that shows `offset`, or of the picture
    /// within a line that stands for it; 0 when neither
    /// does (the start of a line that draws nothing). An offset
    /// the window does not hold, where the cursor line was scrolled away
    /// from it, is looked up in its block laid out alone.
    fn sticky(&self, offset: usize) -> usize {
        let col = |layout: &Layout, _| {
            let cell = layout.map.to_cell(offset)?;
            let mut places = places_in(layout, cell.line);
            places
                .find(|unit| unit.offset == offset)
                .map(|unit| unit.col)
                .or_else(|| column_at(layout, offset))
        };
        let found = if self.holds_offset(offset) {
            col(&self.layout, 0..0)
        } else {
            self.aside(offset, col).flatten()
        };
        found.unwrap_or(0)
    }

    /// The source line, from 1, that layout line `index` stands for when
    /// it draws nothing of it (`Source::line_of`), and the offset that
    /// line starts at.
    pub(crate) fn stands_for(&self, index: usize) -> Option<(usize, usize)> {
        let source = self.text.as_ref()?;
        let shown = self.line_source(index)?;
        // The rule of a CSV table stands for no delimiter line, as that of
        // markdown does: it is of the header.
        let line = if self.delimited || self.lines()?.is_of_record(index) {
            shown.line
        } else {
            source.line_of(shown.bytes)
        };
        Some((line, source.line_text(line)?.start))
    }

    /// Where the column cursor is on a cursor line that has no place:
    /// at the start of the source line that layout line stands for
    /// (`Source::line_of`), in column 1.
    fn no_place(&self) -> Place {
        let (line, offset) = self.stands_for(self.cursor).unwrap_or((1, 0));
        Place {
            line,
            col: 1,
            offset,
            drawn: false,
        }
    }

    /// Where the column cursor stands, while it is on: on the place of
    /// the cursor line at the column it was last put at (see the module
    /// docs), or at the start of a line that has no place.
    pub(crate) fn column_place(&self) -> Option<Place> {
        let offset = self.column?;
        if self.record_view().is_some() {
            let found = self.in_record().zip(self.text.as_ref());
            return Some(found.map_or_else(
                || self.no_place(),
                |(found, source)| {
                    let (line, col) = source.line_col(found.unit.offset);
                    Place {
                        line,
                        col,
                        offset: found.unit.offset,
                        drawn: true,
                    }
                },
            ));
        }
        let sticky = self.sticky(offset);
        let place = self
            .place_at(self.cursor, sticky)
            .zip(self.text.as_ref())
            .map(|(unit, source)| {
                let (line, col) = source.line_col(unit.offset);
                Place {
                    line,
                    col,
                    offset: unit.offset,
                    drawn: true,
                }
            });
        Some(place.unwrap_or_else(|| self.no_place()))
    }

    /// The source line, from 1, the cursor is on: the one the column
    /// cursor's character is on while it is on, else the one the
    /// cursor's layout line starts on; 1 while there is no document.
    pub(crate) fn current_line(&self) -> usize {
        self.column_place().map_or_else(
            || self.cursor_source_line().unwrap_or(1),
            |place| place.line,
        )
    }

    /// Turns the column cursor off and ends the selection: what leaving
    /// the cursor mode is. The cursor stays on the text it was on
    /// ([`DocView::end_column`]).
    pub(crate) fn leave_cursor_mode(&mut self) {
        self.end_column();
        self.selection = None;
    }

    /// Turns the column cursor on, on the first place of the cursor
    /// line, or on the search match that starts at the offset `mark`; in
    /// the record view on the record's first value character. One that is
    /// on already stays where it is. Whether it was put on `mark`.
    ///
    /// # Errors
    ///
    /// `1002 view.no_value` in a record that has no value character: the
    /// cursor stays off.
    pub(crate) fn column_on(&mut self, mark: Option<usize>) -> Result<bool, Error> {
        if self.record_without_value() {
            return Err(crate::record::no_value());
        }
        if self.column.is_some() || self.column_to_first_value() {
            return Ok(false);
        }
        if let Some(offset) = self.character_left() {
            self.column = Some(offset);
        } else if let Some(mark) = mark
            && let Some(source) = &self.text
        {
            let (line, col) = source.line_col(mark);
            self.place_column(line, col);
            return Ok(true);
        } else {
            self.column = Some(self.row_start());
        }
        Ok(false)
    }

    /// The offset of the first place of the cursor's row, or without one of
    /// the line the row stands for.
    fn row_start(&self) -> usize {
        let first = self.places(self.cursor).next();
        first.map_or_else(|| self.no_place().offset, |unit| unit.offset)
    }

    /// The bytes in which a search match that the column cursor begins on
    /// starts: the source line the cursor line shows, or a line joined to
    /// it or wrapped from it, as far as it is not above or below the `rows`
    /// rows of the screen. How far it is scrolled sideways does not count.
    /// `None` on the rule under a header, which shows no text to be on.
    fn mark_span(&self, rows: usize) -> Option<Range<usize>> {
        if self.lines()?.is_rule(self.cursor) {
            return None;
        }
        let shown = self.line_source(self.cursor)?;
        let line = self.text.as_ref()?.line_text(shown.line)?;
        let screen = self.source_of(self.top..self.top.saturating_add(rows.max(1)))?;
        let end = line.end.max(shown.bytes.end).min(screen.end);
        Some(line.start.max(screen.start)..end)
    }

    /// The same where the cursor is on a table row, so that it does not leave
    /// its row: what that shows of the source.
    fn mark_pieces(&self) -> Option<Vec<Range<usize>>> {
        let lines = self.lines()?;
        lines
            .is_of_record(self.cursor)
            .then(|| lines.pieces_of_record(self.cursor))
    }

    /// Puts the column cursor on the place that shows character `col`
    /// (from 1) of source line `line` (from 1, a line of the document),
    /// turns it on and moves the cursor line to the layout line of that
    /// place. A character that is not drawn (markup, or one past the end
    /// of the line) is the nearest place of the line, counted in source
    /// characters, and of two as near the one after it; a line with no
    /// place has the cursor at its start, and a blank one without a row at
    /// the start of the row after it, or of the last. The window slides to the line
    /// first, and on to the character when it is in a piece of a long
    /// line the window does not hold with the line's first row: the top
    /// stays on its global line only where the window still holds it, so
    /// a caller that keeps the top reads it before.
    pub(crate) fn place_column(&mut self, line: usize, col: usize) {
        let first = self.locate_revealed(line);
        self.cursor = first - self.base;
        if self.is_beside_blank(line) {
            self.column = Some(self.row_start());
            return;
        }
        let Some((span, target)) = self.character(line, col) else {
            self.column = Some(0);
            return;
        };
        if !self.holds_offset(target) {
            self.hold_offset(target);
        }
        // The line's first row, or the window's when it starts inside
        // the line.
        if let Some((row, offset)) =
            self.nearest_place(first.saturating_sub(self.base), line, &span, target)
        {
            self.cursor = row.unwrap_or(self.cursor);
            self.column = Some(offset);
        }
    }

    /// The row, of those held, that [`Self::place_column`] puts the cursor on;
    /// `None` when the window has to slide for it.
    pub(crate) fn row_of_character(&self, line: usize, col: usize) -> Option<usize> {
        let lines = self.lines()?;
        let first = lines.first_showing(line);
        if lines.is_beside_blank(first, line) {
            return lines.first_from(0..self.layout.lines.len(), line);
        }
        let (span, target) = self.character(line, col)?;
        if !self.holds_offset(target) {
            return None;
        }
        self.nearest_place(first, line, &span, target)?.0
    }

    /// The source of line `line`, and where its character `col` is or, past its
    /// end, that. `None` without a document.
    fn character(&self, line: usize, col: usize) -> Option<(Range<usize>, usize)> {
        let source = self.text.as_ref()?;
        let span = source.line_text(line).unwrap_or(0..0);
        let target = source.text()[span.clone()]
            .char_indices()
            .nth(col.saturating_sub(1))
            .map_or(span.end, |(at, _)| span.start + at);
        Some((span, target))
    }

    /// The place nearest to source `target` of source line `line`, whose text is
    /// `span` and whose first row is `first`: its row and its offset. Without a
    /// place it is the start of the line, and the row that shows it, if that is
    /// of a table.
    fn nearest_place(
        &self,
        first: usize,
        line: usize,
        span: &Range<usize>,
        target: usize,
    ) -> Option<(Option<usize>, usize)> {
        let text = self.text.as_ref()?.text();
        // The layout lines that show the source line follow one another. In a
        // table row it is the one that shows the character.
        let named = self.lines()?.named_in_row(first, target, span);
        let shown = named.as_ref().and_then(|rows| rows.first().copied());
        let rows = named.unwrap_or_else(|| {
            let lines = &self.layout.lines;
            let after = |&index: &usize| lines[index].source.start.line > line;
            (first..(first..lines.len()).find(after).unwrap_or(lines.len())).collect()
        });
        // Of a drawing, whose rows all show the same, the first.
        let rows = rows
            .into_iter()
            .filter(|&index| index == first || !self.is_drawn(index));
        // A character inside a unit is the unit: its start is what the
        // character's cell shows, where markup shows what follows it.
        let map = &self.layout.map;
        let start = map.to_cell(target).and_then(|cell| map.to_source(cell));
        let target = start.map_or(target, |start| start.min(target));
        let (mut before, mut on, mut after) = (None, None, None);
        for index in rows {
            for unit in self.places(index).filter(|u| span.contains(&u.offset)) {
                let found = Some((unit.offset, index));
                match unit.offset.cmp(&target) {
                    Ordering::Less => before = before.max(found),
                    Ordering::Equal => on = found,
                    Ordering::Greater => after = after.min(found).or(found),
                }
            }
        }
        let chars = |from: usize, to: usize| text[from..to].chars().count();
        let nearest = on.or(match (before, after) {
            (Some(b), Some(a)) if chars(b.0, target) < chars(target, a.0) => Some(b),
            (b, a) => a.or(b),
        });
        Some(nearest.map_or((shown, span.start), |(offset, index)| (Some(index), offset)))
    }
}

impl ViewState {
    /// Turns the column cursor on in the active view
    /// ([`DocView::column_on`]).
    fn column_on(&mut self, mark: Option<usize>) -> Result<(), Error> {
        let rows = self.active_rows()?;
        let shown = self.active_mut();
        let (top, before) = (shown.global_top(), shown.global_cursor());
        let marked = shown.column_on(mark)?;
        let mut cursor = shown.global_cursor();
        // A match in a drawing is on each of its rows, and it is put on the
        // first. A cursor on one of them on the screen stays there; else it
        // takes the nearest row of the screen, as in vim.
        if marked {
            let base = shown.base;
            let room = drawing_rows(&shown.layout, cursor - base);
            let stays = (top..top + rows).contains(&before)
                && room.is_some_and(|room| (room.start + base..room.end + base).contains(&before));
            cursor = if stays { before } else { cursor.max(top) };
        }
        // The window slid to the mark: it holds the screen again.
        shown.place(top, cursor);
        Ok(())
    }
}

/// Where the search match starts that the column cursor begins on: of those
/// in the [`DocView::mark_pieces`] or the [`DocView::mark_span`] the one the session is at, else the first.
/// An error, too, when the command is put back until that is known.
fn mark_on(context: &mut Context<'_, ViewState>) -> Result<Option<usize>, Error> {
    let view = context.state_mut();
    let pieces = view.active().mark_pieces();
    let Some(span) = view.active().mark_span(view.active_rows()?) else {
        return Ok(None);
    };
    let info = context.dispatch("session.info", json!({}))?;
    let at = info["location"]["pos"]["offset"].as_u64();
    let at = at.and_then(|offset| usize::try_from(offset).ok());
    match pieces {
        Some(pieces) => highlight_starting_in_any(context.registry_mut(), pieces, at),
        None => highlight_starting_in(context.registry_mut(), span, at),
    }
}

#[derive(Deserialize, JsonSchema)]
struct ColumnParams {
    /// Whether the column cursor is on. Omitted: flips it.
    enabled: Option<bool>,
}

#[derive(Serialize, JsonSchema)]
struct ColumnResult {
    /// Whether the column cursor is on now.
    enabled: bool,
    /// The source line, from 1, the cursor is on; only while it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    /// The cursor's column on that line, from 1, in characters; only
    /// while it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    col: Option<usize>,
    /// The cursor's offset in bytes from the start of the text; only
    /// while it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<usize>,
}

/// Registers `view.column`.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "view.column",
            Layer::View,
            Stability::Unstable,
            "Turns the column cursor on with `enabled` true, off with false, \
             or flips it without. Turned on, it stands on the first \
             character drawn of the cursor line, or where search marks \
             are shown on one that starts on that line: the match the \
             session is at, as after `search.next`, else the first that \
             starts on the screen; in a table row only a match on that row \
             of the screen counts; in the \
             record view (`view.record`) on the first character of the \
             record's first value: there it stands on values only, never \
             on a label or the separator, and its motions move over the \
             record's lines drawn and stop at their ends; in a record with \
             no value character it cannot be turned on, and one that is on \
             is turned off when such a record is shown. One that is on \
             already stays where it is. Turned off, the session's cursor \
             stays on the character it was on, and a selection is cleared as by \
             `sel.clear`. Returns `enabled`, and while it is on the source \
             `line` (from 1), the `col` on it (from 1, in characters) and \
             the `offset` (in bytes of the text) the cursor is on: a line \
             that draws no character has `col` 1 and the offset of its \
             start. Error 1002 (view.no_value) when turned on in a record \
             with no value character, error 1006 (view.no_client) when no \
             client is attached.",
        ),
        |context: &mut Context<'_, ViewState>, p: ColumnParams| {
            let view = context.state_mut();
            view.client_size()?;
            let enabled = p.enabled.unwrap_or(view.active().column.is_none());
            let mark = if enabled { mark_on(context)? } else { None };
            let view = context.state_mut();
            if enabled {
                // The mode begins on the cursor: one the wheel left is
                // shown first.
                view.return_to_cursor();
                view.column_on(mark)?;
            } else {
                view.return_to_cursor();
                view.active_mut().end_column();
                view.area_mut().selection = None;
            }
            let place = view.active().column_place();
            Ok::<_, Error>(ColumnResult {
                enabled,
                line: place.map(|place| place.line),
                col: place.map(|place| place.col),
                offset: place.map(|place| place.offset),
            })
        },
    )
}

/// Leaves the cursor mode when it was in effect and a pane has taken the
/// focus since. A column cursor turned on while a pane had the focus was no
/// mode yet, and stays.
pub(crate) fn leave_unfocused(session: &mut pathlamp_core::Session) {
    let view = view_of(session);
    if view.cursor_applied && view.panes.focused_context().is_some() {
        view.return_to_cursor();
        view.area_mut().leave_cursor_mode();
    }
}

fn view_of(session: &mut pathlamp_core::Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// Draws the column cursor over the document rows already in `buffer`:
/// the document starts at column `left`, `rows` rows from row 0. The
/// cells of the unit the cursor is on get the `cursor` overlay of the
/// theme (reverse) on top of the style they have, and so does the one
/// cell that stands for the cursor on an empty line. A cell that is
/// reversed already, by a search mark or the selection, would not show
/// it: there the cell stays reversed and its underline and its bold are
/// flipped, the bold for a terminal that draws no underline. In the
/// record view the cells are the record's, of the value place the
/// cursor is on ([`DocView::in_record`]).
pub(crate) fn paint(view: &ViewState, buffer: &mut Buffer, left: u16, rows: u16) {
    let area = view.area();
    let Some(place) = area.column_place() else {
        return;
    };
    let overlay = view.theme.resolve("cursor");
    let lit = |cell: &mut ratatui::buffer::Cell| {
        let reversed = cell.modifier.contains(Modifier::REVERSED);
        cell.set_style(cell_style(&overlaid(theme_style(cell), &overlay)));
        if reversed && overlay.reverse {
            cell.modifier
                .toggle(Modifier::BOLD.union(Modifier::UNDERLINED));
        }
    };
    if area.record_view().is_some() {
        // The record is drawn from its first line, unscrolled.
        let Some(found) = area.in_record() else {
            return;
        };
        let y = u16::try_from(found.line).ok().filter(|&y| y < rows);
        let x = u16::try_from(found.unit.col).ok();
        if let Some((x, y)) = x.zip(y) {
            for dx in 0..u16::try_from(found.unit.width).unwrap_or(0) {
                let at = left.saturating_add(x).saturating_add(dx);
                if let Some(cell) = buffer.cell_mut((at, y)) {
                    lit(cell);
                }
            }
        }
    } else if place.drawn {
        // Every row of a drawing shows the same source.
        let shows = |index, offset| {
            let on = index == area.cursor || !area.is_drawn(index);
            (offset == place.offset && on).then_some(())
        };
        crate::search_marks::paint_source(view, buffer, left, rows, shows, |cell, ()| lit(cell));
    } else if area.empty_row(area.cursor)
        && let Some(cell) = area.empty_cell(buffer, left, rows, area.cursor)
    {
        lit(cell);
    }
}
