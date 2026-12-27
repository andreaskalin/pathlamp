//! The properties of a table that is laid out some rows at a time (release
//! 5, table-rows-as-pieces, criteria 1 and 2), on tables of every stage and
//! kind that are longer than a piece: markdown ones, also beside other
//! blocks and in lists and quotes, and delimited files with short records,
//! records without text, quoted line breaks and blank lines between them.
//!
//! * Any windows of pieces, laid out with or without the window before,
//!   are what `layout` has of them: lines, map, table entries.
//! * Each piece measures as its lines are, and all of them together as the
//!   whole.
//! * Every table is cut where the rule says ([`check_cut`]), and nothing
//!   else is but a long source line.
//!
//! What is expected is read off the full layout, whose tables other tests
//! pin, not off the crate's own functions for pieces.

mod table_measured_common;
mod table_pieces_common;

use pathlamp_layout::{
    BlockHeight, Cell, Layout, LayoutOptions, Line, LineUnit, PIECE_BYTES, Pieces, TableLayout,
    heights, heights_pieces, layout, layout_pieces, line_width, measure_laid_out,
    pieces_with_tables,
};
use pathlamp_model::BlockKind;
use proptest::prelude::*;
use proptest::sample::Index;
use std::collections::BTreeMap;
use std::ops::Range;
use table_measured_common::{Case, any_long_case, long_seeded, outcomes};
use table_pieces_common::{check_cut, each_alone, rows_shown};

/// `cases` cases, unless `PROPTEST_CASES` says otherwise.
fn config(cases: u32) -> ProptestConfig {
    let set = std::env::var("PROPTEST_CASES").ok();
    ProptestConfig::with_cases(set.and_then(|set| set.parse().ok()).unwrap_or(cases))
}

/// The ranges that `cuts` split `0..len` into.
fn split(len: usize, cuts: &[Index]) -> Vec<Range<usize>> {
    let mut at: Vec<usize> = cuts.iter().map(|cut| cut.index(len + 1)).collect();
    at.extend([0, len]);
    at.sort_unstable();
    at.dedup();
    at.windows(2).map(|pair| pair[0]..pair[1]).collect()
}

fn range(len: usize, (a, b): (Index, Index)) -> Range<usize> {
    let (a, b) = (a.index(len + 1), b.index(len + 1));
    a.min(b)..a.max(b)
}

/// The top-level block of a block id.
fn top_level(id: &str) -> &str {
    id.split('.').next().unwrap_or(id)
}

/// A case, the pieces of its document, and the full layout with the place
/// of each piece in it.
struct Cut<'c> {
    case: &'c Case,
    pieces: Pieces,
    /// What the pieces are laid out with.
    options: LayoutOptions,
    full: Layout,
    /// The first line of each piece, and the number of lines.
    starts: Vec<usize>,
}

/// What a window shows: its lines, their units and the table entries.
type Shown = (Vec<Line>, Vec<Vec<LineUnit>>, Vec<TableLayout>);

fn shown(laid: &Layout, lines: Range<usize>, tables: Vec<TableLayout>) -> Shown {
    let units = lines.clone().map(|i| laid.map.units(i).collect()).collect();
    (laid.lines[lines].to_vec(), units, tables)
}

impl<'c> Cut<'c> {
    /// Lays out every piece alone, and checks that they are cut by the rule
    /// and are the full layout, one after the other. The pieces are laid out
    /// with lines wrapped if `wrap_lines`, which may be otherwise than they
    /// were made for.
    fn new(case: &'c Case, wrap_lines: bool) -> Result<Self, TestCaseError> {
        let (d, w, g) = (&case.document, case.width, case.glyphs);
        let pieces = pieces_with_tables(d, w, &case.options, g);
        let options = LayoutOptions {
            wrap_lines,
            ..case.options.clone()
        };
        let full = layout(d, w, &options, g);
        let alone = each_alone(d, &pieces, w, &options, g);
        for (j, block) in d.blocks.iter().enumerate() {
            let of_block = pieces.of_block(j);
            let length = block.source.end.offset - block.source.start.offset;
            if matches!(block.kind, BlockKind::Table { .. }) {
                let rows: Option<Vec<_>> = alone[of_block].iter().map(rows_shown).collect();
                prop_assert!(rows.is_some(), "a piece of block {} without rows", j);
                let cut = check_cut(d, &pieces, j, &rows.unwrap());
                prop_assert_eq!(cut, Ok(()));
            } else if block.kind != BlockKind::Line || length <= PIECE_BYTES {
                prop_assert_eq!(of_block.len(), 1, "the pieces of block {}", j);
            }
        }
        let mut starts = vec![0];
        for laid in &alone {
            starts.push(starts[starts.len() - 1] + laid.lines.len());
        }
        let cut = Cut {
            case,
            pieces,
            options,
            full,
            starts,
        };
        prop_assert_eq!(cut.starts[alone.len()], cut.full.lines.len());
        for (i, laid) in alone.iter().enumerate() {
            cut.is_as_in_full(laid, i..i + 1)?;
        }
        Ok(cut)
    }

    fn lay(&self, window: Range<usize>, previous: Option<(&Layout, Range<usize>)>) -> Layout {
        let (d, w, g) = (&self.case.document, self.case.width, self.case.glyphs);
        layout_pieces(d, &self.pieces, w, &self.options, g, window, previous)
    }

    /// The lines of the pieces `window` in the full layout.
    fn lines(&self, window: &Range<usize>) -> Range<usize> {
        self.starts[window.start]..self.starts[window.end]
    }

    /// `laid`, a layout of the pieces `window`, shows what the full layout
    /// has of them, and has the entry of every table with a part in it, once.
    fn is_as_in_full(&self, laid: &Layout, window: Range<usize>) -> Result<(), TestCaseError> {
        let d = &self.case.document;
        let blocks: Vec<&str> = window
            .clone()
            .filter_map(|i| self.pieces.piece(d, i))
            .map(|piece| d.blocks[piece.block].id.as_str())
            .collect();
        let tables = self.full.tables.iter();
        let tables = tables.filter(|table| blocks.contains(&top_level(&table.block)));
        let want = shown(&self.full, self.lines(&window), tables.cloned().collect());
        let got = shown(laid, 0..laid.lines.len(), laid.tables.clone());
        prop_assert_eq!(got.2, want.2, "the table entries of {:?}", &window);
        prop_assert_eq!(got.0.len(), want.0.len(), "the lines of {:?}", &window);
        for (i, (got, want)) in got.0.iter().zip(&want.0).enumerate() {
            prop_assert_eq!(got, want, "line {} of {:?}", i, &window);
        }
        for (i, (got, want)) in got.1.iter().zip(&want.1).enumerate() {
            prop_assert_eq!(got, want, "the units of line {} of {:?}", i, &window);
        }
        Ok(())
    }

    /// The map of `laid`, a layout of the pieces `window`, leads from every
    /// place shown to the source and back as that of the full layout does.
    fn maps_as_full(&self, laid: &Layout, window: Range<usize>) -> Result<(), TestCaseError> {
        let lines = self.lines(&window);
        for line in 0..laid.lines.len() {
            for unit in laid.map.units(line).filter(|unit| unit.width > 0) {
                let col = unit.col;
                let at = laid.map.to_source(Cell { line, col });
                let line = lines.start + line;
                prop_assert_eq!(at, self.full.map.to_source(Cell { line, col }));
                let back = laid.map.to_cell(unit.offset);
                let Some(want) = self.full.map.to_cell(unit.offset) else {
                    return Err(TestCaseError::fail("a shown offset is nowhere"));
                };
                // What is shown more than once may be first above the window.
                if lines.contains(&want.line) {
                    let line = want.line - lines.start;
                    prop_assert_eq!(back, Some(Cell { line, ..want }));
                }
            }
        }
        Ok(())
    }
}

/// The measure of `lines`, those of a piece; one that does not start its
/// block has no first line with text.
fn read_off(lines: &[Line], first: bool, options: &LayoutOptions) -> BlockHeight {
    let mut height = BlockHeight {
        height: lines.len(),
        ..BlockHeight::default()
    };
    let mut before = None;
    for (i, line) in lines.iter().enumerate() {
        height.widest = height.widest.max(line_width(line, options));
        if line.runs.iter().all(|run| run.text.is_empty()) {
            continue;
        }
        if first {
            height.first_text.get_or_insert(i);
        }
        let heading = line.runs.iter().any(|r| r.class.starts_with("heading."));
        if heading && before != Some(&line.block) {
            height.heading_starts.push(i);
        }
        before = Some(&line.block);
    }
    height
}

proptest! {
    #![proptest_config(config(24))]

    #[test]
    fn any_windows_of_the_pieces_of_a_table_are_what_the_layout_has_of_them(
        case in any_long_case(),
        wrap_lines in any::<bool>(),
        cuts in prop::collection::vec(any::<Index>(), 0..4),
        windows in prop::collection::vec(any::<(Index, Index)>(), 2..5),
    ) {
        let cut = Cut::new(&case, wrap_lines)?;
        let count = cut.pieces.len();
        prop_assert_eq!(&cut.lay(0..count, None), &cut.full);
        // A split, each window with the one before it, and then windows
        // that lie over one another.
        let mut all = split(count, &cuts);
        all.extend(windows.into_iter().map(|window| range(count, window)));
        let mut previous: Option<(Layout, Range<usize>)> = None;
        for window in all {
            let before = previous.as_ref().map(|(laid, window)| (laid, window.clone()));
            let after = before.as_ref().map(|(_, window)| window.clone());
            let laid = cut.lay(window.clone(), before);
            if let Err(error) = cut.is_as_in_full(&laid, window.clone()) {
                return Err(TestCaseError::fail(format!("after {after:?}: {error}")));
            }
            cut.maps_as_full(&laid, window.clone())?;
            previous = Some((laid, window));
        }
    }

    #[test]
    fn the_pieces_of_a_table_measure_as_their_lines_and_together_as_the_whole(
        case in any_long_case(),
        wrap_lines in any::<bool>(),
        window in any::<(Index, Index)>(),
    ) {
        let cut = Cut::new(&case, wrap_lines)?;
        let (d, w, o, g) = (&case.document, case.width, &cut.options, case.glyphs);
        let count = cut.pieces.len();
        let measured = heights_pieces(d, &cut.pieces, w, o, g, 0..count);
        prop_assert_eq!(measured.len(), count);
        for (i, measured) in measured.iter().enumerate() {
            let first = cut.pieces.piece(d, i).unwrap().first;
            let lines = &cut.full.lines[cut.lines(&(i..i + 1))];
            prop_assert_eq!(measured, &read_off(lines, first, o), "piece {}", i);
        }
        for (j, whole) in heights(d, w, o, g).blocks.iter().enumerate() {
            let own = &measured[cut.pieces.of_block(j)];
            let height: usize = own.iter().map(|piece| piece.height).sum();
            let widest = own.iter().map(|piece| piece.widest).max();
            prop_assert_eq!(height, whole.height, "block {}", j);
            prop_assert_eq!(widest, Some(whole.widest), "block {}", j);
            prop_assert_eq!(own[0].first_text, whole.first_text, "block {}", j);
        }
        let window = range(count, window);
        let some = heights_pieces(d, &cut.pieces, w, o, g, window.clone());
        prop_assert_eq!(&some[..], &measured[window.clone()]);
        let laid = cut.lay(window.clone(), None);
        prop_assert_eq!(measure_laid_out(d, &cut.pieces, o, &laid, window), some);
    }
}

/// The generator reaches every stage, and what makes pieces hard to tell
/// apart, over tables of fixed seeds that are drawn as the properties draw
/// theirs.
#[test]
fn the_long_tables_reach_every_stage_and_kind() {
    const TABLES: u64 = 100;
    let mut reached: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in 0..TABLES {
        let case = long_seeded(seed);
        let laid = case.layout();
        for kind in outcomes(&case, &laid).into_iter().chain(case.kinds) {
            *reached.entry(kind).or_default() += 1;
        }
    }
    println!("of {TABLES} tables: {reached:?}");
    let few: Vec<_> = KINDS
        .iter()
        .map(|kind| (kind, reached.get(kind).copied().unwrap_or(0)))
        .filter(|&(_, count)| count < 2)
        .collect();
    assert!(few.is_empty(), "too few of {few:?} in {reached:?}");
}

const KINDS: &[&str] = &[
    "natural",
    "shrunk",
    "shrunk and tall",
    "scrolled",
    "scrolled for a tall row",
    "capped",
    "wide",
    "combining",
    "ambiguous wide",
    "tab",
    "code",
    "link",
    "hard break",
    "short row",
    "row not filled up",
    "rows without text",
    "row longer than a piece",
    "delimited",
    "quoted line break",
    "blank line between records",
    "beside long lines",
    "among others",
    "under a heading",
    "list",
    "quote",
];
