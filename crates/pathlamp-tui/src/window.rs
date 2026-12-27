//! The window: a view lays out only the pieces of the document near what
//! it shows, and counts layout lines over the whole document all the
//! same.
//!
//! **Pieces.** The window counts in the document's pieces
//! (`pathlamp_layout::Pieces`, [`DocView::pieces`]): its top-level
//! blocks, with a source line longer than `pathlamp_layout::PIECE_BYTES`
//! cut into several, each laid out and measured on its own (P98). A file
//! of one line of 16 MiB is then a thousand pieces, as a file of a
//! thousand lines is a thousand blocks, and the window holds the few
//! near the screen. The table is made when a document is first laid
//! out, and again when the options start or stop formatting it (a
//! formatted line is not cut); [`DocView::blocks`] is its length.
//!
//! A [`DocView`] that knows its rows (the document area's, once a client
//! is attached) lays out a **window** of consecutive pieces
//! (`DocView::window`) through `pathlamp_layout::layout_pieces`: the
//! pieces whose lines cover [`ABOVE`] screens above the screen and
//! [`BELOW`] below it, as far as the document goes. `DocView::layout`
//! holds the window's lines only; `top` and `cursor` stay indices into
//! them, so whatever reads the layout on and near the screen reads it as
//! before. `DocView::base` is the layout line of the whole document the
//! window's first line is: the motions and the reports count in
//! **global** lines, `base` plus a local index, so `view.info`'s `top`,
//! `view.scroll`'s result and `view.cursor`'s `index` are the whole
//! document's numbers (`docs/decisions.md`, P59).
//!
//! The window slides when what a motion lands on is not within [`SLACK`]
//! screens of its edges: the pieces of the new window that the old one
//! holds are reused, the others laid out, and the pieces beyond the new
//! window dropped. So scrolling lays each piece out once while it stays
//! in the window. With the lines chopped (wrapping off, or scrolled
//! sideways) a piece of a long line is one row, as costly as a screen of
//! wrapped rows: the window then holds no more than [`REACH`] bytes of
//! source beyond the lines it is placed for on either side, and is
//! placed anew once it holds more than twice that beyond the screen it is
//! asked to show (a window placed around a screen of a long line's pieces
//! is not kept for a screen of the short lines above them). Pieces asked
//! for by name (going to a line or an offset) need only be held: the
//! screen that follows them applies the check, so a turn lays each piece
//! out once.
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
//! over the lines ([`DocView::reach`]), a selection's free end put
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

use std::collections::HashSet;
use std::ops::Range;

use pathlamp_layout::{BlockHeight, Layout, LayoutOptions, Line, Piece, Pieces, line_width};

use crate::motion::{block_starts, first_layout_line, heading_starts, last_layout_line, stepped};
use crate::view::DocView;

/// Lays out a window of pieces of a piece table at a width in columns,
/// reusing the pieces of a previous window (its layout and its pieces).
pub(crate) type WindowLayout = Box<
    dyn Fn(&Pieces, usize, &LayoutOptions, Range<usize>, Option<(&Layout, Range<usize>)>) -> Layout
        + Send,
>;

/// Measures a range of pieces of a piece table at a width in columns.
pub(crate) type Measurer =
    Box<dyn Fn(&Pieces, usize, &LayoutOptions, Range<usize>) -> Vec<BlockHeight> + Send>;

/// The screens of lines a window covers above the screen when it is
/// placed.
const ABOVE: usize = 2;

/// The screens of lines a window covers below the screen when it is
/// placed.
const BELOW: usize = 3;

/// The screens of lines a window must still cover above and below the
/// screen, else it slides.
const SLACK: usize = 1;

/// The fewest pieces the height pass measures at a time when it measures
/// on to a line.
const CHUNK: usize = 64;

/// The source bytes past which the height pass stops measuring at a
/// time, [`CHUNK`] pieces or not (at least one piece).
const SOURCE: usize = 64 * 1024;

/// The source bytes beyond the lines it is placed for that a window of
/// chopped lines holds on either side, at least a piece: a piece of a
/// long line is a row then ([`DocView::hold`]).
const REACH: usize = 64 * 1024;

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
/// drawings ([`DocView::kept_but_drawings`]), or shows the document again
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
}

impl Kept {
    /// This height pass, of `document`, for a layout with `drawings` in place
    /// of those it was measured with.
    pub(crate) fn but_drawings(
        self,
        document: &pathlamp_core::Document,
        drawings: &pathlamp_layout::Drawings,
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
fn drawn_otherwise<'a>(
    had: &'a pathlamp_layout::Drawings,
    now: &'a pathlamp_layout::Drawings,
) -> HashSet<&'a str> {
    let ids = had.keys().chain(now.keys());
    ids.filter(|id| had.get(*id) != now.get(*id))
        .filter_map(|id| id.split('.').next())
        .collect()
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
        let Some(top) = self.layout.lines.get(self.top) else {
            return 0;
        };
        let line = top.source.start.line;
        let above = &self.layout.lines[..self.top];
        let before = above.iter().rposition(|row| row.source.start.line < line);
        if let Some(before) = before {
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
                let mut rows = layout.lines.iter();
                let at = rows.position(|row| row.source.start.line >= line)?;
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

    /// Makes the piece table of the document shown for `options`
    /// ([`DocView::pieces`]), unless it was made for options that cut
    /// the same blocks: only a plan (`view.format`) changes which.
    pub(crate) fn cut_pieces(&mut self, options: &LayoutOptions) {
        let plain = options.format.is_none();
        if self.cut == Some(plain) {
            return;
        }
        let shown = self.document.as_ref().and(self.shown.as_deref());
        self.pieces = shown.map_or_else(Pieces::default, |document| {
            pathlamp_layout::pieces(document, options)
        });
        self.blocks = self.pieces.len();
        self.cut = shown.map(|_| plain);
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
    /// does. Several for a long source line.
    fn pieces_of_line(&self, line: usize) -> Range<usize> {
        let Some(document) = self.shown.as_deref() else {
            return 0..0;
        };
        let block = document
            .blocks
            .partition_point(|block| block.source.start.line <= line)
            .saturating_sub(1);
        self.pieces.of_block(block)
    }

    /// The source offsets just outside a layout of the pieces `pieces`
    /// that are of the same source line as the layout's first row and
    /// its last: the end of the piece before, when the first piece does
    /// not start its line, and the start of the piece after, when the
    /// last does not end it. What a row at the layout's edge reads of
    /// the rows beyond it.
    pub(crate) fn seams(&self, pieces: &Range<usize>) -> (Option<usize>, Option<usize>) {
        if !self.windowed || pieces.is_empty() {
            return (None, None);
        }
        let before = self
            .piece(pieces.start)
            .filter(|piece| !piece.first)
            .map(|piece| piece.bytes.start - 1);
        let after = self
            .piece(pieces.end)
            .filter(|piece| !piece.first)
            .map(|piece| piece.bytes.start);
        (before, after)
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

    /// The height pass to keep for a layout of the document shown with
    /// `drawings` in place of those it has: only the blocks that have
    /// another drawing, or one in them, are measured again. `None` for a
    /// view that lays out no window.
    pub(crate) fn kept_but_drawings(&self, drawings: &pathlamp_layout::Drawings) -> Option<Kept> {
        let shown = self.shown.as_deref().filter(|_| self.windowed)?;
        let others = drawn_otherwise(&self.options.drawings, drawings);
        let options = LayoutOptions {
            drawings: drawings.clone(),
            ..self.layout_options()
        };
        let changed = |block: usize| others.contains(shown.blocks[block].id.as_str());
        Some(self.kept_unless(shown, options, changed))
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
        if kept.width != self.text_width || kept.options != options || kept.pieces != self.pieces {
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
    /// global lines `lines` with [`SLACK`] screens around them, as far as
    /// the document has them, and the pieces `blocks`; `force` places it
    /// anew even so. `top` and `cursor` stay on their global lines where
    /// the new window holds them; a caller that moves them reads them
    /// first.
    fn hold(&mut self, lines: Range<usize>, blocks: Option<Range<usize>>, force: bool) {
        if !self.windowed {
            return;
        }
        let screen = self.rows.unwrap_or(1).max(1);
        // Chopped, the pieces a screen's lines are in: a window that holds
        // more than twice `REACH` beyond them is placed anew, so that one
        // placed around a screen of a long line's pieces is not kept for
        // a screen far from them. Pieces asked for by name only need to
        // be held: each caller that moves the screen to them then slides
        // to the screen, which applies the check, and a window cut to
        // the pieces would be laid out again for that screen.
        let shown = (blocks.is_none() && self.chops()).then(|| {
            let first = self.block_at(lines.start);
            first..self.block_at(lines.end.saturating_sub(1)).max(first) + 1
        });
        let held = |view: &Self| {
            let window = &view.window;
            let first = window.start == 0 || view.base + SLACK * screen <= lines.start;
            let end = view.base + view.layout.lines.len();
            let last = window.end >= view.blocks || end >= lines.end + SLACK * screen;
            let blocks = blocks
                .as_ref()
                .is_none_or(|b| window.start <= b.start && b.end <= window.end);
            let near = shown.as_ref().is_none_or(|shown| view.near(shown));
            !window.is_empty() && first && last && blocks && near
        };
        if !force && held(self) {
            return;
        }
        let low = lines.start.saturating_sub(ABOVE * screen);
        let high = lines.end.saturating_add(BELOW * screen);
        let mut first = self.block_at(low);
        let mut last = if self.chops() {
            // Chopped, a piece of a long line is one row as costly to lay
            // out and measure as a screen of wrapped rows: the window
            // holds no more than `REACH` bytes beyond the lines asked for.
            let shown = self.block_at(lines.start);
            first = first.max(self.reach_back(shown));
            let shown = self.block_at(lines.end.saturating_sub(1)) + 1;
            let reach = self.reach_on(shown);
            self.measure_lines_within(high.saturating_sub(1), reach);
            let measured = &self.measure.starts[..reach.min(self.measure.heights.len())];
            measured
                .partition_point(|&start| start < high)
                .max(shown)
                .min(reach)
        } else {
            self.block_at(high.saturating_sub(1)) + 1
        };
        if let Some(blocks) = &blocks {
            first = first.min(blocks.start);
            last = last.max(blocks.end);
        }
        let last = last.min(self.blocks);
        self.measure_to(last);
        let options = self.layout_options();
        let Some(window_layout) = &self.window_layout else {
            return;
        };
        let previous = (!self.window.is_empty()).then(|| (&self.layout, self.window.clone()));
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

    /// Whether the window holds no more than twice [`REACH`] bytes of
    /// source before the pieces `shown` and after them, or a single piece
    /// on a side that holds more.
    fn near(&self, shown: &Range<usize>) -> bool {
        // Past the last piece, the end of the text.
        let text = self.text.as_ref().map_or(0, |source| source.text().len());
        let start = |piece: usize| self.piece_start(piece).unwrap_or(text);
        let window = &self.window;
        let above = window.start + 1 >= shown.start
            || start(shown.start).saturating_sub(start(window.start)) <= 2 * REACH;
        let below = window.end <= shown.end + 1
            || start(window.end).saturating_sub(start(shown.end)) <= 2 * REACH;
        above && below
    }

    /// The first piece from which the source to piece `piece` is no more
    /// than [`REACH`] bytes, the piece before `piece` at least.
    fn reach_back(&self, piece: usize) -> usize {
        let Some(end) = self.piece_start(piece) else {
            return piece.saturating_sub(1);
        };
        let (mut low, mut high) = (0, piece);
        while low < high {
            let middle = low + (high - low) / 2;
            let near = self
                .piece_start(middle)
                .is_some_and(|start| end - start <= REACH);
            if near {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low.min(piece.saturating_sub(1))
    }

    /// The end of the pieces from piece `piece` whose source is no more
    /// than [`REACH`] bytes, one piece at least, as far as the document
    /// has them.
    fn reach_on(&self, piece: usize) -> usize {
        let Some(start) = self.piece_start(piece) else {
            return self.blocks;
        };
        // The first piece after `piece` that starts `REACH` bytes past
        // it, or the end.
        let (mut low, mut high) = (piece + 1, self.blocks.max(piece + 1));
        while low < high {
            let middle = low + (high - low) / 2;
            let far = self
                .piece_start(middle)
                .is_none_or(|end| end - start > REACH);
            if far {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low.min(self.blocks)
    }

    /// Slides the window to show global lines `top` and `cursor`, and puts
    /// the top and the cursor on them.
    pub(crate) fn place(&mut self, top: usize, cursor: usize) {
        if cursor != self.global_cursor() {
            self.placed = None;
        }
        self.slide(top, cursor, false);
        self.top = top.saturating_sub(self.base);
        self.cursor = cursor.saturating_sub(self.base);
    }

    /// Slides the window to hold the screen from global line `top` and the
    /// cursor at `cursor`; see [`DocView::hold`].
    pub(crate) fn slide(&mut self, top: usize, cursor: usize, force: bool) {
        let screen = self.rows.unwrap_or(1).max(1);
        let lines = top.min(cursor)..top.saturating_add(screen).max(cursor.saturating_add(1));
        self.hold(lines, None, force);
    }

    /// Slides the window to hold piece `piece`, the piece before it and
    /// `after` pieces from it on, which is where the layout lines that
    /// show a source line of the piece are.
    fn hold_around(&mut self, piece: usize, after: usize) {
        self.hold_blocks(piece.saturating_sub(1)..piece.saturating_add(after));
    }

    /// Slides the window to hold the pieces `blocks`, as far as the
    /// document has them.
    fn hold_blocks(&mut self, blocks: Range<usize>) {
        if !self.windowed {
            return;
        }
        let blocks = blocks.start.min(self.blocks)..blocks.end.min(self.blocks);
        self.measure_to(blocks.end);
        let lines = self.measure.starts[blocks.start]..self.measure.starts[blocks.end];
        self.hold(lines, Some(blocks), false);
    }

    /// Slides the window to hold the piece that holds source offset
    /// `offset` and the piece after it, so that the layout's position map
    /// finds the cell of the offset as it does in the whole document: a
    /// cell of that piece, or the first of the next for an offset between
    /// the two.
    pub(crate) fn hold_offset(&mut self, offset: usize) {
        let piece = self.block_of_offset(offset);
        self.hold_blocks(piece..piece.saturating_add(2));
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
        self.hold(line..line + 1, None, false);
        line.checked_sub(self.base)
            .filter(|&local| local < self.layout.lines.len())
    }

    /// The piece that holds source offset `offset`: the last that starts
    /// at it or before it, the first when none does.
    pub(crate) fn block_of_offset(&self, offset: usize) -> usize {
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
            .then(|| self.piece_start(self.window.start))
            .flatten();
        let end = self.piece_start(self.window.end);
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
        let piece = self.block_of_offset(offset);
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
    /// [`first_layout_line`] finds it in the whole document; the window
    /// slides to hold it.
    pub(crate) fn locate(&mut self, line: usize) -> usize {
        self.hold_around(self.pieces_of_line(line).start, 2);
        self.base + first_layout_line(&self.layout, line)
    }

    /// The global layout line of the last row of source line `line`, as
    /// [`last_layout_line`] finds it; the window slides to hold it.
    pub(crate) fn locate_last(&mut self, line: usize) -> usize {
        let pieces = self.pieces_of_line(line);
        self.hold_around(pieces.end.saturating_sub(1).max(pieces.start), 2);
        self.base + last_layout_line(&self.layout, line)
    }

    /// The first global layout line that starts at or after source line
    /// `line`, 0 when there is none; the window slides to hold it.
    pub(crate) fn locate_from(&mut self, line: usize) -> usize {
        let mut after = 3;
        let first = self.pieces_of_line(line).start;
        loop {
            self.hold_around(first, after);
            let found = self
                .layout
                .lines
                .iter()
                .position(|l| l.source.start.line >= line);
            match found {
                Some(index) => return self.base + index,
                None if self.window.end >= self.blocks || !self.windowed => return 0,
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
        let found = self.locate_by(row_holding, line, start);
        let Some(at) = found.checked_sub(self.base) else {
            return found;
        };
        found - same_start_above(&self.layout, at)
    }

    /// [`Self::row_starting`] without sliding the window, so that the view
    /// stays as it is: a line that starts above the window, far up a long
    /// line, is looked up in its piece laid out alone.
    pub(crate) fn row_started(&mut self, line: usize) -> usize {
        let start = self.text.as_ref().and_then(|text| text.line_text(line));
        let found = start.and_then(|text| {
            let start = text.start;
            let first = |layout: &Layout| {
                let at = row_holding(layout, line, start)?;
                Some(at - same_start_above(layout, at))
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
    /// Of several that start there (a table row that wraps) it is
    /// `within` rows below the first, or the last; of a drawing it is the
    /// first. The window slides to hold it.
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
        let starts = |line: &Line| line.source.start.offset == text;
        let rows = &self.layout.lines[..(found + 1).saturating_sub(self.base)];
        let same = rows.iter().rev().take_while(|line| starts(line)).count();
        found - same.saturating_sub(within + 1)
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
        let starts_on = |view: &Self, at: usize| view.layout.lines[at].source.start.line;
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
        let line = starts_on(self, at).max(line);
        let wanted = first.saturating_add(row.unsigned_abs());
        if let Some(at) = self.reach(wanted) {
            let from = first.saturating_sub(self.base);
            // The further lines of a table row are at its end, which can be
            // on a later source line.
            let of_row = table_row_lines(&self.layout, from).unwrap_or(from..from);
            let next = |at: &usize| !of_row.contains(at) && starts_on(self, *at) > line;
            match (from..=at).find(next) {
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
    /// wraps, the line that draws it ([`row_showing`]). [`Self::locate_from`]
    /// when no line does, or the one found ends before `line` (an offset
    /// that does not belong to the line); the window slides to hold it.
    pub(crate) fn locate_holding(&mut self, line: usize, offset: usize) -> usize {
        self.locate_by(row_showing, line, offset)
    }

    /// [`Self::locate_holding`] with the line of the layout that `row` finds.
    fn locate_by(
        &mut self,
        row: fn(&Layout, usize, usize) -> Option<usize>,
        line: usize,
        offset: usize,
    ) -> usize {
        let pieces = self.pieces_of_line(line);
        let last = pieces.end.saturating_sub(1).max(pieces.start);
        let piece = self.block_of_offset(offset).clamp(pieces.start, last);
        self.hold_around(piece, 3);
        match row(&self.layout, line, offset) {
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
                block += 1;
            } else {
                for line in starts.into_iter().rev().map(|s| start + s) {
                    if line < at && left > 0 {
                        at = line;
                        left -= 1;
                    }
                }
                match block.checked_sub(1) {
                    Some(previous) => block = previous,
                    None => break,
                }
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

    /// Brings global lines `top` and `cursor` inside the document and
    /// `rows` rows, and puts the view there.
    pub(crate) fn settle_at(&mut self, top: usize, cursor: usize, rows: usize) {
        let lines = self.lines_upto(top.saturating_add(rows));
        let top = top.min(lines.saturating_sub(rows));
        let last = top
            .saturating_add(rows.max(1) - 1)
            .min(lines.saturating_sub(1));
        let cursor = cursor.clamp(top, last.max(top));
        self.place(top, cursor);
    }

    /// How far the widest line of the document reaches past the width it
    /// was laid out at: the last offset `view.hscroll` can reach. Lines
    /// are measured as the layout measures them
    /// (`pathlamp_layout::line_width`): in a window the height pass gives
    /// every block's widest line, else the whole layout's lines do.
    pub(crate) fn max_hscroll(&mut self) -> usize {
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

    /// The widest line of the document with the lines chopped, in cells
    /// as the layout counts them, from the layout when it is chopped,
    /// else from a layout of the whole document, or the height pass
    /// when the view lays out windows.
    fn widest_chopped(&mut self, options: &LayoutOptions) -> usize {
        if !self.chops() {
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

/// The line of `layout` that holds source offset `offset`, which is on
/// source line `line`; see [`DocView::locate_holding`].
fn row_holding(layout: &Layout, line: usize, offset: usize) -> Option<usize> {
    let holds = |l: &Line| l.source.start.offset <= offset && l.source.start.line <= line;
    let found = layout.lines.iter().rposition(holds)?;
    (layout.lines[found].source.end.line >= line).then_some(found)
}

/// [`row_holding`], but in a table row of several lines the one that draws
/// the character at `offset`: the source of such a row's first line is all of
/// the row's, and its other lines are at its end. An offset that draws nothing
/// is on the line with the row's next text, or on its last. Of the rows of a
/// drawing, which all show the same source, it is the first.
pub(crate) fn row_showing(layout: &Layout, line: usize, offset: usize) -> Option<usize> {
    let held = row_holding(layout, line, offset)?;
    if let Some(rows) = drawing_rows(layout, held) {
        return Some(rows.start);
    }
    Some(drawn_in_table_row(layout, held, offset).unwrap_or(held))
}

/// The rows of the drawing of a diagram that line `at` of `layout` is one
/// of: each shows the whole code of the block. `None` for any other line.
pub(crate) fn drawing_rows(layout: &Layout, at: usize) -> Option<Range<usize>> {
    let row = layout.lines.get(at)?;
    let of_it = |line: &&Line| line.block == row.block && line.source == row.source;
    let above = layout.lines[..at].iter().rev().take_while(of_it).count();
    let rest = layout.lines[at..].iter().take_while(of_it).count();
    let rows = at - above..at + rest;
    let mut runs = layout.lines[rows.clone()]
        .iter()
        .flat_map(|line| &line.runs);
    runs.any(|run| run.class.starts_with("diagram."))
        .then_some(rows)
}

/// The line that shows source `offset` in the table row that line `at` of
/// `layout` is of, as the position map has it; `None` when no line of the row
/// does, or `at` is of no table.
pub(crate) fn drawn_in_table_row(layout: &Layout, at: usize, offset: usize) -> Option<usize> {
    let row = layout.lines.get(at)?;
    row.row?;
    let drawn = layout.map.to_cell(offset)?.line;
    let line = layout.lines.get(drawn)?;
    (line.row == row.row && line.block == row.block).then_some(drawn)
}

/// The lines of `layout` of the table row that line `at` is of; `None` when
/// it is of no table.
pub(crate) fn table_row_lines(layout: &Layout, at: usize) -> Option<Range<usize>> {
    let row = layout.lines.get(at)?;
    row.row?;
    let of_it = |line: &&Line| line.row == row.row && line.block == row.block;
    let above = layout.lines[..at].iter().rev().take_while(of_it).count();
    let rest = layout.lines[at..].iter().take_while(of_it).count();
    Some(at - above..at + rest)
}

/// How many lines just above line `at` of `layout` show the same source
/// from its start on, blank ones left out: the rows of a table row that
/// wraps.
fn same_start_above(layout: &Layout, at: usize) -> usize {
    let Some(last) = layout.lines.get(at) else {
        return 0;
    };
    let start = last.source.start.offset;
    let shows = |row: &&Line| !row.runs.is_empty() && row.source.start.offset == start;
    let above = layout.lines[..at].iter().rev();
    above.take_while(shows).count()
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
}
