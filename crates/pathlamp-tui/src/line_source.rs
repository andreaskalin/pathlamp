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
//!   source line is counted from there;
//! * the rule under a table's header, which has the header's row number, shows
//!   what the layout says, like any line that is of no table.
//!
//! In a table the lines start in the order of the source, so a source line is
//! found in it by bisection: a row can have thousands of lines, and what is
//! asked at each key and frame must not walk over them.

use std::ops::Range;

use pathlamp_layout::{Layout, Line};

use crate::selection::Source;
use crate::view::DocView;
use crate::window::{drawing_rows, drawn_in_table_row};

/// What a layout line shows of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LineSource {
    /// The source line, from 1, it starts on.
    pub(crate) line: usize,
    pub(crate) bytes: Range<usize>,
}

/// The lines of a layout, asked for the source they show.
#[derive(Clone, Copy)]
pub(crate) struct Lines<'a> {
    layout: &'a Layout,
    source: &'a Source,
    /// Whether the document is a delimited file, whose blank lines are no
    /// records.
    delimited: bool,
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
            delimited: self.delimited,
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
        // The last record with text, which starts before `at`; without one the
        // table starts there.
        let from = match first.checked_sub(1).filter(|last| *last >= table.start) {
            Some(last) => self.layout.lines[last].row?,
            None => 0,
        };
        let number = self.record_after((from, at.line), (index, line.row?), &table);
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

    /// The source line of the record of line `index`, which is empty as all are
    /// after record `from`; that one ends on source line `line`. `table` are the
    /// lines of the table.
    fn record_after(
        &self,
        (from, line): (usize, usize),
        (index, row): (usize, usize),
        table: &Range<usize>,
    ) -> usize {
        let records = row - from;
        let count = line + records;
        if !self.delimited {
            // A line for each row, and the delimiter line after the header.
            return count + usize::from(from == 0 && row > 0);
        }
        // Counted at once when there are as many lines as records to the next one
        // with text, or to the last of the file; else blank lines are among them.
        let lines = &self.layout.lines;
        let with_text = partition_point(index..table.end, |i| {
            lines[i].source.start.offset <= lines[index].source.start.offset
        });
        let (other, other_line) = if with_text < table.end {
            let next = &lines[with_text];
            (next.row, next.source.start.line)
        } else {
            (lines[table.end - 1].row, self.source.last_line_written())
        };
        if other.is_some_and(|other| other_line == line + (other - from)) {
            return count;
        }
        let written = |line: &usize| {
            let text = self.source.line_text(*line);
            text.is_some_and(|text| !text.is_empty())
        };
        let Some(before) = records.checked_sub(1) else {
            return line;
        };
        (line + 1..=other_line)
            .filter(written)
            .nth(before)
            .unwrap_or(count)
    }

    /// The source from the start of the source line that line `index` starts on
    /// to the end of that line, or of the text it shows of a line joined to it.
    /// Of a table row it is every source line the row is written on.
    pub(crate) fn source_lines(&self, index: usize) -> Option<Range<usize>> {
        let shown = self.shows(index)?;
        let record = table_row_lines(self.layout, index).filter(|_| self.is_of_record(index));
        let Some(record) = record else {
            let line = self.source.line_text(shown.line)?;
            return Some(line.start..line.end.max(shown.bytes.end));
        };
        let start = self.shows(record.start)?.bytes.start;
        // A record whose cells are all empty is laid out above its line.
        let end = self.layout.lines[index].source.end.offset;
        let end = end.max(shown.bytes.end);
        Some(self.source.line_around(start).start..self.source.line_around(end).end)
    }

    /// Whether the text at source `offset` is on line `index`. Of a table row
    /// that is the line that draws it, or the last for what draws nothing after
    /// the row's text (the quote that ends a field).
    pub(crate) fn holds(&self, index: usize, offset: usize) -> bool {
        let Some((line, shown)) = self.layout.lines.get(index).zip(self.shows(index)) else {
            return false;
        };
        if !of_record(line) {
            return (shown.bytes.start..=shown.bytes.end).contains(&offset);
        }
        let end = shown.bytes.end.max(line.source.end.offset);
        offset <= end
            && match drawn_in_table_row(self.layout, index, offset) {
                Some(drawn) => drawn == index,
                None => offset >= shown.bytes.start && Some(index) == self.last_of_record(index),
            }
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

    /// Whether line `index` is of a table row, and not the rule under the
    /// header.
    pub(crate) fn is_of_record(&self, index: usize) -> bool {
        self.layout.lines.get(index).is_some_and(of_record)
    }

    /// The last line of the table row that line `index` is of.
    fn last_of_record(&self, index: usize) -> Option<usize> {
        let rows = table_row_lines(self.layout, index)?;
        let rule = rows.end - 1;
        Some(rule - usize::from(!of_record(&self.layout.lines[rule]) && rule > index))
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
    /// the line, but in a table row the one that draws the character there. An
    /// offset that draws nothing is on the line with the row's next text, or on
    /// its last. Of the rows of a drawing, which all show the same source, it
    /// is the first. `None` when the line found ends before `line`.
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
        }
        let ends = self.layout.lines[held].source.end.line;
        if ends.max(self.start(held)) < line {
            return None;
        }
        if let Some(rows) = drawing_rows(self.layout, held) {
            return Some(rows.start);
        }
        Some(drawn_in_table_row(self.layout, held, offset).unwrap_or(held))
    }

    /// How many lines just above line `index` show the same source from its
    /// start on, blank ones left out: those of a drawing, and those of a table
    /// row that draw nothing.
    pub(crate) fn same_start_above(&self, index: usize) -> usize {
        let start = |i| self.shows(i).map(|shown| shown.bytes.start);
        let shows = |i: &usize| !self.layout.lines[*i].runs.is_empty() && start(*i) == start(index);
        (0..index).rev().take_while(shows).count()
    }

    /// The first line that shows source line `line` (from 1): the
    /// first that shows text of the source and whose source range holds the
    /// line's start, in a table row the one that draws that; or else the last
    /// line that starts at or before it,
    /// which for a blank source line is the blank spacing line that stands
    /// for it, and for a line drawn as a frame or a divider (a fence, a
    /// table's delimiter line) is that frame or divider.
    ///
    /// A line that shows nothing of the source is not asked whether its
    /// range holds the line: a table's divider reaches to the first cell of
    /// the first row, and that row's source line is the row, not the
    /// divider.
    pub(crate) fn first_showing(&self, line: usize) -> usize {
        let lines = &self.layout.lines;
        let shows = |&i: &usize| range_shows(&lines[i], line) && self.draws(i);
        if let Some(found) = (0..lines.len()).find(shows) {
            if !self.is_of_record(found) {
                return found;
            }
            let start = self.source.line_text(line).map(|text| text.start);
            let drawn = start.and_then(|at| drawn_in_table_row(self.layout, found, at));
            return drawn.or(self.last_of_record(found)).unwrap_or(found);
        }
        let Some(last) = lines.iter().rposition(|l| l.source.start.line <= line) else {
            return 0;
        };
        let Some(table) = self.table_lines(last) else {
            return last;
        };
        // Of a header with empty cells the row itself, not the rule under it.
        let first = partition_point(table.start..last + 1, |i| self.start(i) < line);
        if first <= last && self.start(first) == line {
            return first;
        }
        first.saturating_sub(1).max(table.start)
    }

    /// The last line of the run that shows source line `line`: from
    /// [`Self::first_showing`] on, as long as the next line shows text of the
    /// same source line (a wrapped line has a row for each piece).
    pub(crate) fn last_showing(&self, line: usize) -> usize {
        let lines = &self.layout.lines;
        let first = self.first_showing(line);
        let text = self.source.line_text(line).unwrap_or(0..0);
        let of_record = self.is_of_record(first);
        let shows = |i: &usize| {
            if of_record {
                let mut units = self.layout.map.sources(*i, 0..usize::MAX);
                return units.any(|unit| unit.start < text.end && text.start < unit.end);
            }
            range_shows(&lines[*i], line) && self.draws(*i)
        };
        first + (first + 1..lines.len()).take_while(shows).count()
    }

    /// Whether a cell of line `index` shows something of the source.
    fn draws(&self, index: usize) -> bool {
        self.layout.map.units(index).any(|unit| unit.width > 0)
    }
}

/// Whether the source range of `l` holds source line `line`.
fn range_shows(l: &Line, line: usize) -> bool {
    let (start, end) = (l.source.start, l.source.end);
    // An end at column 1 is the start of the next line, not on it.
    let end_line = if end.col == 1 && end.offset > start.offset {
        end.line - 1
    } else {
        end.line
    };
    start.line <= line && line <= end_line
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
fn partition_point(among: Range<usize>, before: impl Fn(usize) -> bool) -> usize {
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
