//! The window: a view lays out only the top-level blocks near what it
//! shows, and counts layout lines over the whole document all the same.
//!
//! A [`DocView`] that knows its rows (the document area's, once a client
//! is attached) lays out a **window** of consecutive top-level blocks
//! (`DocView::window`) through `pathlamp_layout::layout_window`: the
//! blocks whose lines cover [`ABOVE`] screens above the screen and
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
//! screens of its edges: the blocks of the new window that the old one
//! holds are reused, the others laid out, and the blocks beyond the new
//! window dropped. So scrolling lays each block out once while it stays
//! in the window.
//!
//! **The height pass** (`pathlamp_layout::heights_range`) measures the
//! blocks without laying them out: each block's height, its first line
//! with text, its heading starts and its widest line. It is measured as
//! a prefix, on demand: the blocks above the window to know `base`, the
//! blocks to a line a motion needs, all of them only for what needs the
//! whole document (the last line, `G`, the widest line). A measure on to
//! a line takes at least [`CHUNK`] blocks at a time, but stops once their
//! source passes [`SOURCE`] bytes, so a document of a few huge
//! paragraphs measures the blocks the screen needs. It is kept until the
//! width or the options change ([`DocView::lay_out`]); a reweave, the
//! same text with more links woven in, keeps it and measures again only
//! the top-level blocks that changed ([`DocView::kept`]).
//!
//! **Beyond the window.** What reads the layout away from the screen
//! slides the window first: the column cursor's motions as they walk
//! over the lines ([`DocView::reach`]), a selection's free end put
//! anywhere ([`DocView::hold_offset`]), a column placed on a line far
//! away ([`DocView::locate`]). What only asks about an offset outside
//! the window, the sticky column of a column cursor scrolled away from
//! or the row a selection's anchor is on, is answered from that
//! offset's top-level block laid out alone ([`DocView::aside`]), not
//! from a wider window. So the window is bounded by the screen whatever
//! the view is doing. A view without rows (the directory pane's, or the
//! area's before a client is attached) lays out the whole document
//! ([`DocView::lay_out`]); attaching a client gives the area its rows
//! before it is laid out.

use std::ops::Range;

use pathlamp_layout::{BlockHeight, Layout, LayoutOptions, line_width};

use crate::motion::{block_starts, first_layout_line, heading_starts, last_layout_line, stepped};
use crate::view::DocView;

/// Lays out a window of top-level blocks at a width in columns, reusing
/// the blocks of a previous window (its layout and its blocks).
pub(crate) type WindowLayout = Box<
    dyn Fn(usize, &LayoutOptions, Range<usize>, Option<(&Layout, Range<usize>)>) -> Layout + Send,
>;

/// Measures a range of top-level blocks at a width in columns.
pub(crate) type Measurer =
    Box<dyn Fn(usize, &LayoutOptions, Range<usize>) -> Vec<BlockHeight> + Send>;

/// The screens of lines a window covers above the screen when it is
/// placed.
const ABOVE: usize = 2;

/// The screens of lines a window covers below the screen when it is
/// placed.
const BELOW: usize = 3;

/// The screens of lines a window must still cover above and below the
/// screen, else it slides.
const SLACK: usize = 1;

/// The fewest blocks the height pass measures at a time when it measures
/// on to a line.
const CHUNK: usize = 64;

/// The source bytes past which the height pass stops measuring at a
/// time, [`CHUNK`] blocks or not (at least one block).
const SOURCE: usize = 64 * 1024;

/// The most blocks [`DocView::aside`] keeps laid out: one for the column
/// cursor's offset and one for a selection's anchor, and room for both
/// ends of a selection.
const ASIDE: usize = 4;

/// What the height pass has measured: the first blocks of the document,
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
    /// The lines of the blocks measured.
    fn lines(&self) -> usize {
        self.starts.last().copied().unwrap_or(0)
    }
}

/// The height pass of a view kept for its next layout, which shows the
/// same text with more links woven in ([`DocView::kept`]).
pub(crate) struct Kept {
    /// The text width and the options it was measured at: the next
    /// layout keeps it only at the same.
    width: usize,
    options: LayoutOptions,
    measure: Measure,
    /// The measured blocks the new document has otherwise, in order.
    changed: Vec<usize>,
}

#[cfg(test)]
impl Measure {
    /// The heights of the blocks measured, and the global layout line
    /// each starts on with the line after the last; for tests.
    pub(crate) fn measured(&self) -> (&[BlockHeight], &[usize]) {
        (&self.heights, &self.starts)
    }
}

/// The blocks of `blocks` that are not in `kept`: what a window layout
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

    /// Measures the blocks below block `end`.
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
        for height in measurer(self.text_width, &options, have..end) {
            let next = self.measure.lines() + height.height;
            self.measure.starts.push(next);
            self.measure.heights.push(height);
        }
    }

    /// Measures until the blocks measured reach past global line `line`,
    /// or every block is.
    fn measure_lines(&mut self, line: usize) {
        while self.measure.heights.len() < self.blocks && self.measure.lines() <= line {
            let have = self.measure.heights.len();
            let short = line.saturating_sub(self.measure.lines()).saturating_add(1);
            let before = self.measure.heights.len();
            self.measure_to(self.within_source(have, have.saturating_add(short.max(CHUNK))));
            if self.measure.heights.len() == before {
                return;
            }
        }
    }

    /// The end of the blocks from block `from` to block `to` that the
    /// height pass measures at a time: `to`, or the first block whose
    /// source and the blocks' before it from `from` passes [`SOURCE`]
    /// bytes, whichever comes first; at least one block.
    fn within_source(&self, from: usize, to: usize) -> usize {
        let to = to.min(self.blocks);
        let Some(&start) = self.block_offsets.get(from) else {
            return to;
        };
        let ends = self.block_offsets.get(from + 1..to).unwrap_or(&[]);
        let within = ends.partition_point(|&end| end.saturating_sub(start) < SOURCE);
        (from + 1 + within).min(to)
    }

    /// The height pass to keep for a layout of `new`, the document `old`
    /// the view shows with more links woven in: what the view has
    /// measured, and which of those blocks `new` has otherwise (a new
    /// link, or a link's id counted on after one). `None` for a view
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
        let measured = self.measure.heights.len();
        let blocks = old.blocks[..measured].iter().zip(&new.blocks[..measured]);
        let changed = blocks
            .enumerate()
            .filter(|(_, (old, new))| old != new)
            .map(|(index, _)| index)
            .collect();
        Some(Kept {
            width: self.text_width,
            options: self.layout_options(),
            measure: self.measure.clone(),
            changed,
        })
    }

    /// Takes the height pass `kept` as this layout's, if it was measured
    /// at the layout's width and options: the blocks it names changed
    /// are measured again and the starts counted anew.
    pub(crate) fn keep(&mut self, kept: Kept) {
        let options = self.layout_options();
        if kept.width != self.text_width || kept.options != options {
            return;
        }
        let Some(measurer) = &self.measurer else {
            return;
        };
        let mut measure = kept.measure;
        for &block in &kept.changed {
            if let Some(height) = measurer(self.text_width, &options, block..block + 1).pop() {
                measure.heights[block] = height;
            }
        }
        measure.starts.truncate(1);
        for height in &measure.heights {
            let next = measure.lines() + height.height;
            measure.starts.push(next);
        }
        self.measure = measure;
    }

    /// The block global line `line` is in; the last block for a line past
    /// the end.
    fn block_at(&mut self, line: usize) -> usize {
        self.measure_lines(line);
        let measured = self.measure.heights.len();
        self.measure.starts[..measured]
            .partition_point(|&start| start <= line)
            .saturating_sub(1)
    }

    /// The block source line `line` is in: the last that starts on it or
    /// before it, the first when none does.
    fn block_of_line(&self, line: usize) -> usize {
        self.block_lines
            .partition_point(|&start| start <= line)
            .saturating_sub(1)
    }

    /// Slides the window, if the view lays out one, so that it holds the
    /// global lines `lines` with [`SLACK`] screens around them, as far as
    /// the document has them, and the blocks `blocks`; `force` places it
    /// anew even so. `top` and `cursor` stay on their global lines where
    /// the new window holds them; a caller that moves them reads them
    /// first.
    fn hold(&mut self, lines: Range<usize>, blocks: Option<Range<usize>>, force: bool) {
        if !self.windowed {
            return;
        }
        let screen = self.rows.unwrap_or(1).max(1);
        let held = |view: &Self| {
            let window = &view.window;
            let first = window.start == 0 || view.base + SLACK * screen <= lines.start;
            let end = view.base + view.layout.lines.len();
            let last = window.end >= view.blocks || end >= lines.end + SLACK * screen;
            let blocks = blocks
                .as_ref()
                .is_none_or(|b| window.start <= b.start && b.end <= window.end);
            !window.is_empty() && first && last && blocks
        };
        if !force && held(self) {
            return;
        }
        let low = lines.start.saturating_sub(ABOVE * screen);
        let high = lines.end.saturating_add(BELOW * screen);
        let mut first = self.block_at(low);
        let mut last = self.block_at(high.saturating_sub(1)) + 1;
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
        let layout = window_layout(self.text_width, &options, first..last, previous);
        let (top, cursor) = (self.global_top(), self.global_cursor());
        self.layout = layout;
        self.window = first..last;
        self.base = self.measure.starts[first];
        self.top = top.saturating_sub(self.base);
        self.cursor = cursor.saturating_sub(self.base);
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

    /// Slides the window to hold source line `line`'s block and the
    /// blocks on either side of it, which is where the layout lines that
    /// show the line are.
    fn hold_line(&mut self, line: usize, after: usize) {
        let block = self.block_of_line(line);
        self.hold_blocks(block.saturating_sub(1)..block.saturating_add(after));
    }

    /// Slides the window to hold the top-level blocks `blocks`, as far as
    /// the document has them.
    fn hold_blocks(&mut self, blocks: Range<usize>) {
        if !self.windowed {
            return;
        }
        let blocks = blocks.start.min(self.blocks)..blocks.end.min(self.blocks);
        self.measure_to(blocks.end);
        let lines = self.measure.starts[blocks.start]..self.measure.starts[blocks.end];
        self.hold(lines, Some(blocks), false);
    }

    /// Slides the window to hold the block that holds source offset
    /// `offset` and the block after it, so that the layout's position map
    /// finds the cell of the offset as it does in the whole document: a
    /// cell of that block, or the first of the next for an offset between
    /// the two.
    pub(crate) fn hold_offset(&mut self, offset: usize) {
        let block = self.block_of_offset(offset);
        self.hold_blocks(block..block.saturating_add(2));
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

    /// The top-level block that holds source offset `offset`: the last
    /// that starts at it or before it, the first when none does.
    pub(crate) fn block_of_offset(&self, offset: usize) -> usize {
        self.block_offsets
            .partition_point(|&start| start <= offset)
            .saturating_sub(1)
    }

    /// The source offsets the window's blocks cover: from the first
    /// block's start, or the text's start for the document's first block,
    /// to the start of the block after the last, or past the text's end;
    /// all of them for a view of the whole document.
    pub(crate) fn window_offsets(&self) -> Range<usize> {
        if self.whole() {
            return 0..usize::MAX;
        }
        let start = (self.window.start > 0)
            .then(|| self.block_offsets.get(self.window.start).copied())
            .flatten();
        let end = self.block_offsets.get(self.window.end).copied();
        start.unwrap_or(0)..end.unwrap_or(usize::MAX)
    }

    /// Whether the layout holds the block that holds source offset
    /// `offset`, so that what the position map says of it is what the
    /// whole document's says.
    pub(crate) fn holds_offset(&self, offset: usize) -> bool {
        self.whole() || self.window.contains(&self.block_of_offset(offset))
    }

    /// `f` of the layout of the top-level block that holds source offset
    /// `offset`, laid out alone at the layout's width and options, with
    /// that layout's line indices: for what is asked about an offset the
    /// window does not hold ([`DocView::holds_offset`]). The last few
    /// blocks laid out so are kept until the view is laid out again.
    /// `None` without a document.
    pub(crate) fn aside<R>(&self, offset: usize, f: impl FnOnce(&Layout) -> R) -> Option<R> {
        let block = self.block_of_offset(offset);
        let mut kept = self.aside.borrow_mut();
        if let Some(at) = kept.iter().position(|(held, _)| *held == block) {
            return Some(f(&kept[at].1));
        }
        let window_layout = self.window_layout.as_ref()?;
        let options = self.layout_options();
        let layout = window_layout(self.text_width, &options, block..block + 1, None);
        if kept.len() >= ASIDE {
            kept.remove(0);
        }
        kept.push((block, layout));
        kept.last().map(|(_, layout)| f(layout))
    }

    /// The global layout line that shows source line `line`, as
    /// [`first_layout_line`] finds it in the whole document; the window
    /// slides to hold it.
    pub(crate) fn locate(&mut self, line: usize) -> usize {
        self.hold_line(line, 2);
        self.base + first_layout_line(&self.layout, line)
    }

    /// The global layout line of the last row of source line `line`, as
    /// [`last_layout_line`] finds it; the window slides to hold it.
    pub(crate) fn locate_last(&mut self, line: usize) -> usize {
        self.hold_line(line, 2);
        self.base + last_layout_line(&self.layout, line)
    }

    /// The first global layout line that starts at or after source line
    /// `line`, 0 when there is none; the window slides to hold it.
    pub(crate) fn locate_from(&mut self, line: usize) -> usize {
        let mut after = 3;
        loop {
            self.hold_line(line, after);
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

    /// The global layout line that holds source offset `offset`, which
    /// is on source line `line`: the last that starts at or before the
    /// offset and on or before the line, so that the second source line
    /// of a joined paragraph is the paragraph's row. [`Self::locate_from`]
    /// when no line does, or the one found ends before `line` (an offset
    /// that does not belong to the line); the window slides to hold it.
    pub(crate) fn locate_holding(&mut self, line: usize, offset: usize) -> usize {
        self.hold_line(line, 3);
        let found = self
            .layout
            .lines
            .iter()
            .rposition(|l| l.source.start.offset <= offset && l.source.start.line <= line)
            .filter(|&index| self.layout.lines[index].source.end.line >= line);
        match found {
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
                (_, Some(measurer)) => measurer(self.text_width, options, 0..self.blocks)
                    .iter()
                    .map(|height| height.widest)
                    .max()
                    .unwrap_or(0),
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
