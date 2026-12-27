//! No text is lost and every place is right, whatever marks are before it:
//! the rule is in `nesting_limit.rs`.
//!
//! The words are looked for by what is written: what a line has to show is
//! worked out from its own characters (`nesting_common::past`), and a place is
//! right if the source has there what is shown.

mod common;
mod nesting_common;

use common::verify_ranges;
use nesting_common::{MARKS, MOST_BLOCKS, doc, each, past, source, text};
use pathlamp_model::{BlockKind, Document};
use proptest::prelude::*;

const UNITS: [&str; 14] = [
    ">", "> ", "- ", "+ ", "* ", "1. ", "2) ", "-   ", "-\t", ">\t", ">   ", "[^a]: ", "[^b]:",
    " > ",
];

/// A line of the document without its word.
fn start() -> impl Strategy<Value = String> {
    let marks = (
        prop::collection::vec(prop::sample::select(&UNITS[..]), 1..4),
        prop_oneof![0usize..6, MARKS - 2..MARKS + 4, 10usize..120],
    )
        .prop_map(|(unit, marks)| unit.into_iter().cycle().take(marks).collect::<String>());
    let indent = prop_oneof![
        3 => Just(String::new()),
        1 => (0usize..140).prop_map(|columns| " ".repeat(columns)),
        1 => (0usize..35).prop_map(|tabs| "\t".repeat(tabs)),
    ];
    (indent, marks).prop_map(|(indent, marks)| indent + &marks)
}

/// The starts of some lines that belong together.
fn part() -> impl Strategy<Value = Vec<String>> {
    prop_oneof![
        // Lines, each of which can be the same as the one before it, or go on
        // with its paragraph.
        (
            start(),
            prop::collection::vec(
                prop_oneof![
                    Just(None),
                    Just(Some(String::new())),
                    start().prop_map(Some),
                ],
                0..4
            )
        )
            .prop_map(|(first, next)| {
                let next = next.into_iter().map(|line| line.unwrap_or(first.clone()));
                [first.clone()]
                    .into_iter()
                    .chain(next.collect::<Vec<_>>())
                    .collect()
            }),
        // A list with a level more on each line, and a line in all of it.
        (
            prop::sample::select(&["  ", "   ", "    ", "\t"][..]),
            prop::sample::select(&["- ", "+ ", "1. "][..]),
            1usize..60,
            start(),
        )
            .prop_map(|(step, mark, levels, last)| {
                let mut lines: Vec<_> = (0..levels).map(|i| step.repeat(i) + mark).collect();
                lines.push(step.repeat(levels) + &last);
                lines
            }),
    ]
}

/// The word of line `i`.
fn word(i: usize) -> String {
    format!("wé{i}.")
}

/// `start` without footnotes if it is far in: comrak has a limit of its own, of
/// 100 blocks in each other, a list and its item being two, and past it reads
/// `[^b]:word` as the definition of a link, which is not shown. (The marks of
/// a list are text there.)
fn without_far_notes(start: &str) -> String {
    let blanks = start.chars().take_while(|c| c.is_whitespace());
    let columns: usize = blanks.map(|c| if c == '\t' { 4 } else { 1 }).sum();
    match columns > 64 {
        true => start.replace("[^a]: ", "> ").replace("[^b]:", ">"),
        false => start.to_string(),
    }
}

/// The document of `parts`, and the text each of its lines has to show: its
/// word, after the marks that are past a limit.
fn document(parts: &[(Vec<String>, bool)], end: &str) -> (String, Vec<String>) {
    let (mut md, mut shown) = (String::new(), Vec::new());
    for (starts, blank) in parts {
        for start in starts {
            let line = without_far_notes(start) + &word(shown.len());
            let from = past(&line).unwrap_or(line.len() - word(shown.len()).len());
            shown.push(line[from..].to_string());
            md += &(line + end);
        }
        if *blank {
            md += end;
        }
    }
    (md, shown)
}

/// Every line of `shown` is, once and in order, a line of the text of the
/// document or the end of one, and every place is right.
fn check(doc: &Document, shown: &[String]) -> Result<(), TestCaseError> {
    let mut blocks = Vec::new();
    each(&doc.blocks, 0, &mut blocks);
    let mut lines = Vec::new();
    for (depth, block) in blocks {
        prop_assert!(depth <= MOST_BLOCKS, "a block {depth} blocks deep");
        let range = (block.source.start.offset, block.source.end.offset);
        for child in &block.children {
            let within = (child.source.start.offset, child.source.end.offset);
            prop_assert!(range.0 <= within.0 && within.1 <= range.1);
        }
        match block.kind {
            BlockKind::Paragraph => {
                verify_ranges(doc, &block.spans, range).map_err(TestCaseError::fail)?;
                lines.extend(text(&block.spans).split('\n').map(str::to_string));
            }
            // An indent of four columns or more after a blank line.
            BlockKind::Code { .. } => {
                let code = source(doc, block).split(['\n', '\r']).map(str::trim_start);
                lines.extend(code.filter(|line| !line.is_empty()).map(str::to_string));
            }
            _ => {}
        }
    }
    prop_assert_eq!(lines.len(), shown.len(), "{:?}", lines);
    for (line, shown) in lines.iter().zip(shown) {
        prop_assert!(line.ends_with(shown.as_str()), "{line:?} for {shown:?}");
    }
    Ok(())
}

proptest! {
    #[test]
    fn every_line_is_shown_with_the_marks_past_the_limits(
        parts in prop::collection::vec((part(), any::<bool>()), 1..5),
        end in prop::sample::select(&["\n", "\r\n", "\r"][..]),
        mark in any::<bool>(),
    ) {
        let (md, shown) = document(&parts, end);
        let md = if mark { format!("\u{feff}{md}") } else { md };
        check(&doc(&md), &shown)?;
    }
}
