//! Every word of a table with a wide header over short rows is shown, and of
//! a table after it.

mod common;

use common::{doc, lay, texts};

/// Columns, and rows: more than the 500 000 cells that may be filled in for
/// a document, so that there are rows after the limit.
const N: usize = 750;

/// A header of `N` words over `N` rows of one word.
fn hostile() -> String {
    let header: String = (0..N).map(|i| format!("|h{i}.")).collect();
    let rows: String = (0..N).map(|i| format!("|w{i}.\n")).collect();
    format!("{header}\n{}\n{rows}", "|-".repeat(N))
}

/// The hostile table and after it an ordinary one with short rows.
fn two_tables() -> String {
    format!(
        "{}\n| first. | second. |\n|---|---|\n| third. |\n| fourth. | fifth. |\n| sixth. |\n",
        hostile()
    )
}

/// `md` with `first` before its first line and `other` before the others.
fn inside(md: &str, first: &str, other: &str) -> String {
    md.split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| format!("{}{line}", if i == 0 { first } else { other }))
        .collect()
}

#[track_caller]
fn assert_all_shown(md: &str) {
    // Joined without what the quote or the list puts before each line and the
    // frame of code around it, as a document with such a table is shown as its
    // source, so that a word cut where a line wraps is still found.
    let shown: String = texts(&lay(&doc(md)))
        .iter()
        .map(|line| line.trim_matches([' ', '│']))
        .collect();
    let words = (0..N)
        .flat_map(|i| [format!("h{i}."), format!("w{i}.")])
        .chain(["first.", "second.", "third.", "fourth.", "fifth.", "sixth."].map(String::from))
        .filter(|word| md.contains(word.as_str()));
    let missing: Vec<String> = words
        .filter(|word| !shown.contains(word.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "{} words are not shown, {:?} first",
        missing.len(),
        &missing[..missing.len().min(5)]
    );
}

#[test]
fn a_wide_header_and_short_rows() {
    assert_all_shown(&hostile());
    assert_all_shown(&hostile().replace('\n', "\r\n"));
}

#[test]
fn a_second_table_after_it() {
    assert_all_shown(&two_tables());
}

#[test]
fn in_a_quote_and_in_a_list_with_crlf() {
    assert_all_shown(&inside(&two_tables(), "> ", "> "));
    assert_all_shown(&inside(&two_tables(), "- ", "  ").replace('\n', "\r\n"));
}
