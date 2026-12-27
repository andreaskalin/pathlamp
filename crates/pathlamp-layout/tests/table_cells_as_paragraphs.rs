//! A cell of a table is drawn as the same text is in a paragraph of its own
//! (release 5, plain-cell-costs-little, criterion 1): for any table, each of
//! its lines is put together here from paragraphs as wide as the columns, with
//! the padding and the bars between them, and has the same runs, the same
//! places in the position map and the same source as the line laid out.
//!
//! So what is expected does not come from the layout of tables, whatever way
//! that takes for a cell. The widths of the columns are read off the divider;
//! that they are what they should be, `table_measured.rs` and
//! `table_layouts_pinned.rs` say.

mod table_measured_common;

use pathlamp_layout::{Glyphs, Layout, LayoutOptions, Line, TableStage, layout};
use pathlamp_model::{Alignment, Block, BlockKind, Document, INITIAL_REVISION, Span};
use pathlamp_text::{Range, WidthOptions, width_of};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use table_measured_common::{Case, any_case, seeded, tables};

/// The text, the class and whether it is a link, of a piece of a line. The ids
/// of links are counted over a document, so they are others in a paragraph.
type Run = (String, String, bool);

/// The column, the width and the offset of a unit of the position map.
type Unit = (usize, usize, usize);

/// A line of a cell or of a row.
#[derive(Debug, Clone, Default, PartialEq)]
struct Drawn {
    runs: Vec<Run>,
    units: Vec<Unit>,
    width: usize,
}

impl Drawn {
    fn of(laid: &Layout, index: usize, width: WidthOptions) -> Drawn {
        let line = &laid.lines[index];
        let runs = line.runs.iter();
        let units = laid.map.units(index);
        Drawn {
            runs: runs
                .map(|run| (run.text.clone(), run.class.clone(), run.link.is_some()))
                .collect(),
            units: units.map(|u| (u.col, u.width, u.offset)).collect(),
            width: line.runs.iter().map(|r| width_of(&r.text, width)).sum(),
        }
    }

    /// Adds text that is not from the source.
    fn put(&mut self, text: &str, class: &str, width: usize) {
        self.runs.push((text.to_owned(), class.to_owned(), false));
        self.width += width;
    }

    fn push(&mut self, other: &Drawn) {
        self.runs.extend(other.runs.iter().cloned());
        let moved = |&(col, width, offset): &Unit| (col + self.width, width, offset);
        self.units.extend(other.units.iter().map(moved));
        self.width += other.width;
    }
}

/// Wider than any cell.
const UNWRAPPED: usize = 1_000_000;

/// The lines of paragraphs with the spans of `cells`, by their place in it,
/// wrapped at `width`; one empty line for one without spans.
fn paragraphs(case: &Case, cells: &[&Vec<Span>], width: usize) -> Vec<Vec<Drawn>> {
    let blocks: Vec<Block> = cells
        .iter()
        .filter(|spans| !spans.is_empty())
        .map(|spans| {
            let source = Range {
                start: spans[0].source.start,
                end: spans[spans.len() - 1].source.end,
            };
            let mut block = Block::new(BlockKind::Paragraph, source);
            block.spans = spans.to_vec();
            block
        })
        .collect();
    let (kind, text) = (case.document.kind, case.document.text.clone());
    let document = Document::new("cells", kind, "cells", INITIAL_REVISION, text, blocks);
    let options = LayoutOptions {
        block_modes: BTreeMap::new(),
        ..case.options.clone()
    };
    let laid = layout(&document, width, &options, case.glyphs);
    let mut by_block: BTreeMap<&str, Vec<Drawn>> = BTreeMap::new();
    for (index, line) in laid.lines.iter().enumerate() {
        let drawn = Drawn::of(&laid, index, options.width);
        by_block.entry(&line.block).or_default().push(drawn);
    }
    let mut blocks = document.blocks.iter();
    cells
        .iter()
        .map(|spans| {
            if spans.is_empty() {
                return vec![Drawn::default()];
            }
            let id = blocks.next().unwrap().id.as_str();
            let mut lines = by_block.remove(id).unwrap();
            // The blank line between two paragraphs is of the second.
            if id != document.blocks[0].id {
                assert!(lines[0].runs.is_empty(), "no blank line above {id}");
                lines.remove(0);
            }
            lines
        })
        .collect()
}

/// The lines of the cells of a column `width` wide of a table at `stage`: a
/// table that is not shrunk has a cell on one line if it fits.
fn column(
    case: &Case,
    stage: TableStage,
    cells: &[&Vec<Span>],
    width: usize,
    wrapped: &mut usize,
) -> Vec<Vec<Drawn>> {
    let narrow = paragraphs(case, cells, width.max(1));
    if stage == TableStage::ShrinkWrap {
        *wrapped += narrow.iter().filter(|lines| lines.len() > 1).count();
        return narrow;
    }
    let whole = paragraphs(case, cells, UNWRAPPED);
    let one = |(lines, narrow): (Vec<Drawn>, Vec<Drawn>)| {
        let mut joined = Drawn::default();
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                joined.put(" ", "text", 1);
            }
            joined.push(line);
        }
        if joined.width > width {
            *wrapped += 1;
            narrow
        } else {
            vec![joined]
        }
    };
    whole.into_iter().zip(narrow).map(one).collect()
}

/// The bar and the crossing of the divider.
fn marks(glyphs: Glyphs) -> (&'static str, &'static str) {
    match glyphs {
        Glyphs::Unicode | Glyphs::Basic => ("│", "┼"),
        Glyphs::Ascii => ("|", "+"),
    }
}

/// How the lines of a table differ from its cells as paragraphs; what is laid
/// out of each is counted in `reached`.
fn assert_table(
    case: &Case,
    laid: &Layout,
    table: &Block,
    reached: &mut BTreeSet<&'static str>,
) -> Result<(), TestCaseError> {
    let Some(entry) = laid.tables.iter().find(|entry| entry.block == table.id) else {
        return Ok(());
    };
    let options = case.options.width;
    let (bar, cross) = marks(case.glyphs);
    let lines: Vec<(usize, &Line)> = laid
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.block == table.id && line.row.is_some())
        .collect();
    let of_row = |row: usize| lines.iter().filter(move |(_, line)| line.row == Some(row));
    let (divider, _) = *of_row(0).next_back().unwrap();
    let rule = laid.lines[divider].runs.last().unwrap();
    let widths: Vec<usize> = rule
        .text
        .split(cross)
        .map(|part| width_of(part, options) - 2)
        .collect();
    // What the containers put before each line.
    let before = entry.width - width_of(&rule.text, options);
    let BlockKind::Table { alignments, .. } = &table.kind else {
        unreachable!("a table")
    };

    let mut wrapped = 0;
    let columns: Vec<Vec<Vec<Drawn>>> = (0..widths.len())
        .map(|c| {
            let cells: Vec<&Vec<Span>> = table.rows.iter().filter_map(|row| row.get(c)).collect();
            column(case, entry.stage, &cells, widths[c], &mut wrapped)
        })
        .collect();
    // Rows may have fewer cells: the next of each column.
    let mut next = vec![0; widths.len()];
    for (i, row) in table.rows.iter().enumerate() {
        let cells: Vec<&Vec<Drawn>> = (0..row.len())
            .map(|c| {
                next[c] += 1;
                &columns[c][next[c] - 1]
            })
            .collect();
        let height = cells.iter().map(|lines| lines.len()).max().unwrap_or(1);
        let own: Vec<_> = of_row(i).collect();
        prop_assert_eq!(
            own.len(),
            height + usize::from(i == 0),
            "lines of row {}",
            i
        );
        let spans = || row.iter().flatten();
        for (k, (index, line)) in own.into_iter().take(height).enumerate() {
            let mut want = Drawn::default();
            for (c, lines) in cells.iter().enumerate() {
                if c > 0 {
                    want.put(bar, "table.border", width_of(bar, options));
                }
                let cell = lines.get(k).cloned().unwrap_or_default();
                let extra = widths[c].saturating_sub(cell.width);
                let left = match alignments.get(c) {
                    Some(Alignment::Right) => extra,
                    Some(Alignment::Center) => extra / 2,
                    _ => 0,
                };
                let blank = |n: usize| " ".repeat(n);
                want.put(&blank(1 + left), "text", 1 + left);
                want.push(&cell);
                want.put(&blank(1 + extra - left), "text", 1 + extra - left);
            }
            let mut got = Drawn::of(laid, *index, options);
            let mut skipped = 0;
            while skipped < before {
                skipped += width_of(&got.runs.remove(0).0, options);
            }
            prop_assert_eq!(skipped, before, "what is before the table");
            got.width -= before;
            got.units.iter_mut().for_each(|unit| unit.0 -= before);
            prop_assert_eq!(got, want, "line {} of row {}", k, i);
            if let (Some(first), Some(last)) = (spans().next(), spans().last()) {
                let end = last.source.end.offset;
                let start = if k == 0 {
                    first.source.start.offset
                } else {
                    end
                };
                let source = (line.source.start.offset, line.source.end.offset);
                prop_assert_eq!(source, (start, end), "source of line {} of row {}", k, i);
            }
        }
    }
    reached.insert(match (entry.stage, wrapped > 0) {
        (TableStage::ShrinkWrap, true) => "shrunk, with wrapped cells",
        (TableStage::ShrinkWrap, false) => "shrunk, all cells on a line",
        (TableStage::Natural, _) => "natural",
        (_, true) => "scrolled, with wrapped cells",
        (_, false) => "scrolled",
    });
    Ok(())
}

fn assert_alike(case: &Case, reached: &mut BTreeSet<&'static str>) -> Result<(), TestCaseError> {
    let laid = case.layout();
    for table in tables(&case.document.blocks) {
        assert_table(case, &laid, table, reached)?;
    }
    Ok(())
}

/// `cases` cases, unless `PROPTEST_CASES` says otherwise.
fn config(cases: u32) -> ProptestConfig {
    let set = std::env::var("PROPTEST_CASES").ok();
    ProptestConfig::with_cases(set.and_then(|set| set.parse().ok()).unwrap_or(cases))
}

proptest! {
    #![proptest_config(config(384))]

    #[test]
    fn a_cell_is_drawn_as_a_paragraph_as_wide_as_its_column(case in any_case()) {
        assert_alike(&case, &mut BTreeSet::new())?;
    }
}

/// Tables of fixed seeds are alike too, and reach every way a table comes out,
/// each many times.
#[test]
fn the_tables_compared_come_out_in_every_way() {
    let mut reached: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in 0..300 {
        let case = seeded(seed);
        let mut ways = BTreeSet::new();
        assert_alike(&case, &mut ways).unwrap_or_else(|e| panic!("seed {seed}, {case:?}: {e}"));
        for way in ways {
            *reached.entry(way).or_default() += 1;
        }
    }
    println!("{reached:?}");
    assert!(reached.len() >= 4, "{reached:?}");
    assert!(reached.values().all(|&count| count >= 5), "{reached:?}");
}
