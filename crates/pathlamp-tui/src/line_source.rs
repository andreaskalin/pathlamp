//! Which source a layout line shows.
//!
//! The layout gives each line a source range, and for a line of a text, a
//! paragraph or a code block that is what it shows. A table row that wraps is
//! otherwise: its first line has the range of the whole row, and each further
//! one the empty range at the row's end. That says where the row is, which is
//! what the anchors and the pieces of a table go by, and not what a line of it
//! shows. Whoever wants to know the latter (the source line the cursor is on,
//! the row that shows a source line, what is on the screen) asks here:
//!
//! * a line of a table row shows the units it draws, from the first to the end
//!   of the last. Two long cells beside each other have text of the row between
//!   them that is on other lines: what matters then is asked of the position
//!   map ([`Lines::holds`]);
//! * one that draws nothing (a break left it empty) shows what the nearest line
//!   of the same table row does that draws something;
//! * the row of a record whose cells are all empty has no place in the
//!   document: the layout has it at the end of the last row with text. Its
//!   source line is counted from there, also when a window of a long table
//!   does not hold that row ([`DocView::text_above`]);
//! * the rule under a table's header, which has the header's row number, shows
//!   what the layout says, like any line that is of no table.
//!
//! In a table the lines start in the order of the source, so a source line is
//! found in it by bisection: a row can have thousands of lines, and what is
//! asked at each key and frame must not walk over them.

use std::ops::Range;

use pathlamp_layout::{Layout, Line};

use crate::motion::{first_layout_line, last_layout_line, shows_line, shows_source};
use crate::selection::Source;
use crate::view::DocView;
use crate::window::drawing_rows;

/// What a layout line shows of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LineSource {
    /// The source line, from 1, it starts on.
    pub(crate) line: usize,
    pub(crate) bytes: Range<usize>,
}

/// A gap of so many bytes between two texts of a table row is not read again
/// for each place in it.
const LONG_GAP: usize = 4096;

/// What a long gap was read for ([`shares`]).
#[derive(Debug, Clone)]
pub(crate) struct LongGap {
    gap: Range<usize>,
    delimited: bool,
    followed: bool,
    of_none: Range<usize>,
}

/// The lines of a layout, asked for the source they show.
#[derive(Clone, Copy)]
pub(crate) struct Lines<'a> {
    layout: &'a Layout,
    source: &'a Source,
    /// The view, for what is asked of its document.
    view: &'a DocView,
}

impl DocView {
    /// The lines the view holds; `None` without a document.
    pub(crate) fn lines(&self) -> Option<Lines<'_>> {
        self.lines_of(&self.layout)
    }

    /// The lines of `layout`, a layout of the document shown.
    pub(crate) fn lines_of<'a>(&'a self, layout: &'a Layout) -> Option<Lines<'a>> {
        let source = self.text.as_ref()?;
        Some(Lines {
            layout,
            source,
            view: self,
        })
    }

    /// The source from the start of the first of the layout lines `rows` to the
    /// furthest end of them, as far as there are so many; `None` for none.
    pub(crate) fn source_of(&self, rows: Range<usize>) -> Option<Range<usize>> {
        let start = self.line_source(rows.start)?.bytes.start;
        let shown = rows.map_while(|row| Some(self.line_source(row)?.bytes.end));
        Some(start..shown.max()?.max(start))
    }

    /// What layout line `index` shows of the source.
    pub(crate) fn line_source(&self, index: usize) -> Option<LineSource> {
        self.lines()?.shows(index)
    }
}

impl Lines<'_> {
    /// What line `index` shows of the source; see the module documentation.
    pub(crate) fn shows(&self, index: usize) -> Option<LineSource> {
        let line = self.layout.lines.get(index)?;
        let whole = line.source.start.offset..line.source.end.offset;
        let as_laid_out = LineSource {
            line: line.source.start.line,
            bytes: whole.clone(),
        };
        if !of_record(line) {
            return Some(as_laid_out);
        }
        if !whole.is_empty() {
            // The first line of the row.
            let goes_on = self.layout.lines.get(index + 1);
            let goes_on = goes_on.is_some_and(|next| of_record(next) && same_row(line, next));
            let end = self.drawn(index).filter(|_| goes_on);
            let bytes = whole.start..end.map_or(whole.end, |drawn| drawn.end);
            return Some(LineSource {
                bytes,
                ..as_laid_out
            });
        }
        if let Some(bytes) = self.drawn(index) {
            return Some(LineSource {
                line: self.source.line_at(bytes.start),
                bytes,
            });
        }
        let of_row = |&at: &usize| {
            let other = &self.layout.lines[at];
            of_record(other) && same_row(line, other)
        };
        let above = self.layout.map.drawn_above(index).next().filter(of_row);
        let below = self.layout.map.drawn_below(index).next().filter(of_row);
        let nearest = above.into_iter().chain(below);
        match nearest.min_by_key(|at| at.abs_diff(index)) {
            Some(nearest) => self.shows(nearest),
            None => Some(self.empty_record(index).unwrap_or(as_laid_out)),
        }
    }

    /// The source from the first unit line `index` draws to the last.
    fn drawn(&self, index: usize) -> Option<Range<usize>> {
        let units = self.layout.map.sources(index, 0..usize::MAX);
        units.reduce(|all, unit| all.start.min(unit.start)..all.end.max(unit.end))
    }

    /// The source line of the record of line `index`, whose cells are all
    /// empty: so many after the last record with text as there are records
    /// from that to this.
    fn empty_record(&self, index: usize) -> Option<LineSource> {
        let table = self.table_lines(index)?;
        let line = &self.layout.lines[index];
        let at = line.source.start;
        let starts_above = |i: usize| self.layout.lines[i].source.start.offset < at.offset;
        let first = partition_point(table.start..index, starts_above);
        // The last record with text, which starts before `at`: above the
        // layout, when that begins with one of the empty ones.
        let from = match first.checked_sub(1).filter(|last| *last >= table.start) {
            Some(last) => self.layout.lines[last].row,
            None => {
                let begins = self.layout.lines[table.start].row?;
                self.view.text_above(at.offset, begins)
            }
        };
        let row = line.row?;
        let number = record_without_text(self.source, self.view.delimited, at.line, from, row);
        Some(LineSource {
            line: number,
            bytes: self.source.line_text(number)?,
        })
    }

    /// The source of a line of a table row, selected as a whole, that draws
    /// characters from `first` to the cluster `last`: out to the start of the
    /// source line when no other line of the row draws anything of that before
    /// it, and to the end of its text when none does after.
    pub(crate) fn row_drawn(&self, first: usize, last: Range<usize>) -> Range<usize> {
        let map = &self.layout.map;
        let next = |offset| map.to_source(map.to_cell(offset)?);
        let head = self.source.line_around(first);
        let tail = self.source.line_around(last.start);
        let shown_before = next(head.start).is_some_and(|shown| shown < first);
        let shown_after = next(last.end).is_some_and(|shown| (last.end..tail.end).contains(&shown));
        let start = if shown_before { first } else { head.start };
        let end = if shown_after { last.end } else { tail.end };
        start..end
    }

    /// The line of the table row that line `index` is of that shows source
    /// `offset`: the one that draws it, and for what draws nothing the one of
    /// the text it is of ([`shares`]), or the row's first. `None` for an offset
    /// that is not of the row ([`Self::record_text`]), and when `index` is of
    /// no table.
    pub(crate) fn shown_in_row(&self, index: usize, offset: usize) -> Option<usize> {
        let row = table_row_lines(self.layout, index)?;
        let map = &self.layout.map;
        let next = map.to_cell(offset)?;
        if map.to_source(next).is_some_and(|start| start <= offset) {
            return row.contains(&next.line).then_some(next.line);
        }
        let record = self.record_text(row.start)?;
        if !(record.start..=record.end).contains(&offset) {
            return None;
        }
        let parts = self.parts_of_gap(&row, &record, offset);
        let of = parts.iter().find(|(part, _)| offset < part.end);
        // The end of the row is of what is before it.
        let last = || parts.iter().rfind(|(part, _)| !part.is_empty());
        Some(of.or_else(last).unwrap_or(&parts[0]).1)
    }

    /// The lines of the table row that line `index` is of on which a place is
    /// looked for that is named by its source line, whose text is `span`: that
    /// of [`Self::shown_in_row`]. Where that is of the text on another source
    /// line, or shows nothing of this one, it is those of the texts before and
    /// after the place that are on this one.
    pub(crate) fn named_in_row(
        &self,
        index: usize,
        offset: usize,
        span: &Range<usize>,
    ) -> Option<Vec<usize>> {
        let shown = self.shown_in_row(index, offset)?;
        let map = &self.layout.map;
        // A line end is of no line, but may be drawn, as a blank.
        let within = offset.min(span.end.saturating_sub(1));
        let before = map.last_drawn(within).map(|(at, text)| (at, text.start));
        let after = map.to_cell(offset);
        let after = after.and_then(|cell| Some((cell.line, map.to_source(cell)?)));
        let on_it = |&(_, start): &(usize, usize)| span.contains(&start);
        let of_other = after.is_some_and(|after| after.0 == shown && !on_it(&after));
        if !of_other
            && map
                .sources(shown, 0..usize::MAX)
                .any(|text| span.contains(&text.start))
        {
            return Some(vec![shown]);
        }
        let near: Vec<usize> = before
            .into_iter()
            .chain(after)
            .filter(on_it)
            .map(|(at, _)| at)
            .collect();
        Some(if near.is_empty() { vec![shown] } else { near })
    }

    /// What draws nothing around source `offset` of the table row on the lines
    /// `row`, which `record` is the text of: from the text before it to the
    /// text after it, in three parts ([`shares`]), each with the line it is of.
    fn parts_of_gap(
        &self,
        row: &Range<usize>,
        record: &Range<usize>,
        offset: usize,
    ) -> [(Range<usize>, usize); 3] {
        let map = &self.layout.map;
        let before = map.last_drawn(offset).filter(|(at, _)| row.contains(at));
        let (before, start) = before.map_or((row.start, record.start), |(at, text)| (at, text.end));
        let after = map.to_cell(offset).filter(|cell| row.contains(&cell.line));
        let after = after.and_then(|cell| Some((cell.line, map.to_source(cell)?)));
        let end = after.map_or(record.end, |(_, start)| start);
        let of_none = self.shares(start..end, after.is_some());
        [
            (start..of_none.start, before),
            (of_none.clone(), row.start),
            (of_none.end..end, after.map_or(row.start, |(at, _)| at)),
        ]
    }

    /// [`shares`] of `gap`. An address can be a megabyte long, so that of a long
    /// gap is kept: a place in it is asked for more than once at a key.
    fn shares(&self, gap: Range<usize>, followed: bool) -> Range<usize> {
        let delimited = self.view.delimited;
        let read = |gap| shares(self.source.text(), gap, delimited, followed);
        if gap.len() < LONG_GAP {
            return read(gap);
        }
        let mut kept = self.source.gap.borrow_mut();
        let asked = (&gap, delimited, followed);
        let last = kept.take();
        let known = last.filter(|last| (&last.gap, last.delimited, last.followed) == asked);
        let long = known.unwrap_or_else(|| LongGap {
            of_none: read(gap.clone()),
            gap,
            delimited,
            followed,
        });
        kept.insert(long).of_none.clone()
    }

    /// The source lines that the table row that starts on line `first` is on,
    /// to the end of their text, and in a delimited file the empty ones above
    /// them, which have no row of their own.
    fn record_text(&self, first: usize) -> Option<Range<usize>> {
        let row = &self.layout.lines[first].source;
        let (start, end) = if row.start.offset == row.end.offset {
            let line = self.shows(first)?.line;
            (line, line)
        } else {
            (row.start.line, row.end.line)
        };
        let end = self.source.line_text(end)?.end;
        let start = self.source.line_text(start)?.start;
        if !self.view.delimited {
            return Some(start..end);
        }
        let above = self.source.text()[..start].trim_end_matches(['\r', '\n']);
        let start = match above.len() {
            0 => 0,
            above => self.source.line_end(self.source.line_at(above))?,
        };
        Some(start..end)
    }

    /// The source that is on line `index` of a table row ([`Self::holds`]), in
    /// order: a piece of each cell, with what draws nothing and is of its text
    /// ([`shares`]), and on the row's first line what is of no text.
    pub(crate) fn pieces_of_record(&self, index: usize) -> Vec<Range<usize>> {
        let Some(row) = table_row_lines(self.layout, index) else {
            return Vec::new();
        };
        let Some(record) = self.record_text(row.start) else {
            return Vec::new();
        };
        let mut pieces: Vec<Range<usize>> = Vec::new();
        let mut add = |piece: Range<usize>| match pieces.last_mut() {
            Some(last) if piece.start <= last.end => last.end = last.end.max(piece.end),
            _ if piece.is_empty() => {}
            _ => pieces.push(piece),
        };
        // What is of this line of the gap that `offset` is in, if it is in one.
        let map = &self.layout.map;
        let of_gap = |offset: usize| {
            let shown = map.to_cell(offset).and_then(|cell| map.to_source(cell));
            let hidden = shown.is_none_or(|start| start > offset);
            let gap = (hidden && record.contains(&offset))
                .then(|| self.parts_of_gap(&row, &record, offset));
            let parts = gap.into_iter().flatten();
            parts.filter_map(|(part, line)| (line == index).then_some(part))
        };
        // The gaps beside the text of the line, and that at the row's end.
        let end = (index == row.start).then_some(record.end..record.end);
        for unit in map.sources(index, 0..usize::MAX).chain(end) {
            let before = unit.start.checked_sub(1);
            before.into_iter().flat_map(of_gap).for_each(&mut add);
            add(unit.clone());
            of_gap(unit.end).for_each(&mut add);
        }
        pieces
    }

    /// The source lines that start on line `index` of a table row written over
    /// several source lines and drawn on several layout lines, in runs of a
    /// first and a last line: those whose start is of the line's text
    /// ([`Self::pieces_of_record`]), and on the row's first line its first.
    /// `None` for any other line, which starts what its range says.
    pub(crate) fn starting_on(&self, index: usize) -> Option<Vec<(usize, usize)>> {
        if !self.is_of_record(index) {
            return None;
        }
        let row = table_row_lines(self.layout, index)?;
        let whole = &self.layout.lines[row.start].source;
        if row.len() == 1 || whole.end.line == whole.start.line {
            return None;
        }
        let first = whole.start.line;
        let of_first = (index == row.start).then_some((first, first));
        let further = self
            .pieces_of_record(index)
            .into_iter()
            .filter_map(|piece| {
                let at = self.source.line_at(piece.start);
                let starts = self.source.line_text(at)?.start;
                let from = at + usize::from(starts < piece.start);
                let to = self.source.line_at(piece.end - 1);
                let from = from.max(first + 1);
                (from <= to).then_some((from, to))
            });
        Some(of_first.into_iter().chain(further).collect())
    }

    /// Whether the text at source `offset` is on line `index`: of a table row,
    /// the line of [`Self::shown_in_row`].
    pub(crate) fn holds(&self, index: usize, offset: usize) -> bool {
        let Some((line, shown)) = self.layout.lines.get(index).zip(self.shows(index)) else {
            return false;
        };
        if !of_record(line) {
            return (shown.bytes.start..=shown.bytes.end).contains(&offset);
        }
        self.shown_in_row(index, offset) == Some(index)
    }

    /// Whether source line `line` starts on layout line `index`, or that starts
    /// on it: a range may end at the start of the next line, which it does not
    /// show.
    pub(crate) fn shows_line(&self, index: usize, line: usize) -> bool {
        let Some(shown) = self.shows(index) else {
            return false;
        };
        let start = self.source.line_text(line).map(|text| text.start);
        line == shown.line
            || start.is_some_and(|start| match self.is_of_record(index) {
                true => self.holds(index, start),
                false => shown.bytes.contains(&start),
            })
    }

    /// Whether source line `line` is blank and line `index` the row of
    /// another. A record with the line in a field is a row of it; one that
    /// starts or ends beside it, and the rule under the header, are not.
    pub(crate) fn is_beside_blank(&self, index: usize, line: usize) -> bool {
        let text = self.source.line_text(line);
        if text.is_none_or(|text| !self.source.text()[text].trim().is_empty()) {
            return false;
        }
        let Some(row) = table_row_lines(self.layout, index) else {
            return !self.shows_line(index, line);
        };
        let record = &self.layout.lines[row.start].source;
        !self.is_of_record(index) || !(record.start.line..=record.end.line).contains(&line)
    }

    /// Whether line `index` is of a table row, and not the rule under the
    /// header.
    pub(crate) fn is_of_record(&self, index: usize) -> bool {
        self.layout.lines.get(index).is_some_and(of_record)
    }

    /// Whether line `index` is the rule under a table's header.
    pub(crate) fn is_rule(&self, index: usize) -> bool {
        let line = self.layout.lines.get(index);
        line.is_some_and(|line| line.row.is_some() && !of_record(line))
    }

    /// The lines of the table that line `index` is of, the rule among them.
    fn table_lines(&self, index: usize) -> Option<Range<usize>> {
        let lines = &self.layout.lines;
        let line = lines.get(index).filter(|line| line.row.is_some())?;
        let of_it = |other: &Line| other.row.is_some() && other.block == line.block;
        Some(run_around(lines, index, of_it))
    }

    /// The source line that line `index` starts on; `index` is a line.
    fn start(&self, index: usize) -> usize {
        self.shows(index).map_or(0, |shown| shown.line)
    }

    /// The first of the lines `among` that starts on source line `line` or
    /// after it.
    pub(crate) fn first_from(&self, among: Range<usize>, line: usize) -> Option<usize> {
        let end = among.end.min(self.layout.lines.len());
        let mut at = among.start;
        while at < end {
            let run = at..self
                .table_lines(at)
                .map_or(at + 1, |table| table.end.min(end));
            let found = partition_point(run.clone(), |i| self.start(i) < line);
            if found < run.end {
                return Some(found);
            }
            at = run.end;
        }
        None
    }

    /// The last line, but not the rule under the header of a table without
    /// rows, which has no text: the header. 0 without lines.
    pub(crate) fn last(&self) -> usize {
        let last = self.layout.lines.len().saturating_sub(1);
        last - usize::from(self.is_rule(last))
    }

    /// The last line above line `index` that starts before source line `line`.
    pub(crate) fn last_before(&self, index: usize, line: usize) -> Option<usize> {
        let mut end = index;
        while let Some(last) = end.checked_sub(1) {
            let run = self.table_lines(last).map_or(last, |table| table.start)..end;
            let found = partition_point(run.clone(), |i| self.start(i) < line);
            if found > run.start {
                return Some(found - 1);
            }
            end = run.start;
        }
        None
    }

    /// The line that holds source offset `offset`, which is on source line
    /// `line`: the last that starts at or before the offset and on or before
    /// the line, but in a table row the one that shows the character there
    /// ([`Self::shown_in_row`]). Of the rows of a drawing, which all show the
    /// same source, it is the first. `None` when the line found ends before
    /// `line`, or `line` is blank and has no row.
    pub(crate) fn showing(&self, line: usize, offset: usize) -> Option<usize> {
        let starts = |l: &Line| l.source.start.offset <= offset && l.source.start.line <= line;
        let mut held = self.layout.lines.iter().rposition(starts)?;
        if let Some(table) = self.table_lines(held) {
            let starts = |i| {
                let shown = self.shows(i);
                shown.is_some_and(|shown| shown.bytes.start <= offset && shown.line <= line)
            };
            let after = partition_point(table.start..held + 1, starts);
            held = after.saturating_sub(1).max(table.start);
            // The text of a row whose first cell has none starts further on.
            let next = table.contains(&after) && {
                let lines = &self.layout.lines;
                !same_row(&lines[after], &lines[held])
            };
            if next && self.start(after) == line {
                held = after;
            }
        }
        let ends = self.layout.lines[held].source.end.line;
        if ends.max(self.start(held)) < line || self.is_beside_blank(held, line) {
            return None;
        }
        if let Some(rows) = drawing_rows(self.layout, held) {
            return Some(rows.start);
        }
        Some(self.shown_in_row(held, offset).unwrap_or(held))
    }

    /// How many lines just above line `index` show the same source from its
    /// start on, blank ones left out: those of a drawing, and those of a table
    /// row that draw nothing.
    pub(crate) fn same_start_above(&self, index: usize) -> usize {
        let start = |i| self.shows(i).map(|shown| shown.bytes.start);
        let shows = |i: &usize| !self.layout.lines[*i].runs.is_empty() && start(*i) == start(index);
        (0..index).rev().take_while(shows).count()
    }

    /// The first line that shows source line `line`, as [`first_layout_line`]
    /// finds it, but in a table the line of the row that shows its start
    /// ([`Self::shown_in_row`]).
    pub(crate) fn first_showing(&self, line: usize) -> usize {
        let found = first_layout_line(self.layout, line);
        let Some(table) = self.table_lines(found) else {
            return found;
        };
        let row = &self.layout.lines[found];
        if self.is_of_record(found)
            && shows_line(row, line)
            && shows_source(self.layout, found, row)
        {
            let start = self.source.line_text(line).map(|text| text.start);
            let shown = start.and_then(|at| self.shown_in_row(found, at));
            return shown.unwrap_or(found);
        }
        // No line has text of it: a record with empty cells, or the rule. Of a
        // header with empty cells it is the row itself, not the rule under it.
        let first = partition_point(table.start..found + 1, |i| self.start(i) < line);
        if first <= found && self.start(first) == line {
            return first;
        }
        first.saturating_sub(1).max(table.start)
    }

    /// The last line of the run that shows source line `line`: from
    /// [`Self::first_showing`] on, as long as the next line shows text of the
    /// same source line (a wrapped line has a row for each piece).
    pub(crate) fn last_showing(&self, line: usize) -> usize {
        let first = self.first_showing(line);
        if !self.is_of_record(first) {
            return last_layout_line(self.layout, line);
        }
        let text = self.source.line_text(line).unwrap_or(0..0);
        let shows = |i: &usize| {
            let mut units = self.layout.map.sources(*i, 0..usize::MAX);
            units.any(|unit| unit.start < text.end && text.start < unit.end)
        };
        first
            + (first + 1..self.layout.lines.len())
                .take_while(shows)
                .count()
    }
}

#[cfg(test)]
thread_local! {
    /// The bytes of the gaps that [`shares`] has read.
    static READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Of the source `gap` between two texts of a table row, which draws nothing,
/// what is of neither. Before it is what is of the text before the gap: the
/// markup that ends it, and all else up to the end of its cell, the bar or the
/// comma there included. After it is what is of the text after the gap, if one
/// of the row is `followed`: the markup that opens it, with no blank between,
/// and the blanks before that, where a line was wrapped. What is of neither is
/// in a cell before its text, or in one without.
fn shares(text: &str, gap: Range<usize>, delimited: bool, followed: bool) -> Range<usize> {
    let hidden = &text[gap.clone()];
    #[cfg(test)]
    READ.set(READ.get() + hidden.len());
    let ends_cell = |at: usize, c: char| match delimited {
        true => matches!(c, ',' | '\t'),
        false => c == '|' && !text[..gap.start + at].ends_with('\\'),
    };
    let past = |(at, c): (usize, char)| at + c.len_utf8();
    let after = if followed {
        let blank = |c: char| c.is_whitespace() && !(delimited && c == '\t');
        let mut opens = hidden.char_indices().rev();
        let apart = opens.find(|&(at, c)| c.is_whitespace() || ends_cell(at, c));
        let opening = apart.map_or(0, past);
        hidden[..opening].trim_end_matches(blank).len()
    } else {
        hidden.len()
    };
    let mut ends = hidden.char_indices().filter(|&(at, c)| ends_cell(at, c));
    let before = ends.next().map_or(after, past);
    gap.start + before..gap.start + after
}

/// Whether `line` is of a table row, and not the rule under the header, which
/// ends with its dashes where a row ends with its padding.
fn of_record(line: &Line) -> bool {
    let rule = || {
        line.runs
            .last()
            .is_some_and(|run| run.class == "table.border")
    };
    line.row.is_some_and(|row| row > 0 || !rule())
}

fn same_row(a: &Line, b: &Line) -> bool {
    a.row == b.row && a.block == b.block
}

/// The source line of row `row` of a table, a record without text: `from` is
/// the last row above it with text, which ends on source line `line`; without
/// one the table starts there. In a `delimited` file blank lines are no
/// records.
pub(crate) fn record_without_text(
    source: &Source,
    delimited: bool,
    line: usize,
    from: Option<usize>,
    row: usize,
) -> usize {
    let from = from.unwrap_or(0);
    if delimited {
        return source.written_after(line, row - from);
    }
    // A line for each row, and the delimiter line after the header.
    line + row - from + usize::from(from == 0 && row > 0)
}

/// The lines of `layout` of the table row that line `at` is of, the rule among
/// the header's; `None` when it is of no table.
pub(crate) fn table_row_lines(layout: &Layout, at: usize) -> Option<Range<usize>> {
    let row = layout.lines.get(at).filter(|line| line.row.is_some())?;
    Some(run_around(&layout.lines, at, |line| same_row(line, row)))
}

/// The run of `lines` around line `at` that `of_it` holds for; it holds for no
/// line apart from them. The cost goes by the logarithm of its length.
fn run_around(lines: &[Line], at: usize, of_it: impl Fn(&Line) -> bool) -> Range<usize> {
    let (mut above, mut below) = (1, 1);
    while above <= at && of_it(&lines[at - above]) {
        above *= 2;
    }
    while at + below < lines.len() && of_it(&lines[at + below]) {
        below *= 2;
    }
    let start = partition_point(at.saturating_sub(above)..at, |i| !of_it(&lines[i]));
    let end = partition_point(at..lines.len().min(at + below), |i| of_it(&lines[i]));
    start..end
}

/// The first of `among` that `before` does not hold for, which it does for a
/// number of the first ones; the end when it holds for all.
pub(crate) fn partition_point(among: Range<usize>, before: impl Fn(usize) -> bool) -> usize {
    let Range { mut start, mut end } = among;
    while start < end {
        let middle = start + (end - start) / 2;
        if before(middle) {
            start = middle + 1;
        } else {
            end = middle;
        }
    }
    start
}

#[cfg(test)]
mod tests {
    use pathlamp_core::Session;
    use pathlamp_layout::Glyphs;
    use serde_json::json;

    use super::{Lines, READ, partition_point, run_around, shares};
    use crate::selection::Source;
    use crate::view::{DocView, Size, ViewState};

    /// `f` of the lines of a viewer on `text`, saved as `name`.
    fn shown(text: &str, name: &str, f: impl FnOnce(Lines<'_>)) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        let parsed = session.dispatch("doc.parse", json!({ "path": path }));
        let view = session.state_mut::<ViewState>().unwrap();
        view.attach(Size {
            width: 50,
            height: 60,
        });
        view.open(parsed.unwrap(), Glyphs::Unicode).unwrap();
        let wrap = json!({ "enabled": true });
        session.dispatch("view.wrap", wrap).unwrap();
        let view = session.state_mut::<ViewState>().unwrap();
        f(view.area().lines().unwrap());
    }

    /// Every place of a table row is on one line of it, and in the pieces of
    /// that line only.
    #[test]
    fn the_pieces_of_a_row_are_the_places_its_lines_hold() {
        let wide = "one two three [four five](a\\|b \"c d\") **six** seven `eight` nine";
        let markdown = format!(
            "text\n\n\n| {wide} | b | {wide} |  |\n|--|--|--|--|\n|  | {wide} |  | [x](y) |\n\
             |  |  |  |  |\n| **a** | b | c | {wide} |\n"
        );
        let field = "\"one two  three\n\nfour, five \"\"six\"\" seven\t eight nine\n\"";
        let csv = format!("a,b,c\n\n\n{field},,{field}\n,{field},\"\"\n,,\nx,,\n");
        for (name, text) in [("doc.md", markdown), ("doc.csv", csv)] {
            shown(&text, name, |lines| {
                let mut tall = 0;
                let of_record = (0..lines.layout.lines.len()).filter(|&at| lines.is_of_record(at));
                for index in of_record {
                    let pieces = lines.pieces_of_record(index);
                    tall += usize::from(!pieces.is_empty());
                    for at in 0..text.trim_end().len() {
                        // The end of a line is where a range on it may end.
                        if !text.is_char_boundary(at) || text[at..].starts_with('\n') {
                            continue;
                        }
                        let within = pieces.iter().any(|piece| piece.contains(&at));
                        let rest = &text[at..];
                        assert_eq!(within, lines.holds(index, at), "{name} {index} {rest:?}");
                    }
                }
                assert!(tall > 10, "{name}: {tall} lines with text");
            });
        }
    }

    /// However many places of a long address are asked for, it is read once.
    #[test]
    fn a_long_address_is_not_read_for_each_place_in_it() {
        let address = "x".repeat(200_000);
        let words = "some words ".repeat(300);
        for after in [" and more", "."] {
            let text = format!("| k | wide |\n|--|--|\n| a | {words}[lnk]({address}){after} |\n");
            shown(&text, "doc.md", |lines| {
                let at = text.find(&address).unwrap();
                let read = READ.get();
                let line = lines.shown_in_row(2, at);
                assert!(line > Some(20), "{line:?}");
                for place in (at..at + address.len()).step_by(2000) {
                    assert_eq!(lines.shown_in_row(2, place), line);
                }
                // With what is small: the start of the line, a word's end.
                let bytes = READ.get() - read;
                assert!(bytes < 2 * address.len(), "{bytes} bytes");
            });
        }
    }

    /// The kept gap of a text read as markdown says nothing of it as a file of
    /// fields.
    #[test]
    fn a_long_gap_is_read_again_for_another_format() {
        let blanks = "\t".repeat(5000);
        let text = format!("| k | wide |\n|--|--|\n| a | b{blanks}c |\n");
        let start = text.find(&blanks).unwrap();
        let gap = start..start + blanks.len();
        shown(&text, "doc.md", |lines| {
            let mut view = DocView::default();
            for delimited in [false, true] {
                view.delimited = delimited;
                let lines = Lines {
                    view: &view,
                    ..lines
                };
                let read = shares(&text, gap.clone(), delimited, true);
                assert_eq!(lines.shares(gap.clone(), true), read, "{delimited}");
            }
        });
    }

    /// `text` has a gap between `<` and `>`: which part of it is of neither.
    fn of_neither(text: &str, delimited: bool, followed: bool) -> String {
        let gap = text.find('<').unwrap()..text.find('>').unwrap() - 1;
        let text = text.replace(['<', '>'], "");
        let part = shares(&text, gap.clone(), delimited, followed);
        assert!(gap.start <= part.start && part.end <= gap.end, "{part:?}");
        format!("{}[{}]", &text[gap.start..part.start], &text[part.clone()])
            + &text[part.end..gap.end]
    }

    #[test]
    fn what_draws_nothing_is_of_the_text_before_it_or_leads_to_the_next() {
        for (text, parts) in [
            // Blanks where a line was wrapped are of the next text, but not
            // the markup before them.
            ("one<  >two", "[]  "),
            ("lnk<](zurl) >next", "](zurl)[] "),
            ("lnk<](a b) >next", "](a b)[] "),
            ("a< **>b", "[] **"),
            ("a<** [>b", "**[] ["),
            ("a<](zurl)  **[>b", "](zurl)[]  **["),
            ("a<**>b", "[]**"),
            // A cell ends with its bar, and has the blanks before that.
            ("a<) | **>b", ") |[] **"),
            ("a<  | >b", "  |[] "),
            ("a< | | **>b", " |[ |] **"),
            ("a< | | >b", " |[ |] "),
            ("a<](x\\|y) | >b", "](x\\|y) |[] "),
            ("a\\<|y >b", "|y[] "),
        ] {
            assert_eq!(of_neither(text, false, true), parts, "{text}");
        }
        // Nothing drawn after it in the row.
        assert_eq!(of_neither("a<](zurl) |>", false, false), "](zurl) |[]");
        assert_eq!(of_neither("a<** | |>", false, false), "** |[ |]");
        assert_eq!(of_neither("a<`>", false, false), "`[]");
        assert_eq!(of_neither("a<  >", false, false), "  []");
    }

    #[test]
    fn a_field_ends_with_its_comma_or_tab() {
        for (text, parts) in [
            ("a<\",\">b", "\",[]\""),
            ("a<,,>b", ",[,]"),
            ("a<\t\t>b", "\t[\t]"),
            // Blanks where a field was wrapped, and a bar is a character.
            ("a< \n>b", "[] \n"),
            ("a<\" , >b", "\" ,[] "),
            ("a<|>b", "[]|"),
        ] {
            assert_eq!(of_neither(text, true, true), parts, "{text:?}");
        }
    }

    #[test]
    fn a_line_is_counted_from_another_without_the_empty_ones() {
        let source = Source::new("a\n\n\nb\r\n\r\nc\nd\n\ne\n");
        let written = [1, 4, 6, 7, 9];
        for (at, &line) in written.iter().enumerate() {
            let after: Vec<usize> = (0..written.len() - at)
                .map(|count| source.written_after(line, count))
                .collect();
            assert_eq!(after, written[at..]);
        }
    }

    #[test]
    fn a_run_is_found_from_any_line_of_it() {
        let line = |row| pathlamp_layout::Line {
            runs: Vec::new(),
            source: pathlamp_text::Range {
                start: pathlamp_text::Pos {
                    offset: 0,
                    line: 1,
                    col: 1,
                },
                end: pathlamp_text::Pos {
                    offset: 0,
                    line: 1,
                    col: 1,
                },
            },
            block: String::new(),
            row: Some(row),
            picture: None,
            inline: Box::default(),
        };
        for (before, run, after) in [(0, 1, 0), (0, 5, 3), (4, 9, 0), (7, 1, 1), (3, 40, 12)] {
            let rows = [vec![1; before], vec![2; run], vec![3; after]].concat();
            let lines: Vec<_> = rows.into_iter().map(line).collect();
            for at in before..before + run {
                let found = run_around(&lines, at, |line| line.row == Some(2));
                assert_eq!(found, before..before + run, "from {at}");
            }
        }
    }

    #[test]
    fn a_partition_may_be_at_either_end() {
        for point in 3..=8 {
            assert_eq!(partition_point(3..8, |i| i < point), point);
        }
    }
}
