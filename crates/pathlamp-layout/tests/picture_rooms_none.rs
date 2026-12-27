//! What the rooms of pictures (markdown 6, room-for-pictures) leave as it is:
//! a formula without a picture, and every document without one.

mod common;
mod picture_common;
#[path = "../../../test-support/formulas.rs"]
mod written;

use common::{doc, lay, texts};
use pathlamp_layout::{DrawnId, Glyphs, LayoutOptions, layout};
use picture_common::{CONTEXTS, FORMULAS, formulas, inside, sized};
use proptest::prelude::*;
use written::documents;

/// The rows, classes and sources of a document with the formulas in every
/// container, to the letter.
#[test]
fn a_formula_without_a_picture_is_laid_out_as_it_was() {
    let mut out = String::new();
    let alone = FORMULAS.iter().map(|formula| (*formula).to_owned());
    let within = CONTEXTS
        .iter()
        .flat_map(|context| FORMULAS.iter().filter_map(|f| inside(context, f)));
    for md in alone.chain(within) {
        out.push_str(&format!("{md:?}\n"));
        for line in layout(&doc(&md), 24, &LayoutOptions::default(), Glyphs::Unicode).lines {
            let (start, end) = (line.source.start.offset, line.source.end.offset);
            let runs: Vec<String> = line
                .runs
                .iter()
                .map(|run| format!("{}{:?}", run.class, run.text))
                .collect();
            let runs = runs.join(" ");
            out.push_str(&format!("  {} {start}..{end} {runs}\n", line.block));
        }
    }
    let want = include_str!("picture_rooms_none.txt");
    for (got, want) in out.lines().zip(want.lines()) {
        assert_eq!(got, want);
    }
    assert_eq!(out, want);
}

/// A place within the block names a formula in a paragraph, not the block.
#[test]
fn a_picture_of_a_span_is_not_one_of_its_block() {
    for formula in FORMULAS {
        let d = doc(formula);
        let plain = lay(&d);
        let mut options = LayoutOptions::default();
        let id = DrawnId {
            block: formulas(&d.blocks).remove(0),
            span: Some(0),
        };
        options.drawings.insert(id, sized(10, 3));
        let l = layout(&d, 80, &options, Glyphs::Unicode);
        assert_eq!(texts(&l), texts(&plain), "{formula:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn no_line_is_a_pictures_in_a_document_without_one(
        written in documents(),
        width in 1usize..100,
    ) {
        let l = layout(&doc(&written.md), width, &LayoutOptions::default(), Glyphs::Unicode);
        prop_assert!(l.lines.iter().all(|line| line.picture.is_none()));
    }
}
