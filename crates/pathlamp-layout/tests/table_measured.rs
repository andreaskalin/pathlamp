//! A table is measured as it is laid out: for any table, width, block mode
//! and set of glyphs, the height pass gives what is read off the layout
//! (release 5, table-measured-without-layout, criterion 1).
//!
//! What is expected is read off the lines here, not by the crate's own
//! `measure_laid_out`, so that the two cannot be wrong together.

mod table_measured_common;

use pathlamp_layout::{
    BlockHeight, BlockMode, Glyphs, Heights, Layout, LayoutOptions, Line, TALL_ROW, TableStage,
    heights, heights_pieces, layout, pieces_with_tables,
};
use pathlamp_markdown::parse;
use pathlamp_text::{AmbiguousWidth, TextStore, width_of};
use proptest::prelude::*;
use std::collections::BTreeMap;
use table_measured_common::{Case, any_case, outcomes, seeded, tallest_row};

/// The lines of `case`'s layout as the height pass would count them.
fn read_off(case: &Case, laid: &Layout) -> Vec<BlockHeight> {
    let top_level = |line: &Line| line.block.split('.').next().unwrap_or("").to_owned();
    let mut next = 0;
    let measured = case
        .document
        .blocks
        .iter()
        .map(|block| {
            let mut height = BlockHeight::default();
            let mut before = None;
            while let Some(line) = laid.lines.get(next)
                && top_level(line) == block.id
            {
                let widths = line
                    .runs
                    .iter()
                    .map(|r| width_of(&r.text, case.options.width));
                height.widest = height.widest.max(widths.sum());
                if line.runs.iter().any(|run| !run.text.is_empty()) {
                    height.first_text.get_or_insert(height.height);
                    let heading = line.runs.iter().any(|r| r.class.starts_with("heading."));
                    if heading && before != Some(&line.block) {
                        height.heading_starts.push(height.height);
                    }
                    before = Some(&line.block);
                }
                height.height += 1;
                next += 1;
            }
            height
        })
        .collect();
    assert_eq!(next, laid.lines.len(), "every line is of a block, in order");
    measured
}

/// The measure of a block from those of its pieces, itself for a single one:
/// a long table is several, which have the first text and the headings of it
/// in the first.
fn together(pieces: &[BlockHeight]) -> BlockHeight {
    let mut whole = pieces[0].clone();
    for piece in &pieces[1..] {
        assert_eq!((piece.first_text, piece.heading_starts.len()), (None, 0));
        whole.height += piece.height;
        whole.widest = whole.widest.max(piece.widest);
    }
    whole
}

/// `cases` cases, unless `PROPTEST_CASES` says otherwise.
fn config(cases: u32) -> ProptestConfig {
    let set = std::env::var("PROPTEST_CASES").ok();
    ProptestConfig::with_cases(set.and_then(|set| set.parse().ok()).unwrap_or(cases))
}

proptest! {
    #![proptest_config(config(384))]

    #[test]
    fn a_table_measures_as_it_is_laid_out(case in any_case()) {
        let (d, w, o, g) = (&case.document, case.width, &case.options, case.glyphs);
        let blocks = read_off(&case, &case.layout());
        let table = pieces_with_tables(d, w, o, g);
        let measured = heights_pieces(d, &table, w, o, g, 0..table.len());
        let of_blocks: Vec<_> = (0..d.blocks.len())
            .map(|block| together(&measured[table.of_block(block)]))
            .collect();
        prop_assert_eq!(&of_blocks, &blocks);
        prop_assert_eq!(heights(d, w, o, g), Heights { blocks });
    }
}

proptest! {
    #![proptest_config(config(2000))]

    /// What lets the measure of a table leave most cells uncounted: two
    /// neighbouring lines of a cell are together wider than its column, so a
    /// cell narrower than three times the column and one is never taller
    /// than a row may be.
    #[test]
    fn a_cell_narrower_than_three_columns_and_three_is_not_tall(
        (column, cell) in uneven_cell(),
        tab_width in 0usize..=8,
        wide in any::<bool>(),
    ) {
        let mut options = LayoutOptions { tab_width, ..LayoutOptions::default() };
        if wide {
            options.width.ambiguous = AmbiguousWidth::Wide;
        }
        if let Some((natural, lines)) = wrapped_alone(&cell, column, options) {
            prop_assert!(
                natural >= 3 * (column + 1) || lines <= TALL_ROW,
                "{} lines of {} cells in a column of {}", lines, natural, column
            );
        }
    }
}

/// A column's width, and a cell that takes many lines in it for its width:
/// words as wide as the column and of one letter in turns, marks, tabs and
/// wide characters between and in them. A word wider than the column breaks,
/// in a column of 20 or more.
fn uneven_cell() -> impl Strategy<Value = (usize, String)> {
    let between = prop::sample::select(
        &[
            " ",
            " ",
            " ",
            " ",
            "",
            "\t",
            "&Tab;",
            "\u{3000}",
            "\u{a0}",
            "\u{301}",
            "\u{9cb}",
            "\u{1933}",
            "\u{11D93}",
            "\u{600}",
            "\u{200d}",
            "日",
            "🇸",
            "&#x1F1EA;",
            "👩",
            "±",
            "\x1b",
            " *\u{301}* ",
            "`\u{9cb}`",
        ][..],
    );
    prop::sample::select(&[8, 9, 13, 20, 21, 24][..]).prop_flat_map(move |column| {
        let word = prop::sample::select(vec![1, 1, 1, 2, column - 1, column, column, column + 1]);
        let words = prop::collection::vec((word, between.clone()), 1..9);
        let cell = words.prop_map(|words| {
            let one = |(length, after): (usize, &str)| "a".repeat(length) + after;
            words.into_iter().map(one).collect()
        });
        (Just(column), cell)
    })
}

/// The width of `cell`, the only one of a table, on one line, and the lines
/// it takes in a column `column` wide. `None` if it is not wrapped there.
fn wrapped_alone(cell: &str, column: usize, mut options: LayoutOptions) -> Option<(usize, usize)> {
    let md = format!("| {cell} |\n|---|");
    let document = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    // The padding of the cell is two.
    let wide = layout(&document, 10_000, &options, Glyphs::Ascii);
    let natural = wide.tables[0].width - 2;
    options
        .block_modes
        .insert("b1".to_string(), BlockMode::Wrap);
    let laid = layout(&document, column + 2, &options, Glyphs::Ascii);
    let shrunk = laid.tables[0].stage == TableStage::ShrinkWrap;
    shrunk.then(|| (natural, tallest_row(&laid, "b1")))
}

/// The bound is near: a cell little wider is too tall.
#[test]
fn a_cell_of_three_columns_and_ten_can_be_tall() {
    let cell = "a aaaaaaaa a aaaaaaaa a aaaaaaaa a";
    let wrapped = wrapped_alone(cell, 8, LayoutOptions::default());
    assert_eq!(wrapped, Some((3 * 8 + 10, TALL_ROW + 1)));
}

/// The generator reaches every stage, and every kind of text and of table,
/// many times: counted over tables of fixed seeds, drawn as the property
/// draws its own.
#[test]
fn the_tables_reach_every_stage_and_kind() {
    const TABLES: u64 = 500;
    let mut reached: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in 0..TABLES {
        let case = seeded(seed);
        let laid = case.layout();
        assert!(!laid.tables.is_empty(), "no table: {case:?}");
        for kind in outcomes(&case, &laid).into_iter().chain(case.kinds) {
            *reached.entry(kind).or_default() += 1;
        }
    }
    println!("of {TABLES} tables: {reached:?}");
    let few: Vec<_> = KINDS
        .iter()
        .map(|kind| (kind, reached.get(kind).copied().unwrap_or(0)))
        .filter(|&(_, count)| count < 10)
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
    "plain",
    "letters",
    "wide",
    "combining",
    "ambiguous",
    "ambiguous wide",
    "tab",
    "replaced",
    "space",
    "escape",
    "html",
    "emphasis",
    "code",
    "link",
    "image",
    "nested",
    "hard break",
    "soft break",
    "line ending",
    "short row",
    "empty row",
    "empty cell",
    "row not filled up",
    "delimited",
    "quoted line break",
    "doubled quote",
    "quoted delimiter",
    "left",
    "right",
    "centre",
    "no alignment",
    "list",
    "quote",
    "under a heading",
    "among others",
];
