//! The one cell of a list's empty entry in the corners: an entry of
//! characters that take no column, one of only blanks, a list longer
//! than the window that is laid out, a search that marks the same cell,
//! and a list made again.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;

use empty_entry_common::*;
use serde_json::json;

#[test]
fn an_entry_of_characters_with_no_width_has_the_cell_of_an_empty_one() {
    let text = "a\n\u{200b}\n\u{200b}\u{200b}\nb\n";
    let (mut view, _dir) = filtered(text, ".", WIDTH, HEIGHT);
    for entry in 1..=4 {
        step(&mut view, "next");
        assert_eq!(yanked_line(&mut view), Some(entry));
        let row = row_of(usize::try_from(entry).unwrap());
        assert_eq!(reversed_on(&mut view, row, WIDTH), [1], "entry {entry}");
    }
    click(&mut view, 1, row_of(3));
    assert_eq!(at(&mut view), in_file(3));
}

#[test]
fn an_entry_of_only_blanks_keeps_the_cells_of_its_blanks() {
    let (mut view, _dir) = filtered("a\n   \nb\n", ".", WIDTH, HEIGHT);
    step(&mut view, "next");
    step(&mut view, "next");
    assert_eq!(yanked_line(&mut view), Some(2));
    assert_eq!(reversed_on(&mut view, row_of(2), WIDTH), [1, 2, 3]);
    step(&mut view, "next");
    assert_eq!(yanked_line(&mut view), Some(3));
}

/// The rows on the screen are far from the start of the list, and the
/// lines before them are not laid out.
#[test]
fn deep_in_a_long_list_the_cell_is_of_the_entry_on_its_row() {
    let text = "\n".repeat(20_000);
    let (mut view, _dir) = filtered(&text, "^$", WIDTH, HEIGHT);
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "line", "value": 15_000 }),
    );
    view.draw().unwrap();
    step(&mut view, "next");
    let first = cursor(&mut view);
    assert!((14_980..=15_000).contains(&first), "{first}");
    assert_eq!(yanked_line(&mut view), Some(first));
    click(&mut view, 1, row_of(4));
    assert_eq!(at(&mut view), in_file(first + 3));
}

#[test]
fn a_search_that_finds_the_empty_rows_leaves_them_to_be_followed() {
    let (mut view, _dir) = list();
    ok(
        &mut view,
        "search.start",
        json!({ "pattern": "^$", "mode": "regex" }),
    );
    assert_eq!(reversed_on(&mut view, row_of(4), WIDTH), [1]);
    click(&mut view, 1, row_of(4));
    assert_eq!(at(&mut view), in_file(LINES[3]));
}

#[test]
fn a_list_made_again_has_the_links_of_its_new_entries() {
    let (mut view, _dir) = list();
    step(&mut view, "next");
    let path = ok(&mut view, "session.info", json!({}))["location"]["path"].clone();
    let file = path
        .as_str()
        .unwrap()
        .strip_prefix("results:filter_lines:")
        .unwrap()
        .to_owned();
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "path": file, "pattern": "^$|[0-9]", "mode": "regex" }),
    );
    view.draw().unwrap();
    // Lines 1 (empty), 2 (`1 2`), 4 (empty), 5 (`3 4`), 6 and 8.
    for line in [1, 2, 4, 5, 6, 8] {
        step(&mut view, "next");
        assert_eq!(yanked_line(&mut view), Some(line));
    }
}
