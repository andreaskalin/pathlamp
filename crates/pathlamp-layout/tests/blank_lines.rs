//! The source line a blank spacing line reports: the blank source line
//! it stands for, when there is one, so the status line counts every
//! line of the file.

mod common;

use common::{doc, lay};
use pathlamp_layout::Layout;

/// The source line of each line with no text (blank or bar only).
fn blank_source_lines(l: &Layout) -> Vec<usize> {
    l.lines
        .iter()
        .filter(|line| line.source.start == line.source.end)
        .map(|line| line.source.start.line)
        .collect()
}

#[test]
fn a_blank_line_between_top_level_blocks_reports_the_blank_source_line() {
    assert_eq!(blank_source_lines(&lay(&doc("one\n\n> two\n"))), vec![2]);
}

#[test]
fn a_spacing_line_with_no_blank_source_line_reports_the_following_block() {
    // Two lines above a heading, one blank line in the source.
    assert_eq!(blank_source_lines(&lay(&doc("one\n\n# two\n"))), vec![2, 3]);
    // A paragraph right below a heading: no blank line in the source.
    assert_eq!(blank_source_lines(&lay(&doc("# one\ntwo\n"))), vec![2]);
}

#[test]
fn a_blank_line_after_a_list_reports_the_blank_source_line() {
    let md = "- a\n  - b\n    > c\n    > d\n\n> e\n";
    assert_eq!(blank_source_lines(&lay(&doc(md))), vec![5]);
}

#[test]
fn a_blank_line_inside_a_quote_reports_its_own_source_line() {
    assert_eq!(blank_source_lines(&lay(&doc("> a\n>\n> - b\n"))), vec![2]);
}

#[test]
fn a_blank_line_in_a_loose_list_reports_the_blank_source_line() {
    assert_eq!(blank_source_lines(&lay(&doc("- a\n\n- b\n"))), vec![2]);
    let md = "- a\n\n  b\n";
    assert_eq!(blank_source_lines(&lay(&doc(md))), vec![2]);
}

#[test]
fn a_block_followed_by_several_blank_lines_reports_the_first() {
    assert_eq!(blank_source_lines(&lay(&doc("one\n\n\n\ntwo\n"))), vec![2]);
}
