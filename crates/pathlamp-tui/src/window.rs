//! The window: a view lays out only the pieces of the document near what
//! it shows, and counts layout lines over the whole document all the
//! same.
//!
//! **Pieces.** The window counts in the document's pieces
//! (`pathlamp_layout::Pieces`, [`DocView::pieces`]): its top-level
//! blocks, with a source line longer than `pathlamp_layout::PIECE_BYTES`
//! and a long table cut into several, each laid out and measured on its own
//! (P98). A file
//! of one line of 16 MiB is then a thousand pieces, as a file of a
//! thousand lines is a thousand blocks, and the window holds the few
//! near the screen. The pieces are made when a document is first laid
//! out, and again when the options start or stop formatting it (a
//! formatted line is not cut); [`DocView::blocks`] is their number.
//!
//! **Tables.** A long table at the top level is cut between its rows. Its
//! columns are planned for a width and for the options its cells are
//! measured by, in one pass over them, so with such a table the pieces are
//! made again for another of those ([`DocView::cut_pieces`]), not for a
//! sideways scroll. Records without text have no place of their own in the
//! source, and several pieces of them start at one offset: which piece has
//! a source line ([`DocView::locate`]), an offset
//! ([`DocView::block_of_offset`]) or a row ([`DocView::row_steps_on`]) is
//! told by the number of the row.
//!
//! A [`DocView`] that knows its rows (the document area's, once a client
//! is attached) lays out a **window** of consecutive pieces
//! (`DocView::window`) through `pathlamp_layout::layout_pieces`: the
//! pieces whose lines cover two screens above the screen and three below it
//! (`PLACED`), as far as the document goes. `DocView::layout`
//! holds the window's lines only; `top` and `cursor` stay indices into
//! them, so whatever reads the layout on and near the screen reads it as
//! before. `DocView::base` is the layout line of the whole document the
//! window's first line is: the motions and the reports count in
//! **global** lines, `base` plus a local index, so `view.info`'s `top`,
//! `view.scroll`'s result and `view.cursor`'s `index` are the whole
//! document's numbers (`docs/decisions.md`, P59).
//!
//! On either side the window is bounded in source too, to [`REACH`] bytes, or
//! a piece where that is longer. A piece of a long line that is chopped
//! (wrapping off, or scrolled sideways) is one row, as costly as a screen of
//! wrapped rows, and so is a row of a table of many columns. Ordinary text has
//! far less in some screens.
//!
//! The window slides when what a motion lands on does not have [`SLACK`]
//! beside it, a screen of lines or a part of those bytes: the pieces of the
//! new window that the old one holds are reused, the others laid out, and the
//! pieces beyond the new window dropped. So scrolling lays each piece out once
//! while it stays in the window, and the window slides now and then, not at
//! every line. It is also placed anew once it holds more than [`REACH`] and as
//! much again beside the screen it is asked to show (a window placed around a
//! screen of a long line's pieces is not kept for a screen of the short lines
//! above them). The second [`REACH`] is what a screen nearby wants beside it
//! ([`DocView::near`]). Both are counted in whole pieces, one at least, so
//! going to and fro beside blocks of any size lays each out once.
//!
//! What looks for a line before the screen is known (going to a line or an
//! offset, a walk of the column cursor) says which screen will follow
//! ([`Shown`]): the window is placed for that one, so one motion places it
//! once, also where a screen is longer than [`REACH`].
//!
//! A window may start or end inside a long line. What reads the rows of
//! a source line at the window's edge reads the rest of the line from
//! the pieces beyond it: the gutter does not number a first row that
//! continues a line ([`DocView::window_continues`]), and a row by rows of
//! a selection knows the line goes on ([`DocView::seams`]). Going to a
//! line (`locate`) holds the line's first piece, going to its last row
//! (`locate_last`, `G`) its last.
//!
//! **The height pass** (`pathlamp_layout::heights_pieces`) measures the
//! pieces without laying them out: each piece's height, its first line
//! with text (only for a piece that starts its block, so that a step to
//! the next block does not stop inside a line), its heading starts and
//! its widest line. It is measured as a prefix, on demand: the pieces
//! above the window to know `base`, the pieces to a line a motion needs,
//! all of them only for what needs the whole document (the last line,
//! `G`, the widest line). A measure on to a line takes at least
//! [`CHUNK`] pieces at a time, but stops once their source passes
//! [`SOURCE`] bytes, so a document of a few huge paragraphs measures the
//! pieces the screen needs. It is kept until the width or the options
//! change ([`DocView::lay_out`]); a reweave, the same text with more
//! links woven in, keeps it and measures again only the pieces of the
//! top-level blocks that changed ([`DocView::kept`]).
//!
//! **Beyond the window.** What reads the layout away from the screen
//! slides the window first: the column cursor's motions as they walk
//! over the lines ([`DocView::reach`]), at once over the rows of a table
//! without text ([`DocView::over_rows_without_text`]), a selection's free end put
//! anywhere ([`DocView::hold_offset`]), a column placed on a line far
//! away ([`DocView::locate`]). What only asks about an offset outside
//! the window, the sticky column of a column cursor scrolled away from
//! or the row a selection's anchor is on, is answered from that
//! offset's piece laid out alone ([`DocView::aside`]), not from a wider
//! window. So the window is bounded by the screen whatever the view is
//! doing. A view without rows (the directory pane's, or the area's
//! before a client is attached) lays out the whole document
//! ([`DocView::lay_out`]); attaching a client gives the area its rows
//! before it is laid out.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::ops::Range;

use pathlamp_layout::{
    BlockHeight, BlockId, Drawing, Drawings, DrawnId, Layout, LayoutOptions, Line, Piece, Pieces,
    line_width,
};

use crate::column::places_in;
use crate::line_source::{Lines, partition_point, record_without_text};
use crate::motion::{block_starts, heading_starts, stepped};
use crate::view::{DocView, is_wider};

/// Lays out a window of pieces of a piece table at a width in columns,
/// reusing the pieces of a previous window (its layout and its pieces).
pub(crate) type WindowLayout = Box<
    dyn Fn(&Pieces, usize, &LayoutOptions, Range<usize>, Option<(Layout, Range<usize>)>) -> Layout
        + Send,
>;

/// Makes the pieces of the document for a width in columns and options;
/// `None` when the given ones are for those too.
pub(crate) type Cutter =
    Box<dyn Fn(Option<&Pieces>, usize, &LayoutOptions) -> Option<Pieces> + Send>;

/// Measures a range of pieces of a piece table at a width in columns.
pub(crate) type Measurer =
    Box<dyn Fn(&Pieces, usize, &LayoutOptions, Range<usize>) -> Vec<BlockHeight> + Send>;

/// What a window holds beside the screen: some screens of lines, but on
/// either side no more than some bytes of source, at least a piece
/// ([`DocView::around`]).
#[derive(Debug, Clone, Copy)]
struct Beside {
    above: usize,
    below: usize,
    bytes: usize,
}

/// The source bytes that a window is placed with on either side of the screen,
/// at most. The rows of a table of many columns, and the pieces of a long line
/// that is chopped, are a line each and cost as much as a screen of others.
const REACH: usize = 64 * 1024;

/// What a window covers when it is placed.
const PLACED: Beside = Beside {
    above: 2,
    below: 3,
    bytes: REACH,
};

/// What a window must still cover, else it slides. Fewer bytes than it is
/// placed with, or it would slide at every line.
const SLACK: Beside = Beside {
    above: 1,
    below: 1,
    bytes: REACH / 4,
};

/// The screen that lines are held for: when the window has to slide, it is
/// placed for that one, and the screen that follows finds it there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// The lines are the screen and the cursor.
    These,
    /// The first of them is put at the top, or the document's last screen is
    /// shown.
    AtTop,
    /// The view is scrolled just as far as shows them
    /// ([`DocView::reveal_at`]).
    Revealed,
}

/// The fewest pieces the height pass measures at a time when it measures
/// on to a line.
const CHUNK: usize = 64;

/// The source bytes past which the height pass stops measuring at a
/// time, [`CHUNK`] pieces or not (at least one piece).
const SOURCE: usize = 64 * 1024;

/// The most pieces [`DocView::aside`] keeps laid out: one for the column
/// cursor's offset and one for a selection's anchor, and room for both
/// ends of a selection.
const ASIDE: usize = 4;

/// What the height pass has measured: the first pieces of the document,
/// in order.
#[derive(Debug, Clone)]
pub(crate) struct Measure {
    heights: Vec<BlockHeight>,
    /// The global layout line each measured block starts on, and after
    /// them the line after the last: one more than `heights`.
    starts: Vec<usize>,
}

impl Default for Measure {
    fn default() -> Self {
        Measure {
            heights: Vec::new(),
            starts: vec![0],
        }
    }
}

impl Measure {
    /// The lines of the pieces measured.
    fn lines(&self) -> usize {
        self.starts.last().copied().unwrap_or(0)
    }
}

/// The height pass of a view kept for its next layout, which shows the
/// same text with more links woven in ([`DocView::kept`]) or with other
/// drawings ([`DocView::kept_but`]), or shows the document again
/// after the other view of it ([`DocView::kept_as_is`]).
pub(crate) struct Kept {
    /// The text width and the options it was measured at: the next
    /// layout keeps it only at the same.
    width: usize,
    options: LayoutOptions,
    /// The piece table it was measured by: the next layout keeps it only
    /// with the same.
    pieces: Pieces,
    measure: Measure,
    /// The measured pieces whose block the new document has otherwise,
    /// in order.
    changed: Vec<usize>,
    /// The window the view held: what the next layout most likely holds
    /// again.
    window: Range<usize>,
    /// Whether the next layout is of the very document it was measured of,
    /// for which the pieces need not be made again.
    same: bool,
}

impl Kept {
    /// This height pass, of `document`, for a layout with `drawings` in place
    /// of those it was measured with.
    pub(crate) fn but_drawings(
        self,
        document: &pathlamp_core::Document,
        drawings: &Drawings,
    ) -> Kept {
        let others = drawn_otherwise(&self.options.drawings, drawings);
        if others.is_empty() {
            return self;
        }
        let changed = |block: usize| others.contains(document.blocks[block].id.as_str());
        let changed = changed_pieces(document, &self.pieces, &self.measure, changed);
        Kept {
            options: LayoutOptions {
                drawings: drawings.clone(),
                ..self.options
            },
            changed,
            ..self
        }
    }
}

/// The top-level blocks with another drawing in `now` than in `had`, or with
/// one in them.
pub(crate) fn drawn_otherwise<'a>(had: &'a Drawings, now: &'a Drawings) -> HashSet<&'a str> {
    let others = changes(had, now);
    others
        .filter_map(|(id, ..)| id.block.split('.').next())
        .collect()
}

/// What is drawn otherwise in `now` than in `had`, with the drawing it had and
/// the one it has. Both are gone through once, side by side, unless they are the
/// same one.
pub(crate) fn changes<'a>(
    had: &'a Drawings,
    now: &'a Drawings,
) -> impl Iterator<Item = (&'a DrawnId, Option<&'a Drawing>, Option<&'a Drawing>)> {
    let most = if had.is_same(now) { 0 } else { usize::MAX };
    let mut had = had.iter().take(most).peekable();
    let mut now = now.iter().take(most).peekable();
    let sides = std::iter::from_fn(move || {
        let order = match (had.peek(), now.peek()) {
            (Some((before, _)), Some((after, _))) => before.cmp(after),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => return None,
        };
        let before = had.next_if(|_| order.is_le());
        let after = now.next_if(|_| order.is_ge());
        let (id, _) = before.or(after)?;
        Some((id, before.map(|(_, had)| had), after.map(|(_, now)| now)))
    });
    sides.filter(|(_, before, after)| before != after)
}

/// The pieces that `measure` has of the blocks of `document` that are
/// `changed`, in order.
fn changed_pieces(
    document: &pathlamp_core::Document,
    pieces: &Pieces,
    measure: &Measure,
    changed: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let measured = measure.heights.len();
    let blocks = measured
        .checked_sub(1)
        .and_then(|last| pieces.piece(document, last))
        .map_or(0, |piece| piece.block + 1);
    (0..blocks)
        .filter(|&block| changed(block))
        .flat_map(|block| pieces.of_block(block))
        .filter(|&piece| piece < measured)
        .collect()
}

#[cfg(test)]
impl Measure {
    /// The heights of the pieces measured, and the global layout line
    /// each starts on with the line after the last; for tests.
    pub(crate) fn measured(&self) -> (&[BlockHeight], &[usize]) {
        (&self.heights, &self.starts)
    }
}

/// The pieces of `blocks` that are not in `kept`: what a window layout
/// lays out, in at most two runs.
#[cfg(test)]
pub(crate) fn fresh(
    blocks: Range<usize>,
    kept: Range<usize>,
) -> impl Iterator<Item = Range<usize>> {
    let before = blocks.start..blocks.end.min(kept.start);
    let after = blocks.start.max(kept.end)..blocks.end;
    [before, after].into_iter().filter(|run| !run.is_empty())
}

impl DocView {
    /// Whether the view lays out the whole document: it has no rows to
    /// lay out a window for (see the module documentation).
    pub(crate) fn wants_wide(&self) -> bool {
        #[cfg(test)]
        if self.whole {
            return true;
        }
        self.rows.is_none()
    }

    /// The top line, counted in the whole document's layout lines.
    pub(crate) fn global_top(&self) -> usize {
        self.base + self.top
    }

    /// The cursor line, counted in the whole document's layout lines.
    pub(crate) fn global_cursor(&self) -> usize {
        self.base + self.cursor
    }

    /// How many rows below the first that starts on or after its source line
    /// ([`DocView::locate_from`]) the top row is. The window stays, and a
    /// long line that starts above it starts a piece, whose first row the
    /// height pass has. Asked at every scroll key.
    pub(crate) fn rows_above_top(&self) -> usize {
        let Some((lines, top)) = self.lines().zip(self.line_source(self.top)) else {
            return 0;
        };
        let line = top.line;
        if let Some(before) = lines.last_before(self.top, line) {
            return self.top - before - 1;
        }
        let start = self.text.as_ref().and_then(|text| text.line_text(line));
        let first = start.filter(|text| !self.holds_offset(text.start));
        let first = first.and_then(|text| {
            let piece = self.block_of_offset(text.start);
            if self.piece_start(piece) == Some(text.start) {
                return self.measure.starts.get(piece).copied();
            }
            // The line is in the middle of a block of several.
            self.aside(text.start, |layout, pieces| {
                let lines = self.lines_of(layout)?;
                let at = lines.first_from(0..layout.lines.len(), line)?;
                Some(self.measure.starts.get(pieces.start)? + at)
            })?
        });
        self.global_top() - first.unwrap_or(self.base).min(self.global_top())
    }

    /// Whether the layout holds every block of the document.
    fn whole(&self) -> bool {
        !self.windowed || (self.window.start == 0 && self.window.end >= self.blocks)
    }

    /// The whole document's layout lines, or more than `n` of them:
    /// exactly the count when it is `n` or fewer, else some count above
    /// `n`, which is all a clamp to `n` needs.
    pub(crate) fn lines_upto(&mut self, n: usize) -> usize {
        if self.whole() {
            return self.layout.lines.len();
        }
        self.measure_lines(n);
        self.measure.lines()
    }

    /// The whole document's layout lines to the end of the block that
    /// holds global line `n`: all of them for a line past the end, or a
    /// view of the whole document. Unlike [`DocView::lines_upto`] the
    /// count is exact, so it differs between two layouts only where a
    /// block to `n`'s is laid out at another height.
    pub(crate) fn lines_through(&mut self, n: usize) -> usize {
        if self.whole() {
            return self.layout.lines.len();
        }
        let block = self.block_at(n);
        self.measure.starts.get(block + 1).copied().unwrap_or(0)
    }

    /// Measures the pieces below piece `end`.
    fn measure_to(&mut self, end: usize) {
        let end = end.min(self.blocks);
        let have = self.measure.heights.len();
        if end <= have {
            return;
        }
        let options = self.layout_options();
        let Some(measurer) = &self.measurer else {
            return;
        };
        for height in measurer(&self.pieces, self.text_width, &options, have..end) {
            let next = self.measure.lines() + height.height;
            self.measure.starts.push(next);
            self.measure.heights.push(height);
        }
    }

    /// Measures until the pieces measured reach past global line `line`,
    /// or every piece is.
    fn measure_lines(&mut self, line: usize) {
        self.measure_lines_within(line, self.blocks);
    }

    /// [`DocView::measure_lines`], measuring no piece from piece `end` on.
    fn measure_lines_within(&mut self, line: usize, end: usize) {
        let end = end.min(self.blocks);
        while self.measure.heights.len() < end && self.measure.lines() <= line {
            let have = self.measure.heights.len();
            let short = line.saturating_sub(self.measure.lines()).saturating_add(1);
            let before = self.measure.heights.len();
            let to = have.saturating_add(short.max(CHUNK)).min(end);
            self.measure_to(self.within_source(have, to));
            if self.measure.heights.len() == before {
                return;
            }
        }
    }

    /// The end of the pieces from piece `from` to piece `to` that the
    /// height pass measures at a time: `to`, or the first piece whose
    /// source and the pieces' before it from `from` passes [`SOURCE`]
    /// bytes, whichever comes first; at least one piece.
    fn within_source(&self, from: usize, to: usize) -> usize {
        let to = to.min(self.blocks);
        let Some(start) = self.piece_start(from) else {
            return to;
        };
        // The first piece from `from + 1` whose start is `SOURCE` bytes
        // or more past `from`'s, or `to`: the starts rise.
        let (mut low, mut high) = (from + 1, to.max(from + 1));
        while low < high {
            let middle = low + (high - low) / 2;
            let far = self
                .piece_start(middle)
                .is_none_or(|end| end.saturating_sub(start) >= SOURCE);
            if far {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low.min(to)
    }

    /// Makes the pieces of the document shown ([`DocView::pieces`]) for
    /// `options` and the layout's width, unless those there are, or those in
    /// `kept`, are for them: only a plan (`view.format`) changes which lines
    /// are cut, and a table that is cut is planned for a width and options.
    pub(crate) fn cut_pieces(&mut self, options: &LayoutOptions, kept: Option<&mut Kept>) {
        let plain = options.format.is_none();
        if let Some(kept) = kept.filter(|kept| kept.same) {
            self.pieces = std::mem::take(&mut kept.pieces);
            self.cut = Some(kept.options.format.is_none());
        }
        let had = (self.cut == Some(plain)).then_some(&self.pieces);
        let made = self
            .cutter
            .as_ref()
            .and_then(|cut| cut(had, self.text_width, options));
        self.cut = Some(plain);
        if let Some(pieces) = made {
            self.pieces = pieces;
            #[cfg(test)]
            {
                self.cuts += 1;
            }
        }
        self.blocks = self.pieces.len();
    }

    /// Piece `index` of the document shown; `None` past the last.
    fn piece(&self, index: usize) -> Option<Piece> {
        self.pieces.piece(self.shown.as_deref()?, index)
    }

    /// The source offset piece `index` starts at; `None` past the last.
    fn piece_start(&self, index: usize) -> Option<usize> {
        Some(self.piece(index)?.bytes.start)
    }

    /// The pieces of the top-level block source line `line` is in: the
    /// last block that starts on it or before it, the first when none
    /// does. Several for a long source line; of a table that is cut only the
    /// one with the row that shows the line.
    fn pieces_of_line(&self, line: usize) -> Range<usize> {
        let Some(document) = self.shown.as_deref() else {
            return 0..0;
        };
        let block = document
            .blocks
            .partition_point(|block| block.source.start.line <= line)
            .saturating_sub(1);
        let pieces = self.pieces.of_block(block);
        if self.pieces.first_row(pieces.start).is_none() {
            return pieces;
        }
        let after = partition_point(pieces.clone(), |piece| {
            self.row_starts(piece).is_some_and(|start| start.0 <= line)
        });
        let piece = after.saturating_sub(1).max(pieces.start);
        piece..piece + 1
    }

    /// The source line that the first row of piece `piece` starts on, and the
    /// offset of its text or, without any, of that line; `None` when the piece
    /// is not of a table that is cut.
    fn row_starts(&self, piece: usize) -> Option<(usize, usize)> {
        let first = self.pieces.first_row(piece)?;
        let start = self.piece(piece)?.start;
        if first.text == Some(first.row) {
            return Some((start.line, start.offset));
        }
        let source = self.text.as_ref()?;
        let line = record_without_text(source, self.delimited, start.line, first.text, first.row);
        Some((line, source.line_text(line)?.start))
    }

    /// The source of the top-level table that offset `at` is in; `None`
    /// anywhere else.
    pub(crate) fn table_at(&self, at: usize) -> Option<Range<usize>> {
        let block = self.piece(self.last_from(at))?.block;
        let table = self.shown.as_deref()?.blocks.get(block)?;
        let source = table.source.start.offset..table.source.end.offset;
        (!table.rows.is_empty() && source.contains(&at)).then_some(source)
    }

    /// Whether `part`, which is not empty and in a top-level table, has some
    /// text of a row in it. The last row that starts in it is looked for, in
    /// one piece.
    pub(crate) fn has_text_of_row(&self, part: &Range<usize>) -> bool {
        let last = self.last_from(part.end - 1);
        let piece = self.piece(last);
        let blocks = self.shown.as_deref().map(|document| &document.blocks);
        let Some((piece, blocks)) = piece.zip(blocks) else {
            return false;
        };
        let rows = &blocks[piece.block].rows;
        let first = self.pieces.first_row(last);
        // The first row of the next piece, which may be of another table.
        let next = self.pieces.first_row(last + 1).map(|next| next.row);
        let end = next.filter(|&row| row > 0).unwrap_or(rows.len());
        let mut own = rows[first.map_or(0, |first| first.row)..end].iter().rev();
        let ends = own.find_map(|row| {
            let mut spans = row.iter().flatten();
            let start = spans.next()?.source;
            let end = spans.next_back().map_or(start.end, |last| last.source.end);
            (start.start.offset < part.end).then_some(end.offset)
        });
        // Without one the piece starts where the last text above it ends.
        let above = || first?.text.and(Some(piece.bytes.start));
        ends.or_else(above).is_some_and(|end| end > part.start)
    }

    /// The display column that the text of the nearest record with any begins
    /// in, above the window or else below it, for line `index` of a record
    /// without text that has none above it in the window; `None` for any other
    /// line, and where the window holds the one below.
    pub(crate) fn col_beside_window(&self, index: usize) -> Option<usize> {
        let line = self.layout.lines.get(index)?;
        let first = self.pieces.first_row(self.window.start)?;
        let starts = self.piece(self.window.start)?;
        if self.shown.as_deref()?.blocks.get(starts.block)?.id != line.block {
            return None;
        }
        let col = |layout: &Layout, i: usize| Some(places_in(layout, i).next()?.col);
        match first.text {
            Some(text) if text == first.row => None,
            Some(text) => {
                let above = self.pieces.of_row(starts.block, text);
                self.laid_aside(above, |layout, _| {
                    let mut lines = (0..layout.lines.len()).rev();
                    lines.find_map(|i| col(layout, i))
                })?
            }
            None => {
                // The last piece that starts where the table does, or the one
                // after it, has the first record with text.
                let first = self.last_from(starts.bytes.start);
                let end = self.pieces.of_block(starts.block).end;
                (first..end).take(2).find_map(|piece| {
                    self.laid_aside(piece, |layout, _| {
                        (0..layout.lines.len()).find_map(|i| col(layout, i))
                    })?
                })
            }
        }
    }

    /// The offset from which the source is of piece `piece`: where its text
    /// starts, or for a table row without any the line it is on. `None` past
    /// the last piece.
    fn source_starts(&self, piece: usize) -> Option<usize> {
        match self.row_starts(piece) {
            Some((_, offset)) => Some(offset),
            None => self.piece_start(piece),
        }
    }

    /// The source offsets just outside a layout of the pieces `pieces`
    /// that are of the same source line as the layout's first row and
    /// its last: the end of the piece before, when the first piece does
    /// not start its line, and the start of the piece after, when the
    /// last does not end it. A table is cut between its rows, which share
    /// no source line. What a row at the layout's edge reads of
    /// the rows beyond it.
    pub(crate) fn seams(&self, pieces: &Range<usize>) -> (Option<usize>, Option<usize>) {
        if !self.windowed || pieces.is_empty() {
            return (None, None);
        }
        let goes_on = |index: usize| {
            let piece = self.piece(index).filter(|piece| !piece.first)?;
            let is_row = self.pieces.first_row(index).is_some();
            (!is_row).then_some(piece.bytes.start)
        };
        (goes_on(pieces.start).map(|at| at - 1), goes_on(pieces.end))
    }

    /// The height pass to keep for a layout of `new`, the document `old`
    /// the view shows with more links woven in: what the view has
    /// measured, and which of those pieces are of a block `new` has
    /// otherwise (a new link, or a link's id counted on after one). `None`
    /// for a view
    /// that lays out no window or a text that is not the same, whose
    /// height pass is measured anew.
    pub(crate) fn kept(
        &self,
        old: &pathlamp_core::Document,
        new: &pathlamp_core::Document,
    ) -> Option<Kept> {
        let same = self.windowed
            && old.kind == new.kind
            && old.blocks.len() == new.blocks.len()
            && old.text.text() == new.text.text();
        if !same {
            return None;
        }
        let changed = |block: usize| old.blocks[block] != new.blocks[block];
        Some(self.kept_unless(old, self.layout_options(), changed))
    }

    /// The height pass to keep for a layout of the document shown with the
    /// options there are now, after the top-level `blocks` alone got other
    /// drawings: only these are measured again. `None` for a view that lays out
    /// no window.
    pub(crate) fn kept_but(&self, blocks: &HashSet<BlockId>) -> Option<Kept> {
        let shown = self.shown.as_deref().filter(|_| self.windowed)?;
        let changed = |block: usize| blocks.contains(shown.blocks[block].id.as_str());
        Some(self.kept_unless(shown, self.layout_options(), changed))
    }

    /// The height pass of the document shown, for when the view shows it
    /// again after another view of its text ([`crate::written`]). `None` for
    /// a view that lays out no window.
    pub(crate) fn kept_as_is(&mut self) -> Option<Kept> {
        self.windowed.then(|| Kept {
            width: self.text_width,
            options: self.layout_options(),
            pieces: std::mem::take(&mut self.pieces),
            measure: std::mem::take(&mut self.measure),
            changed: Vec::new(),
            window: self.window.clone(),
            // The rendered document is kept as it is; the one as it is
            // written may get other links.
            same: !self.written,
        })
    }

    /// What the view has measured of `document`, which it shows, for a
    /// layout with `options` that has the blocks that are `changed`
    /// otherwise.
    fn kept_unless(
        &self,
        document: &pathlamp_core::Document,
        options: LayoutOptions,
        changed: impl Fn(usize) -> bool,
    ) -> Kept {
        Kept {
            width: self.text_width,
            options,
            pieces: self.pieces.clone(),
            measure: self.measure.clone(),
            changed: changed_pieces(document, &self.pieces, &self.measure, changed),
            window: self.window.clone(),
            same: false,
        }
    }

    /// Takes the height pass `kept` as this layout's, if it was measured
    /// at the layout's width and options and by the same piece table: the
    /// pieces it names changed are measured again and the starts counted
    /// anew. The changed pieces in the window the view held, and those
    /// between them, are laid out and measured from that layout instead:
    /// it is the window the next slide starts from, so such a piece is
    /// laid out once, not measured and then laid out (release 2,
    /// weave-links-within-a-frame).
    pub(crate) fn keep(&mut self, kept: Kept) {
        let options = self.layout_options();
        let same_pieces = kept.same || kept.pieces == self.pieces;
        if kept.width != self.text_width || kept.options != options || !same_pieces {
            return;
        }
        let (Some(measurer), Some(window_layout), Some(document)) =
            (&self.measurer, &self.window_layout, self.shown.as_deref())
        else {
            return;
        };
        let mut measure = kept.measure;
        let held = kept.window.start..kept.window.end.min(measure.heights.len());
        let mut inside = kept.changed.iter().filter(|piece| held.contains(piece));
        let window = inside.next().map_or(0..0, |&first| {
            first..inside.next_back().map_or(first, |&last| last) + 1
        });
        let laid_out = (!window.is_empty()).then(|| {
            window_layout(
                &self.pieces,
                self.text_width,
                &options,
                window.clone(),
                None,
            )
        });
        if let Some(layout) = &laid_out {
            let heights = pathlamp_layout::measure_laid_out(
                document,
                &self.pieces,
                &options,
                layout,
                window.clone(),
            );
            for (piece, height) in window.clone().zip(heights) {
                measure.heights[piece] = height;
            }
        }
        for &piece in &kept.changed {
            if window.contains(&piece) {
                continue;
            }
            let measured = measurer(&self.pieces, self.text_width, &options, piece..piece + 1);
            if let Some(height) = measured.into_iter().next_back() {
                measure.heights[piece] = height;
            }
        }
        measure.starts.truncate(1);
        for height in &measure.heights {
            let next = measure.lines() + height.height;
            measure.starts.push(next);
        }
        self.measure = measure;
        if let Some(layout) = laid_out {
            self.layout = layout;
            self.window = window;
        }
    }

    /// The global layout line that a step of `count` rows (negative: up) from
    /// the cursor's goes to in a window of a table that is cut: the first line
    /// of that row, past the last row the line after the table, or that of
    /// the last row where the document ends, and above the header the line
    /// before the table, or its first. The window slides to hold the row. `None`
    /// elsewhere, and for no rows.
    pub(crate) fn row_steps_on(&mut self, count: i64) -> Option<usize> {
        if !self.windowed || count == 0 {
            return None;
        }
        let row = self.cursor_row()?;
        let at = self.block_at(self.global_cursor());
        self.pieces.first_row(at)?;
        let block = self.piece(at)?.block;
        let rows = self.shown.as_deref()?.blocks.get(block)?.rows.len();
        let pieces = self.pieces.of_block(block);
        let count =
            isize::try_from(count).unwrap_or(if count < 0 { isize::MIN } else { isize::MAX });
        let to = match row.checked_add_signed(count) {
            Some(to) if to < rows => to,
            None if pieces.start > 0 => {
                return Some(self.measure.starts.get(pieces.start)? - 1);
            }
            None => 0,
            Some(_) if pieces.end < self.blocks => {
                self.measure_to(pieces.end);
                return self.measure.starts.get(pieces.end).copied();
            }
            Some(_) => rows - 1,
        };
        Some(self.hold_row(block, to)?.start)
    }

    /// The global layout lines of row `row` of the top-level block `block`, a
    /// table that is cut, the rule among the header's. The window slides to
    /// hold them.
    fn hold_row(&mut self, block: usize, row: usize) -> Option<Range<usize>> {
        let piece = self.pieces.of_row(block, row);
        self.hold_blocks(piece..piece + 1, piece, Shown::Revealed);
        let starts = self.measure.starts.get(piece)?.checked_sub(self.base)?;
        let lines = self.layout.lines.get(starts..)?;
        let of_row = |line: &Line| line.row == Some(row);
        // A blank line above the table is of its block too.
        let first = lines.iter().position(of_row)?;
        let count = lines[first..].iter().take_while(|line| of_row(line));
        let first = self.base + starts + first;
        Some(first..first + count.count())
    }

    /// The last of the global layout lines from line `line` on (`forward`), or
    /// back, that are of rows of a table without text: a motion that looks for
    /// text goes on from there, to a row with some or out of the table. `line`
    /// itself when the window does not hold it, or it is not of such a row of a
    /// table that is cut. The blank line above a table is of its first row
    /// here. The lines between are not laid out: the document tells the row
    /// with text, some pieces and the rows of one looked at, and the window
    /// slides to it.
    pub(crate) fn over_rows_without_text(&mut self, line: usize, forward: bool) -> usize {
        self.rows_without_text_end(line, forward).unwrap_or(line)
    }

    /// [`DocView::over_rows_without_text`]; `None` when that is `line`.
    fn rows_without_text_end(&mut self, line: usize, forward: bool) -> Option<usize> {
        if !self.windowed {
            return None;
        }
        let row = self.layout.lines.get(line.checked_sub(self.base)?)?.row?;
        let at = self.block_at(line);
        self.pieces.first_row(at)?;
        let block = self.piece(at)?.block;
        let rows = &self.shown.as_deref()?.blocks.get(block)?.rows;
        let has_text = |row: &usize| rows[*row].iter().any(|cell| !cell.is_empty());
        if has_text(&row) {
            return None;
        }
        let pieces = self.pieces.of_block(block);
        if !forward {
            let first = self.pieces.first_row(at)?;
            let above = (first.row..row).rev().find(has_text).or(first.text);
            return match above {
                Some(found) => Some(self.hold_row(block, found)?.end),
                None => self.measure.starts.get(pieces.start).copied(),
            };
        }
        // The next row with text is the first of piece `next`, or in the piece
        // before it: up to every earlier piece's first row there is none.
        let next = partition_point(at + 1..pieces.end, |piece| {
            let first = self.pieces.first_row(piece);
            first.is_some_and(|first| first.text <= Some(row))
        });
        let from = self.pieces.first_row(next - 1)?.row.max(row + 1);
        let to = self.pieces.first_row(next).filter(|_| next < pieces.end);
        let to = to.map_or(rows.len(), |first| first.row + 1);
        match (from..to).find(has_text) {
            Some(found) => Some(self.hold_row(block, found)?.start - 1),
            None => {
                self.measure_to(pieces.end);
                Some(self.measure.starts.get(pieces.end)? - 1)
            }
        }
    }

    /// The piece global line `line` is in; the last piece for a line past
    /// the end.
    fn block_at(&mut self, line: usize) -> usize {
        self.measure_lines(line);
        let measured = self.measure.heights.len();
        self.measure.starts[..measured]
            .partition_point(|&start| start <= line)
            .saturating_sub(1)
    }

    /// The global lines of the top-level block that global line `row` is
    /// in, all its pieces, in a view that lays out a window; `None` past
    /// the end. Nothing is laid out.
    pub(crate) fn block_rows(&mut self, row: usize) -> Option<Range<usize>> {
        let at = self.block_at(row);
        if self.measure.lines() <= row {
            return None;
        }
        let block = self.piece(at)?.block;
        let pieces = self.pieces.of_block(block);
        self.measure_to(pieces.end);
        let starts = &self.measure.starts;
        Some(*starts.get(pieces.start)?..*starts.get(pieces.end)?)
    }

    /// Slides the window, if the view lays out one, so that it holds the
    /// global lines `lines` with [`SLACK`] around them ([`DocView::around`]),
    /// or the pieces `blocks` when they are asked for by name; `force` places
    /// it anew even so. It is placed for the screen that `shown` says. `top`
    /// and `cursor` stay on their global lines where the new window holds them;
    /// a caller that moves them reads them first.
    fn hold(
        &mut self,
        lines: Range<usize>,
        blocks: Option<Range<usize>>,
        shown: Shown,
        force: bool,
    ) {
        if !self.windowed {
            return;
        }
        if !force && self.holds(&lines, blocks.as_ref(), shown) {
            return;
        }
        let blocks = blocks.unwrap_or_else(|| self.pieces_at(&lines));
        let screen = self.screen_of(&lines, shown);
        let around = self.around(&lines, &screen, PLACED);
        let placed = around.start.min(blocks.start)..around.end.max(blocks.end).min(self.blocks);
        let Range {
            start: first,
            end: last,
        } = self.with_what_is_left(placed);
        self.measure_to(last);
        let options = self.layout_options();
        let Some(window_layout) = &self.window_layout else {
            return;
        };
        // Nothing reads the view between this and the new layout.
        let previous = (!self.window.is_empty())
            .then(|| (std::mem::take(&mut self.layout), self.window.clone()));
        let layout = window_layout(
            &self.pieces,
            self.text_width,
            &options,
            first..last,
            previous,
        );
        let (top, cursor) = (self.global_top(), self.global_cursor());
        self.layout = layout;
        self.window = first..last;
        self.base = self.measure.starts[first];
        self.top = top.saturating_sub(self.base);
        self.cursor = cursor.saturating_sub(self.base);
    }

    /// The pieces `placed` that the window is about to hold, and when the
    /// screen it leaves is among them, those that the window has of what going
    /// back to it asks for: its [`SLACK`], and the piece on each side that
    /// looking for a line of it reads ([`DocView::hold_around`]).
    fn with_what_is_left(&mut self, placed: Range<usize>) -> Range<usize> {
        if self.window.is_empty() {
            return placed;
        }
        let top = self.global_top();
        let left = top..top.saturating_add(self.rows.unwrap_or(1).max(1));
        let shown = self.pieces_at(&left);
        let held = &self.window;
        let among = |pieces: &Range<usize>| pieces.start <= shown.start && shown.end <= pieces.end;
        if !among(&placed) || !among(held) {
            return placed;
        }
        let beside = self.around(&left, &left, SLACK);
        let first = beside.start.min(shown.start.saturating_sub(1));
        let last = beside.end.max(shown.end + 1);
        let (first, last) = (first.max(self.window.start), last.min(self.window.end));
        placed.start.min(first)..placed.end.max(last)
    }

    /// Whether the window need not slide to hold what [`DocView::hold`] is
    /// asked to. Pieces asked for by name are read, and need nothing beside
    /// them: the screen that follows has its own [`SLACK`]. Only that screen is
    /// asked whether the window is still near.
    fn holds(&mut self, lines: &Range<usize>, blocks: Option<&Range<usize>>, shown: Shown) -> bool {
        if self.window.is_empty() {
            return false;
        }
        let wanted = match blocks {
            Some(blocks) => blocks.clone(),
            None => self.around(lines, lines, SLACK),
        };
        let within = |pieces: &Range<usize>, all: &Range<usize>| {
            all.start <= pieces.start && pieces.end <= all.end
        };
        within(&wanted, &self.window)
            && (shown != Shown::These || {
                let near = self.pieces_at(lines);
                within(&self.window, &self.near(&near))
            })
    }

    /// The screen, in global lines, that the window is placed for when it is
    /// to hold `lines`.
    fn screen_of(&mut self, lines: &Range<usize>, shown: Shown) -> Range<usize> {
        let rows = self.rows.unwrap_or(1).max(1);
        let top = match shown {
            Shown::These => return lines.clone(),
            Shown::AtTop => {
                let end = lines.start.saturating_add(rows);
                lines.start.min(self.lines_upto(end).saturating_sub(rows))
            }
            Shown::Revealed => {
                let lowest = lines.end.saturating_sub(rows);
                self.global_top().min(lines.start).max(lowest)
            }
        };
        top..top.saturating_add(rows)
    }

    /// The pieces that have the global lines `lines` and some beside them:
    /// the screens of lines that `beside` says, but no more than its bytes of
    /// source from `screen` on, the screen that they are held for, or a piece
    /// where that is longer. As far as the document has them.
    fn around(
        &mut self,
        lines: &Range<usize>,
        screen: &Range<usize>,
        beside: Beside,
    ) -> Range<usize> {
        let rows = self.rows.unwrap_or(1).max(1);
        let low = self.block_at(lines.start.saturating_sub(beside.above * rows));
        let high = lines.end.saturating_add(beside.below * rows);
        let held = lines.start.min(screen.start)..lines.end.max(screen.end);
        let held = self.pieces_at(&held);
        let reach = self.reach_on(held.end, beside.bytes);
        self.measure_lines_within(high.saturating_sub(1), reach);
        let measured = &self.measure.starts[..reach.min(self.measure.heights.len())];
        let last = measured.partition_point(|&start| start < high);
        low.max(self.reach_back(held.start, beside.bytes))..last.max(held.end).min(reach)
    }

    /// The pieces that the global lines `lines` are in, one at least.
    fn pieces_at(&mut self, lines: &Range<usize>) -> Range<usize> {
        let first = self.block_at(lines.start);
        first..self.block_at(lines.end.saturating_sub(1)).max(first) + 1
    }

    /// The most that the window may hold when the pieces `shown` are: [`REACH`]
    /// on each side, and as much again from there. That is what a window placed
    /// for any screen in the first of the two holds. So when the reader goes to
    /// such a screen and back nothing is dropped that the next step needs, also
    /// where one piece is longer than all of [`REACH`]: the piece that each
    /// ends in counts whole.
    fn near(&self, shown: &Range<usize>) -> Range<usize> {
        let back = |piece| self.first_within(piece, REACH).saturating_sub(1);
        let on = |piece| self.reach_on(piece, REACH);
        back(back(shown.start))..on(on(shown.end))
    }

    /// The first piece from which the source to piece `piece` is no more
    /// than `bytes`, the piece before `piece` at least.
    fn reach_back(&self, piece: usize, bytes: usize) -> usize {
        let first = self.first_within(piece, bytes);
        first.min(piece.saturating_sub(1))
    }

    /// The first piece from which the source to piece `piece` is no more
    /// than `bytes`, or `piece`.
    fn first_within(&self, piece: usize, bytes: usize) -> usize {
        let Some(end) = self.piece_start(piece) else {
            return piece;
        };
        let far = |before| {
            self.piece_start(before)
                .is_none_or(|start| end - start > bytes)
        };
        partition_point(0..piece, far)
    }

    /// The end of the pieces that `bytes` of source from piece `piece` on are
    /// in, the last whole, that piece at least, as far as the document has
    /// them.
    fn reach_on(&self, piece: usize, bytes: usize) -> usize {
        let Some(start) = self.piece_start(piece) else {
            return self.blocks;
        };
        let near = |after| {
            self.piece_start(after)
                .is_some_and(|end| end - start <= bytes)
        };
        partition_point(piece + 1..self.blocks.max(piece + 1), near).min(self.blocks)
    }

    /// Slides the window to show global lines `top` and `cursor`, and puts
    /// the top and the cursor on them.
    pub(crate) fn place(&mut self, top: usize, cursor: usize) {
        if cursor != self.global_cursor() {
            self.placed = None;
        }
        let moved = cursor != self.global_cursor();
        self.slide(top, cursor, false);
        self.top = top.saturating_sub(self.base);
        self.cursor = cursor.saturating_sub(self.base);
        // A cursor that moved is left no more. Nor is that of the cursor mode
        // once it is on the screen; outside the mode it is left until a key
        // moves it, which starts inside the scroll margin.
        let rows = self.rows.unwrap_or(1).max(1);
        let shown = (top..top.saturating_add(rows)).contains(&cursor);
        self.away &= !moved && (self.column.is_none() || !shown);
    }

    /// Whether the wheel left the cursor where it is, with what is selected or
    /// in the cursor mode: it may be off the screen, and nothing but a motion
    /// of it, or a command that changes the selection, brings the two
    /// together.
    pub(crate) fn cursor_left(&self) -> bool {
        self.away && (self.column.is_some() || self.selection.is_some())
    }

    /// Brings the view back to a cursor that the wheel left
    /// ([`DocView::cursor_left`]), as far as a motion of it would scroll.
    pub(crate) fn return_to_cursor(&mut self, rows: usize, margin: usize) {
        if self.cursor_left() {
            self.reveal_cursor(rows, margin);
        }
        self.away = false;
    }

    /// Puts a cursor that the wheel left off the screen on it, and leaves the
    /// view where it is: for a click, which says where the cursor goes.
    pub(crate) fn take_cursor_along(&mut self, rows: usize) {
        if std::mem::take(&mut self.away) {
            self.settle(rows);
        }
    }

    /// Slides the window to hold the screen from global line `top` and the
    /// cursor at `cursor`; see [`DocView::hold`].
    pub(crate) fn slide(&mut self, top: usize, cursor: usize, force: bool) {
        let screen = self.rows.unwrap_or(1).max(1);
        let lines = top.min(cursor)..top.saturating_add(screen).max(cursor.saturating_add(1));
        self.hold(lines, None, Shown::These, force);
    }

    /// Slides the window to hold piece `piece`, the piece before it and
    /// `after` pieces from it on, which is where the layout lines that
    /// show a source line of the piece are, for the screen that `shown` says.
    fn hold_around(&mut self, piece: usize, after: usize, shown: Shown) {
        let pieces = piece.saturating_sub(1)..piece.saturating_add(after);
        self.hold_blocks(pieces, piece, shown);
    }

    /// Slides the window to hold the pieces `blocks`, as far as the
    /// document has them. It is placed for the screen that `shown` says of the
    /// lines of piece `target`, the one of them that is looked for.
    fn hold_blocks(&mut self, blocks: Range<usize>, target: usize, shown: Shown) {
        if !self.windowed {
            return;
        }
        let blocks = blocks.start.min(self.blocks)..blocks.end.min(self.blocks);
        self.measure_to(blocks.end);
        let target = target.min(self.blocks.saturating_sub(1));
        self.measure_to(target + 1);
        let start = |piece: usize| self.measure.starts.get(piece).copied().unwrap_or(0);
        let lines = start(target)..start(target + 1);
        self.hold(lines, Some(blocks), shown, false);
    }

    /// Slides the window to hold the piece that holds source offset
    /// `offset` and the piece after it, so that the layout's position map
    /// finds the cell of the offset as it does in the whole document: a
    /// cell of that piece, or the first of the next for an offset between
    /// the two, or in the rows of a table without text.
    pub(crate) fn hold_offset(&mut self, offset: usize) {
        let piece = self.last_from(offset);
        self.hold_blocks(piece..piece.saturating_add(2), piece, Shown::Revealed);
    }

    /// The local index of global layout line `line`, sliding the window
    /// first if it does not hold the line with a screen around it;
    /// `None` for a line past the end of the document. The top and the
    /// cursor stay on their global lines only where the new window
    /// holds them: a caller reads them first and puts them back.
    pub(crate) fn reach(&mut self, line: usize) -> Option<usize> {
        if self.lines_upto(line) <= line {
            return None;
        }
        self.hold(line..line + 1, None, Shown::Revealed, false);
        line.checked_sub(self.base)
            .filter(|&local| local < self.layout.lines.len())
    }

    /// The piece that holds source offset `offset`: the last that starts
    /// at it or before it, the first when none does. Of the rows of a table
    /// without text, which all start where the text above them ends, it is
    /// the one that `offset` is on the line of.
    pub(crate) fn block_of_offset(&self, offset: usize) -> usize {
        let last = self.last_from(offset);
        let first = self.pieces.first_row(last);
        if first.is_none_or(|first| first.text == Some(first.row)) {
            return last;
        }
        let line = self.text.as_ref().map(|text| text.line_at(offset));
        line.map_or(last, |line| self.pieces_of_line(line).start)
    }

    /// The last piece whose text starts at source offset `offset` or before
    /// it.
    fn last_from(&self, offset: usize) -> usize {
        self.shown
            .as_deref()
            .map_or(0, |document| self.pieces.of_offset(document, offset))
    }

    /// The source offsets the window's pieces cover: from the first
    /// piece's start, or the text's start for the document's first piece,
    /// to the start of the piece after the last, or past the text's end;
    /// all of them for a view of the whole document.
    pub(crate) fn window_offsets(&self) -> Range<usize> {
        if self.whole() {
            return 0..usize::MAX;
        }
        let start = (self.window.start > 0)
            .then(|| self.source_starts(self.window.start))
            .flatten();
        let end = self.source_starts(self.window.end);
        start.unwrap_or(0)..end.unwrap_or(usize::MAX)
    }

    /// Whether the layout holds the piece that holds source offset
    /// `offset`, so that what the position map says of it is what the
    /// whole document's says.
    pub(crate) fn holds_offset(&self, offset: usize) -> bool {
        self.whole() || self.window.contains(&self.block_of_offset(offset))
    }

    /// `f` of the layout of the piece that holds source offset `offset`,
    /// laid out alone at the layout's width and options, with that
    /// layout's line indices, and the piece: for what is asked about an
    /// offset the window does not hold ([`DocView::holds_offset`]). The
    /// last few pieces laid out so are kept until the view is laid out
    /// again. `None` without a document.
    pub(crate) fn aside<R>(
        &self,
        offset: usize,
        f: impl FnOnce(&Layout, Range<usize>) -> R,
    ) -> Option<R> {
        self.laid_aside(self.block_of_offset(offset), f)
    }

    /// [`Self::aside`] of piece `piece`.
    pub(crate) fn laid_aside<R>(
        &self,
        piece: usize,
        f: impl FnOnce(&Layout, Range<usize>) -> R,
    ) -> Option<R> {
        let mut kept = self.aside.borrow_mut();
        if let Some(at) = kept.iter().position(|(held, _)| *held == piece) {
            return Some(f(&kept[at].1, piece..piece + 1));
        }
        let window_layout = self.window_layout.as_ref()?;
        let options = self.layout_options();
        let layout = window_layout(
            &self.pieces,
            self.text_width,
            &options,
            piece..piece + 1,
            None,
        );
        if kept.len() >= ASIDE {
            kept.remove(0);
        }
        kept.push((piece, layout));
        kept.last().map(|(_, layout)| f(layout, piece..piece + 1))
    }

    /// The global layout line that shows source line `line`, as
    /// [`Lines::first_showing`](crate::line_source::Lines::first_showing) finds it in the whole document; the window
    /// slides to hold it.
    pub(crate) fn locate(&mut self, line: usize) -> usize {
        self.locate_for(line, Shown::AtTop)
    }

    /// The global layout line of source line `line`, which is named by its
    /// number: the one that shows it ([`Self::locate`]), or, when it is blank
    /// and has no row, the one that a jump to it gives
    /// ([`Self::locate_from`]).
    pub(crate) fn locate_named(&mut self, line: usize) -> usize {
        self.locate_named_for(line, Shown::AtTop)
    }

    /// [`Self::locate_named`] for a view that is scrolled just as far as shows
    /// the line ([`Self::reveal_at`]).
    pub(crate) fn locate_revealed(&mut self, line: usize) -> usize {
        self.locate_named_for(line, Shown::Revealed)
    }

    fn locate_named_for(&mut self, line: usize, shown: Shown) -> usize {
        let row = self.locate_for(line, shown);
        let at = row - self.base;
        let beside = self.lines().is_some_and(|l| l.is_beside_blank(at, line));
        if beside { self.locate_from(line) } else { row }
    }

    fn locate_for(&mut self, line: usize, shown: Shown) -> usize {
        self.hold_around(self.pieces_of_line(line).start, 2, shown);
        self.base + self.lines().map_or(0, |lines| lines.first_showing(line))
    }

    /// The global layout line of the last row of source line `line`, as
    /// [`Lines::last_showing`](crate::line_source::Lines::last_showing) finds it; the window slides to hold it.
    pub(crate) fn locate_last(&mut self, line: usize) -> usize {
        let pieces = self.pieces_of_line(line);
        let last = pieces.end.saturating_sub(1).max(pieces.start);
        self.hold_around(last, 2, Shown::AtTop);
        self.base + self.lines().map_or(0, |lines| lines.last_showing(line))
    }

    /// The first global layout line that starts at or after source line
    /// `line`, the document's last ([`Lines::last`]) when there is none; the
    /// window slides to hold it.
    pub(crate) fn locate_from(&mut self, line: usize) -> usize {
        let mut after = 2;
        let first = self.pieces_of_line(line).start;
        loop {
            self.hold_around(first, after, Shown::AtTop);
            let held = 0..self.layout.lines.len();
            let found = self.lines().and_then(|lines| lines.first_from(held, line));
            match found {
                Some(index) => return self.base + index,
                None if self.window.end >= self.blocks || !self.windowed => {
                    return self.base + self.lines().map_or(0, |lines| lines.last());
                }
                None => after = after.saturating_mul(2),
            }
        }
    }

    /// The global layout line that shows the start of source line `line`:
    /// the row a place in the line is counted from
    /// ([`crate::held::Held`]). It is the row of another line when `line`
    /// starts in the middle of one (a joined paragraph), the first of
    /// several rows that show the same source (a table row that wraps),
    /// and not a blank row put above them; when no row shows the start,
    /// the first row after it ([`Self::locate_from`]). The window slides
    /// to hold it.
    pub(crate) fn row_starting(&mut self, line: usize) -> usize {
        let start = self.text.as_ref().and_then(|text| text.line_text(line));
        let Some(start) = start.map(|text| text.start) else {
            return self.locate_from(line);
        };
        let found = self.locate_holding(line, start);
        let above = |lines: Lines<'_>| lines.same_start_above(found.saturating_sub(self.base));
        found - self.lines().map_or(0, above)
    }

    /// [`Self::row_starting`] without sliding the window, so that the view
    /// stays as it is: a line that starts above the window, far up a long
    /// line, is looked up in its piece laid out alone.
    pub(crate) fn row_started(&mut self, line: usize) -> usize {
        let start = self.text.as_ref().and_then(|text| text.line_text(line));
        let found = start.and_then(|text| {
            let start = text.start;
            let first = |layout: &Layout| {
                let lines = self.lines_of(layout)?;
                let at = lines.showing(line, start)?;
                Some(at - lines.same_start_above(at))
            };
            if self.holds_offset(start) {
                return Some(self.base + first(&self.layout)?);
            }
            let above = |layout: &Layout, pieces: Range<usize>| {
                Some(self.measure.starts.get(pieces.start)? + first(layout)?)
            };
            self.aside(start, above)?
        });
        found.unwrap_or_else(|| {
            let (top, cursor, placed) = (self.global_top(), self.global_cursor(), self.placed);
            let found = self.row_starting(line);
            self.slide(top, cursor, false);
            self.top = top.saturating_sub(self.base);
            self.cursor = cursor.saturating_sub(self.base);
            self.placed = placed;
            found
        })
    }

    /// The global layout line that shows the text at source offset
    /// `text` of line `line`: the one that draws its character when it is
    /// a `character`, else the one that holds it ([`Self::locate_holding`]).
    /// Of several that start there (lines of a table row that draw nothing)
    /// it is `within` rows below the first, or the last; of a drawing it is
    /// the first. The window slides to hold it.
    pub(crate) fn row_of_text(
        &mut self,
        line: usize,
        text: usize,
        within: usize,
        character: bool,
    ) -> usize {
        if character {
            self.hold_offset(text);
            if let Some(cell) = self.layout.map.to_cell(text) {
                return self.base + cell.line;
            }
        }
        let found = self.locate_holding(line, text);
        let at = found.saturating_sub(self.base);
        let starts = |&row: &usize| {
            let shown = self.line_source(row);
            shown.is_some_and(|shown| shown.bytes.start == text)
        };
        if self.is_drawn(at) || !starts(&at) {
            return found;
        }
        let above = (0..at).rev().take_while(starts).count();
        let below = (at + 1..self.layout.lines.len()).take_while(starts);
        found - above + within.min(above + below.take(within).count())
    }

    /// The global layout line `row` rows below `first`, the row that
    /// shows the start of source line `line`, or the last row of the
    /// line when it has no so many; above it when negative, as far as
    /// the rows there are blank, or draw no character and are of its
    /// block (the rule under a table's header). The window slides to hold
    /// it. The line
    /// is measured to that row, not to its end: what is below it costs
    /// nothing.
    pub(crate) fn row_of_line(&mut self, first: usize, line: usize, row: isize) -> usize {
        if row == 0 {
            return first;
        }
        let Some(at) = self.reach(first) else {
            return first;
        };
        if row < 0 {
            let block = &self.layout.lines[at].block;
            let blank = |&above: &usize| {
                let line = &self.layout.lines[above];
                let undrawn = || line.block == *block && self.places(above).next().is_none();
                line.runs.is_empty() || undrawn()
            };
            let above = (0..at).rev().take(row.unsigned_abs());
            return first - above.take_while(blank).count();
        }
        // `line` may start in a row of the line before, or have no row.
        let starts = self.line_source(at).map_or(line, |shown| shown.line);
        let line = starts.max(line);
        let wanted = first.saturating_add(row.unsigned_abs());
        if let Some(at) = self.reach(wanted) {
            let from = first.saturating_sub(self.base);
            let next = |lines: Lines<'_>| lines.first_from(from..at + 1, line + 1);
            match self.lines().and_then(next) {
                None => return wanted,
                Some(next) if next > from => return self.base + next - 1,
                // The line ends above the window.
                Some(_) => {}
            }
        }
        // The line ends above `wanted`, so it is measured to its end.
        self.locate_last(line).max(first)
    }

    /// The global layout line that holds source offset `offset`, which
    /// is on source line `line`: the last that starts at or before the
    /// offset and on or before the line, so that the second source line
    /// of a joined paragraph is the paragraph's row; in a table row that
    /// wraps, the line that draws it ([`Lines::showing`]). [`Self::locate_from`]
    /// when no line does, or the one found ends before `line` (an offset
    /// that does not belong to the line); the window slides to hold it.
    pub(crate) fn locate_holding(&mut self, line: usize, offset: usize) -> usize {
        let pieces = self.pieces_of_line(line);
        let last = pieces.end.saturating_sub(1).max(pieces.start);
        let piece = self.block_of_offset(offset).clamp(pieces.start, last);
        self.hold_around(piece, 2, Shown::AtTop);
        match self.lines().and_then(|lines| lines.showing(line, offset)) {
            Some(index) => self.base + index,
            None => self.locate_from(line),
        }
    }

    /// Global line `from` moved `count` block starts on, or heading starts
    /// with `headings` (back if negative): [`stepped`] over the whole
    /// document's starts, found by the height pass in a window.
    pub(crate) fn step_starts(&mut self, headings: bool, from: usize, count: i64) -> usize {
        if self.whole() {
            let starts = if headings {
                heading_starts(&self.layout)
            } else {
                block_starts(&self.layout)
            };
            return self.base + stepped(&starts, from - self.base, count);
        }
        let starts_of = |height: &BlockHeight| -> Vec<usize> {
            if headings {
                height.heading_starts.clone()
            } else {
                height.first_text.into_iter().collect()
            }
        };
        let mut at = from;
        let mut left = count.unsigned_abs();
        let mut block = self.block_at(from);
        while left > 0 && block < self.blocks {
            self.measure_to(block + 1);
            let start = self.measure.starts[block];
            let starts = starts_of(&self.measure.heights[block]);
            if count > 0 {
                for line in starts.into_iter().map(|s| start + s) {
                    if line > at && left > 0 {
                        at = line;
                        left -= 1;
                    }
                }
                // The further pieces of a block start nothing.
                let further = self.piece(block).map(|piece| piece.block);
                block = further.map_or(block + 1, |block| self.pieces.of_block(block).end);
            } else {
                for line in starts.into_iter().rev().map(|s| start + s) {
                    if line < at && left > 0 {
                        at = line;
                        left -= 1;
                    }
                }
                let Some(previous) = block.checked_sub(1).and_then(|at| self.piece(at)) else {
                    break;
                };
                block = self.pieces.of_block(previous.block).start;
            }
        }
        at
    }

    /// Scrolls just far enough for the cursor at global line `cursor` to
    /// be `margin` lines from the edges of `rows` rows from global line
    /// `top`, but not past the last full screen.
    pub(crate) fn reveal_at(&mut self, top: usize, cursor: usize, rows: usize, margin: usize) {
        let highest = cursor.saturating_sub(margin);
        let below = (cursor + margin + 1).saturating_sub(rows);
        let lines = self.lines_upto(cursor + margin + 1);
        let lowest = below.min(lines.saturating_sub(rows));
        self.place(top.min(highest).max(lowest), cursor);
    }

    /// Puts the cursor at the start of what global line `index` shows, or the
    /// document's last. It scrolls nothing when that is on the `rows` rows
    /// shown, else as [`Self::reveal_at`] does with `margin`.
    pub(crate) fn stand_on_row(&mut self, index: usize, rows: usize, margin: usize) {
        self.held = None;
        self.placed = None;
        let lines = self.lines_upto(index.saturating_add(1));
        let index = index.min(lines.saturating_sub(1));
        let top = self.global_top();
        let shown = (top..top.saturating_add(rows)).contains(&index);
        self.reveal_at(top, index, rows, if shown { 0 } else { margin });
    }

    /// Brings global lines `top` and `cursor` inside the document and
    /// `rows` rows, and puts the view there.
    pub(crate) fn settle_at(&mut self, top: usize, cursor: usize, rows: usize) {
        let lines = self.lines_upto(top.saturating_add(rows));
        let top = top.min(lines.saturating_sub(rows));
        let last = top
            .saturating_add(rows.max(1) - 1)
            .min(lines.saturating_sub(1));
        let cursor = if self.cursor_left() {
            let held = self.lines_upto(cursor.saturating_add(1));
            cursor.min(held.saturating_sub(1))
        } else {
            cursor.clamp(top, last.max(top))
        };
        self.place(top, cursor);
    }

    /// How far the widest line of the document reaches past the width it
    /// was laid out at: the last offset `view.hscroll` can reach. Lines
    /// are measured as the layout measures them
    /// (`pathlamp_layout::line_width`): in a window the height pass gives
    /// every block's widest line, else the whole layout's lines do.
    pub(crate) fn max_hscroll(&mut self) -> usize {
        // As in a closed pane: the width measured for has not changed when it
        // is opened again, so this must not be remembered.
        if self.layout.lines.is_empty() {
            return 0;
        }
        // The widest line chopped does not depend on whether the lines
        // are wrapped now, so it is measured once for a document, a
        // width and the options, not at every scroll sideways.
        let options = LayoutOptions {
            wrap_lines: false,
            ..self.layout_options()
        };
        let widest = match &self.reach {
            Some((width, kept, widest)) if *width == self.text_width && *kept == options => *widest,
            _ => {
                let widest = self.widest_chopped(&options);
                self.reach = Some((self.text_width, options, widest));
                widest
            }
        };
        widest.saturating_sub(self.width.saturating_sub(self.gutter))
    }

    /// The sideways scroll `target`, or as far as the lines reach. Measuring
    /// every line of a large document takes many frames, so it is not done
    /// when a line near the screen reaches as far.
    pub(crate) fn hscroll_within(&mut self, target: usize) -> usize {
        if target == 0 || (self.reach.is_none() && self.reaches_sideways(target)) {
            return target;
        }
        target.min(self.max_hscroll())
    }

    /// Whether a line laid out now is known to reach a sideways scroll of
    /// `target`, so that [`Self::max_hscroll`] is no less.
    fn reaches_sideways(&self, target: usize) -> bool {
        // Lines that wrap say nothing of how wide they are chopped.
        if self.has_lines && !self.chops() {
            return false;
        }
        let columns = target
            .saturating_sub(1)
            .saturating_add(self.width.saturating_sub(self.gutter));
        let mut lines = self.layout.lines.iter();
        lines.any(|line| is_wider(line, columns))
    }

    /// The widest line of the document with the lines chopped, in cells
    /// as the layout counts them, from the layout when it is chopped or
    /// has no such lines, else from a layout of the whole document, or the height pass
    /// when the view lays out windows.
    fn widest_chopped(&mut self, options: &LayoutOptions) -> usize {
        if self.has_lines && !self.chops() {
            match (&self.document, &self.measurer) {
                (Some(document), _) if !self.windowed => document(self.text_width, options)
                    .lines
                    .iter()
                    .map(|line| line_width(line, options))
                    .max()
                    .unwrap_or(0),
                (_, Some(measurer)) => {
                    measurer(&self.pieces, self.text_width, options, 0..self.blocks)
                        .iter()
                        .map(|height| height.widest)
                        .max()
                        .unwrap_or(0)
                }
                _ => 0,
            }
        } else if self.whole() {
            let options = self.layout_options();
            let widths = self
                .layout
                .lines
                .iter()
                .map(|line| line_width(line, &options));
            widths.max().unwrap_or(0)
        } else {
            self.measure_to(self.blocks);
            let heights = self.measure.heights.iter();
            heights.map(|height| height.widest).max().unwrap_or(0)
        }
    }
}

/// The rows of the drawing that line `at` of `layout` is one of: the room of
/// a picture, whose first row may have source before the picture's as well, or
/// the rows of a diagram, each of which shows the whole code of the block.
/// `None` for any other line.
pub(crate) fn drawing_rows(layout: &Layout, at: usize) -> Option<Range<usize>> {
    // A table row has no drawing, and may have very many lines alike.
    let row = layout.lines.get(at).filter(|line| line.row.is_none())?;
    fn picture(line: &Line) -> Option<&DrawnId> {
        line.picture.as_ref().map(|picture| &picture.of)
    }
    let of_it = |line: &&Line| match (picture(line), picture(row)) {
        (None, None) => line.block == row.block && line.source == row.source,
        (of, here) => of == here,
    };
    let above = layout.lines[..at].iter().rev().take_while(of_it).count();
    let rest = layout.lines[at..].iter().take_while(of_it).count();
    let rows = at - above..at + rest;
    if row.picture.is_some() {
        return Some(rows);
    }
    let mut runs = layout.lines[rows.clone()]
        .iter()
        .flat_map(|line| &line.runs);
    runs.any(|run| run.class.starts_with("diagram."))
        .then_some(rows)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use pathlamp_core::Session;
    use pathlamp_layout::Glyphs;
    use serde_json::{Value, json};

    use crate::view::{Size, ViewState};

    /// A session showing the markdown file at `path` (from the
    /// workspace root) on a client of `size`; a window unless `whole`.
    fn shown(path: &str, size: Size, whole: bool) -> Session {
        shown_at(
            &format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR")),
            size,
            whole,
        )
    }

    /// [`shown`] for the file at the absolute `path`.
    fn shown_at(path: &str, size: Size, whole: bool) -> Session {
        let mut session = Session::with_extensions(&[crate::register]);
        let parsed = session
            .dispatch("doc.parse", json!({ "path": path }))
            .unwrap();
        let view = session.state_mut::<ViewState>().unwrap();
        view.attach(size);
        view.open(parsed, Glyphs::Unicode).unwrap();
        if whole {
            // A view without rows lays out the whole document.
            let area = view.area_mut();
            let width = u16::try_from(area.width).unwrap();
            area.rows = None;
            area.lay_out(Some(width));
        }
        session
    }

    /// The motions a reader makes through a long document.
    fn steps(lines: usize) -> Vec<(&'static str, Value)> {
        let mut steps = Vec::new();
        for count in [1, 3, -2, 7, -1] {
            for unit in ["line", "half_page", "page"] {
                steps.push(("view.scroll", json!({"unit": unit, "count": count})));
            }
        }
        for target in ["block", "heading"] {
            for (direction, count) in [("next", 1), ("next", 5), ("prev", 2), ("next", 40)] {
                steps.push((
                    "view.goto",
                    json!({"target": target, "direction": direction, "count": count}),
                ));
            }
        }
        for line in (1..=lines + 2).step_by(lines / 13 + 1) {
            steps.push(("view.goto", json!({"target": "line", "value": line})));
            steps.push(("view.scroll", json!({"unit": "page", "count": 1})));
            steps.push((
                "view.goto",
                json!({"target": "heading", "direction": "prev"}),
            ));
            steps.push((
                "view.cursor",
                json!({"line": (lines + 1).saturating_sub(line).max(1)}),
            ));
            steps.push(("view.goto", json!({"target": "block", "direction": "next"})));
        }
        for percent in [0, 33, 50, 99, 100] {
            steps.push(("view.goto", json!({"target": "percent", "value": percent})));
        }
        steps.push(("view.goto", json!({"target": "bottom"})));
        steps.push(("view.scroll", json!({"unit": "page", "count": -3})));
        steps.push(("view.hscroll", json!({"count": 5})));
        steps.push(("view.goto", json!({"target": "top"})));
        steps.push(("view.scroll", json!({"unit": "line", "count": 10_000})));
        steps
    }

    /// In a markdown document, a view that lays out a window answers
    /// every motion as a view of the whole document does, and its
    /// window stays bounded by the screen.
    #[test]
    fn a_window_of_markdown_moves_as_the_whole_document() {
        for path in ["docs/architecture.md", "fixtures/markdown/idea-review.md"] {
            for (width, height) in [(80, 12), (37, 9), (120, 30)] {
                let size = Size { width, height };
                let mut window = shown(path, size, false);
                let mut whole = shown(path, size, true);
                let lines = whole.state_mut::<ViewState>().unwrap().area().source_lines;
                let mut partial = 0;
                for (method, params) in steps(lines) {
                    let what = format!("{path} {width}x{height}: {method} {params}");
                    let got = window.dispatch(method, params.clone()).ok();
                    let want = whole.dispatch(method, params).ok();
                    assert_eq!(got, want, "{what}");
                    let got = window.dispatch("view.info", json!({})).unwrap();
                    let want = whole.dispatch("view.info", json!({})).unwrap();
                    assert_eq!(got, want, "{what}: view.info");
                    let got = window.dispatch("view.cursor", json!({})).unwrap();
                    let want = whole.dispatch("view.cursor", json!({})).unwrap();
                    assert_eq!(got, want, "{what}: view.cursor");
                    let area = window.state_mut::<ViewState>().unwrap().area();
                    assert!(area.windowed, "{what}: a window");
                    let blocks = area.window.len();
                    assert!(
                        blocks <= 10 * usize::from(height),
                        "{what}: {blocks} blocks"
                    );
                    partial += usize::from(blocks < area.blocks);
                }
                assert!(
                    partial > 0 || path.starts_with("fixtures"),
                    "{path} {width}x{height}: a window smaller than the document"
                );
            }
        }
    }

    /// A file named `name` holding `text`, in a directory of its own,
    /// which goes with the returned handle; the file's path.
    fn file(name: &str, text: &str) -> (tempfile::TempDir, String) {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-tui-window-")
            .tempdir()
            .unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        (dir, path.to_str().unwrap().to_owned())
    }

    /// Paragraphs of one line each, the first `first`.
    fn paragraphs(first: &str) -> String {
        let rest: Vec<String> = (2..=80).map(|i| format!("Paragraph {i}.")).collect();
        format!("{first}\n\n{}\n", rest.join("\n\n"))
    }

    fn view(session: &mut Session) -> &mut ViewState {
        session.state_mut::<ViewState>().unwrap()
    }

    /// A reweave whose document lays a block above the window out taller
    /// shows the same source lines as before: the whole document's line
    /// count changed, so the view is put back by source line.
    #[test]
    fn a_reweave_that_changes_a_height_above_the_window_keeps_the_source_line() {
        let size = Size {
            width: 80,
            height: 12,
        };
        let (_before_dir, before) = file("reweave-before.md", &paragraphs("Short."));
        let taller = paragraphs(&"word ".repeat(60));
        let (_after_dir, after) = file("reweave-after.md", &taller);
        let mut session = shown_at(&before, size, false);
        session
            .dispatch("view.goto", json!({"target": "line", "value": 141}))
            .unwrap();
        let position = view(&mut session).area().position();
        assert!(
            view(&mut session).area().window.start > 0,
            "a window below the top"
        );
        session
            .dispatch("doc.open", json!({"path": after}))
            .unwrap();
        crate::view::reweave(&mut session);
        assert_eq!(view(&mut session).area().position(), position);
    }

    /// A focused link, which keeps the whole layout, survives a reweave
    /// while the view is screens away from it. (The reweave is to a
    /// twin of the document shown: to the same one it lays nothing out.)
    #[test]
    fn a_reweave_keeps_a_focused_link_screens_away() {
        let size = Size {
            width: 80,
            height: 12,
        };
        let text = paragraphs("A [link](elsewhere.md).");
        let (_before_dir, before) = file("reweave-focus.md", &text);
        let (_after_dir, path) = file("reweave-focus-twin.md", &text);
        let mut session = shown_at(&before, size, false);
        session
            .dispatch("view.goto", json!({"target": "link", "direction": "next"}))
            .unwrap();
        session
            .dispatch("view.scroll", json!({"unit": "page", "count": 4}))
            .unwrap();
        let focus = view(&mut session).area().focus.clone();
        assert!(focus.is_some(), "the link is focused");
        session.dispatch("doc.open", json!({"path": path})).unwrap();
        crate::view::reweave(&mut session);
        assert_eq!(view(&mut session).area().focus, focus);
    }

    /// A reweave at the top of a long document measures the blocks down
    /// to the screen, not all of them: measuring a large document whole
    /// took seconds in a debug build.
    #[test]
    fn a_reweave_at_the_top_measures_no_more_than_the_screen_needs() {
        const BLOCKS: usize = 2_000;
        let size = Size {
            width: 80,
            height: 12,
        };
        let text: Vec<String> = (1..=BLOCKS).map(|i| format!("Paragraph {i}.")).collect();
        let (_before_dir, before) = file("reweave-cost-before.md", &text.join("\n\n"));
        let (_after_dir, after) = file("reweave-cost-after.md", &text.join("\n\n"));
        let mut session = shown_at(&before, size, false);
        session
            .dispatch("doc.open", json!({"path": after}))
            .unwrap();
        let measured = Arc::new(AtomicUsize::new(0));
        let told = Arc::clone(&measured);
        view(&mut session).area_mut().measure_probe = Some(Arc::new(move |blocks| {
            told.fetch_add(blocks.len(), Ordering::Relaxed);
        }));
        crate::view::reweave(&mut session);
        let count = measured.load(Ordering::Relaxed);
        assert!(count < BLOCKS / 4, "{count} of {BLOCKS} blocks measured");
        assert_eq!(view(&mut session).area().global_top(), 0);
    }

    /// `count` paragraphs of `lines` source lines each, about 70 bytes
    /// to a line.
    fn huge_paragraphs(count: usize, lines: usize) -> String {
        let paragraph = |i: usize| -> String {
            let lines: Vec<String> = (1..=lines)
                .map(|l| format!("line {l} of paragraph {i} with some words in it, alpha beta"))
                .collect();
            lines.join("\n")
        };
        let paragraphs: Vec<String> = (1..=count).map(paragraph).collect();
        paragraphs.join("\n\n")
    }

    /// Opening a document of a few huge paragraphs measures the blocks
    /// the screen needs, not 64 of them: a paragraph of 1 500 lines is
    /// about 90 KiB of source, and the height pass measured 32
    /// paragraphs of 500 lines (1.1 MiB) to show the first, which took
    /// most of a second in a debug build. The screen needs the first
    /// paragraph; one more is room for where a bound by the source's
    /// bytes stops.
    #[test]
    fn opening_a_document_of_huge_paragraphs_measures_no_more_than_the_screen_needs() {
        const PARAGRAPHS: usize = 6;
        let size = Size {
            width: 80,
            height: 12,
        };
        let (_dir, path) = file("huge.md", &huge_paragraphs(PARAGRAPHS, 1_500));
        let mut session = Session::with_extensions(&[crate::register]);
        let parsed = session
            .dispatch("doc.parse", json!({ "path": path }))
            .unwrap();
        let measured = Arc::new(AtomicUsize::new(0));
        let told = Arc::clone(&measured);
        let shown = view(&mut session);
        shown.attach(size);
        shown.area_mut().measure_probe = Some(Arc::new(move |blocks| {
            told.fetch_add(blocks.len(), Ordering::Relaxed);
        }));
        shown.open(parsed, Glyphs::Unicode).unwrap();
        let window = shown.area().window.clone();
        assert_eq!(window, 0..1, "the screen shows the first paragraph");
        let count = measured.load(Ordering::Relaxed);
        assert!(
            count <= 2,
            "{count} of {PARAGRAPHS} blocks measured to show the window {window:?}"
        );
    }

    /// A reweave that changes no height slides the window once: it laid
    /// the window out, then found the document's line count changed
    /// (the height pass of the view had measured every block, the fresh
    /// one measured 64) and put the view back by source line, which
    /// slid the window again to hold the blocks after the top's.
    #[test]
    fn a_reweave_that_changes_no_height_slides_the_window_once() {
        let size = Size {
            width: 80,
            height: 12,
        };
        let text = huge_paragraphs(80, 200);
        let (_before_dir, before) = file("reweave-once.md", &text);
        let (_after_dir, after) = file("reweave-once-twin.md", &text);
        let mut session = shown_at(&before, size, false);
        for target in ["bottom", "top"] {
            session
                .dispatch("view.goto", json!({ "target": target }))
                .unwrap();
        }
        let position = view(&mut session).area().position();
        session
            .dispatch("doc.open", json!({ "path": after }))
            .unwrap();
        let runs = Arc::new(std::sync::Mutex::new(Vec::new()));
        let told = Arc::clone(&runs);
        view(&mut session).area_mut().probe = Some(Arc::new(move |run| {
            told.lock().unwrap().push(run);
        }));
        crate::view::reweave(&mut session);
        let runs = runs.lock().unwrap().clone();
        assert!(runs.len() <= 1, "the window slid more than once: {runs:?}");
        assert_eq!(view(&mut session).area().position(), position);
    }

    /// The pieces of a table are for the width it is planned for and the
    /// options that its cells are measured by: they are made again when one of
    /// those is another, and not for a motion, sideways or not.
    #[test]
    fn the_pieces_of_a_table_are_made_again_only_for_another_plan() {
        let row = |cell: &str| format!("{}\n", [cell; 12].join(","));
        let table = row("head") + &row("some words").repeat(300);
        let (_dir, path) = file("made-again.csv", &table);
        let size = Size {
            width: 80,
            height: 12,
        };
        let mut session = shown_at(&path, size, false);
        view(&mut session).area_mut().cuts = 0;
        let steps = [
            ("view.hscroll", json!({"count": 8}), 0),
            ("view.hscroll", json!({"count": 8}), 0),
            ("view.goto", json!({"target": "bottom"}), 0),
            ("view.hscroll", json!({"offset": 0}), 0),
            ("view.resize", json!({"width": 80, "height": 20}), 0),
            ("view.resize", json!({"width": 70, "height": 20}), 1),
            ("view.wrap", json!({"enabled": true}), 1),
            ("view.wrap", json!({"enabled": false}), 1),
        ];
        for (method, params, made) in steps {
            session.dispatch(method, params.clone()).unwrap();
            let area = view(&mut session).area_mut();
            let cuts = std::mem::take(&mut area.cuts);
            assert_eq!(cuts, made, "{method} {params}");
        }
        view(&mut session).set_tab_width(7);
        assert_eq!(view(&mut session).area().cuts, 1, "another tab width");
    }

    /// Has a view with a window and one of the whole document do `steps` on
    /// `table` in a CSV file, and compares the screen, the selection and the
    /// cursor after each.
    fn assert_selected_alike(table: &str, steps: &[(&str, Value)]) {
        assert_selected_alike_in("selected.csv", table, steps);
    }

    /// [`assert_selected_alike`] for `text` in a file `name`, and compares the screen, the selection and the
    /// cursor after each.
    fn assert_selected_alike_in(name: &str, text: &str, steps: &[(&str, Value)]) {
        let (_dir, path) = file(name, text);
        let size = Size {
            width: 40,
            height: 12,
        };
        let mut both = [false, true].map(|whole| shown_at(&path, size, whole));
        for (method, params) in steps {
            let [window, whole] = both.each_mut().map(|session| {
                session.dispatch(method, params.clone()).unwrap();
                let said = ["sel.get", "view.cursor", "view.info"]
                    .map(|asked| session.dispatch(asked, json!({})).ok());
                (said, crate::view::render(view(session), size))
            });
            assert_eq!(window, whole, "{method} {params}");
        }
        let area = view(&mut both[0]).area();
        assert!(area.window.len() < area.blocks, "a window");
    }

    /// Records with text around `empty` records without any.
    fn with_empty(above: usize, empty: usize, below: usize) -> String {
        let text = |of: &str, count: usize| -> String {
            (0..count).map(|i| format!("{of}{i},x,y,z\n")).collect()
        };
        let none = ",,,\n".repeat(empty);
        format!(",b,c,d\n{}{none}{}", text("a", above), text("b", below))
    }

    fn line(value: usize) -> (&'static str, Value) {
        ("view.goto", json!({"target": "line", "value": value}))
    }

    /// A selection by rows whose ends are in records without text, one of them
    /// or both outside the window: the rows marked as selected are those
    /// between what draws a character and the cursor.
    #[test]
    fn a_selection_among_records_without_text_marks_the_rows_that_the_whole_does() {
        let column = ("view.column", json!({"enabled": true}));
        let select = |mode: &str| ("sel.start", json!({ "mode": mode }));
        let down = |count: i64| ("view.scroll", json!({"unit": "line", "count": count}));
        let text = with_empty(3, 2_000, 3);
        for mode in ["line", "char"] {
            // All between records without text, far apart, both ways.
            let steps = [line(300), column.clone(), select(mode), down(900)];
            assert_selected_alike(&text, &steps);
            let steps = [line(1_300), column.clone(), select(mode), down(-900)];
            assert_selected_alike(&text, &steps);
            // From a record with text, and to one.
            let steps = [line(3), column.clone(), select(mode), down(900)];
            assert_selected_alike(&text, &steps);
            let steps = [
                line(900),
                column.clone(),
                select(mode),
                down(1_106),
                down(-500),
            ];
            assert_selected_alike(&text, &steps);
        }
    }

    /// A range set beside the cursor: what is above and below the window
    /// counts only where it draws something.
    #[test]
    fn a_range_of_records_without_text_marks_the_rows_that_the_whole_does() {
        let text = with_empty(3, 2_000, 3);
        let set = |from: usize, to: usize| {
            let range = json!({"start": {"line": from}, "end": {"line": to}});
            ("sel.set", json!({ "range": range }))
        };
        for (from, to) in [
            (3, 1_500),
            (100, 1_500),
            (100, 2_006),
            (900, 1_100),
            (3, 900),
        ] {
            assert_selected_alike(&text, &[line(1_000), set(from, to)]);
        }
    }

    /// A range from a short table, which is one piece, to the end of a long one
    /// whose only text is there: it begins with text above the window, and ends
    /// with text below it.
    #[test]
    fn a_range_from_a_short_table_marks_the_rows_that_the_whole_does() {
        let short = "| a | b |\n|---|---|\n| c | d |\n";
        let none = "|  |  |\n".repeat(1_500);
        let text = format!("{short}\n|  |  |\n|---|---|\n{none}| x | y |\n");
        let range = json!({"start": {"line": 3}, "end": {"line": 1_507, "col": 5}});
        let steps = [line(698), ("sel.set", json!({ "range": range }))];
        assert_selected_alike_in("short-table.md", &text, &steps);
    }

    /// The header and all records but the last are without text: the cursor
    /// on one is drawn where the text of the last begins.
    #[test]
    fn a_cursor_far_above_the_first_text_is_drawn_in_its_column() {
        let text = format!("{},,x,y\n", ",,,\n".repeat(1_500));
        let column = ("view.column", json!({"enabled": true}));
        assert_selected_alike(&text, &[line(20), column.clone()]);
        assert_selected_alike(&text, &[line(700), column]);
    }

    /// `view.hscroll`'s reach is the same whether the view lays out a
    /// window or the whole document: both measure the widest line with
    /// the layout's widths (U+17D8 is 2 cells there, 3 to ratatui).
    #[test]
    fn the_widest_line_is_measured_alike_in_a_window_and_whole() {
        let size = Size {
            width: 40,
            height: 12,
        };
        let mut text: Vec<String> = (1..=200).map(|i| format!("line {i}")).collect();
        text[2] = "\u{17d8}".repeat(40);
        let (_tmp, path) = file("widest.txt", &text.join("\n"));
        let mut offsets = Vec::new();
        for whole in [false, true] {
            let mut session = shown_at(&path, size, whole);
            let reached = session
                .dispatch("view.hscroll", json!({"offset": 1000}))
                .unwrap();
            offsets.push(reached["offset"].clone());
        }
        assert_eq!(offsets[0], offsets[1], "window, whole: {offsets:?}");
        assert_eq!(offsets[0], json!(80 - 40));
    }

    /// The text of the row that `locate_from` gives for source line `line`
    /// of `text`, laid out in a window.
    fn row_from(name: &str, text: &str, line: usize) -> String {
        let (_dir, path) = file(name, text);
        let size = Size {
            width: 40,
            height: 12,
        };
        let mut session = shown_at(&path, size, false);
        let area = view(&mut session).area_mut();
        let row = area.locate_from(line) - area.base;
        let runs = area.layout.lines[row].runs.iter();
        runs.map(|run| run.text.as_str()).collect()
    }

    /// Far below the first window too: that no row held is after the line
    /// says nothing of the rest of the document.
    #[test]
    fn a_line_with_no_row_after_it_gives_the_last_row() {
        let text = format!("{}\n\n", paragraphs("Paragraph 1."));
        assert_eq!(row_from("doc.md", &text, 161), "Paragraph 80.");
        assert_eq!(row_from("doc.md", &text, 1000), "Paragraph 80.");
        assert_eq!(row_from("doc.txt", "one\ntwo\n\n", 4), "");
    }

    /// The next text may be far below the pieces that the line is looked for
    /// in: link definitions have no row. A definition itself is not blank.
    #[test]
    fn only_a_blank_line_named_by_its_number_has_the_row_after_it() {
        let definitions = "[l]: x.md\n".repeat(300);
        let above = paragraphs("Paragraph 1.");
        let text = format!("{above}\n\n{definitions}\n{above}");
        let blank = above.lines().count() + 2;
        let (_dir, path) = file("doc.md", &text);
        let size = Size {
            width: 40,
            height: 12,
        };
        let mut session = shown_at(&path, size, false);
        let area = view(&mut session).area_mut();
        let (before, after) = (area.locate(blank), area.locate_from(blank));
        assert!(before < after, "the premise");
        for from in [0, before, after + 100] {
            area.place(from, from);
            assert_eq!(area.locate_named(blank), after, "from {from}");
            area.place(from, from);
            assert_eq!(area.locate_revealed(blank), after, "from {from}");
            assert_eq!(area.locate_named(blank + 1), area.locate(blank + 1));
        }
    }

    /// The rule under a header has no text.
    #[test]
    fn a_line_below_a_table_of_a_header_gives_the_header() {
        assert_eq!(row_from("doc.csv", "a,b\n\n\n", 3).trim_end(), " a │ b");
        let markdown = "|a|b|\n|-|-|\n\n\n";
        assert_eq!(row_from("doc.md", markdown, 4).trim_end(), " a │ b");
    }
}
