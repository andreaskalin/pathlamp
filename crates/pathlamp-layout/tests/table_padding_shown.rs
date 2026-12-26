//! Every word of a table with one very wide cell over short rows is shown.

mod common;

use common::{doc, lay, texts};
use std::collections::HashSet;

/// Words `w0.`, `w1.` and so on in the wide cell.
const WORDS: usize = 800;

/// Short rows under or around the wide cell.
const ROWS: usize = 400;

fn wide(word: &str) -> String {
    (0..WORDS).map(|i| format!("{word}{i}. ")).collect()
}

fn short_rows(from: usize, to: usize) -> String {
    (from..to).map(|i| format!("|r{i}.|s{i}.\n")).collect()
}

/// `md` with `first` before its first line and `other` before the others.
fn inside(md: &str, first: &str, other: &str) -> String {
    md.split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| format!("{}{line}", if i == 0 { first } else { other }))
        .collect()
}

/// Every word of the wide cell and of the short rows is in a line.
#[track_caller]
fn assert_all_shown(md: &str, word: &str) {
    let lines = texts(&lay(&doc(md)));
    let shown: HashSet<&str> = lines.iter().flat_map(|l| l.split_whitespace()).collect();
    let missing: Vec<String> = (0..WORDS)
        .map(|i| format!("{word}{i}."))
        .chain((0..ROWS).flat_map(|i| [format!("r{i}."), format!("s{i}.")]))
        .filter(|word| !shown.contains(word.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "{} words are not shown, {:?} first",
        missing.len(),
        &missing[..missing.len().min(5)]
    );
}

fn wide_header(word: &str, delimiter: &str) -> String {
    format!("|{}|b|\n{delimiter}\n{}", wide(word), short_rows(0, ROWS))
}

#[test]
fn a_wide_header_in_every_alignment() {
    for delimiter in ["|-|-|", "|--:|:-:|", "|:-:|--:|"] {
        assert_all_shown(&wide_header("w", delimiter), "w");
    }
}

#[test]
fn a_wide_cell_in_the_body_and_in_the_last_column() {
    for row in [format!("|{}|y\n", wide("w")), format!("|x|{}\n", wide("w"))] {
        let md = format!(
            "|a|b|\n|-|-|\n{}{row}{}",
            short_rows(0, ROWS / 2),
            short_rows(ROWS / 2, ROWS)
        );
        assert_all_shown(&md, "w");
    }
}

#[test]
fn a_wide_cell_of_wide_characters_in_a_quote_and_a_list() {
    let md = wide_header("語", "|-|-|");
    assert_all_shown(&inside(&md, "> ", "> "), "語");
    assert_all_shown(&inside(&md, "- ", "  "), "語");
}
