//! Tables: the cascade of stages that fit a table to the layout width.
//!
//! 1. **Natural width**: every column as wide as its widest cell, if the
//!    table fits the width its containers leave.
//! 2. **Shrink and wrap**: otherwise, columns shrink in proportion to
//!    their natural widths, each down to its floor, and cell text wraps
//!    inside its column.
//!
//! 3. **Horizontal scroll**: a table that cannot meet every column's
//!    floor, or whose wrapped rows are too tall, keeps its natural
//!    widths and is laid out in lines wider than the layout width, with
//!    its frozen regions in the metadata.
//!
//! Every table with a column has an entry in
//! [`Layout::tables`](crate::Layout::tables); only a table without
//! cells goes to the fallback.
//!
//! # Natural width
//!
//! The look is markless's borderless table (`render_table`,
//! `render_table_row` and `render_table_inner_divider`, markless 0.9.29,
//! `src/document/parser.rs`, https://github.com/jvanderberg/markless, MIT,
//! Copyright (c) 2026 Josh V. Ported here, see `THIRD-PARTY.md`): no
//! outer border, every cell padded with one space either side, columns
//! separated by `│`, and one divider line of `─` and `┼` under the
//! header row only. Under `Ascii` glyphs these are `|`, `-` and `+`.
//! A bar takes the cells it is drawn with, two where ambiguous
//! characters are wide, in fitting, freezing and the record view alike.
//!
//! * A column is as wide as its widest rendered cell, measured in
//!   display cells.
//! * A row is drawn as far as the model has cells for it. The parsers fill
//!   short rows up with empty cells, so that the bars go on to the last
//!   column; only in a markdown table that misses very many cells for its
//!   size do they not, and there a row ends after its last cell with text
//!   and its padding. So what is laid out is in proportion to the model,
//!   not to columns times rows.
//! * A cell's text is padded to its column by the column's alignment:
//!   left and none on the right, right on the left, centre on both with
//!   the odd cell on the right.
//! * Cells are laid out by the inline machinery, so emphasis, code and
//!   links keep their classes and their source mapping. A cell of a
//!   delimited file is aligned by its rules (the `field` module). A cell that
//!   holds a line ending shows its lines joined by a space.
//! * Separators, padding and the divider have class `table.border` or
//!   `text` and map to no source. The divider line's source is the gap
//!   between the header row and the first row after it.
//!
//! # Shrink and wrap
//!
//! The same look, with narrower columns and rows of more than one line.
//!
//! * A column's *floor* is [`FLOOR`] cells, or its longest word (a run of
//!   non-whitespace, as the wrapper splits words) if that is longer, but
//!   at most [`FLOOR_CAP`] cells, and never more than its natural width.
//!   A table whose floors and separators do not fit the width is not
//!   shrunk. Each column's floor holds on its own, so a short column
//!   never collapses beside a sibling with a long unbreakable word
//!   (glow issue 941).
//! * A picture within a cell's text is a part of a word that is never
//!   broken: no floor is below the widest picture of its column, and no cap
//!   either (see the next stage).
//! * The room the separators leave is shared out in proportion to the
//!   natural widths. A column whose share is below its floor gets its
//!   floor, and the rest is shared again among the others; the cells
//!   left over by rounding go one each to the largest remainders, the
//!   leftmost first.
//! * Each cell is wrapped by the greedy word wrap at its column's width
//!   (see the `wrap` module): a word longer than the column breaks at
//!   grapheme boundaries, and a line ending in a cell starts a new line.
//!   Only whitespace at wrap points is dropped, never a cell's text.
//! * A row is as tall as its tallest cell; shorter cells are padded with
//!   empty lines below. Every line of a cell is aligned on its own.
//! * A row's first line has the row's source; its other lines have the
//!   empty range at the row's end.
//!
//! The proportional shape was studied from termimad's `TblFit` (MIT).
//!
//! # Horizontal scroll
//!
//! Layout does not scroll: scrolling is a property of the client's view.
//! This stage produces the natural look (one line per row, see above)
//! at the natural width, which is wider than the layout width, and
//! records in [`FrozenRegion`](crate::FrozenRegion) what a client keeps
//! in place while it scrolls the rest.
//!
//! * The stage applies when the floors and separators do not fit the
//!   width, or when shrinking would leave a row taller than
//!   [`TALL_ROW`] lines, even if every column meets its floor.
//! * The frozen header is the table's first [`header_lines`] lines: the
//!   header row and its divider. The frozen first column is the first
//!   [`first_column_width`] cells of every line: what containers put
//!   before the table, then the first column with its padding and the
//!   separator after it. Lines of the divider and of body rows alike are
//!   as wide as the whole table, but for rows with fewer cells.
//! * No cell text is dropped, and none is wrapped but by the next rule.
//! * One very wide cell would cost its width in blanks in every row. When
//!   the padding, the widths of the columns in every row less the text, is
//!   more than [`PADDING_PER_BYTE`] cells for each byte of the table's
//!   source, the columns are capped at one width, and cells that are wider
//!   wrap at it as in the stage above. An ordinary table is far
//!   below: a header of 240 cells over 20 short rows has 8 for each byte.
//!   The sum is over all columns, so several wide ones share the bound.
//!   The header is then as many lines as its tallest cell.
//! * The cap is the widest column's width, halved until the padding is
//!   within the bound. It is never less than [`FLOOR_CAP`], nor so narrow
//!   that a row does not fill the layout width: a wide cell between short
//!   ones is wrapped at a screenful, not in a thin column.
//! * The further lines of a wrapped row count as padding too, about as many
//!   cells as they take bytes, so that a wide cell beside very many columns
//!   is not wrapped into more than it saves. A narrower cap saves padding in
//!   every row and costs further lines: where no halving is within the bound,
//!   the width at which the two are equal is tried as well, and the cap is
//!   the one of all these with the least padding.
//! * In the further lines, more than [`SEPARATE_CELLS`] empty cells side by
//!   side are one run of class `table.border`, their blanks and bars, all but
//!   the last of them. That one is drawn as ever, so a row always ends with
//!   its padding, and the rule under the header, which ends with its dashes,
//!   can be told from the header's lines.
//!
//! # Measure, plan, rows
//!
//! A table is laid out in three parts. The [`Measure`] is counted from its
//! cells in one pass (see the `cell` module), some numbers for each column,
//! and is good for every width. The [`Plan`] for a width comes from the
//! measure, and has the stage, the widths of the columns and the
//! [`TableLayout`]; it looks at the cells again only to find a row that is
//! too tall and to cap the columns. [`lay_out_row`] draws one row by the
//! plan. A cell that fits its column and is one text as it is in the source
//! is drawn from that ([`cell::written`]), any other from the lines a builder
//! of its own gives. The height pass uses the first two and draws nothing.
//! Both are kept as a [`Planned`] for a table that is cut into pieces (see the
//! `pieces` module), whose rows are laid out some at a time.
//!
//! # Record view
//!
//! Not a cascade stage: [`lay_out_record`] renders one row the client
//! picks as one field per line, in the spirit of `psql`'s `\x`. Each
//! field is its column's header cell, then `│` (`|` under `Ascii`), then
//! the row's cell, so the columns of a row read down the screen. Labels
//! are padded to the widest header, which is at most half the width; a
//! label or value that does not fit wraps like a paragraph, so nothing
//! is truncated. At widths of 1 to 3 half the width is one cell, and a
//! wide grapheme of a label takes two: the label column is then two
//! cells for every field, so the bar stays in one column. Such lines are
//! wider than the width, as all the record's lines are there. A two-cell
//! bar also narrows the label column as far as it must to leave the value
//! a cell, so the lines fit from 6 cells on. Values keep
//! their inline classes and source mapping and are left-aligned. A line's
//! source is its cell's, the first line of a field from the cell's start
//! and the others at its end. The layout has no [`TableLayout`] entry.
//!
//! [`header_lines`]: crate::FrozenRegion::header_lines
//! [`first_column_width`]: crate::FrozenRegion::first_column_width

use crate::builder::{Builder, fill};
use crate::cell::{self, Size, Written};
use crate::map::Unit;
use crate::wrap::is_space;
use crate::{
    BlockHeight, BlockMode, FirstRow, FrozenRegion, Glyphs, InlinePicture, PIECE_BYTES, Run,
    TableLayout, TableStage, fallback, inline,
};
use pathlamp_model::{Alignment, Block, BlockKind, Span};
use pathlamp_text::{WidthOptions, width_of};
use std::ops::Range;

/// One rendered cell: runs and units from column 0.
#[derive(Default)]
pub(crate) struct Rendered {
    pub runs: Vec<Run>,
    pub units: Vec<Unit>,
    pub width: usize,
    /// The pictures in it, in column order.
    pub inline: Vec<InlinePicture>,
}

/// A cell of a row, laid out in its column.
enum Cell<'s> {
    /// On one line, as it is in the source.
    Written(Written<'s>),
    /// In lines laid out by a builder.
    Lines(Vec<Rendered>),
}

impl<'s> Cell<'s> {
    /// The cell `spans` of the table `block` in a column of `plan` that is
    /// `width` wide. One that fits is on one line, but for its line endings in
    /// a shrunk table.
    fn of(
        b: &Builder<'_>,
        text: &str,
        block: &Block,
        plan: &Plan,
        spans: &'s [Span],
        width: usize,
    ) -> Self {
        let fits = |cell: usize| cell <= width;
        if let Some(cell) = cell::written(b, text, spans).filter(|cell| fits(cell.width)) {
            return Cell::Written(cell);
        }
        if plan.table.stage != TableStage::ShrinkWrap {
            let line = render_cell(b, text, &block.id, spans);
            if fits(line.width) {
                return Cell::Lines(vec![line]);
            }
        }
        Cell::Lines(wrap_cell(b, text, &block.id, spans, width))
    }

    /// The lines it takes.
    fn height(&self) -> usize {
        match self {
            Cell::Written(_) => 1,
            Cell::Lines(lines) => lines.len(),
        }
    }

    /// The width of its line `k`, 0 past the last.
    fn width(&self, k: usize) -> usize {
        match self {
            Cell::Written(cell) if k == 0 => cell.width,
            Cell::Written(_) => 0,
            Cell::Lines(lines) => lines.get(k).map_or(0, |line| line.width),
        }
    }

    /// Adds its line `k` to `row`, nothing past the last. A line is drawn once.
    fn draw(&mut self, b: &Builder<'_>, k: usize, row: &mut Row) {
        match self {
            Cell::Written(cell) if k == 0 => {
                cell.add_to(b, row.col, &mut row.runs, &mut row.units);
                row.col += cell.width;
            }
            Cell::Written(_) => {}
            Cell::Lines(lines) => row.cell(taken(lines, k)),
        }
    }
}

/// Line `k` of the lines of a cell, taken out of them; one without text past
/// the last.
fn taken(lines: &mut [Rendered], k: usize) -> Rendered {
    lines.get_mut(k).map(std::mem::take).unwrap_or_default()
}

/// The characters of the separators and the divider.
struct Glyph {
    bar: &'static str,
    dash: &'static str,
    cross: &'static str,
}

fn glyph(glyphs: Glyphs) -> Glyph {
    match glyphs {
        Glyphs::Unicode | Glyphs::Basic => Glyph {
            bar: "│",
            dash: "─",
            cross: "┼",
        },
        Glyphs::Ascii => Glyph {
            bar: "|",
            dash: "-",
            cross: "+",
        },
    }
}

/// The narrowest a column shrinks to, if its longest word is shorter.
const FLOOR: usize = 8;

/// The widest a column's floor gets, however long its longest word.
const FLOOR_CAP: usize = 20;

/// The most cells of padding for each byte of its source that a table that
/// scrolls has before its columns are capped.
const PADDING_PER_BYTE: usize = 32;

/// How many cells of padding an empty cell with runs of its own in a further
/// line of a row counts for beside its width: its runs and their classes take
/// about as many bytes.
const EMPTY_CELL: usize = 256;

/// The most empty cells side by side in a further line of a row that are drawn
/// each with runs of its own, as in any other line. One run would be less from
/// two cells on; but a few for each line cost little, and only very many
/// columns need it. A table of up to five columns has none that are joined.
const SEPARATE_CELLS: usize = 4;

/// How many cells of padding a joined empty cell of a further line counts for
/// beside its width: the bytes of the two blanks around it and of its bar.
/// Counted as [`EMPTY_CELL`] they gave a cap that is too wide: the layout of a
/// file of 256 kB, three quarters of it one cell before 16,000 columns, held
/// 531 bytes for each of the file's, and now 218.
const JOINED_CELL: usize = "  │".len();

/// The tallest a wrapped row may get before the table scrolls instead:
/// a row of more than this many lines is too tall to read.
pub const TALL_ROW: usize = 6;

/// The most cells of a piece of a table of more than one row.
const PIECE_CELLS: usize = 512;

/// The most rows of a piece of a table: what bounds it where rows have no
/// cells.
const PIECE_ROWS: usize = 512;

/// Where a piece of a table starts.
pub(crate) struct PieceStart {
    pub row: FirstRow,
    /// The offset of the row's text, for the first piece that of the table,
    /// and for a row without text the end of the text above it.
    pub offset: usize,
    /// Where the source of the row itself starts, which its layout takes: for
    /// a row without text that is its own line ([`cells_source`]).
    pub at: usize,
}

/// Where the pieces of the table `block` of `text` start, `delimited` being
/// whether it is a delimited file. A piece has
/// as many rows as fit [`PIECE_CELLS`] cells and [`PIECE_BYTES`] of source up
/// to the start of the next piece, at least one and at most [`PIECE_ROWS`].
pub(crate) fn piece_starts(text: &str, delimited: bool, block: &Block) -> Vec<PieceStart> {
    let end = block.source.end.offset;
    // The last row with text, and where it ends.
    let mut with_text = None;
    let mut above = block.source.start.offset;
    let mut starts: Vec<PieceStart> = Vec::new();
    let mut cells = 0;
    let mut rows = row_sources(text, delimited, block);
    for (i, row) in block.rows.iter().enumerate() {
        let at = rows.next().map_or(end, |(start, _)| start);
        let (from, to) = text_source(row).unwrap_or((above, above));
        let next = block
            .rows
            .get(i + 1)
            .map_or(end, |row| text_source(row).map_or(to, |(start, _)| start));
        above = to;
        if row.iter().any(|cell| !cell.is_empty()) {
            with_text = Some(i);
        }
        let fits = starts.last().is_some_and(|last| {
            i - last.row.row < PIECE_ROWS
                && cells + row.len() <= PIECE_CELLS
                && next.saturating_sub(last.offset) <= PIECE_BYTES
        });
        // A single row is a piece however large.
        if !fits {
            let offset = if i == 0 {
                block.source.start.offset
            } else {
                from
            };
            let row = FirstRow {
                row: i,
                text: with_text,
            };
            let at = if i == 0 { offset } else { at };
            starts.push(PieceStart { row, offset, at });
            cells = 0;
        }
        cells += row.len();
    }
    starts
}

/// The source of each row of the table `block`, see [`cells_source`].
fn row_sources(text: &str, delimited: bool, block: &Block) -> impl Iterator<Item = (usize, usize)> {
    let mut at = block.source.start.offset;
    block.rows.iter().enumerate().map(move |(i, row)| {
        let source = cells_source(text, delimited, row, i, at);
        at = source.1;
        source
    })
}

/// What is counted of a table once for every width it is laid out at.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Measure {
    columns: Vec<Column>,
    /// The width of all cells together.
    text: usize,
}

/// What is counted of a column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Column {
    /// The most of its cells: the widest, the longest word, and whether any
    /// has a line ending.
    most: Size,
    /// How many rows have a cell in it.
    cells: usize,
}

impl Column {
    /// Its width when the columns are capped at `cap`: it holds its widest
    /// picture all the same.
    fn capped(&self, cap: usize) -> usize {
        self.most.width.min(cap).max(self.most.picture)
    }
}

impl Measure {
    /// Counts the table `block` in one pass over its cells, keeping nothing
    /// for a cell or a row. No columns if it has none.
    fn of(b: &Builder<'_>, text: &str, block: &Block) -> Self {
        let columns = block.rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut measure = Measure {
            columns: vec![Column::default(); columns.max(alignments(block).len())],
            text: 0,
        };
        for row in &block.rows {
            for (column, cell) in measure.columns.iter_mut().zip(row) {
                let size = size_of(b, text, &block.id, cell);
                let most = &mut column.most;
                most.width = most.width.max(size.width);
                most.word = most.word.max(size.word);
                most.breaks |= size.breaks;
                most.picture = most.picture.max(size.picture);
                column.cells += 1;
                measure.text += size.width;
            }
        }
        measure
    }

    /// The cells that are not text in the lines of a table with its columns
    /// capped at `cap`, without those around every cell of a row's first
    /// line. Each cell of its further lines counts for more than its width,
    /// the first [`SEPARATE_CELLS`] of a line for [`EMPTY_CELL`], as if they
    /// were not joined, and the others for [`JOINED_CELL`]. `rows` has the
    /// cells of each row and the width of the widest that may be above the cap;
    /// none are needed at the width of the widest cell.
    fn padding(&self, rows: &[(usize, usize)], cap: usize) -> Padding {
        let mut first = 0;
        // What a further line takes, by the number of its row's cells.
        let mut further = vec![0];
        let mut line = 0;
        for (c, column) in self.columns.iter().enumerate() {
            let width = column.capped(cap);
            first += width * column.cells;
            let runs = c < SEPARATE_CELLS;
            line += width + if runs { EMPTY_CELL } else { JOINED_CELL };
            further.push(line);
        }
        let lines = rows
            .iter()
            .map(|&(columns, widest)| widest.saturating_sub(1) / cap.max(1) * further[columns]);
        Padding {
            first,
            further: lines.sum(),
        }
    }
}

/// The cells of a table's lines, see [`Measure::padding`].
struct Padding {
    /// Those of the first line of every row: the more the wider the columns.
    first: usize,
    /// What the further lines count for: the less the wider the columns.
    further: usize,
}

impl Padding {
    /// The cells that are not the text of the table measured as `measure`.
    fn cells(&self, measure: &Measure) -> usize {
        (self.first + self.further).saturating_sub(measure.text)
    }
}

/// How a table is laid out at a width. Any of its rows can be drawn by it
/// ([`lay_out_row`]), without the others.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Plan {
    /// The width of each column.
    widths: Vec<usize>,
    /// The stage, the width and what is frozen.
    table: TableLayout,
}

impl Plan {
    /// The plan of the table `block`, measured as `measure`, for the width of
    /// `b`. The table has a column.
    fn of(b: &Builder<'_>, text: &str, block: &Block, measure: &Measure) -> Self {
        let columns = &measure.columns;
        let bar = width_of(glyph(b.glyphs()).bar, b.width_options());
        // Every column's padding, and the bars between them.
        let chrome = 2 * columns.len() + bar * (columns.len() - 1);
        let available = b.width().saturating_sub(b.context_width());
        let mode = b.block_mode(&block.id);
        let natural: Vec<usize> = columns.iter().map(|column| column.most.width).collect();
        let mut plan = Plan {
            widths: natural,
            table: TableLayout {
                block: block.id.clone(),
                stage: TableStage::Scroll,
                width: 0,
                frozen: None,
            },
        };
        let room = available
            .checked_sub(chrome)
            .filter(|_| mode != Some(BlockMode::Scroll));
        if let Some(room) = room {
            plan.fit(room, columns);
        }
        if plan.table.stage == TableStage::ShrinkWrap
            && mode != Some(BlockMode::Wrap)
            && plan.has_tall_row(b, text, block, columns)
        {
            plan.table.stage = TableStage::Scroll;
            plan.widths = columns.iter().map(|column| column.most.width).collect();
        }
        if plan.table.stage == TableStage::Scroll {
            let cap = scroll_cap(b, text, block, measure, chrome, available);
            plan.widths = columns.iter().map(|column| column.capped(cap)).collect();
            let wrapping = plan.wrapping(columns);
            let header = block
                .rows
                .first()
                .map(|header| plan.height(b, text, header, columns, &wrapping));
            plan.table.frozen = Some(FrozenRegion {
                header_lines: header.map_or(0, |lines| lines + 1),
                first_column_width: b.context_width()
                    + plan.widths[0]
                    + 2
                    + if columns.len() > 1 { bar } else { 0 },
            });
        }
        plan.table.width = plan.row_width(b, columns.len());
        plan
    }

    /// The width of the lines of a row of `cells` cells: what containers put
    /// before it, the columns with their padding, and the bars between them.
    fn row_width(&self, b: &Builder<'_>, cells: usize) -> usize {
        let bar = width_of(glyph(b.glyphs()).bar, b.width_options());
        let columns: usize = self.widths[..cells].iter().map(|width| width + 2).sum();
        b.context_width() + columns + bar * cells.saturating_sub(1)
    }

    /// Lets the columns, as wide as their widest cells, keep that width if
    /// it fits `room` cells, or shrinks them to it if their floors fit.
    fn fit(&mut self, room: usize, columns: &[Column]) {
        if self.widths.iter().sum::<usize>() <= room {
            self.table.stage = TableStage::Natural;
            return;
        }
        let floors: Vec<usize> = columns
            .iter()
            .map(|column| column.capped(column.most.word.clamp(FLOOR, FLOOR_CAP)))
            .collect();
        if let Some(widths) = shrink(&self.widths, &floors, room) {
            self.table.stage = TableStage::ShrinkWrap;
            self.widths = widths;
        }
    }

    /// Whether a cell of `size` in column `c` is wrapped: it is wider than
    /// the column, or it has a line ending, which only a shrunk table shows.
    fn wraps(&self, c: usize, size: &Size) -> bool {
        size.width > self.widths[c] || size.breaks && self.table.stage == TableStage::ShrinkWrap
    }

    /// The columns with a cell that is wrapped.
    fn wrapping(&self, columns: &[Column]) -> Vec<usize> {
        (0..columns.len())
            .filter(|&c| self.wraps(c, &columns[c].most))
            .collect()
    }

    /// Whether a row takes more than [`TALL_ROW`] lines. Two neighbouring
    /// lines of a cell are together wider than its column, or the second
    /// would have gone on the first: a cell without a line ending has to be
    /// three times as wide as the column and one, and only such are counted.
    fn has_tall_row(&self, b: &Builder<'_>, text: &str, block: &Block, columns: &[Column]) -> bool {
        let may_be_tall = |c: usize, size: &Size| {
            size.breaks || size.width >= TALL_ROW / 2 * (self.widths[c] + 1)
        };
        let suspects: Vec<usize> = (0..columns.len())
            .filter(|&c| may_be_tall(c, &columns[c].most))
            .collect();
        !suspects.is_empty()
            && block.rows.iter().any(|row| {
                cells_in(row, &suspects).any(|(c, cell)| {
                    may_be_tall(c, &size_of(b, text, &block.id, cell))
                        && lines_of(b, text, &block.id, cell, self.widths[c]) > TALL_ROW
                })
            })
    }

    /// The lines of the row `row`, those of its tallest cell, `wrapping`
    /// being those of `columns` with a cell that is wrapped. One that is not
    /// has one line, which is also what is counted for it but where it has a
    /// line ending that does not show.
    fn height(
        &self,
        b: &Builder<'_>,
        text: &str,
        row: &[Vec<Span>],
        columns: &[Column],
        wrapping: &[usize],
    ) -> usize {
        let id = &self.table.block;
        let shows_endings = self.table.stage == TableStage::ShrinkWrap;
        let lines = cells_in(row, wrapping).map(|(c, cell)| {
            let counted = shows_endings || !columns[c].most.breaks;
            if counted || self.wraps(c, &size_of(b, text, id, cell)) {
                lines_of(b, text, id, cell, self.widths[c])
            } else {
                1
            }
        });
        lines.max().unwrap_or(1)
    }
}

/// The cells of `row` in `columns`, which are in order, up to the row's end.
fn cells_in<'r>(
    row: &'r [Vec<Span>],
    columns: &[usize],
) -> impl Iterator<Item = (usize, &'r Vec<Span>)> {
    columns.iter().map_while(|&c| Some((c, row.get(c)?)))
}

/// The size of a cell: counted, or if it is not one of those that can be,
/// read off its layout.
fn size_of(b: &Builder<'_>, text: &str, id: &str, spans: &[Span]) -> Size {
    cell::size(b, spans).unwrap_or_else(|| laid_out_size(b, text, id, spans))
}

/// The lines of a cell wrapped at `width`, counted or laid out as in
/// [`size_of`].
fn lines_of(b: &Builder<'_>, text: &str, id: &str, spans: &[Span], width: usize) -> usize {
    cell::lines(b, spans, width).unwrap_or_else(|| wrap_cell(b, text, id, spans, width).len())
}

/// A table measured, and planned for a width: any of its rows can be laid
/// out or measured by it, without the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Planned {
    measure: Measure,
    plan: Plan,
}

impl Planned {
    /// The table `block`, for the width and the options of `b`. `None` for
    /// one without columns.
    pub fn of(b: &Builder<'_>, text: &str, block: &Block) -> Option<Self> {
        let measure = Measure::of(b, text, block);
        if measure.columns.is_empty() {
            return None;
        }
        let plan = Plan::of(b, text, block, &measure);
        Some(Planned { measure, plan })
    }

    /// The table's entry in [`Layout::tables`](crate::Layout::tables).
    pub fn entry(&self) -> &TableLayout {
        &self.plan.table
    }

    /// Lay out the rows `rows` of the table `block`, the header with the
    /// divider under it. `at` is where the source of the first starts.
    pub fn lay_out(
        &self,
        b: &mut Builder<'_>,
        text: &str,
        block: &Block,
        rows: Range<usize>,
        mut at: usize,
    ) {
        for row in rows {
            at = lay_out_row(b, text, block, &self.plan, row, at);
        }
    }

    /// What the height pass measures of the lines that
    /// [`lay_out`](Self::lay_out) gives the rows `rows`, without laying them
    /// out. Without the header they do not start the table, and have no
    /// first line with text.
    pub fn measure(
        &self,
        b: &Builder<'_>,
        text: &str,
        block: &Block,
        rows: Range<usize>,
    ) -> BlockHeight {
        let has_header = rows.start == 0;
        let rows = &block.rows[rows];
        let Some(first) = rows.first() else {
            return BlockHeight::default();
        };
        let columns = &self.measure.columns;
        let wrapping = self.plan.wrapping(columns);
        let lines = if wrapping.is_empty() {
            rows.len()
        } else {
            rows.iter()
                .map(|row| self.plan.height(b, text, row, columns, &wrapping))
                .sum()
        };
        // The divider is as wide as the table.
        let cells = rows.iter().map(Vec::len).max().unwrap_or(0);
        let widest = if has_header { columns.len() } else { cells };
        BlockHeight {
            height: lines + usize::from(has_header),
            // A header without cells is a line without text above the divider.
            first_text: has_header.then_some(usize::from(first.is_empty())),
            heading_starts: Vec::new(),
            widest: self.plan.row_width(b, widest),
        }
    }
}

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    let Some(planned) = Planned::of(b, text, block) else {
        fallback::lay_out(b, text, block);
        return;
    };
    let start = block.source.start.offset;
    planned.lay_out(b, text, block, 0..block.rows.len(), start);
    b.tables.push(planned.plan.table);
}

/// Lay out row `i` of the table `block` by `plan`, the header with the
/// divider under it. `at` is the end of the source of the rows before, or
/// where that of this one starts; the end of it is returned.
fn lay_out_row(
    b: &mut Builder<'_>,
    text: &str,
    block: &Block,
    plan: &Plan,
    i: usize,
    at: usize,
) -> usize {
    let id = block.id.as_str();
    let g = glyph(b.glyphs());
    let options = b.width_options();
    let alignments = alignments(block);
    let row = &block.rows[i];
    let mut cells: Vec<Cell> = row
        .iter()
        .zip(&plan.widths)
        .map(|(spans, &width)| Cell::of(b, text, block, plan, spans, width))
        .collect();
    let delimited = b.is_delimited();
    let (start, end) = cells_source(text, delimited, row, i, at);
    let height = cells.iter().map(Cell::height).max().unwrap_or(1);
    let scrolls = plan.table.stage == TableStage::Scroll;
    for k in 0..height {
        let joins = scrolls && k > 0;
        let apart = if joins {
            // One cell with text, between as many empty ones as are not joined.
            cells.len().min(2 * SEPARATE_CELLS + 1)
        } else {
            cells.len()
        };
        // The padding on both sides of each cell, the cell and a bar.
        let mut line = Row::with_room(options, 4 * apart);
        let mut c = 0;
        while c < cells.len() {
            if joins {
                let empty = cells[c..].iter().take_while(|cell| cell.height() <= k);
                let empty = empty.count();
                if empty > SEPARATE_CELLS {
                    // The last one is drawn as ever: a row ends with its padding.
                    line.empty_cells(&plan.widths[c..c + empty - 1], g.bar);
                    c += empty - 1;
                }
            }
            let cell = &mut cells[c];
            let align = alignments.get(c).copied().unwrap_or(Alignment::None);
            let (left, right) = padding(align, plan.widths[c].saturating_sub(cell.width(k)));
            line.blank(1 + left);
            cell.draw(b, k, &mut line);
            line.blank(1 + right);
            c += 1;
            if c < cells.len() {
                line.text(g.bar, "table.border");
            }
        }
        let from = if k == 0 { start } else { end };
        let prefix = b.table_line(id, i, line.runs, line.units, from, end);
        b.place_pictures(line.inline, prefix);
    }
    if i == 0 {
        let next = block.rows.get(1).map_or(block.source.end.offset, |r| {
            cells_source(text, delimited, r, 1, end).0
        });
        let divider = plan
            .widths
            .iter()
            .map(|w| fill(g.dash, w + 2, options))
            .collect::<Vec<_>>()
            .join(g.cross);
        let mut line = Row::new(options);
        line.text(&divider, "table.border");
        b.table_line(id, 0, line.runs, line.units, end, next.max(end));
    }
    end
}

/// The alignments of the columns of the table `block`.
fn alignments(block: &Block) -> &[Alignment] {
    match &block.kind {
        BlockKind::Table { alignments, .. } => alignments,
        _ => &[],
    }
}

/// Lay out row `row` of the table `block` (an index into its rows, the
/// header row being 0) as field and value lines. Nothing is laid out if
/// there is no such row or the table has no columns.
pub(crate) fn lay_out_record(b: &mut Builder<'_>, text: &str, block: &Block, row: usize) {
    let (Some(values), Some(headers)) = (block.rows.get(row), block.rows.first()) else {
        return;
    };
    // The parsers give the header a cell for each column.
    let columns = headers.len();
    if columns == 0 {
        return;
    }
    let g = glyph(b.glyphs());
    let bar = width_of(g.bar, b.width_options());
    let mut most = b.width() / 2;
    if bar > 1 {
        // Half the width may leave a wide bar no room: leave the value a
        // cell after the bar and its spaces.
        most = most.min(b.width().saturating_sub(bar + 3));
    }
    let most = most.max(1);
    // One that is wider than a label can be is its source, whose width counts.
    b.set_widest_picture(most);
    let labels: Vec<Rendered> = (0..columns)
        .map(|c| render_cell(b, text, &block.id, cell(headers, c)))
        .collect();
    let widest = labels.iter().map(|l| l.width).max().unwrap_or(0);
    let label_width = widest.clamp(1, most);
    let id = block.id.as_str();
    let mut labels: Vec<Vec<Rendered>> = (0..columns)
        .map(|c| wrap_cell(b, text, id, cell(headers, c), label_width))
        .collect();
    b.set_widest_picture(usize::MAX);
    // A grapheme wider than the column overflows its line: the column is
    // as wide as the widest line.
    let widest = labels.iter().flatten().map(|l| l.width).max().unwrap_or(0);
    let label_width = label_width.max(widest);
    let value_width = b.width().saturating_sub(label_width + bar + 2).max(1);
    // Where an empty value is: looked for once, however many there are.
    let row_end = record_end(text, b.is_delimited(), block, row);
    for (c, label) in labels.iter_mut().enumerate() {
        let mut value = wrap_cell(b, text, id, cell(values, c), value_width);
        let (start, end) = match (cell(values, c).first(), cell(values, c).last()) {
            (Some(first), Some(last)) => (first.source.start.offset, last.source.end.offset),
            _ => (row_end, row_end),
        };
        for k in 0..label.len().max(value.len()) {
            let mut line = Row::with_room(b.width_options(), 6);
            line.cell(taken(label, k));
            // The label, and a space before the bar.
            line.blank(label_width - line.col);
            line.blank(1);
            line.text(g.bar, "table.border");
            line.blank(1);
            line.cell(taken(&mut value, k));
            let from = if k == 0 { start } else { end };
            let prefix = b.line(id, line.runs, line.units, from, end);
            b.place_pictures(line.inline, prefix);
        }
    }
}

/// The width that the columns of the table `block` are capped at when it
/// scrolls: that of the widest, or less if the padding is out of proportion
/// to the table's source; see the module docs. There are `chrome` cells
/// around and between its columns, and `available` cells of the layout width
/// are the table's. Only when the padding is above its bound are the rows
/// looked at again, and two numbers kept for each.
fn scroll_cap(
    b: &Builder<'_>,
    text: &str,
    block: &Block,
    measure: &Measure,
    chrome: usize,
    available: usize,
) -> usize {
    let columns = || measure.columns.iter();
    let most = PADDING_PER_BYTE * (block.source.end.offset - block.source.start.offset);
    let widest = columns().map(|column| column.most.width).max().unwrap_or(0);
    if measure.padding(&[], widest).cells(measure) <= most {
        return widest;
    }
    let fills = |cap: usize| {
        chrome + columns().map(|column| column.capped(cap)).sum::<usize>() >= available
    };
    // The narrowest cap at which a row fills the layout width.
    let least = partition_point(FLOOR_CAP..widest, |cap| !fills(cap));
    if widest <= least {
        return widest;
    }
    // Only cells wider than a cap give a row further lines.
    let columns = 0..measure.columns.len();
    let wide: Vec<usize> = columns
        .filter(|&c| measure.columns[c].most.width > least)
        .collect();
    let widest_in = |row| {
        let widths = cells_in(row, &wide).map(|(_, cell)| size_of(b, text, &block.id, cell).width);
        widths.max().unwrap_or(0)
    };
    let rows: Vec<(usize, usize)> = block
        .rows
        .iter()
        .map(|row| (row.len(), widest_in(row)))
        .collect();
    least_padded(measure, &rows, least..widest, most)
}

/// The width in `caps` to cap the columns of a table at: the end of `caps`
/// halved until the padding is at most `most`. If it never is, the one with
/// the least padding of these and of the width where the first lines of the
/// rows, which take more the wider the columns are, and their further lines,
/// which take less, are equal.
fn least_padded(
    measure: &Measure,
    rows: &[(usize, usize)],
    caps: Range<usize>,
    most: usize,
) -> usize {
    let padded = |cap| (measure.padding(rows, cap).cells(measure), cap);
    let mut cap = caps.end;
    let mut best = padded(cap);
    while cap > caps.start && best.0 > most {
        cap = (cap / 2).max(caps.start);
        best = best.min(padded(cap));
    }
    if best.0 > most {
        let balanced = partition_point(caps, |cap| {
            let padding = measure.padding(rows, cap);
            padding.first < padding.further
        });
        best = best.min(padded(balanced));
    }
    best.1
}

/// The first of `among` that `before` does not hold for, its end if it holds
/// for all: it holds up to some number and for none after.
fn partition_point(among: Range<usize>, before: impl Fn(usize) -> bool) -> usize {
    let Range { mut start, mut end } = among;
    while start < end {
        let middle = start.midpoint(end);
        if before(middle) {
            start = middle + 1;
        } else {
            end = middle;
        }
    }
    start
}

/// Column widths that share `room` in proportion to the `natural`
/// widths, none below its floor; `None` if the floors do not fit. Only
/// called when the natural widths do not fit, so no column grows.
fn shrink(natural: &[usize], floors: &[usize], room: usize) -> Option<Vec<usize>> {
    if floors.iter().sum::<usize>() > room {
        return None;
    }
    let mut fixed = vec![false; natural.len()];
    loop {
        let budget = room
            - (0..natural.len())
                .filter(|&c| fixed[c])
                .map(|c| floors[c])
                .sum::<usize>();
        let total: usize = (0..natural.len())
            .filter(|&c| !fixed[c])
            .map(|c| natural[c])
            .sum();
        let share = |c: usize| (budget * natural[c]).checked_div(total).unwrap_or(0);
        let below: Vec<usize> = (0..natural.len())
            .filter(|&c| !fixed[c] && share(c) < floors[c])
            .collect();
        if below.is_empty() {
            let mut widths: Vec<usize> = (0..natural.len())
                .map(|c| if fixed[c] { floors[c] } else { share(c) })
                .collect();
            let shared: usize = (0..natural.len())
                .filter(|&c| !fixed[c])
                .map(|c| widths[c])
                .sum();
            let mut free: Vec<usize> = (0..natural.len())
                .filter(|&c| !fixed[c] && widths[c] < natural[c])
                .collect();
            free.sort_by_key(|&c| std::cmp::Reverse((budget * natural[c]) % total));
            for &c in free.iter().take(budget - shared) {
                widths[c] += 1;
            }
            return Some(widths);
        }
        for c in below {
            fixed[c] = true;
        }
    }
}

/// The display width of the longest word of a rendered cell, a picture being
/// a part of one.
fn longest_word(b: &Builder<'_>, cell: &Rendered) -> usize {
    let measure = b.scratch(0);
    let (mut longest, mut word) = (0, 0);
    let mut read = |text: &str| {
        for (g, width) in measure.cells(text) {
            word = if is_space(&g) { 0 } else { word + width };
            longest = longest.max(word);
        }
    };
    let mut pictures = cell.inline.iter().peekable();
    let (mut text, mut col) = (String::new(), 0);
    for run in &cell.runs {
        // The run of blanks at the column of a picture is its own; one before
        // it without width is none.
        let is_blank = run.text.bytes().all(|byte| byte == b' ');
        let its_own = |p: &&InlinePicture| is_blank && (p.col, p.width) == (col, run.text.len());
        if let Some(picture) = pictures.next_if(its_own) {
            read(&std::mem::take(&mut text));
            // As many letters.
            read(&"x".repeat(picture.width));
        } else {
            text.push_str(&run.text);
        }
        col += width_of(&run.text, b.width_options());
    }
    read(&text);
    longest
}

/// The spans of column `c` of `row`; none past the row's end.
fn cell(row: &[Vec<Span>], c: usize) -> &[Span] {
    row.get(c).map_or(&[], Vec::as_slice)
}

/// Padding left and right of a cell's text, `extra` cells in all.
fn padding(align: Alignment, extra: usize) -> (usize, usize) {
    match align {
        Alignment::Right => (extra, 0),
        Alignment::Center => (extra / 2, extra - extra / 2),
        Alignment::Left | Alignment::None => (0, extra),
    }
}

/// Where the first text of a row's cells starts and the last ends; `None`
/// for a row without any.
fn text_source(row: &[Vec<Span>]) -> Option<(usize, usize)> {
    let mut spans = row.iter().flatten();
    let first = spans.next()?;
    let last = spans.next_back().unwrap_or(first);
    Some((first.source.start.offset, last.source.end.offset))
}

/// The source range of row `i` of a table of `text`, `delimited` being
/// whether it is a delimited file: that of its text. A row without any is on
/// its whole line ([`empty_row`]), `at` being as there.
fn cells_source(
    text: &str,
    delimited: bool,
    row: &[Vec<Span>],
    i: usize,
    at: usize,
) -> (usize, usize) {
    text_source(row).unwrap_or_else(|| empty_row(text, delimited, i, at))
}

/// The line of row `i` of a table, whose cells are all empty, without its
/// end. `at` is where the row before ends, and the row on a later line; or it
/// is the start of the row's own line, where a piece of the table starts. The
/// header's line is the one of `at`, where the table starts. A delimited file
/// has no row on an empty line, and markdown the delimiter line under the
/// header.
fn empty_row(text: &str, delimited: bool, i: usize, at: usize) -> (usize, usize) {
    let bytes = text.as_bytes();
    let ends = |at: usize| matches!(bytes.get(at), Some(b'\n' | b'\r'));
    let line_end = |at: usize| {
        let found = text[at..].find(['\n', '\r']);
        found.map_or(text.len(), |found| at + found)
    };
    let next_line = |at: usize| {
        let end = line_end(at);
        let two = usize::from(bytes[end..].starts_with(b"\r\n"));
        text.len().min(end + 1 + two)
    };
    let mut start = at;
    let starts_line = at == 0 || (ends(at - 1) && !bytes[at - 1..].starts_with(b"\r\n"));
    if i > 0 && !starts_line {
        start = next_line(start);
        if delimited {
            while ends(start) {
                start += 1;
            }
        } else if i == 1 {
            start = next_line(start);
        }
    }
    (start, line_end(start))
}

/// Where the source of row `row` of the table `block`, which it has, ends.
fn record_end(text: &str, delimited: bool, block: &Block, row: usize) -> usize {
    // A row with text says where it is; those without are counted on from it.
    let has_text = |row: &Vec<Vec<Span>>| row.iter().any(|cell| !cell.is_empty());
    let from = block.rows[..=row].iter().rposition(has_text).unwrap_or(0);
    let rows = block.rows.iter().enumerate().take(row + 1).skip(from);
    let start = block.source.start.offset;
    rows.fold(start, |at, (i, row)| {
        cells_source(text, delimited, row, i, at).1
    })
}

/// A cell's spans as runs and units, laid out like a paragraph that
/// never wraps.
pub(crate) fn render_cell(b: &Builder<'_>, text: &str, id: &str, spans: &[Span]) -> Rendered {
    joined(b, cell_lines(b.scratch(usize::MAX), text, id, spans))
}

/// The lines of a cell as one, a space between them.
fn joined(b: &Builder<'_>, lines: Vec<Rendered>) -> Rendered {
    let mut row = Row::new(b.width_options());
    for (i, line) in lines.into_iter().enumerate() {
        if i > 0 {
            row.text(" ", "text");
        }
        row.cell(line);
    }
    Rendered {
        width: row.col,
        runs: row.runs,
        units: row.units,
        inline: row.inline,
    }
}

/// The size of a cell, read off its layout.
pub(crate) fn laid_out_size(b: &Builder<'_>, text: &str, id: &str, spans: &[Span]) -> Size {
    let lines = cell_lines(b.scratch(usize::MAX), text, id, spans);
    let breaks = lines.len() > 1;
    let cell = joined(b, lines);
    Size {
        width: cell.width,
        word: longest_word(b, &cell),
        breaks,
        picture: cell.inline.iter().map(|p| p.width).max().unwrap_or(0),
    }
}

/// A cell's spans wrapped at `width`, a [`Rendered`] per line; one empty
/// line for an empty cell.
pub(crate) fn wrap_cell(
    b: &Builder<'_>,
    text: &str,
    id: &str,
    spans: &[Span],
    width: usize,
) -> Vec<Rendered> {
    let mut sb = b.scratch(width);
    sb.set_wrap(&[], &[]);
    let lines = cell_lines(sb, text, id, spans);
    if lines.is_empty() {
        vec![Rendered::default()]
    } else {
        lines
    }
}

/// The lines `sb` lays a cell's spans out in, as [`Rendered`]s.
fn cell_lines(mut sb: Builder<'_>, text: &str, id: &str, spans: &[Span]) -> Vec<Rendered> {
    let (Some(first), Some(last)) = (spans.first(), spans.last()) else {
        return Vec::new();
    };
    sb.begin(id, first.source.start.offset);
    inline::spans(&mut sb, text, spans);
    sb.end(last.source.end.offset);
    sb.lines
        .into_iter()
        .zip(sb.units)
        .map(|(mut line, units)| Rendered {
            width: units.last().map_or(0, |u| u.col + u.width),
            runs: line.runs.take_own(),
            units,
            inline: line.inline.into_vec(),
        })
        .collect()
}

/// A line being put together from cells and unmapped text.
struct Row {
    width: WidthOptions,
    runs: Vec<Run>,
    units: Vec<Unit>,
    inline: Vec<InlinePicture>,
    col: usize,
}

impl Row {
    fn new(width: WidthOptions) -> Self {
        Row::with_room(width, 0)
    }

    /// A line with room for `runs` runs.
    fn with_room(width: WidthOptions, runs: usize) -> Self {
        Row {
            width,
            runs: Vec::with_capacity(runs),
            units: Vec::with_capacity(runs),
            inline: Vec::new(),
            col: 0,
        }
    }

    /// Text that is not from the source.
    fn text(&mut self, text: &str, class: &str) {
        self.unmapped(text.to_string(), width_of(text, self.width), class);
    }

    /// `cells` blank cells.
    fn blank(&mut self, cells: usize) {
        self.unmapped(" ".repeat(cells), cells, "text");
    }

    /// Cells without text in columns of `widths`, a `bar` after each, as one
    /// run.
    fn empty_cells(&mut self, widths: &[usize], bar: &str) {
        let blanks: usize = widths.iter().map(|width| width + 2).sum();
        let mut text = String::with_capacity(blanks + widths.len() * bar.len());
        for width in widths {
            text.extend(std::iter::repeat_n(' ', width + 2));
            text.push_str(bar);
        }
        let cells = blanks + widths.len() * width_of(bar, self.width);
        self.unmapped(text, cells, "table.border");
    }

    /// Text that is not from the source and is `width` cells wide.
    fn unmapped(&mut self, text: String, width: usize, class: &str) {
        if width == 0 {
            return;
        }
        self.runs.push(Run {
            text,
            class: class.to_string(),
            link: None,
            style: None,
        });
        self.units.push(Unit::single(self.col, width, None));
        self.col += width;
    }

    fn cell(&mut self, cell: Rendered) {
        self.runs.extend(cell.runs);
        self.inline
            .extend(cell.inline.into_iter().map(|p| InlinePicture {
                col: p.col + self.col,
                ..p
            }));
        self.units.extend(cell.units.into_iter().map(|u| Unit {
            col: u.col + self.col,
            ..u
        }));
        self.col += cell.width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layout, LayoutOptions, layout};
    use pathlamp_markdown::parse;
    use pathlamp_text::{AmbiguousWidth, TextStore};

    fn wide() -> WidthOptions {
        WidthOptions {
            ambiguous: AmbiguousWidth::Wide,
        }
    }

    #[test]
    fn a_wide_glyph_fills_pairs_of_cells_and_a_space_the_odd_one() {
        assert_eq!(fill("─", 5, wide()), "── ");
    }

    #[test]
    fn a_narrow_glyph_fills_every_cell() {
        assert_eq!(fill("─", 3, WidthOptions::default()), "───");
        assert_eq!(fill("-", 3, wide()), "---");
    }

    /// A table that is capped: a cell of 600 words before `names` cells `n`,
    /// over 250 rows.
    fn capped(names: usize) -> Layout {
        let cells = "word ".repeat(600) + &"|n".repeat(names);
        let marks = "-|".repeat(names + 1);
        let text = format!("|{cells}|\n|{marks}\n{}", "|x|\n".repeat(250));
        let document = parse("t.md", TextStore::from_bytes(text.as_bytes()));
        let laid = layout(&document, 80, &LayoutOptions::default(), Glyphs::Unicode);
        assert!(laid.tables[0].frozen.unwrap().header_lines > 3);
        laid
    }

    /// The classes of the runs of the header's second line after its words.
    fn beside_the_words(laid: &Layout) -> Vec<&str> {
        let runs = laid.lines[1].runs.iter();
        let mut classes = runs.map(|run| run.class.as_str());
        // The padding before the words, and they.
        assert_eq!([classes.next(), classes.next()], [Some("text"); 2]);
        classes.collect()
    }

    #[test]
    fn many_empty_cells_of_a_further_line_are_a_run_and_the_last_is_drawn_as_ever() {
        let laid = capped(SEPARATE_CELLS + 1);
        let border = "table.border";
        // Of the words' cell the padding and the bar, then the joined cells,
        // and the last one's padding on both sides.
        let want = ["text", border, border, "text", "text"];
        assert_eq!(beside_the_words(&laid), want);
        let run = &laid.lines[1].runs[4];
        assert_eq!(run.text, "   │".repeat(SEPARATE_CELLS));
    }

    /// A header of a cell `wide` cells wide before `names` of one, over
    /// `records` rows of one cell as wide.
    fn measured(wide: usize, names: usize, records: usize) -> (Measure, Vec<(usize, usize)>) {
        let column = |width, cells| Column {
            most: Size {
                width,
                word: 1,
                breaks: false,
                picture: 0,
            },
            cells,
        };
        let mut columns = vec![column(wide, 1 + records)];
        columns.extend(vec![column(1, 1); names]);
        let text = wide + names + records;
        let mut rows = vec![(1 + names, wide)];
        rows.extend(vec![(1, 1); records]);
        (Measure { columns, text }, rows)
    }

    #[test]
    fn a_joined_cell_of_a_further_line_counts_for_the_bytes_of_its_blanks_and_bar() {
        // Nine further lines of 100 cells, the first of 100 columns.
        let (measure, rows) = measured(1000, 99, 0);
        let separate = SEPARATE_CELLS * EMPTY_CELL;
        let joined = (100 - SEPARATE_CELLS) * "  │".len();
        let line = 100 + 99 + separate + joined;
        assert_eq!(measure.padding(&rows, 100).further, 9 * line);
    }

    #[test]
    fn where_no_halving_is_within_the_bound_the_cap_has_the_least_padding() {
        for (wide, names, records) in [
            (48_000, 4_000, 4_000),
            (96_000, 8_000, 8_000),
            (24_000, 12_000, 8_000),
            (50_000, 3, 9_000),
        ] {
            let (measure, rows) = measured(wide, names, records);
            let cap = least_padded(&measure, &rows, FLOOR_CAP..wide, 0);
            let padding = |cap| measure.padding(&rows, cap).cells(&measure);
            let least = (FLOOR_CAP..wide).step_by(7).map(padding).min().unwrap();
            let got = padding(cap);
            assert!(
                100 * got <= 102 * least,
                "{wide}, {names}, {records}: {got}, {least}"
            );
        }
    }

    #[test]
    fn a_few_empty_cells_of_a_further_line_have_runs_of_their_own() {
        let laid = capped(SEPARATE_CELLS);
        let cell = ["table.border", "text", "text"];
        let want = [&["text"][..], &cell.repeat(SEPARATE_CELLS)].concat();
        assert_eq!(beside_the_words(&laid), want);
    }
}
