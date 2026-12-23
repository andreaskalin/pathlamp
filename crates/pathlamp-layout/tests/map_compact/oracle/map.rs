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
//!   inline layout (see the `inline` module): a resolved entity
//!   (`&copy;` → `©`) is one unit covering the whole entity; an escaped
//!   character (`\*`) is a unit covering only the `*`, and its backslash
//!   renders nothing; an entity shown as two graphemes (`&fjlig;`) is two
//!   units, each covering the whole entity; where rendered text cannot be aligned with its
//!   source at all, the rest of the span maps to where alignment
//!   stopped.
//!
//! * a prefix (a list marker, a quote bar, hanging-indent spaces): one
//!   unit whose cells are not from the source at all.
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
//! [`Layout::lines`]: crate::oracle::Layout::lines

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

/// Rendered text on a line that came from one source range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unit {
    /// First display column.
    pub col: usize,
    /// Display cells covered; may be 0.
    pub width: usize,
    /// Source byte range; `None` for a prefix, text that is not from the
    /// source.
    pub source: Option<Range<usize>>,
}

/// One entry of the source-ordered index.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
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
}

/// Both directions between display cells and source offsets; see the
/// module docs for the rules.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PositionMap {
    /// Units per line, in column order.
    lines: Vec<Vec<Unit>>,
    /// Every unit, sorted by source start, then by cell.
    index: Vec<Entry>,
}

impl PositionMap {
    /// Build the map from the units of each line.
    pub(crate) fn new(lines: Vec<Vec<Unit>>) -> Self {
        let mut index: Vec<Entry> = lines
            .iter()
            .enumerate()
            .flat_map(|(line, units)| {
                units.iter().filter_map(move |u| {
                    let source = u.source.as_ref()?;
                    Some(Entry {
                        start: source.start,
                        line,
                        col: u.col,
                        end: source.end,
                    })
                })
            })
            .collect();
        index.sort();
        PositionMap { lines, index }
    }

    /// The units of line `line`.
    pub(crate) fn line(&self, line: usize) -> &[Unit] {
        &self.lines[line]
    }

    /// The units of line `line` that show source, in column order; a
    /// prefix, which shows none, is left out, and so is every line that
    /// does not exist.
    pub fn units(&self, line: usize) -> impl Iterator<Item = LineUnit> + '_ {
        self.lines.get(line).into_iter().flatten().filter_map(|u| {
            Some(LineUnit {
                col: u.col,
                width: u.width,
                offset: u.source.as_ref()?.start,
            })
        })
    }

    /// The cell where source offset `offset` is shown, or where the text
    /// after it starts if it renders nothing.
    pub fn to_cell(&self, offset: usize) -> Option<Cell> {
        let idx = self.index.partition_point(|e| e.start <= offset);
        if idx > 0 {
            let start = self.index[idx - 1].start;
            let group = self.index.partition_point(|e| e.start < start);
            if let Some(e) = self.index[group..idx]
                .iter()
                .find(|e| offset < e.end || e.start == e.end)
            {
                return Some(e.cell());
            }
        }
        if let Some(e) = self.index.get(idx) {
            return Some(e.cell());
        }
        let line = self.lines.len().checked_sub(1)?;
        let col = self.lines[line].last().map_or(0, |u| u.col + u.width);
        Some(Cell { line, col })
    }

    /// The source offset shown at `cell`, or `None` if nothing from the
    /// source is shown there.
    pub fn to_source(&self, cell: Cell) -> Option<usize> {
        let units = self.lines.get(cell.line)?;
        let i = units.partition_point(|u| u.col + u.width <= cell.col);
        units
            .get(i)
            .filter(|u| u.col <= cell.col)
            .and_then(|u| u.source.as_ref())
            .map(|source| source.start)
    }
}
