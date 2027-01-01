//! The position map: display cells to source offsets and back.
//!
//! # Cells
//!
//! A [`Cell`] is a 0-based line index into [`Layout::lines`] and a
//! 0-based display column on that line. Columns count display cells, as
//! `pathlamp_text` measures them: a grapheme is 0, 1 or 2 cells wide.
//!
//! # Units
//!
//! Each line is a sequence of *units*: rendered text covering zero or
//! more cells, and the source byte range it came from. A unit is
//!
//! * one grapheme of text that appears unchanged in the source: a wide
//!   grapheme is one unit of two cells;
//! * one sanitised control or bidi character: its replacement (`^[`,
//!   `U+FFFD`, …) is one unit whose cells all come from that character;
//! * one expanded tab: all its spaces come from the tab;
//! * one grapheme of text that differs from its source, aligned by the
//!   inline layout (see the `inline` module, and `field` for a delimited
//!   file, where a doubled quote is one unit): a resolved entity
//!   (`&copy;` → `©`) is one unit covering the whole entity; an escaped
//!   character (`\*`) is a unit covering only the `*`, and its backslash
//!   renders nothing; an entity shown as two graphemes (`&fjlig;`) is two
//!   units, each covering the whole entity; where rendered text cannot be aligned with its
//!   source at all, the rest of the span maps to where alignment
//!   stopped.
//!
//! * the prefixes of a line (list markers, quote bars, hanging-indent
//!   spaces): one unit for all of them, whose cells are not from the source
//!   at all.
//!
//! # Wrapping
//!
//! Units are what wrapping moves: a wrapped line holds the units that
//! fit, and whitespace dropped at a wrap point is in no unit, so it
//! renders nothing and its offsets map to the text that follows.
//!
//! # Directions
//!
//! * **Cell → source** ([`PositionMap::to_source`]): every cell of a unit
//!   maps to the start of the unit's source range. A cell outside every
//!   unit (past the end of a line, on an empty line, or on a line that
//!   does not exist), and a cell of a prefix, map to nothing. Source text that renders nothing
//!   (markup delimiters such as `**`, backticks, backslashes of escapes,
//!   link destinations, break syntax) is never the result.
//! * **Source → cell** ([`PositionMap::to_cell`]): an offset inside a
//!   unit's source range maps to the unit's first cell, so any offset
//!   inside a grapheme, entity or replaced character maps to its first
//!   cell. An offset that renders nothing maps to the first cell of the
//!   next unit in source order, the text that follows it (`**b**` maps
//!   its opening `**` to `b`, a break to the start of the next line);
//!   after every unit it maps to the end of the last line. It is `None`
//!   only for an empty layout. A unit with an empty source range (a span
//!   the parser gave text but no source) contains its own start offset.
//!
//! Round trip: for the start offset `o` of every unit at least one cell
//! wide, `to_source(to_cell(o)) == Some(o)`. Every cell `c` with a source
//! maps back to the first cell of its unit: `to_cell(to_source(c))` is
//! `c` or a cell to its left on the same line. The exception is an entity
//! shown as two graphemes (`&fjlig;`, `&ThickSpace;`): both are from the
//! whole entity, so where a line is wrapped between them the second one
//! maps back to the first, on the line above. A zero-width unit (a lone
//! zero-width character) has no cell of its own; its offset maps to the
//! cell after it.
//!
//! [`Layout::lines`]: crate::Layout::lines

use std::ops::Range;

/// A display cell: a line of the layout and a column on it, both 0-based.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell {
    pub line: usize,
    pub col: usize,
}

/// A unit of a layout line as [`PositionMap::units`] reports it: where it
/// starts and how wide it is in display cells, and the start of its
/// source range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineUnit {
    /// First display column.
    pub col: usize,
    /// Display cells covered; may be 0.
    pub width: usize,
    /// Start of the source byte range the unit shows.
    pub offset: usize,
}

/// Rendered text on a line that came from one source range, or, when
/// `linear`, a stretch of such units that map linearly.
///
/// A linear unit stands for `width` consecutive units of one cell and one
/// byte of source each, in order: its cell `col + i` shows the source
/// byte `start + i`. It is how plain ASCII text is stored, as one unit
/// per stretch instead of one per grapheme; every answer of the map is
/// the one its graphemes as units of their own would give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unit {
    /// First display column.
    pub col: usize,
    /// Display cells covered; may be 0.
    pub width: usize,
    /// Source byte range; `None` for a prefix, text that is not from the
    /// source.
    pub source: Option<Range<usize>>,
    /// Whether the unit is a stretch of graphemes that map linearly:
    /// then `source` is `width` bytes long.
    pub linear: bool,
}

impl Unit {
    /// A unit that is one grapheme, a replaced character, a tab, an
    /// entity or a prefix: not a linear stretch.
    pub fn single(col: usize, width: usize, source: Option<Range<usize>>) -> Self {
        Unit {
            col,
            width,
            source,
            linear: false,
        }
    }

    /// The unit of printable ASCII shown as itself from column `col` on, a
    /// cell for each byte of its source, which is not empty.
    pub fn stretch(col: usize, source: Range<usize>) -> Self {
        let width = source.len();
        Unit {
            linear: width > 1,
            ..Unit::single(col, width, Some(source))
        }
    }

    /// Whether the unit is a cell for each byte of source, so that it is a
    /// linear stretch or can be part of one.
    fn is_linear(&self) -> bool {
        self.linear || self.width == 1 && self.source.as_ref().is_some_and(|s| s.len() == 1)
    }

    /// Whether `next`, the unit after this one on its line, continues it
    /// as a linear stretch: both map linearly and `next` starts where
    /// this one ends, in cells and in source.
    fn continued_by(&self, next: &Unit) -> bool {
        self.is_linear()
            && next.is_linear()
            && self.col + self.width == next.col
            && self.source.as_ref().map(|s| s.end) == next.source.as_ref().map(|s| s.start)
    }
}

/// Add `unit` to the units of a line, at its end: a unit that continues
/// a linear stretch joins it.
pub(crate) fn push_unit(units: &mut Vec<Unit>, unit: Unit) {
    if let Some(last) = units.last_mut()
        && last.continued_by(&unit)
    {
        last.width += unit.width;
        if let (Some(source), Some(next)) = (last.source.as_mut(), unit.source) {
            source.end = next.end;
        }
        last.linear = true;
        return;
    }
    units.push(unit);
}

/// One entry of the source-ordered index: a unit with a source, or one
/// grapheme of a linear unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    start: usize,
    line: usize,
    col: usize,
    end: usize,
}

impl Entry {
    fn cell(&self) -> Cell {
        Cell {
            line: self.line,
            col: self.col,
        }
    }

    /// The grapheme of the linear entry `self` that starts at `at`.
    fn grapheme_at(&self, at: usize) -> Entry {
        Entry {
            start: at,
            line: self.line,
            col: self.col + (at - self.start),
            end: at + 1,
        }
    }
}

/// Both directions between display cells and source offsets; see the
/// module docs for the rules.
///
/// The index has the units with a source in two arrays sorted by source
/// start: the linear stretches, and every other unit. A lookup takes the
/// few entries that can decide it from each, a linear stretch as the
/// graphemes it stands for, and decides as one sorted array of units of
/// a grapheme each would.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PositionMap {
    /// Units per line, in column order.
    lines: Vec<Vec<Unit>>,
    /// The units that are not linear, sorted by source start, then by
    /// cell.
    index: Vec<Entry>,
    /// The linear units, sorted by source start, then by cell.
    linear: Vec<Entry>,
    /// For each linear entry, the furthest end of it and every entry
    /// before it.
    reach: Vec<usize>,
    /// The lines with a cell that shows source, in order.
    drawn: Vec<usize>,
}

impl PositionMap {
    /// Build the map from the units of each line.
    pub(crate) fn new(lines: Vec<Vec<Unit>>) -> Self {
        let mut index = Vec::new();
        let mut linear = Vec::new();
        for (line, units) in lines.iter().enumerate() {
            for u in units {
                let Some(source) = &u.source else { continue };
                let entry = Entry {
                    start: source.start,
                    line,
                    col: u.col,
                    end: source.end,
                };
                if u.linear {
                    linear.push(entry);
                } else {
                    index.push(entry);
                }
            }
        }
        index.sort_unstable();
        linear.sort_unstable();
        let reach = linear
            .iter()
            .scan(0, |far, e: &Entry| {
                *far = e.end.max(*far);
                Some(*far)
            })
            .collect();
        let shows = |unit: &Unit| unit.width > 0 && unit.source.is_some();
        let drawn = (0..lines.len())
            .filter(|&line| lines[line].iter().any(shows))
            .collect();
        PositionMap {
            lines,
            index,
            linear,
            reach,
            drawn,
        }
    }

    /// The units of line `line`.
    pub(crate) fn line(&self, line: usize) -> &[Unit] {
        &self.lines[line]
    }

    /// The units of every line, given up.
    pub(crate) fn into_lines(self) -> Vec<Vec<Unit>> {
        self.lines
    }

    /// How many units the map stores: a measure of its size, in which a
    /// stretch of graphemes that map linearly counts as one unit.
    pub fn unit_count(&self) -> usize {
        self.lines.iter().map(Vec::len).sum()
    }

    /// The units of line `line` that show source, in column order; a
    /// prefix, which shows none, is left out, and so is every line that
    /// does not exist. A linear stretch is reported as its graphemes.
    pub fn units(&self, line: usize) -> impl Iterator<Item = LineUnit> + '_ {
        self.lines
            .get(line)
            .into_iter()
            .flatten()
            .filter_map(|u| Some((u, u.source.as_ref()?.start)))
            .flat_map(|(u, start)| {
                let (count, width) = if u.linear { (u.width, 1) } else { (1, u.width) };
                (0..count).map(move |i| LineUnit {
                    col: u.col + i,
                    width,
                    offset: start + i,
                })
            })
    }

    /// The lines above line `line` that have a cell that shows source, the
    /// nearest first. Those without one cost nothing, however many they are.
    pub fn drawn_above(&self, line: usize) -> impl Iterator<Item = usize> + '_ {
        let end = self.drawn.partition_point(|&drawn| drawn < line);
        self.drawn[..end].iter().rev().copied()
    }

    /// [`drawn_above`](PositionMap::drawn_above) for the lines below.
    pub fn drawn_below(&self, line: usize) -> impl Iterator<Item = usize> + '_ {
        let start = self.drawn.partition_point(|&drawn| drawn <= line);
        self.drawn[start..].iter().copied()
    }

    /// The source ranges the columns `cols` of line `line` show, in column
    /// order: a linear stretch cut at the columns, every other unit whole,
    /// also one that is partly in them.
    pub fn sources(
        &self,
        line: usize,
        cols: Range<usize>,
    ) -> impl Iterator<Item = Range<usize>> + '_ {
        let units = self.lines.get(line).map_or(&[][..], Vec::as_slice);
        let first = units.partition_point(|u| u.col + u.width <= cols.start);
        let shown = units[first..].iter().take_while(move |u| u.col < cols.end);
        shown.filter_map(move |u| {
            let source = u.source.clone()?;
            if !u.linear {
                return Some(source);
            }
            let from = cols.start.saturating_sub(u.col);
            let to = u.width.min(cols.end - u.col);
            Some(source.start + from..source.start + to)
        })
    }

    /// The entries that decide where `offset` is shown, a linear one as
    /// the graphemes it stands for, sorted: those that start at the last
    /// start at or before `offset`, and those that start at the first
    /// after it.
    fn candidates(&self, offset: usize) -> Vec<Entry> {
        let mut out = Vec::new();
        let idx = self.index.partition_point(|e| e.start <= offset);
        let mut floor = idx.checked_sub(1).map(|i| self.index[i].start);
        if let Some(start) = floor {
            let group = self.index.partition_point(|e| e.start < start);
            out.extend_from_slice(&self.index[group..idx]);
        }
        if let Some(next) = self.index.get(idx) {
            let to = self.index.partition_point(|e| e.start <= next.start);
            out.extend_from_slice(&self.index[idx..to]);
        }
        let idx = self.linear.partition_point(|e| e.start <= offset);
        for i in (0..idx).rev() {
            // No entry from here back ends after the best start so far,
            // so none has a grapheme there or later.
            if floor.is_some_and(|f| self.reach[i] <= f) {
                break;
            }
            let e = self.linear[i];
            let last = offset.min(e.end - 1);
            out.push(e.grapheme_at(last));
            floor = Some(floor.map_or(last, |f| f.max(last)));
        }
        if let Some(next) = self.linear.get(idx) {
            let to = self.linear.partition_point(|e| e.start <= next.start);
            out.extend(self.linear[idx..to].iter().map(|e| e.grapheme_at(e.start)));
        }
        out.sort_unstable();
        out
    }

    /// The cell where source offset `offset` is shown, or where the text
    /// after it starts if it renders nothing.
    pub fn to_cell(&self, offset: usize) -> Option<Cell> {
        let index = self.candidates(offset);
        let idx = index.partition_point(|e| e.start <= offset);
        if idx > 0 {
            let start = index[idx - 1].start;
            let group = index.partition_point(|e| e.start < start);
            if let Some(e) = index[group..idx]
                .iter()
                .find(|e| offset < e.end || e.start == e.end)
            {
                return Some(e.cell());
            }
        }
        if let Some(e) = index.get(idx) {
            return Some(e.cell());
        }
        let line = self.lines.len().checked_sub(1)?;
        let col = self.lines[line].last().map_or(0, |u| u.col + u.width);
        Some(Cell { line, col })
    }

    /// The line and the source range of the last unit, in source order, that
    /// starts at `offset` or before it: the one that shows it, or the text
    /// before it if it renders nothing. `None` before every unit.
    pub fn last_drawn(&self, offset: usize) -> Option<(usize, Range<usize>)> {
        let mut before = self.candidates(offset).into_iter().rev();
        let last = before.find(|e| e.start <= offset)?;
        Some((last.line, last.start..last.end))
    }

    /// The source offset shown at `cell`, or `None` if nothing from the
    /// source is shown there.
    pub fn to_source(&self, cell: Cell) -> Option<usize> {
        let units = self.lines.get(cell.line)?;
        let i = units.partition_point(|u| u.col + u.width <= cell.col);
        let u = units.get(i).filter(|u| u.col <= cell.col)?;
        let start = u.source.as_ref()?.start;
        Some(if u.linear {
            start + (cell.col - u.col)
        } else {
            start
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_that_show_source_are_found_from_any_line() {
        let shows = || vec![Unit::single(0, 1, Some(0..1))];
        let map = PositionMap::new(vec![
            shows(),
            Vec::new(),
            vec![Unit::single(0, 1, None)],
            vec![Unit::single(0, 0, Some(1..4))],
            shows(),
            shows(),
        ]);
        let above = |line| map.drawn_above(line).collect::<Vec<_>>();
        let below = |line| map.drawn_below(line).collect::<Vec<_>>();
        assert_eq!((above(0), below(0)), (vec![], vec![4, 5]));
        assert_eq!((above(3), below(3)), (vec![0], vec![4, 5]));
        assert_eq!((above(5), below(5)), (vec![4, 0], vec![]));
        assert_eq!((above(9), below(9)), (vec![5, 4, 0], vec![]));
    }

    #[test]
    fn the_last_unit_drawn_is_the_one_there_or_before() {
        let map = PositionMap::new(vec![
            vec![Unit::stretch(0, 2..5)],
            // An entity shown as two graphemes, the second on the next line.
            vec![Unit::single(0, 1, Some(8..13))],
            vec![Unit::single(0, 1, Some(8..13)), Unit::single(1, 2, None)],
        ]);
        let last = |offset| map.last_drawn(offset);
        assert_eq!(last(1), None);
        assert_eq!(last(3), Some((0, 3..4)), "a grapheme of a stretch");
        for hidden in 5..8 {
            assert_eq!(last(hidden), Some((0, 4..5)));
        }
        for after in [8, 12, 13, 99] {
            assert_eq!(last(after), Some((2, 8..13)));
        }
    }

    /// A stretch added whole gives the units that its graphemes do, whatever
    /// is before and after it.
    #[test]
    fn a_stretch_is_the_units_of_its_graphemes() {
        let around = |stretch: &[Unit]| {
            let mut units = Vec::new();
            let before = Unit::single(0, 2, Some(3..6));
            let one = Unit::single(2, 1, Some(6..7));
            let after = Unit::single(6, 1, Some(10..11));
            let apart = Unit::stretch(7, 20..22);
            let all = [before, one].into_iter().chain(stretch.iter().cloned());
            for unit in all.chain([after, apart]) {
                push_unit(&mut units, unit);
            }
            units
        };
        let graphemes = [0, 1, 2].map(|i| Unit::single(3 + i, 1, Some(7 + i..8 + i)));
        let whole = around(&[Unit::stretch(3, 7..10)]);
        assert_eq!(whole, around(&graphemes));
        assert_eq!(whole.len(), 3, "{whole:?}");
        assert_eq!(Unit::stretch(3, 7..8), graphemes[0]);
    }
}
