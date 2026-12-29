//! `search.accept` run as a command is the end of a search as the search
//! prompt's Enter is, not a jump: the cursor mode stays, and a selection by
//! rows goes to the match, as vim's `V` and then `/` does.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use serde_json::json;

/// `x` is on the third row only.
const TEXT: &str = "one\n\ntwo\n\nthree x\n\nlast\n";

fn find() -> serde_json::Value {
    json!({ "pattern": "x" })
}

/// The whole lines from the first to the one with the match.
const TO_THE_MATCH: &str = "one\n\ntwo\n\nthree x\n";

#[test]
fn a_search_accepted_by_command_takes_a_selection_by_rows_to_the_match() {
    let (mut view, _tmp) = selecting(TEXT, "doc.txt", 40, 14);
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    ok(&mut view, "search.start", find());
    ok(&mut view, "search.accept", json!({}));
    assert_eq!(selected(&mut view).as_deref(), Some(TO_THE_MATCH));
}

#[test]
fn a_selection_begun_while_a_command_searches_stands_after_the_accept() {
    let (mut view, _tmp) = selecting(TEXT, "doc.txt", 40, 14);
    ok(&mut view, "search.start", find());
    key(&mut view, "V");
    ok(&mut view, "search.accept", json!({}));
    assert_eq!(selected(&mut view).as_deref(), Some("three x\n"));
}

#[test]
fn a_search_accepted_by_command_keeps_the_cursor_mode() {
    let (mut view, _tmp) = selecting(TEXT, "doc.txt", 40, 14);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    ok(&mut view, "search.start", find());
    ok(&mut view, "search.accept", json!({}));
    // Only in the mode does `h` move a column; it has no other use outside.
    let at = report(&mut view);
    assert_eq!((num(&at, "line"), num(&at, "col")), (5, 7));
    key(&mut view, "h");
    assert_eq!(num(&report(&mut view), "col"), 6);
}

#[test]
fn a_jump_after_an_accepted_search_leaves_the_cursor_mode() {
    let (mut view, tmp) = selecting(TEXT, "doc.txt", 40, 14);
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    ok(&mut view, "search.start", find());
    ok(&mut view, "search.accept", json!({}));
    let path = tmp.path().join("doc.txt");
    ok(&mut view, "nav.goto", json!({ "path": path, "line": 1 }));
    assert_eq!(selected(&mut view), None);
}
