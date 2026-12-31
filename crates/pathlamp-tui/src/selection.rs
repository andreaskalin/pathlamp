//! Selecting with the keyboard: `sel.start`, `sel.extend`, `sel.set`,
//! `sel.get` and `sel.clear`, the selection state, and its highlight.
//!
//! A selection is view state, like the cursor, and lives in source
//! positions: byte offsets into the text of the document the area shows.
//! Layout's position map says which cell shows which offset, so a gutter,
//! a line number and a frame, which show none, are never selected and
//! never in the text (`sel.get` reads the source range, not the screen).
//!
//! * **Anchor and free end.** `sel.start` turns the column cursor on
//!   ([`crate::column`]) if it is off, on the first character of the
//!   cursor line, and puts both ends at its character: the cursor
//!   mode's selection. The free end is the character the cursor stands
//!   on after any motion of it. `sel.extend` and `sel.set` reach any
//!   character; `sel.extend` moves the cursor to the line of the free
//!   end.
//! * **Without the column cursor** there is a selection only when
//!   `sel.set` made it, as the mouse does outside the mode. The pager's
//!   motions (`view.scroll`, `view.goto`, `view.cursor`) then move its
//!   free end to the start of the text of the line the cursor is on.
//!   `sel.start` on it turns the column cursor on at its free end and
//!   sets the mode: the selection stands, and is the cursor mode's.
//! * **Character mode** covers the characters between the two ends, the
//!   one under each end included, as vi's `v` does: the range is
//!   `[start of the cluster at the lower end, end of the cluster at the
//!   higher end)`. A cluster is a grapheme cluster, so a range never
//!   splits a character, an emoji sequence or a combining mark from its
//!   base. Nor what is written for one character of the text shown: the
//!   end is after both quotes of a doubled one, after all of an entity
//!   ([`DocView::chars_between`]).
//! * **Line mode** covers whole rows as drawn (`docs/decisions.md`,
//!   P48), from the row that shows one end to the row that shows the
//!   other ([`DocView::row_source`]): a row's first character to its
//!   last, out to the start of the source line when no row above shows
//!   that line, and to its end when no row below does, with the line's
//!   terminator then. So a row that is all of its source line is that
//!   line as the source has it, markup and line end included, and a
//!   row of a wrapped or joined paragraph is what it shows and no line
//!   end, the white space it was wrapped at left out. An end no row
//!   shows (an empty line, a fence) stands for its source line. A
//!   spacer (a blank row the layout puts above a block, P53) shows no
//!   source and contributes the empty range at the offset it stands
//!   for, which the selection remembers for its ends: one by rows of
//!   spacers alone is empty, and `sel.get` and `sel.yank` say so.
//! * **A range given as one made by lines** (`sel.set mode=line`, which is
//!   how a triple click selects) is marked as it was given, by characters,
//!   and taken as a selection by lines, the end of the last line left out:
//!   pasted into a shell, a command must not run by itself. Once the free
//!   end moves it is a selection by rows like any other, but that line end
//!   stays left out, since a resize can move the free end too. One `V`
//!   made keeps it, also on what was selected so.
//! * **What is taken** ([`taken_text`]), to copy or to send, is what is
//!   marked, but for a selection made by lines: that takes the whole
//!   lines of the source that its rows show, first and last included,
//!   so that how wide the view is makes no difference (P130). A row of
//!   the record view is a field's and no line of the file: there the
//!   values marked are taken whole, one per line. A formatted view
//!   keeps to its rows, since its file may be one line. What is painted
//!   is what is marked.
//! * **A drawing is selected whole** ([`crate::drawings`]): a range that
//!   has any of the source of a block shown as one has all of it, fences
//!   included, and by lines the whole lines it is on. The ends stay where
//!   they were put, so the range is theirs again once the block is shown
//!   as its source, or the free end has left it ([`DocView::range_of`]).
//! * **Blank rows are marked.** A blank row ([`DocView::empty_row`])
//!   from the first to the last row of a selection, the rows of its
//!   ends and of the cursor included for one made in the mode, shows
//!   one marked cell, where the cursor's would be ([`paint`]).
//! * **`sel.set`** takes a range directly and snaps it outward to
//!   cluster boundaries; `sel.get` returns the snapped range.
//! * **It ends** with `sel.clear`, and when the area shows another
//!   document or a new revision of it ([`crate::view::follow`]); a jump
//!   inside the same text keeps it, unless the column cursor is on:
//!   leaving the cursor mode ends its selection.
//! * **The key context** is `cursor` while the column cursor is on and
//!   the document has the focus, with a selection or without, so that
//!   the mode's keys stay its motions; `select` for a selection while
//!   the column cursor is off, on `record` while the record view is on;
//!   with none of these, `link` while there is something to follow
//!   ([`apply`]).
//! * **In the record view** a selection covers the record's values
//!   only, is painted on their cells, and its text is the selected part
//!   of each value, one per line ([`selection_text`]); see
//!   [`crate::record`].
//!
//! The text is the document's source text: a selection over the rendered
//! `bold` of `**bold**` that includes the markup's source characters
//! yields `**bold**`, one that starts after them yields `bold`. It is
//! that text sanitised, as `doc.text` returns it for the range
//! ([`range_text`]): the offsets are the source's, and a control or bidi
//! character in the range comes back as its visible replacement, since a
//! selection's text is pasted into shells and editors. The byte order
//! mark a file starts with is no part of its text, wherever it goes
//! ([`DocView::file_mark_len`]); a selection of nothing else is none.

use std::cell::{OnceCell, RefCell};
use std::ops::Range;
use std::sync::Arc;

use pathlamp_core::command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_layout::{Cell, Layout};
use pathlamp_text::byte_order_mark_len;
use ratatui::buffer::Buffer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use unicode_segmentation::UnicodeSegmentation;

use crate::column::places_in;
use crate::line_source::{LongGap, partition_point};
use crate::record::{pieces, record_places, value_places};
use crate::style::{cell_style, overlaid, theme_style};
use crate::view::{DocView, ViewState, line_width};

/// Whether `c` is a character of a word: alphanumeric, which a wide CJK
/// character is too, or `_`.
pub(crate) fn is_word_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// The source text of the shown document, and where its lines start,
/// counted as `pathlamp_text::TextStore` counts them (`\n`, `\r\n` and
/// a lone `\r` end a line).
pub(crate) struct Source {
    text: Arc<str>,
    starts: Vec<usize>,
    /// The empty lines, from 1, once they are asked for.
    empty: OnceCell<Vec<usize>>,
    /// The long gap between two texts of a table row that was read last.
    pub(crate) gap: RefCell<Option<LongGap>>,
}

/// Whether `written`, which the layout shows as one thing, writes one
/// character: a doubled quote of a delimited file, an entity of markdown.
/// A fence, a picture and a drawing are shown as one thing too, and are not.
fn writes_one_character(written: &str) -> bool {
    written == "\"\"" || written.starts_with('&') && written.ends_with(';')
}

impl Source {
    pub(crate) fn new(text: &str) -> Self {
        let raw = text.as_bytes();
        let mut starts = vec![0];
        let mut i = 0;
        while i < raw.len() {
            match raw[i] {
                b'\r' if raw.get(i + 1) == Some(&b'\n') => i += 2,
                b'\n' | b'\r' => i += 1,
                _ => {
                    i += 1;
                    continue;
                }
            }
            starts.push(i);
        }
        Source {
            text: text.into(),
            starts,
            empty: OnceCell::new(),
            gap: RefCell::default(),
        }
    }

    /// The source of `text`: `previous` itself when it has that text.
    pub(crate) fn renewed(previous: Option<Source>, text: &str) -> Self {
        match previous {
            Some(previous) if *previous.text == *text => previous,
            _ => Source::new(text),
        }
    }

    /// The whole text.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    fn len(&self) -> usize {
        self.text.len()
    }

    /// The 0-based line `offset` is in.
    fn line_index(&self, offset: usize) -> usize {
        self.starts.partition_point(|&s| s <= offset) - 1
    }

    /// The line that is `count` lines after `line`, both from 1, with empty
    /// lines not counted.
    pub(crate) fn written_after(&self, line: usize, count: usize) -> usize {
        let empty = self.empty_lines();
        let after = &empty[empty.partition_point(|&empty| empty <= line)..];
        // Each empty line up to the one looked for puts it a line further on.
        let (mut low, mut high) = (0, after.len());
        while low < high {
            let middle = low + (high - low) / 2;
            if after[middle] <= line + count + middle {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        line + if count == 0 { 0 } else { count + low }
    }

    /// The empty lines, from 1, in order: found when first asked for.
    fn empty_lines(&self) -> &[usize] {
        self.empty.get_or_init(|| {
            let lines = 1..=self.starts.len();
            let empty = |line: &usize| self.line_text(*line).is_some_and(|text| text.is_empty());
            lines.filter(empty).collect()
        })
    }

    /// The first of the run of empty lines right above line `line`, from 1;
    /// `line` itself when the one above it is not empty.
    pub(crate) fn empty_from(&self, line: usize) -> usize {
        let empty = self.empty_lines();
        let above = empty.partition_point(|&empty| empty < line);
        // In a run, a line and its place among the empty ones rise together.
        let apart = |at: usize| line - empty[at] > above - at;
        let run = partition_point(0..above, apart);
        empty
            .get(run)
            .filter(|_| run < above)
            .copied()
            .unwrap_or(line)
    }

    /// Whether every line after line `line`, from 1, is empty.
    pub(crate) fn ends_empty(&self, line: usize) -> bool {
        let empty = self.empty_lines();
        let after = empty.len() - empty.partition_point(|&empty| empty <= line);
        after == self.starts.len().saturating_sub(line)
    }

    /// The line, from 1, that `offset` is on.
    pub(crate) fn line_at(&self, offset: usize) -> usize {
        self.line_index(offset.min(self.len())) + 1
    }

    /// The bytes of 0-based line `index`, terminator included.
    fn line_span(&self, index: usize) -> Range<usize> {
        let end = self.starts.get(index + 1).copied().unwrap_or(self.len());
        self.starts[index]..end
    }

    /// The bytes of the line numbered `line`, from 1, without its
    /// terminator; `None` for a line the text does not have.
    pub(crate) fn line_text(&self, line: usize) -> Option<Range<usize>> {
        let index = line.checked_sub(1).filter(|&i| i < self.starts.len())?;
        let span = self.line_span(index);
        let text = &self.text[span.clone()];
        let ended = text
            .strip_suffix("\r\n")
            .or_else(|| text.strip_suffix(['\n', '\r']))
            .unwrap_or(text);
        Some(span.start..span.start + ended.len())
    }

    /// Where the line numbered `line`, from 1, ends, its terminator
    /// included; `None` for a line the text does not have.
    pub(crate) fn line_end(&self, line: usize) -> Option<usize> {
        let text = self.line_text(line)?;
        Some(self.terminated(text.end))
    }

    /// The line, from 1, that a layout line whose source is `range`
    /// stands for when it draws nothing of it: the first line that
    /// starts in the range, its end included, else the line the range
    /// starts in. A table's divider, whose range reaches from the end of
    /// the header's cells to the first row's, is the delimiter line.
    pub(crate) fn line_of(&self, range: Range<usize>) -> usize {
        let next = self.starts.partition_point(|&start| start < range.start);
        match self.starts.get(next) {
            Some(&start) if start <= range.end => next + 1,
            _ => self.line_at(range.start),
        }
    }

    /// The grapheme cluster `offset` is in, which may start before it;
    /// empty at the end of the text.
    fn cluster(&self, offset: usize) -> Range<usize> {
        let mut offset = offset.min(self.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.line_span(self.line_index(offset));
        self.text[line.clone()]
            .grapheme_indices(true)
            .map(|(i, g)| line.start + i..line.start + i + g.len())
            .find(|c| c.end > offset)
            .unwrap_or(self.len()..self.len())
    }

    /// The word under `offset`: the run of grapheme clusters on its
    /// line that start with an alphanumeric character or `_`, or the
    /// one cluster under it when that is anything else. `None` where
    /// there is no character, at the end of the text and on a line end.
    pub(crate) fn word_at(&self, offset: usize) -> Option<Range<usize>> {
        let under = self.cluster(offset);
        let line = self.line_span(self.line_index(under.start));
        let wordy = |g: &str| g.chars().next().is_some_and(is_word_char);
        if under.is_empty() || self.text[under.clone()].starts_with(['\n', '\r']) {
            return None;
        }
        if !wordy(&self.text[under.clone()]) {
            return Some(under);
        }
        let clusters: Vec<(usize, &str)> = self.text[line.clone()]
            .grapheme_indices(true)
            .map(|(i, g)| (line.start + i, g))
            .collect();
        let at = clusters.iter().position(|&(i, _)| i == under.start)?;
        let first = clusters[..at].iter().rposition(|&(_, g)| !wordy(g));
        let last = clusters[at..].iter().position(|&(_, g)| !wordy(g));
        let start = first.map_or(0, |i| i + 1);
        let end = last.map_or(clusters.len(), |i| at + i);
        let (last_start, last_text) = clusters[end - 1];
        Some(clusters[start].0..last_start + last_text.len())
    }

    /// The bytes of the line `offset` is in, without its terminator.
    pub(crate) fn line_around(&self, offset: usize) -> Range<usize> {
        let index = self.line_index(offset.min(self.len()));
        self.line_text(index + 1)
            .expect("an index from line_index is a line")
    }

    /// The bytes of the lines that have a byte of `range`, which is not
    /// empty, the last one's terminator included.
    fn whole_lines(&self, range: &Range<usize>) -> Range<usize> {
        let first = self.line_index(range.start);
        let last = self.line_index(range.end - 1);
        self.starts[first]..self.line_span(last).end
    }

    /// The bytes of the lines `range` is on, without the last one's
    /// terminator.
    pub(crate) fn lines_around(&self, range: &Range<usize>) -> Range<usize> {
        self.line_around(range.start).start..self.line_around(range.end).end
    }

    /// `end`, or when a line's text ends there, the end of that line's
    /// terminator.
    fn terminated(&self, end: usize) -> usize {
        if self.line_around(end).end == end {
            self.line_span(self.line_index(end)).end
        } else {
            end
        }
    }

    /// The characters from the one at the lower of two offsets to the
    /// one at the higher, both included: what a character selection
    /// with its ends there covers.
    pub(crate) fn between(&self, a: usize, b: usize) -> Range<usize> {
        self.cluster(a.min(b)).start..self.cluster(a.max(b)).end
    }

    /// The 1-based line of `offset` and its column in characters.
    pub(crate) fn line_col(&self, offset: usize) -> (usize, usize) {
        let index = self.line_index(offset);
        let start = self.starts[index];
        (index + 1, self.text[start..offset].chars().count() + 1)
    }

    /// The 1-based line and column (in characters) of `offset`.
    fn position(&self, offset: usize) -> Pos {
        let (line, col) = self.line_col(offset);
        Pos { offset, line, col }
    }

    /// The offset a position names, or why it names none.
    fn resolve(&self, spec: &PosParam) -> Result<usize, Error> {
        let bad = |message: &str| Error::invalid_params("sel.bad_position", message.to_owned());
        match (spec.offset, spec.line) {
            (Some(_), Some(_)) => Err(bad("give `offset`, or `line` and `col`, not both")),
            (Some(offset), None) if offset <= self.len() => Ok(offset),
            (Some(_), None) => Err(bad("the offset is past the end of the text")),
            (None, Some(line)) => {
                let index = line.checked_sub(1).filter(|&i| i < self.starts.len());
                let span = self.line_span(index.ok_or_else(|| bad("no such line"))?);
                let col = spec.col.unwrap_or(1).max(1);
                let mut offset = span.start;
                let mut chars = self.text[span.clone()].char_indices();
                for _ in 1..col {
                    offset = chars
                        .next()
                        .map_or(usize::MAX, |(i, c)| span.start + i + c.len_utf8());
                }
                if offset > span.end {
                    return Err(bad("the line is shorter than `col`"));
                }
                Ok(offset)
            }
            (None, None) => Err(bad("give `offset`, or `line` and `col`")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Char,
    Line,
}

/// The selection: where it started, where its free end was put, and
/// where the cursor was when it was put (see [`DocView::free`]). An end
/// may be on a spacer ([`DocView::spacer`]), whose offset is that of the
/// block below: `anchor_spacer` and `free_spacer` say so, and `parked`
/// has it beside the offset, since a step from a spacer onto the first
/// character of the line it stands for moves the cursor and not the
/// offset. `made_in` is the record it was made in
/// ([`DocView::record_shown`]), `None` outside the record view. `kept` is
/// what a selection by rows covered in the layout before this one, while
/// its free end is where it was put ([`DocView::put_free_end`]): the rows
/// are others now. A selection by lines with a range given for it
/// (`sel.set mode=line`) keeps that too, and `as_given` says so: it is no
/// rows, and a drawing widens it as one by characters. `clicked` says
/// that a triple click made it: the last line's end is not taken.
#[derive(Debug, Clone)]
pub(crate) struct Selection {
    mode: Mode,
    anchor: usize,
    anchor_spacer: bool,
    free: usize,
    free_spacer: bool,
    parked: (usize, bool),
    made_in: Option<(String, usize)>,
    kept: Option<Range<usize>>,
    as_given: bool,
    clicked: bool,
}

impl Selection {
    /// The table and the row of the record the selection was made in;
    /// `None` for one made outside the record view.
    pub(crate) fn made_in(&self) -> Option<&(String, usize)> {
        self.made_in.as_ref()
    }

    /// Puts the free end at `free`. A range given stands for itself only where
    /// that was.
    fn put_free(&mut self, free: (usize, bool)) {
        if free != (self.free, self.free_spacer) {
            (self.free, self.free_spacer) = free;
            (self.kept, self.as_given) = (None, false);
        }
    }
}

/// Where the free end of a selection was in a layout, and the cursor.
pub(crate) struct FreeEnd {
    free: (usize, bool),
    /// The cursor as an end of a selection, and its source line.
    cursor: Option<(usize, bool)>,
    line: Option<usize>,
    /// What is selected by rows.
    rows: Option<Range<usize>>,
}

impl DocView {
    /// The source the row of layout line `index` shows, for a selection
    /// by rows and a triple click: from its first place to its last,
    /// out to the start of the source line when no row above shows that
    /// line and to the end of its text when no row below does (see the
    /// module docs). `None` for a line that has no place.
    pub(crate) fn row_source(&self, index: usize) -> Option<Range<usize>> {
        self.row_source_in(&self.layout, &self.window, index)
    }

    /// [`DocView::row_source`] of line `index` of `layout`, a layout of
    /// the pieces `pieces`: the view's, or a piece's laid out alone. The
    /// rows of the same source line beyond its edges are read from the
    /// pieces around it ([`DocView::seams`]).
    fn row_source_in(
        &self,
        layout: &Layout,
        pieces: &Range<usize>,
        index: usize,
    ) -> Option<Range<usize>> {
        let source = self.text.as_ref()?;
        let offsets = |i: usize| places_in(layout, i).map(|unit| unit.offset);
        let first = offsets(index).min()?;
        let last = places_in(layout, index).max_by_key(|unit| unit.offset)?;
        // More than a character of the source where a picture ends the row.
        let mut drawn = layout.map.sources(index, last.col..last.col + 1);
        let end = drawn.next().map_or(0, |unit| unit.end);
        let last = source.cluster(last.offset);
        let last = last.start..last.end.max(end);
        if let Some(lines) = self.lines_of(layout).filter(|l| l.is_of_record(index)) {
            return Some(lines.row_drawn(first, last));
        }
        let (before, after) = self.seams(pieces);
        let above = (0..index).rev().find_map(|i| offsets(i).max()).or(before);
        let below = (index + 1..layout.lines.len())
            .find_map(|i| offsets(i).min())
            .or(after);
        let (head, tail) = (source.line_around(first), source.line_around(last.start));
        let start = match above {
            Some(shown) if head.contains(&shown) => first,
            _ => head.start,
        };
        let end = match below {
            Some(shown) if tail.contains(&shown) => last.end,
            _ => tail.end,
        };
        Some(start..end)
    }

    /// The source of the row that shows the character at `offset`, or
    /// of its source line when no row shows it (an empty line, markup
    /// that is not drawn). An offset the window does not hold is looked
    /// up in its block laid out alone.
    fn row_around(&self, source: &Source, offset: usize) -> Range<usize> {
        let row = |layout: &Layout, pieces: Range<usize>| {
            let map = &layout.map;
            let cell = map.to_cell(offset);
            // An offset that draws nothing has the cell of what follows it.
            let shows =
                cell.filter(|&cell| map.to_source(cell).is_some_and(|shown| shown <= offset));
            shows.and_then(|cell| self.row_source_in(layout, &pieces, cell.line))
        };
        let found = if self.holds_offset(offset) {
            row(&self.layout, self.window.clone())
        } else {
            self.aside(offset, row).flatten()
        };
        found.unwrap_or_else(|| source.line_around(offset))
    }

    /// The characters from the one at the lower of two offsets to the one
    /// at the higher, both included, the lower one from its start and the
    /// higher one to its end as they are written ([`DocView::written`]):
    /// what a selection by characters covers.
    pub(crate) fn chars_between(&self, source: &Source, a: usize, b: usize) -> Range<usize> {
        let range = source.between(a, b);
        self.written_start(range.start)..range.end.max(self.written_end(a.max(b)))
    }

    /// Where what is written for the character at `offset` starts
    /// ([`DocView::written`]), `offset` itself when it is one.
    fn written_start(&self, offset: usize) -> usize {
        self.written(offset).map_or(offset, |unit| unit.start)
    }

    /// Where what is written for the character at `offset` ends
    /// ([`DocView::written`]), `offset` itself when it is one.
    fn written_end(&self, offset: usize) -> usize {
        self.written(offset).map_or(offset, |unit| unit.end)
    }

    /// What is written for the character at `offset`, when the layout shows
    /// that as one thing and it is one character written with several
    /// ([`writes_one_character`]); `None` when not.
    fn written(&self, offset: usize) -> Option<Range<usize>> {
        let written = |layout: &Layout, _| {
            let cell = layout.map.to_cell(offset)?;
            let mut units = layout.map.sources(cell.line, cell.col..cell.col + 1);
            let unit = units.next()?;
            let text = self.text.as_ref()?.text().get(unit.clone())?;
            (unit.contains(&offset) && writes_one_character(text)).then_some(unit)
        };
        if self.holds_offset(offset) {
            written(&self.layout, self.window.clone())
        } else {
            self.aside(offset, written).flatten()
        }
    }

    /// What the row an end of a selection by rows is on contributes: the
    /// empty range at `offset` for a spacer, which shows no source, else
    /// the source of the row that shows it ([`DocView::row_around`]).
    fn contribution(&self, source: &Source, offset: usize, spacer: bool) -> Range<usize> {
        if spacer {
            offset..offset
        } else {
            self.row_around(source, offset)
        }
    }

    /// The source range `selection` covers with its free end at `free`
    /// (a spacer when `free_spacer`): what is between its ends, with the
    /// whole of each drawing it has a part of, by rows the whole lines the
    /// drawing is on. Asked for every frame and every step of a drag.
    fn range_of(
        &self,
        source: &Source,
        selection: &Selection,
        free: (usize, bool),
    ) -> Range<usize> {
        let range = self.between_ends(source, selection, free);
        if range.is_empty() {
            return range;
        }
        let put = free == (selection.free, selection.free_spacer);
        let given = selection.as_given && selection.kept.is_some() && put;
        self.with_drawings(range, |drawing, in_line| match selection.mode {
            Mode::Char => drawing,
            Mode::Line if given => drawing,
            Mode::Line if in_line => drawing,
            Mode::Line => {
                let lines = source.lines_around(&drawing);
                lines.start..source.terminated(lines.end)
            }
        })
    }

    /// The source range between the ends of `selection`, with its free end
    /// at `free` (a spacer when `free_spacer`), drawings or not.
    fn between_ends(
        &self,
        source: &Source,
        selection: &Selection,
        (free, free_spacer): (usize, bool),
    ) -> Range<usize> {
        let is_put = (free, free_spacer) == (selection.free, selection.free_spacer);
        if let Some(kept) = selection.kept.as_ref().filter(|_| is_put) {
            return kept.clone();
        }
        match selection.mode {
            Mode::Char => self.chars_between(source, selection.anchor, free),
            Mode::Line if self.record_view().is_some() => self
                .record_rows(source, selection.anchor, free)
                .unwrap_or_else(|| self.chars_between(source, selection.anchor, free)),
            Mode::Line => {
                let (a, b) = (
                    self.contribution(source, selection.anchor, selection.anchor_spacer),
                    self.contribution(source, free, free_spacer),
                );
                a.start.min(b.start)..source.terminated(a.end.max(b.end))
            }
        }
    }

    /// The values on the record's lines from the one that shows the
    /// value character at `a` to the one that shows `b`: from the first
    /// value character of the upper line to the end of the last of the
    /// lower. `None` when no record is shown or no line shows either.
    fn record_rows(&self, source: &Source, a: usize, b: usize) -> Option<Range<usize>> {
        let record = self.record_view()?;
        let layout = &record.layout;
        let line_of = |offset: usize| {
            (0..layout.lines.len())
                .find(|&index| value_places(layout, index).any(|unit| unit.offset == offset))
        };
        let (a, b) = (line_of(a)?, line_of(b)?);
        let start = value_places(layout, a.min(b)).next()?.offset;
        let last = value_places(layout, a.max(b)).last()?.offset;
        Some(start..source.cluster(last).end.max(self.written_end(last)))
    }

    /// `low..high` narrowed to the record's values it covers, from the
    /// first value character in it to the end of the last: what a range
    /// selected in the record view stands for. As it is when no record
    /// is shown or the range covers no value character.
    fn values_in(&self, source: &Source, low: usize, high: usize) -> (usize, usize) {
        let Some(record) = self.record_view() else {
            return (low, high);
        };
        let layout = &record.layout;
        // Also the value character that `low` is inside of.
        let low = self.written_start(low);
        let inside = record_places(layout, layout.lines.len())
            .map(|(_, unit)| unit.offset)
            .filter(|offset| (low..high).contains(offset));
        let (first, last) = inside.fold((None, None), |(first, last): (Option<usize>, _), at| {
            (
                Some(first.map_or(at, |first| first.min(at))),
                Some(last.map_or(at, |last: usize| last.max(at))),
            )
        });
        match first.zip(last) {
            Some((first, last)) => (first, source.cluster(last).end),
            None => (low, high),
        }
    }

    /// The offset the cursor line's text starts at: that of its first
    /// cell that shows source, else where the line's source starts.
    fn cursor_start(&self) -> Option<usize> {
        let line = self.layout.lines.get(self.cursor)?;
        let first = (0..line_width(line)).find_map(|col| {
            self.layout.map.to_source(Cell {
                line: self.cursor,
                col,
            })
        });
        first.or_else(|| Some(self.line_source(self.cursor)?.bytes.start))
    }

    /// Where the cursor is, as an end of a selection: the character the
    /// column cursor stands on while it is on, else the start of the
    /// cursor line's text.
    fn point(&self) -> Option<usize> {
        self.column_place()
            .map(|place| place.offset)
            .or_else(|| self.cursor_start())
    }

    /// Where the cursor is ([`DocView::point`]), and whether the column
    /// cursor is on a spacer there.
    fn end(&self) -> Option<(usize, bool)> {
        let spacer = self.column.is_some() && self.spacer(self.cursor);
        self.point().map(|point| (point, spacer))
    }

    /// The free end now, and whether it is on a spacer: the one
    /// `sel.extend` put, while the cursor is still where it was then;
    /// where the cursor is ([`DocView::end`]) once a motion moved it.
    fn free(&self, selection: &Selection) -> (usize, bool) {
        match self.end() {
            Some(end) if end != selection.parked && !self.free_is_remembered() => end,
            _ => (selection.free, selection.free_spacer),
        }
    }

    /// Has the selection's free end stay where it is now, whatever becomes of
    /// the cursor until the next [`DocView::park`].
    pub(crate) fn freeze_free_end(&mut self) {
        let free = self
            .selection
            .as_ref()
            .map(|selection| self.free(selection));
        let Some((selection, free)) = self.selection.as_mut().zip(free) else {
            return;
        };
        selection.put_free(free);
    }

    /// The offset the selection's free end was put at, and whether that is on a
    /// spacer.
    pub(crate) fn free_put(&self) -> Option<(usize, bool)> {
        let selection = self.selection.as_ref()?;
        Some((selection.free, selection.free_spacer))
    }

    /// Has the selection's free end be where the cursor is.
    pub(crate) fn free_at_cursor(&mut self) {
        let end = self.end();
        if let Some((selection, end)) = self.selection.as_mut().zip(end) {
            selection.put_free(end);
        }
    }

    /// Has the selection's free end stay where it was put until a motion
    /// moves the cursor from where it is now.
    pub(crate) fn park(&mut self) {
        let end = self.end();
        if let Some((selection, end)) = self.selection.as_mut().zip(end) {
            selection.parked = end;
        }
    }

    /// The free end of the selection, to be put in another layout of the same
    /// text that is no motion of the reader ([`DocView::put_free_end`]).
    /// Taken before that is made. `None` without a selection.
    pub(crate) fn free_end(&self) -> Option<FreeEnd> {
        let selection = self.selection.as_ref()?;
        let by_rows = self.text.as_ref().filter(|_| selection.mode == Mode::Line);
        Some(FreeEnd {
            rows: by_rows.map(|text| self.between_ends(text, selection, self.free(selection))),
            free: self.free(selection),
            cursor: self.end(),
            line: self.row_source_line(),
        })
    }

    /// The same text is laid out anew, by no motion of the reader: a drag that
    /// goes on keeps the character pressed, with a selection or, after Esc,
    /// without.
    pub(crate) fn keep_press(&mut self) {
        if let Some(press) = &mut self.press {
            press.kept = true;
        }
    }

    /// Puts the free end of the selection where it was, though the cursor's
    /// row may begin with another character now; the next motion moves it.
    /// One was made meanwhile when the reader `jumped` to another place: it
    /// is there.
    pub(crate) fn put_free_end(&mut self, was: FreeEnd, jumped: bool) {
        let Some(end) = self.end() else { return };
        let there = if self.column.is_some() {
            was.cursor == Some(end)
        } else {
            was.line == self.row_source_line()
        };
        if let Some(selection) = &mut self.selection {
            let moved = jumped && !there;
            let free = if moved { end } else { was.free };
            // A range given stands for itself only with its free end where
            // that was put; a motion has made it one by rows.
            selection.as_given &= was.free == (selection.free, selection.free_spacer);
            (selection.free, selection.free_spacer) = free;
            selection.kept = was.rows.filter(|_| !moved);
            selection.parked = end;
        }
    }

    /// The layout line of the row an end of a selection is on: the one
    /// that shows `offset`, or for an empty source line the empty row
    /// that stands for it, or for a spacer that one.
    ///
    /// An end the window does not hold is on a row above it or below
    /// it: the window's first line or its last stands for it, which is
    /// off the screen as the other is. One in a table record without text
    /// is on no row, there as in the window.
    pub(crate) fn row_of(&self, offset: usize, spacer: bool) -> Option<usize> {
        let window = self.window_offsets();
        if !window.contains(&offset) && !spacer && self.table_at(offset).is_some() {
            let drawn = |layout: &Layout, _| {
                let shown = layout.map.to_cell(offset);
                let shown = shown.and_then(|cell| layout.map.to_source(cell));
                shown.is_some_and(|shown| shown <= offset)
            };
            self.aside(offset, drawn).filter(|&drawn| drawn)?;
        }
        if offset < window.start {
            return Some(0);
        }
        if offset >= window.end {
            return self.layout.lines.len().checked_sub(1);
        }
        let source = self.text.as_ref()?;
        let line = source.line_col(offset).0;
        let empty = source.line_text(line).is_some_and(|text| text.is_empty());
        if spacer || empty {
            let stands = |index: &usize| {
                let own = self.stands_for(*index).is_some_and(|(_, at)| at == offset);
                own && self.spacer(*index) == spacer && self.empty_row(*index)
            };
            return (0..self.layout.lines.len()).find(stands);
        }
        let map = &self.layout.map;
        let cell = map.to_cell(offset)?;
        map.to_source(cell)
            .is_some_and(|shown| shown <= offset)
            .then_some(cell.line)
    }

    /// The first and the last layout line of a selection that covers
    /// `range`: the lines that show it and, for one made in the mode,
    /// the rows of its ends and of the cursor. `None` when no row is.
    ///
    /// What the window does not hold is above it or below it: a part of
    /// the range there that draws a character has the window's first
    /// line or its last for its row, and only the part in the window is
    /// looked through character by character.
    fn selected_rows(&self, selection: &Selection, range: &Range<usize>) -> Option<(usize, usize)> {
        let map = &self.layout.map;
        let shown = |offset: usize| {
            let cell = map.to_cell(offset)?;
            let at = map.to_source(cell)?;
            (at <= offset).then_some(cell.line)
        };
        let text = self.text.as_ref().map_or("", |source| source.text());
        let window = self.window_offsets();
        let cut = |at: usize| at.clamp(range.start, range.end);
        let inside = cut(window.start)..cut(window.end);
        let above = self.draws(range.start..inside.start);
        let below = self.draws(inside.end..range.end);
        let last_line = self.layout.lines.len().checked_sub(1);
        let first = if above {
            Some(0)
        } else {
            map.to_cell(range.start)
                .filter(|&cell| map.to_source(cell).is_some_and(|at| range.contains(&at)))
                .map(|cell| cell.line)
        };
        let within = || {
            let covered = text.get(inside.clone())?;
            let mut chars = covered.char_indices().rev();
            chars.find_map(|(at, _)| shown(inside.start + at))
        };
        let last = if below {
            last_line
        } else {
            within().or(above.then_some(0))
        };
        let mut rows: Vec<usize> = first.into_iter().chain(last).collect();
        if self.in_cursor_mode() {
            let (free, free_spacer) = self.free(selection);
            rows.extend(self.row_of(selection.anchor, selection.anchor_spacer));
            rows.extend(self.row_of(free, free_spacer));
            rows.extend(self.column.map(|_| self.cursor));
        }
        Some((rows.iter().copied().min()?, rows.iter().copied().max()?))
    }

    /// Whether the source `part`, which the window does not hold, draws
    /// anything. A text document draws every character but a line's end, and
    /// no document is asked more closely than that, but for a table at either
    /// end of the part: records without text draw nothing.
    fn draws(&self, mut part: Range<usize>) -> bool {
        for at_end in [false, true] {
            if part.is_empty() {
                return false;
            }
            let at = if at_end { part.end - 1 } else { part.start };
            let Some(table) = self.table_at(at) else {
                continue;
            };
            let own = part.start.max(table.start)..part.end.min(table.end);
            if self.has_text_of_row(&own) {
                return true;
            }
            if at_end {
                part.end = own.start;
            } else {
                part.start = own.end;
            }
        }
        let text = self
            .text
            .as_ref()
            .and_then(|source| source.text().get(part));
        text.is_some_and(|part| part.contains(|c| c != '\n' && c != '\r'))
    }

    /// How the selection selects, if there is one.
    pub(crate) fn selecting(&self) -> Option<Mode> {
        self.selection.as_ref().map(|selection| selection.mode)
    }

    /// How many bytes at the start of `range` are the file's byte order
    /// mark, which is left out of the text that is copied: 0 for a range
    /// that starts further in, where a U+FEFF is text.
    pub(crate) fn file_mark_len(&self, range: &Range<usize>) -> usize {
        match &self.text {
            Some(source) if range.start == 0 => byte_order_mark_len(source.text()).min(range.end),
            _ => 0,
        }
    }

    /// The source range selected, if there is a selection. One by rows
    /// that covers nothing, because all its rows are spacers, is none, as
    /// is one of the file's byte order mark alone.
    pub(crate) fn selected(&self) -> Option<Range<usize>> {
        let selection = self.selection.as_ref()?;
        let source = self.text.as_ref()?;
        let range = self.range_of(source, selection, self.free(selection));
        let mark_alone = !range.is_empty() && self.file_mark_len(&range) == range.len();
        let nothing = mark_alone || (selection.mode == Mode::Line && range.is_empty());
        (!nothing).then_some(range)
    }

    /// `range`, which is not empty, out to the whole of the rows its first
    /// and its last character are on: what a triple click that is dragged
    /// on selects.
    pub(crate) fn rows_of(&self, range: Range<usize>) -> Range<usize> {
        let Some(source) = self.text.as_ref() else {
            return range;
        };
        let first = self.row_around(source, range.start);
        let last = self.row_around(source, source.cluster(range.end - 1).start);
        first.start.min(range.start)..last.end.max(range.end)
    }

    /// What a selection by lines takes for `marked`, what it covers: the
    /// whole source lines, and in the record view the whole values. `None`
    /// when what is marked is what is taken: by characters, and in a
    /// formatted view.
    fn taken_by_lines(&self, marked: &Range<usize>) -> Option<Range<usize>> {
        let by_lines = self.selecting() == Some(Mode::Line) && self.options.format.is_none();
        let source = self.text.as_ref().filter(|_| by_lines)?;
        Some(match self.record_view() {
            Some(_) => self.whole_values(source, marked),
            None => self.without_clicked_end(source, source.whole_lines(marked)),
        })
    }

    /// `lines`, whole lines of the source, without the end of the last one
    /// where a triple click made the selection; a line end that is all
    /// there is stays.
    fn without_clicked_end(&self, source: &Source, lines: Range<usize>) -> Range<usize> {
        let clicked = self
            .selection
            .as_ref()
            .is_some_and(|selection| selection.clicked);
        let end = source.line_around(lines.end - 1).end;
        if clicked && end > lines.start {
            lines.start..end
        } else {
            lines
        }
    }

    /// Says that a triple click made the selection: one that was dragged
    /// on in the cursor mode, which `sel.start` anchored.
    pub(crate) fn clicked_here(&mut self) {
        if let Some(selection) = &mut self.selection {
            selection.clicked = true;
        }
    }

    /// `marked` out to the first and the last character the record shows
    /// of each value it has a part of.
    fn whole_values(&self, source: &Source, marked: &Range<usize>) -> Range<usize> {
        let Some(record) = self.record_view() else {
            return marked.clone();
        };
        let touched = |value: &&Range<usize>| value.start < marked.end && marked.start < value.end;
        let values: Vec<_> = record.values.iter().flatten().filter(touched).collect();
        let layout = &record.layout;
        record_places(layout, layout.lines.len())
            .map(|(_, unit)| unit.offset)
            .filter(|offset| values.iter().any(|value| value.contains(offset)))
            .fold(marked.clone(), |all, offset| {
                let end = source.cluster(offset).end.max(self.written_end(offset));
                all.start.min(offset)..all.end.max(end)
            })
    }

    /// The source range between the ends of the selection: what `sel.set`
    /// makes the same selection of, whatever is shown as a drawing.
    pub(crate) fn selected_ends(&self) -> Option<Range<usize>> {
        let selection = self.selection.as_ref()?;
        let source = self.text.as_ref()?;
        Some(self.between_ends(source, selection, self.free(selection)))
    }

    /// Where the column cursor goes when a copy ends the cursor mode, as in
    /// vim: the start of the selection. `None` with the mode off, and where
    /// the cursor is its free end and that is the start already, which a
    /// selection by rows made upward has on its first row, in any column.
    fn start_to_leave_at(&self) -> Option<usize> {
        self.column?;
        let selection = self.selection.as_ref()?;
        let free = self.free(selection);
        let made_backward = self.end() == Some(free) && free.0 <= selection.anchor;
        self.selected()
            .map(|range| range.start)
            .filter(|_| !made_backward)
    }
}

impl ViewState {
    /// Puts the column cursor on the start of the selection when a copy is
    /// to end the cursor mode there ([`DocView::start_to_leave_at`]). A start
    /// off the screen is shown as a jump to it is. Whether it moved the
    /// cursor.
    pub(crate) fn go_to_selection_start(&mut self) -> bool {
        let here = std::ptr::eq(self.active(), self.area());
        let rows = self.active_rows().ok().filter(|_| here);
        let area = self.area_mut();
        let Some((rows, start)) = rows.zip(area.start_to_leave_at()) else {
            return false;
        };
        area.held = None;
        if area.record_view().is_some() {
            area.column = Some(start);
            area.record_line = None;
            return true;
        }
        let Some((line, col)) = area.text.as_ref().map(|text| text.line_col(start)) else {
            return false;
        };
        let top = area.global_top();
        area.place_column(line, col);
        let cursor = area.global_cursor();
        let on_screen = (top..top.saturating_add(rows)).contains(&cursor);
        area.settle_at(if on_screen { top } else { cursor }, cursor, rows);
        area.reveal_cursor(rows, 0);
        true
    }
}

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum ModeParam {
    /// The characters between the two ends.
    Char,
    /// Whole lines.
    Line,
}

/// A position in the document's text.
#[derive(Deserialize, JsonSchema)]
struct PosParam {
    /// Bytes from the start of the text. Not with `line`.
    offset: Option<usize>,
    /// The line, from 1.
    line: Option<usize>,
    /// The column in characters, from 1; default 1. With `line`.
    col: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct RangeParam {
    start: PosParam,
    end: PosParam,
}

#[derive(Deserialize, JsonSchema)]
struct StartParams {
    /// Default `char`.
    mode: Option<ModeParam>,
}

#[derive(Deserialize, JsonSchema)]
struct ExtendParams {
    /// The new free end.
    to: PosParam,
}

#[derive(Deserialize, JsonSchema)]
struct SetParams {
    /// The selection, in either order; not empty.
    range: RangeParam,
    /// How it was made; default `char`. With `line` the range is marked
    /// as given, and copied and sent as the whole lines it is on.
    mode: Option<ModeParam>,
}

#[derive(Serialize, JsonSchema, Clone, Copy)]
struct Pos {
    offset: usize,
    line: usize,
    col: usize,
}

#[derive(Serialize, JsonSchema)]
struct RangeOut {
    start: Pos,
    /// Exclusive.
    end: Pos,
}

#[derive(Serialize, JsonSchema)]
struct Ranged {
    range: RangeOut,
}

#[derive(Serialize, JsonSchema)]
struct Got {
    range: RangeOut,
    /// The source text of the range, sanitised as `doc.text` returns it.
    text: String,
    /// What is copied and sent, when that is not `range` and `text`: the
    /// whole source lines of a selection made by lines.
    #[serde(skip_serializing_if = "Option::is_none")]
    taken: Option<TakenOut>,
}

#[derive(Serialize, JsonSchema)]
struct TakenOut {
    range: RangeOut,
    /// The source text of the range, sanitised as `doc.text` returns it.
    text: String,
}

fn range_out(source: &Source, range: &Range<usize>) -> RangeOut {
    RangeOut {
        start: source.position(range.start),
        end: source.position(range.end),
    }
}

pub(crate) fn no_document() -> Error {
    Error::nothing_to_do("sel.no_document", "no text is shown to select in")
}

pub(crate) fn none() -> Error {
    Error::nothing_to_do(
        "sel.none",
        "nothing is selected: `sel.start` begins a selection",
    )
}

/// The area's view and its text, for a command that needs a client and
/// a document.
pub(crate) fn shown(view: &mut ViewState) -> Result<&mut DocView, Error> {
    view.client_size()?;
    let area = view.area_mut();
    if area.text.is_none() {
        return Err(no_document());
    }
    Ok(area)
}

/// Which of the view's documents a source range is in.
#[derive(Clone, Copy)]
pub(crate) enum Shown {
    /// The document area's, where the selection is.
    Area,
    /// The one that shows the session's current document, where the
    /// cursor is ([`ViewState::active`]).
    Active,
}

/// The sanitised text of the source `range` of a shown document: what
/// `doc.text` returns for it, without the file's byte order mark
/// ([`DocView::file_mark_len`]). The session's current document is asked
/// for by no path, so that the text is the one the view was laid out
/// from; the area's document while the directory pane shows the current
/// one is asked for by its path.
pub(crate) fn range_text(
    context: &mut Context<'_, ViewState>,
    shown: Shown,
    range: &Range<usize>,
) -> Result<String, Error> {
    let view = context.state_mut();
    let current = matches!(shown, Shown::Active) || std::ptr::eq(view.active(), view.area());
    let of = match shown {
        Shown::Area => view.area(),
        Shown::Active => view.active(),
    };
    let start = range.start + of.file_mark_len(range);
    let mut params = json!({
        "range": { "start": { "offset": start }, "end": { "offset": range.end } },
    });
    if !current {
        params["path"] = json!(view.area().path.clone().ok_or_else(no_document)?);
    }
    let result = context.dispatch("doc.text", params)?;
    Ok(result["text"].as_str().unwrap_or_default().to_owned())
}

/// The selection's text, the source text of `range` as
/// [`range_text`] gives it; in the record view the selected part of
/// each value in the order shown, one per line ([`pieces`]).
pub(crate) fn selection_text(
    context: &mut Context<'_, ViewState>,
    range: &Range<usize>,
) -> Result<String, Error> {
    let Some(record) = context.state_mut().area().record_view() else {
        return range_text(context, Shown::Area, range);
    };
    let mut lines = Vec::new();
    for piece in pieces(&record.values, range) {
        lines.push(match piece {
            Some(piece) => range_text(context, Shown::Area, &piece)?,
            None => String::new(),
        });
    }
    Ok(lines.join("\n"))
}

/// The text of what is taken of the selection that covers `marked`, to
/// copy it or to send it: of one made by lines, that of the whole lines
/// or values ([`DocView::taken_by_lines`]), else of what is marked.
pub(crate) fn taken_text(
    context: &mut Context<'_, ViewState>,
    marked: &Range<usize>,
) -> Result<String, Error> {
    let lines = context.state_mut().area().taken_by_lines(marked);
    selection_text(context, lines.as_ref().unwrap_or(marked))
}

/// Registers the `sel.*` commands of the keyboard selection.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_state(
        CommandSpec::new(
            "sel.start",
            Layer::View,
            Stability::Unstable,
            "Starts a selection at the column cursor's character, turning \
             the column cursor on if it is off (`view.column`: on the \
             first character drawn of the cursor line), by `mode` char \
             (default: the characters between the ends) or line (whole \
             rows as drawn, from the anchor's row to the cursor's). While \
             it is active the cursor's motions move its free end to the \
             cursor's character, which is selected too. With a selection \
             active it only changes the mode, and turns the column cursor \
             on at the selection's free end if it is off. In the record \
             view (`view.record`) a selection covers values only: char the \
             values' characters between the ends as shown, line the values \
             on the record's lines from the anchor's to the cursor's; its \
             text (`sel.get`) is the selected part of each \
             value, in the order shown, one value per line, an empty value \
             between two selected ones an empty line, no line end after \
             the last. Of a selection by lines `sel.yank` takes each of \
             those values whole (`sel.get`'s `taken`, where a value is on \
             several rows). Error 1006 \
             (view.no_client) when no client is attached, 1002 \
             (sel.no_document) when no text is shown, 1002 \
             (view.no_value) in a record with no value character.",
        ),
        |view: &mut ViewState, p: StartParams| {
            let mode = match p.mode.unwrap_or(ModeParam::Char) {
                ModeParam::Char => Mode::Char,
                ModeParam::Line => Mode::Line,
            };
            view.go_back();
            let rows = view.doc_rows().unwrap_or(0);
            let area = shown(view)?;
            let made_in = area.selection.as_ref().map_or_else(
                || area.record_shown(),
                |selection| selection.made_in.clone(),
            );
            let ((anchor, anchor_spacer), (free, free_spacer)) = match area.selection.clone() {
                Some(selection) => {
                    // One the mouse made outside the mode stands, with
                    // the cursor where its free end is.
                    let free = area.free(&selection);
                    if area.column.is_none() {
                        let source = area.text.as_ref().expect("shown checked");
                        let (line, col) = source.line_col(free.0);
                        let top = area.global_top();
                        area.place_column(line, col);
                        area.reveal_at(top, area.global_cursor(), rows, 0);
                    }
                    ((selection.anchor, selection.anchor_spacer), free)
                }
                None => {
                    area.column_on(None)?;
                    let end = area.end().ok_or_else(no_document)?;
                    (end, end)
                }
            };
            area.selection = Some(Selection {
                mode,
                anchor,
                anchor_spacer,
                free,
                free_spacer,
                parked: area.end().unwrap_or((free, free_spacer)),
                made_in,
                kept: None,
                as_given: false,
                clicked: false,
            });
            Ok::<_, Error>(Empty {})
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "sel.extend",
            Layer::View,
            Stability::Unstable,
            "Moves the free end of the selection to the position `to` (an \
             `offset`, or a `line` and `col`) and the cursor to its line. \
             Returns the `range`. Error 1002 (sel.none) without a \
             selection, -32602 (sel.bad_position) for a position outside \
             the text.",
        ),
        |view: &mut ViewState, p: ExtendParams| {
            let rows = view.doc_rows()?;
            view.go_back();
            let area = shown(view)?;
            let selection = area.selection.clone().ok_or_else(none)?;
            let source = area.text.as_ref().expect("shown checked");
            let free = source.cluster(source.resolve(&p.to)?).start;
            // The window slides to the free end; the top is put back by
            // the reveal below, which keeps it if it can.
            let top = area.global_top();
            area.hold_offset(free);
            if let Some(cell) = area.layout.map.to_cell(free) {
                area.cursor = cell.line;
            }
            let cursor = area.global_cursor();
            let parked = area.end().unwrap_or((free, false));
            let selection = Selection {
                free,
                free_spacer: false,
                parked,
                kept: None,
                as_given: false,
                ..selection
            };
            let source = area.text.as_ref().expect("shown checked");
            let range = range_out(source, &area.range_of(source, &selection, (free, false)));
            area.selection = Some(selection);
            let margin = view.effective_margin(rows);
            view.area_mut().reveal_at(top, cursor, rows, margin);
            Ok::<_, Error>(Ranged { range })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "sel.set",
            Layer::View,
            Stability::Unstable,
            "Selects the `range` (`start` and `end`, each an `offset`, or a \
             `line` and `col`; in either order; the end exclusive) with no \
             prior `sel.start`. The range is widened to whole characters. \
             With `mode` char, the default, it is a selection by \
             characters; with line, one made by lines, marked as given: \
             `sel.yank` and `user.send` take the whole lines it is on \
             without the last one's line end, as of a triple click \
             (`sel.get`'s `taken`); once its free end moves it is by \
             rows, that line end still left out. Error -32602 for a \
             position outside the text (sel.bad_position) or an empty range (sel.empty_range).",
        ),
        |view: &mut ViewState, p: SetParams| {
            view.go_back();
            let area = shown(view)?;
            let source = area.text.as_ref().expect("shown checked");
            let (a, b) = (
                source.resolve(&p.range.start)?,
                source.resolve(&p.range.end)?,
            );
            let (low, high) = (a.min(b), a.max(b));
            if low == high {
                return Err(Error::invalid_params(
                    "sel.empty_range",
                    "the range is empty: nothing to select",
                ));
            }
            let (low, high) = area.values_in(source, low, high);
            let start = source.cluster(low).start;
            let last = source.cluster(high - 1).start;
            let lines = matches!(p.mode, Some(ModeParam::Line));
            let kept = lines.then(|| area.chars_between(source, start, last));
            let selection = Selection {
                mode: if lines { Mode::Line } else { Mode::Char },
                anchor: start,
                anchor_spacer: false,
                free: last,
                free_spacer: false,
                parked: area.end().unwrap_or((0, false)),
                made_in: area.record_shown(),
                kept,
                as_given: lines,
                clicked: lines,
            };
            area.selection = Some(selection);
            Ok(Empty {})
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "sel.get",
            Layer::View,
            Stability::Unstable,
            "Returns the selection: its `range` and its `text`, the source \
             text of the range (gutters, line numbers and frames are not \
             part of it), sanitised as `doc.text` returns it for that \
             range: the offsets are the source's, a control or bidi \
             character is its visible replacement, and the byte order mark \
             a file starts with is left out; in the record view the \
             values' parts, one per line, as `sel.start` says. A selection \
             that has any of the source of a block shown as a drawing \
             (`view.draw`) has the block's whole source, fences included, \
             and by lines the whole lines it is on. `sel.yank` and \
             `user.send` take what is selected, but of a selection by lines \
             the whole source lines that its rows show (in the record view \
             the whole of each value marked; in a formatted view, \
             `view.format`, what is marked), after a triple click \
             (`sel.set` with `mode` line) without the last line end: when \
             that is not `range` and `text`, it is at \
             `taken` (`range`, `text`). Error 1002 \
             (sel.none) without a selection, or with one of that mark \
             alone.",
        ),
        |context: &mut Context<'_, ViewState>, _: NoParams| {
            let area = shown(context.state_mut())?;
            let selected = area.selected().ok_or_else(none)?;
            let source = area.text.as_ref().expect("shown checked");
            let range = range_out(source, &selected);
            let text = selection_text(context, &selected)?;
            let area = context.state_mut().area();
            let lines = area.taken_by_lines(&selected);
            let taken = match lines.filter(|lines| *lines != selected) {
                Some(lines) => {
                    let text = selection_text(context, &lines)?;
                    let source = context.state_mut().area().text.as_ref();
                    let range = range_out(source.expect("shown checked"), &lines);
                    Some(TakenOut { range, text })
                }
                None => None,
            };
            Ok::<_, Error>(Got { range, text, taken })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "sel.clear",
            Layer::View,
            Stability::Unstable,
            "Ends the selection. Clearing none is not an error.",
        ),
        |view: &mut ViewState, _: NoParams| {
            view.go_back();
            view.area_mut().selection = None;
            Ok::<_, Error>(Empty {})
        },
    )
}

/// The key context of the document area with something to follow.
pub(crate) const LINK: &str = "link";

/// The contexts the document area wants on the key stack, above the
/// pane layer's, innermost last: while it has the focus, `cursor` while
/// the column cursor is on, with a selection or without; else `select`
/// while there is a selection, on `record` while the record view is on
/// too (a miss in `select` falls through to it); else `record` while
/// the record view is on; else `link` while there is something to follow
/// ([`crate::link::follows_on_screen`]), but in the help.
fn wanted(view: &ViewState) -> &'static [&'static str] {
    let record = view.area().record && !view.help_focused();
    let select = view.area().selection.is_some() && !view.help_focused();
    if view.panes.focused_context().is_some() {
        &[]
    } else if view.area().in_cursor_mode() {
        &["cursor"]
    } else if select && record {
        &["record", "select"]
    } else if select {
        &["select"]
    } else if record {
        &["record"]
    } else if !view.help_focused() && crate::link::follows_on_screen(view) {
        &[LINK]
    } else {
        &[]
    }
}

/// The key context `pane.list` tells: that of the pane layer, or `link` in
/// the place of its `document`.
pub(crate) fn key_context(view: &ViewState) -> &'static str {
    let link = wanted(view).iter().copied().find(|on| *on == LINK);
    link.unwrap_or_else(|| view.panes.context(view.help_focused()))
}

/// The contexts [`apply`] put on the key stack, innermost last.
fn applied(view: &ViewState) -> Vec<&'static str> {
    let flags = [
        (view.cursor_applied, "cursor"),
        (view.record_applied, "record"),
        (view.select_applied, "select"),
        (view.link_applied, LINK),
    ];
    flags
        .into_iter()
        .filter_map(|(on, context)| on.then_some(context))
        .collect()
}

/// Whether the key stack holds the contexts the document area wants, on
/// top of what the pane layer wants.
pub(crate) fn is_applied(view: &ViewState) -> bool {
    wanted(view) == applied(view) && view.panes.context_synced(view.help_focused())
}

/// Takes the contexts of the document area ([`wanted`]) off the key stack,
/// if the front end put them there: before the pane layer syncs. They
/// stay when they are still the ones wanted and the pane layer under
/// them will not change: touching the stack drops the keys typed so
/// far, and a count or `f` and its character are typed over several
/// dispatches. What `link` comes to or goes from keeps them
/// ([`stack_for`]).
pub(crate) fn release(session: &mut pathlamp_core::Session) {
    let view = view_of(session);
    let applied = applied(view);
    if applied.is_empty() || is_applied(view) {
        return;
    }
    view.cursor_applied = false;
    view.select_applied = false;
    view.record_applied = false;
    view.link_applied = false;
    for context in applied {
        stack_for(session, context).pop();
    }
}

/// Puts the contexts the document area wants ([`wanted`]) on the key
/// stack, unless they are there: after the pane layer synced.
pub(crate) fn apply(session: &mut pathlamp_core::Session) {
    let view = view_of(session);
    let wanted = wanted(view);
    if wanted == applied(view) {
        return;
    }
    view.cursor_applied = wanted.contains(&"cursor");
    view.select_applied = wanted.contains(&"select");
    view.record_applied = wanted.contains(&"record");
    view.link_applied = wanted.contains(&LINK);
    for context in wanted {
        stack_for(session, context).push(context.parse().expect("a key context"));
    }
}

/// The key stack, to put `context` on it or take it off. `link` leaves the
/// keys typed so far: a reload or a job takes it away or brings it while
/// the reader types.
fn stack_for<'a>(
    session: &'a mut pathlamp_core::Session,
    context: &str,
) -> &'a mut pathlamp_keymap::ContextStack {
    if context == LINK {
        session.key_contexts_mut_keeping_typed()
    } else {
        session.key_contexts_mut()
    }
}

fn view_of(session: &mut pathlamp_core::Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// Draws the selection over the document rows already in `buffer`: the
/// document starts at column `left`, `rows` rows from row 0. Only the
/// cells that show selected source are drawn.
pub(crate) fn paint(view: &ViewState, buffer: &mut Buffer, left: u16, rows: u16) {
    let area = view.area();
    let Some(range) = area.selected() else { return };
    let overlay = view.theme.resolve("selection");
    let mark = |cell: &mut ratatui::buffer::Cell| {
        let merged = overlaid(theme_style(cell), &overlay);
        cell.set_style(cell_style(&merged));
    };
    if let Some(record) = area.record_view() {
        // The record is drawn from its first line, unscrolled.
        for (line, unit) in record_places(&record.layout, usize::from(rows)) {
            if !range.contains(&unit.offset) {
                continue;
            }
            let (Ok(x), Ok(y)) = (u16::try_from(unit.col), u16::try_from(line)) else {
                continue;
            };
            for dx in 0..u16::try_from(unit.width).unwrap_or(0) {
                let at = left.saturating_add(x).saturating_add(dx);
                if let Some(cell) = buffer.cell_mut((at, y)) {
                    mark(cell);
                }
            }
        }
        return;
    }
    let selection = area.selection.as_ref().expect("selected found a selection");
    let rows_of = area.selected_rows(selection, &range);
    // A blank row inside the selection shows one marked cell, where the
    // cursor's is on an empty line.
    let lines = area.top..area.layout.lines.len();
    for index in lines.take(usize::from(rows)) {
        let inside = rows_of.is_some_and(|(low, high)| (low..=high).contains(&index));
        if inside
            && area.empty_row(index)
            && let Some(cell) = area.empty_cell(buffer, left, rows, index)
        {
            mark(cell);
        }
    }
    crate::search_marks::paint_cells(
        view,
        buffer,
        left,
        rows,
        |offset| range.contains(&offset),
        mark,
    );
    let avail = usize::from(buffer.area.width.saturating_sub(left));
    for (y, index) in (0..rows).zip(area.top..area.layout.lines.len()) {
        let Some((frame, end)) = area.unfenced_bottom(index) else {
            continue;
        };
        if !(range.start < end && end <= range.end) {
            continue;
        }
        let columns = area.shown_columns(&area.layout.lines[index], avail);
        for (col, x) in columns.into_iter().flatten().zip(left..) {
            if frame.contains(&col)
                && let Some(cell) = buffer.cell_mut((x, y))
            {
                mark(cell);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::Source;

    #[test]
    fn renewed_keeps_the_previous_source_of_the_same_text() {
        let previous = Source::new("ab\ncd\nef");
        let text = Arc::clone(&previous.text);
        let renewed = Source::renewed(Some(previous), "ab\ncd\nef");
        assert!(Arc::ptr_eq(&renewed.text, &text), "the text is not copied");
        assert_eq!(renewed.starts, [0, 3, 6]);
    }

    #[test]
    fn renewed_makes_a_new_source_of_another_text() {
        let previous = Source::new("ab\ncd\nef");
        let renewed = Source::renewed(Some(previous), "ab\ncd\nef\ngh");
        assert_eq!(renewed.text(), "ab\ncd\nef\ngh");
        assert_eq!(renewed.starts, [0, 3, 6, 9]);
        let fresh = Source::renewed(None, "xy");
        assert_eq!((fresh.text(), &fresh.starts[..]), ("xy", &[0][..]));
    }

    #[test]
    fn a_line_end_and_the_end_of_the_text_are_no_word() {
        let source = Source::new("ab\ncd\r\nef");
        assert_eq!(source.word_at(1), Some(0..2));
        assert_eq!(source.word_at(2), None, "the line feed");
        assert_eq!(source.word_at(5), None, "the carriage return");
        assert_eq!(source.word_at(9), None, "the end of the text");
    }

    #[test]
    fn line_of_is_the_first_line_that_starts_in_the_range() {
        let source = Source::new("ab\ncd\nef");
        assert_eq!(source.line_of(0..0), 1, "the first line, an empty range");
        assert_eq!(source.line_of(0..8), 1, "the first of several");
        assert_eq!(source.line_of(1..4), 2, "a line starts inside");
        assert_eq!(
            source.line_of(1..3),
            2,
            "a line starts at the end, included"
        );
        assert_eq!(source.line_of(3..3), 2, "a line starts at the start");
        assert_eq!(source.line_of(4..8), 3);
    }

    #[test]
    fn line_of_is_the_line_the_range_starts_in_when_none_starts_in_it() {
        let source = Source::new("ab\ncd\nef");
        assert_eq!(
            source.line_of(4..5),
            2,
            "inside a line, the next starts later"
        );
        assert_eq!(source.line_of(1..2), 1, "inside the first line");
        assert_eq!(source.line_of(7..8), 3, "inside the last line");
    }

    #[test]
    fn line_of_at_the_end_of_the_text_is_the_last_line() {
        let source = Source::new("ab\ncd\nef");
        assert_eq!(source.line_of(8..8), 3, "the end of the text");
        assert_eq!(source.line_of(20..20), 3, "past the end of the text");
    }
}
