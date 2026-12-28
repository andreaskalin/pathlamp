//! Whatever a text has in it, and whichever of its formulas have a picture:
//! it is laid out as the same text with as many letters in the place of each
//! (markdown 6, room-in-a-line). The rows break at the same places, every
//! byte is where it was, and only the cells of the formulas differ.

mod common;
mod inline_common;
mod picture_common;

use std::fmt::Write;

use common::{doc, texts};
use inline_common::{Case, within_lines};
use pathlamp_layout::{Glyphs, LayoutOptions, TableStage, layout};
use pathlamp_model::BlockKind;
use picture_common::{CONTEXTS, inside};
use proptest::prelude::*;

const FORMULAS: [&str; 6] = ["$x$", "$$y$$", "$`z`$", "$a+b$", "$\\frac{a}{b}$", "$x$$y$"];

/// A word of a text, some with formulas in it.
fn word() -> impl Strategy<Value = String> {
    let plain = prop::sample::select(vec![
        "a",
        "words",
        "it",
        "is",
        "*em*",
        "`code`",
        "日本語",
        "e\u{301}te",
        "[link](u)",
    ]);
    let formula = prop::sample::select(FORMULAS.to_vec());
    let around = prop::sample::select(vec![
        ("", ""),
        ("", ""),
        ("(", "),"),
        ("", "."),
        ("*", "*"),
        ("**so ", "**"),
        ("[", "](u)"),
        ("[*to ", "* it](v)"),
        ("~~", "~~"),
        ("日", "本"),
    ]);
    let formula = (around, formula)
        .prop_map(|((before, after), formula)| format!("{before}{formula}{after}"));
    prop_oneof![plain.prop_map(str::to_owned), formula]
}

fn words(most: usize) -> impl Strategy<Value = String> {
    let gap = prop::sample::select(vec![" ", " ", " ", "  ", "\t"]);
    prop::collection::vec((word(), gap), 1..=most).prop_map(|words| {
        let mut line = String::new();
        for (word, gap) in &words {
            write!(line, "{word}{gap}").unwrap();
        }
        line.trim_end().to_owned()
    })
}

/// Lines with a soft or a hard break between them.
fn paragraph() -> impl Strategy<Value = String> {
    let ends = prop::sample::select(vec!["\n", "\n", "  \n", "\\\n"]);
    prop::collection::vec((words(6), ends), 1..4).prop_map(|lines| {
        let mut text: String = lines.iter().flat_map(|(l, e)| [l.as_str(), e]).collect();
        // A break at the end of a paragraph is none.
        text.truncate(text.trim_end_matches(['\n', ' ', '\\']).len());
        text + "\n"
    })
}

fn table() -> impl Strategy<Value = String> {
    let mark = prop::sample::select(vec!["---", ":--", "--:", ":-:"]);
    (1usize..4).prop_flat_map(move |columns| {
        let marks = prop::collection::vec(mark.clone(), columns);
        let row = prop::collection::vec(words(5), columns);
        (marks, prop::collection::vec(row, 2..5)).prop_map(|(marks, rows)| {
            let mut md = String::new();
            for (n, row) in rows.iter().enumerate() {
                writeln!(md, "| {} |", row.join(" | ")).unwrap();
                if n == 0 {
                    writeln!(md, "| {} |", marks.join(" | ")).unwrap();
                }
            }
            md
        })
    })
}

fn block() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => paragraph(),
        1 => words(6).prop_map(|line| format!("## {line}\n")),
        2 => table(),
    ]
}

/// A block, in a container or alone.
fn placed() -> impl Strategy<Value = String> {
    (block(), prop::option::of(0..CONTEXTS.len())).prop_map(|(block, context)| {
        let within = context.map(|n| inside(&CONTEXTS[n], &block).unwrap());
        within.unwrap_or(block)
    })
}

/// The text with a picture for some of its formulas, of the sizes in turn.
fn case(md: &str, cols: &[Option<usize>]) -> Case {
    let count = within_lines(&doc(md)).len();
    let cols: Vec<_> = (0..count).map(|n| cols[n % cols.len()]).collect();
    Case::new(md, &cols)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, max_global_rejects: 8192, ..ProptestConfig::default() })]

    #[test]
    fn a_text_is_laid_out_as_with_letters_in_the_place_of_its_pictures(
        parts in prop::collection::vec(placed(), 1..4),
        cols in prop::collection::vec(prop::option::weighted(0.8, 1usize..15), 1..8),
        width in 8usize..90,
        join_lines in any::<bool>(),
    ) {
        let case = case(&parts.join("\n"), &cols);
        let options = LayoutOptions { join_lines, ..LayoutOptions::default() };
        prop_assume!(case.has_like_formulas());
        prop_assume!(!case.is_broken(width, &options));
        let l = case.compare(width, &options).map_err(TestCaseError::fail)?;
        case.assert_parts(&l, width, &options);
    }

    /// At any width, also where the word round one is broken: each is there
    /// once and whole, in order, or it is wider than its line and its source,
    /// and what is counted and laid out in parts agrees.
    #[test]
    fn a_picture_is_whole_or_its_source(
        parts in prop::collection::vec(placed(), 1..4),
        cols in prop::collection::vec(prop::option::weighted(0.9, 1usize..50), 1..8),
        width in 1usize..40,
        join_lines in any::<bool>(),
    ) {
        let case = case(&parts.join("\n"), &cols);
        let options = LayoutOptions { join_lines, ..LayoutOptions::default() };
        let l = case.layout(width, &options);
        case.assert_parts(&l, width, &options);
        let what = format!("{:#?}", texts(&l));
        for formula in &case.formulas {
            let found = l.lines.iter().enumerate().flat_map(|(n, line)| {
                line.inline.iter().filter(|p| p.of == formula.id).map(move |p| (n, p))
            });
            let found: Vec<_> = found.collect();
            let Some(cols) = formula.cols else {
                prop_assert!(found.is_empty(), "{:?}: {}", formula, what);
                continue;
            };
            let block = common::block(&case.document.blocks, &formula.id.block).unwrap();
            let in_table = matches!(block.kind, BlockKind::Table { .. });
            let [(n, picture)] = found[..] else {
                prop_assert!(found.is_empty(), "{:?} is there twice: {}", formula, what);
                prop_assert!(!in_table, "{:?} in a table is its source: {}", formula, what);
                // Containers put four cells before a line at the most, and a
                // heading three.
                prop_assert!(cols + 7 > width, "{:?} fits: {}", formula, what);
                continue;
            };
            prop_assert_eq!(picture.width, cols);
            let end = picture.col + picture.width;
            let scrolls = l.tables.iter().any(|table| {
                table.block == formula.id.block && table.stage == TableStage::Scroll
            });
            prop_assert!(scrolls || end <= width, "{:?} is cut: {}", formula, what);
            let units: Vec<_> = l.map.units(n).filter(|u| {
                formula.source.contains(&u.offset)
            }).map(|u| (u.col, u.width, u.offset)).collect();
            prop_assert_eq!(units, [(picture.col, cols, formula.source.start)]);
            let blank: String = common::text(&l.lines[n]);
            prop_assert!(blank.contains(&" ".repeat(cols)), "{}", what);
        }
        // Those without one are where they are alone.
        if case.formulas.iter().all(|f| f.cols.is_none()) {
            prop_assert_eq!(&l, &layout(&case.document, width, &options, Glyphs::Unicode));
        }
    }
}
