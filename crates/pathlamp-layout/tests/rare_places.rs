//! A table cell with something unusual before a link shows the link, not
//! its source (release 2, inline-places-parser).

mod common;

use common::{doc, lay, text};

/// The row of a table of one cell `cell`, and the texts of its linked
/// runs.
fn row(cell: &str) -> (String, Vec<String>) {
    let layout = lay(&doc(&format!("| h |\n|---|\n| {cell} |\n")));
    let row = &layout.lines[2];
    let linked = row
        .runs
        .iter()
        .filter(|r| r.link.is_some())
        .map(|r| r.text.clone())
        .collect();
    (text(row).trim().to_string(), linked)
}

fn shown(text: &str, link: &str) -> (String, Vec<String>) {
    (text.to_string(), vec![link.to_string()])
}

#[test]
fn a_link_after_escaped_pipes_and_a_wide_character_is_shown() {
    assert_eq!(row(r"\|\|世[x](v)"), shown("||世x", "x"));
}

#[test]
fn a_link_after_a_nul_is_shown() {
    assert_eq!(row("*a*\0[b](u) c"), shown("a^@b c", "b"));
}
