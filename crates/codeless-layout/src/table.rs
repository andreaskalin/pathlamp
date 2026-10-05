//! Tables: the cascade of stages that fit a table to the layout width.
//!
//! Only stage 1 exists so far, a table at natural width. A table whose
//! natural width is more than the width its containers leave goes to the
//! fallback (one line per cell) until the later stages land, and has no
//! entry in [`Layout::tables`](crate::Layout::tables).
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
//!
//! * A column is as wide as its widest rendered cell, measured in
//!   display cells. A row with fewer cells than the table has columns
//!   gets empty ones.
//! * A cell's text is padded to its column by the column's alignment:
//!   left and none on the right, right on the left, centre on both with
//!   the odd cell on the right.
//! * Cells are laid out by the inline machinery, so emphasis, code and
//!   links keep their classes and their source mapping. A cell that
//!   holds a line ending shows its lines joined by a space.
//! * Separators, padding and the divider have class `table.border` or
//!   `text` and map to no source. The divider line's source is the gap
//!   between the header row and the first row after it.

use crate::builder::Builder;
use crate::map::Unit;
use crate::{Glyphs, TableLayout, TableStage, fallback, inline};
use codeless_model::{Alignment, Block, BlockKind, Span};

/// One rendered cell: runs and units from column 0.
#[derive(Default)]
struct Rendered {
    runs: Vec<crate::Run>,
    units: Vec<Unit>,
    width: usize,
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

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    let alignments = match &block.kind {
        BlockKind::Table { alignments, .. } => alignments.as_slice(),
        _ => &[],
    };
    let columns = block
        .rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(alignments.len());
    let rows: Vec<Vec<Rendered>> = block
        .rows
        .iter()
        .map(|row| {
            (0..columns)
                .map(|c| {
                    row.get(c).map_or_else(Rendered::default, |cell| {
                        render_cell(b, text, &block.id, cell)
                    })
                })
                .collect()
        })
        .collect();
    let widths: Vec<usize> = (0..columns)
        .map(|c| rows.iter().map(|r| r[c].width).max().unwrap_or(0))
        .collect();
    let natural = widths
        .iter()
        .map(|w| w + 3)
        .sum::<usize>()
        .saturating_sub(1);
    let room = b.width().saturating_sub(b.context_width());
    if columns == 0 || natural > room {
        fallback::lay_out(b, text, block);
        return;
    }
    b.tables.push(TableLayout {
        block: block.id.clone(),
        stage: TableStage::Natural,
    });
    let g = glyph(b.glyphs());
    let id = block.id.as_str();
    let mut at = block.source.start.offset;
    for (i, row) in block.rows.iter().enumerate() {
        let (start, end) = cells_source(row, at);
        let mut line = Row::default();
        for (c, cell) in rows[i].iter().enumerate() {
            if c > 0 {
                line.text(g.bar, "table.border");
            }
            let align = alignments.get(c).copied().unwrap_or(Alignment::None);
            let (left, right) = padding(align, widths[c] - cell.width);
            line.text(&" ".repeat(1 + left), "text");
            line.cell(cell);
            line.text(&" ".repeat(1 + right), "text");
        }
        b.line(id, line.runs, line.units, start, end);
        at = end;
        if i == 0 {
            let next = block
                .rows
                .get(1)
                .map_or(block.source.end.offset, |r| cells_source(r, end).0);
            let divider = widths
                .iter()
                .map(|w| g.dash.repeat(w + 2))
                .collect::<Vec<_>>()
                .join(g.cross);
            let mut line = Row::default();
            line.text(&divider, "table.border");
            b.line(id, line.runs, line.units, end, next.max(end));
        }
    }
}

/// Padding left and right of a cell's text, `extra` cells in all.
fn padding(align: Alignment, extra: usize) -> (usize, usize) {
    match align {
        Alignment::Right => (extra, 0),
        Alignment::Center => (extra / 2, extra - extra / 2),
        Alignment::Left | Alignment::None => (0, extra),
    }
}

/// The source range of a row's cells; `at` if it has no text.
fn cells_source(row: &[Vec<Span>], at: usize) -> (usize, usize) {
    let spans = || row.iter().flatten();
    match (spans().next(), spans().last()) {
        (Some(first), Some(last)) => (first.source.start.offset, last.source.end.offset),
        _ => (at, at),
    }
}

/// A cell's spans as runs and units, laid out like a paragraph that
/// never wraps.
fn render_cell(b: &Builder<'_>, text: &str, id: &str, spans: &[Span]) -> Rendered {
    let (Some(first), Some(last)) = (spans.first(), spans.last()) else {
        return Rendered::default();
    };
    let mut sb = b.scratch();
    sb.begin(id, first.source.start.offset);
    inline::spans(&mut sb, text, spans);
    sb.end(last.source.end.offset);
    let mut row = Row::default();
    for (i, (line, units)) in sb.lines.into_iter().zip(sb.units).enumerate() {
        if i > 0 {
            row.text(" ", "text");
        }
        let at = row.col;
        row.runs.extend(line.runs);
        row.units.extend(units.into_iter().map(|u| Unit {
            col: u.col + at,
            ..u
        }));
        row.col = row.units.last().map_or(at, |u| u.col + u.width);
    }
    Rendered {
        width: row.col,
        runs: row.runs,
        units: row.units,
    }
}

/// A line being put together from cells and unmapped text.
#[derive(Default)]
struct Row {
    runs: Vec<crate::Run>,
    units: Vec<Unit>,
    col: usize,
}

impl Row {
    /// Text that is not from the source.
    fn text(&mut self, text: &str, class: &str) {
        let width = codeless_text::width_of(text, Default::default());
        if width == 0 {
            return;
        }
        self.runs.push(crate::Run {
            text: text.to_string(),
            class: class.to_string(),
            link: None,
        });
        self.units.push(Unit {
            col: self.col,
            width,
            source: None,
        });
        self.col += width;
    }

    fn cell(&mut self, cell: &Rendered) {
        self.runs.extend(cell.runs.iter().cloned());
        self.units.extend(cell.units.iter().map(|u| Unit {
            col: u.col + self.col,
            ..u.clone()
        }));
        self.col += cell.width;
    }
}
