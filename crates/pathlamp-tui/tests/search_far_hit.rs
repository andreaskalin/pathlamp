//! A search hit that is off the screen sideways is scrolled to (release 5,
//! search-shows-a-far-hit, criterion 1): by `search.start`, the search prompt,
//! `n` and `N`, in a table of 250 columns, a chopped long line and a code
//! block. How many columns are shown to its left is left open.

mod far_hit_common;
mod mouse_common;
mod mouse_select_common;

use far_hit_common::*;
use serde_json::json;

const FAR: &str = HITS[0];
const NEARER: &str = HITS[1];
const LEFT: &str = HITS[2];

/// To the right, back to the left, to the left edge, and all the way back, with
/// the cursor mode off and on.
#[track_caller]
fn assert_steps_show_their_hits(doc: &Doc) {
    for column in [false, true] {
        let what = |step| format!("{step}, column {column}");
        let mut reader = doc.clone().open();
        reader.ok("view.column", json!({ "enabled": column }));
        reader.search(PATTERN);
        reader.assert_shows(FAR, &what("search.start"));
        for (key, hit) in [("n", NEARER), ("n", LEFT), ("N", NEARER), ("N", FAR)] {
            reader.key(key);
            reader.assert_shows(hit, &what(key));
        }
    }
}

#[test]
fn a_search_and_its_steps_bring_the_hit_into_view_in_a_table_of_250_columns() {
    assert_steps_show_their_hits(&csv("wide.csv", &cells()));
    assert_steps_show_their_hits(&table("wide.md", &cells()));
}

#[test]
fn a_search_and_its_steps_bring_the_hit_into_view_in_chopped_lines() {
    assert_steps_show_their_hits(&chopped(&long_lines()));
}

#[test]
fn a_search_and_its_steps_bring_the_hit_into_view_in_a_code_block() {
    assert_steps_show_their_hits(&code());
}

#[test]
fn a_search_accepted_in_the_prompt_brings_the_hit_into_view() {
    for doc in documents() {
        for (open, hit) in [("/", FAR), ("?", NEARER)] {
            let mut reader = doc.clone().open();
            reader.go_to(if open == "/" { 2 } else { 40 });
            reader.type_in(open, PATTERN);
            reader.key("enter");
            reader.assert_shows(hit, open);
        }
    }
}

/// From one edge of a line to the other, with no row between.
#[test]
fn a_step_within_a_line_scrolls_to_the_hit() {
    let mut text = "abcdefghi ".repeat(30);
    text.replace_range(4..11, FAR);
    text.replace_range(200..207, NEARER);
    let mut reader = chopped(&format!("{text}\nlast\n")).open();
    reader.search(PATTERN);
    reader.assert_shows(FAR, "search.start");
    reader.key("n");
    reader.assert_shows(NEARER, "n");
    reader.key("N");
    reader.assert_shows(FAR, "N");
}

/// The screen shows the columns from 100 on, and a part of the hit.
#[test]
fn a_hit_cut_by_an_edge_of_the_screen_is_brought_into_view_whole() {
    for col in [97, 137] {
        let mut text = "abcdefghi ".repeat(30);
        text.replace_range(col..col + FAR.len(), FAR);
        let mut reader = chopped(&format!("{text}\n")).open();
        reader.scroll_to(100);
        assert_eq!(reader.column_of(FAR), None, "the premise: it is cut");
        reader.search(PATTERN);
        reader.assert_shows(FAR, &format!("in column {col}"));
    }
}

/// The hit as wide as the screen has no room beside it; a wider one is shown
/// from its start.
#[test]
fn a_hit_as_wide_as_the_screen_is_shown_whole_and_a_wider_one_from_its_start() {
    for (width, start) in [(40, 40), (41, 1), (150, 1)] {
        for (col, from) in [(120, 0), (20, 200)] {
            let hit = format!("H{}T", "=".repeat(width - 2));
            let line = format!("{}{hit}{}", "a".repeat(col), "b".repeat(300));
            let mut reader = chopped(&format!("{line}\n")).open();
            reader.scroll_to(from);
            reader.search("H=+T");
            let shown = reader.column_of(&hit[..start]);
            let rows = reader.body();
            assert!(shown.is_some(), "{width} columns from {from}: {rows:#?}");
        }
    }
}

/// Columns are counted as they are drawn, two for each of these characters:
/// before the hit, and in it, where one is cut in half by the edge.
#[test]
fn a_hit_of_wide_characters_is_brought_into_view_whole() {
    const HIT: &str = "漢字漢字";
    // The first column of the hit, which is 8 wide, and of the screen.
    for (col, from) in [(200, 0), (33, 0), (99, 100), (93, 100), (20, 100)] {
        for before in ["日", "a"] {
            let filled = before.repeat(col / columns(before));
            let filled = format!("{filled}{}", "a".repeat(col - columns(&filled)));
            let line = format!("{filled}{HIT}{}", "日".repeat(100));
            let mut reader = chopped(&format!("{line}\n")).open();
            reader.scroll_to(from);
            assert_eq!(reader.column_of(HIT), None, "the premise");
            reader.search(HIT);
            reader.assert_shows(HIT, &format!("{before} to {col}, from {from}"));
        }
    }
}

/// A numbered code block keeps its numbers in place, which are not to cover
/// the hit either.
#[test]
fn a_hit_in_a_numbered_code_block_is_brought_into_view() {
    let mut reader = code().open();
    reader.doc.frozen = "│ 60 ".chars().count();
    let on = json!({ "name": "view.code_line_numbers", "value": true });
    reader.ok("config.set", on);
    reader.search(PATTERN);
    reader.assert_shows(FAR, "search.start");
    for (key, hit) in [("n", NEARER), ("n", LEFT), ("N", NEARER)] {
        reader.key(key);
        reader.assert_shows(hit, key);
    }
}

/// The line numbers of a source document leave the lines fewer columns.
#[test]
fn a_hit_beside_line_numbers_is_brought_into_view() {
    let mut reader = chopped(&long_lines()).open();
    reader.doc.frozen = "60 ".len();
    let on = json!({ "name": "view.line_numbers", "value": true });
    reader.ok("config.set", on);
    reader.search(PATTERN);
    reader.assert_shows(FAR, "search.start");
    reader.key("n");
    reader.assert_shows(NEARER, "n");
}

/// Left of the screen, in the column that the frozen one covers and in the one
/// that it covers half of.
#[test]
fn a_hit_under_the_frozen_column_is_brought_out_beside_it() {
    for doc in [csv("wide.csv", &cells()), table("wide.md", &cells())] {
        // Column 200 starts at 2000, and the frozen one covers ten columns.
        for from in [1992, 1995, 2000, 2400] {
            let mut reader = doc.clone().open();
            reader.scroll_to(from);
            assert_eq!(reader.column_of(FAR), None, "the premise");
            reader.search(PATTERN);
            reader.assert_shows(FAR, &format!("from {from}"));
            let rows = reader.body();
            assert!(rows.iter().any(|row| row.contains("r05c000")), "{rows:#?}");
        }
    }
}

/// A cell of 4,000 words is drawn in many lines, wider than the screen: the
/// word is shown in its line and its column.
#[test]
fn a_hit_in_a_further_line_of_a_row_is_brought_into_view() {
    let words: Vec<String> = (0..4000).map(|i| format!("w{i:05}")).collect();
    let rows = "x,y\n".repeat(1500);
    let mut reader = Doc {
        name: "tall.csv",
        text: format!("k,wide\na,first\nb,{}\n{rows}", words.join(" ")),
        wraps: None,
        frozen: 4,
    }
    .open();
    for word in ["w01530", "w01580", "w02017", "w02505"] {
        reader.search(word);
        reader.assert_shows(word, "search.start");
    }
}
