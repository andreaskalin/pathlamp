//! `view.info` reports a cursor line whenever a document is open, an
//! empty one included: the cursor is then on line 1, as it is in an
//! empty source file. `null` is for no document at all.

mod mouse_common;

use mouse_common::*;
use serde_json::json;

#[test]
fn an_open_empty_markdown_document_has_its_cursor_on_line_1() {
    let (mut view, _tmp) = viewing("", 40, 20);
    assert_eq!(info(&mut view)["cursor"], 1);
}

#[test]
fn an_open_empty_source_file_has_its_cursor_on_line_1() {
    let (mut view, _tmp) = viewing_file(
        "doc.rs",
        "",
        pathlamp_tui::Size {
            width: 40,
            height: 20,
        },
        true,
    );
    assert_eq!(info(&mut view)["cursor"], 1);
}

#[test]
fn a_results_document_with_nothing_in_it_has_its_cursor_on_line_1() {
    let (mut view, _tmp) = viewing("# Title\n\nsome words\n", 40, 20);
    // `g /` searches the project: a query that is in no file of it,
    // built here so that this file does not hold it either.
    let query = format!("{}{}", "zq".repeat(6), "jx".repeat(6));
    key(&mut view, "g");
    key(&mut view, "/");
    for character in query.chars() {
        key(&mut view, &character.to_string());
    }
    key(&mut view, "enter");
    let doc = ok(&mut view, "doc.info", json!({}));
    assert_eq!(doc["kind"], "results", "{doc}");
    assert_eq!(doc["blocks"], 0, "{doc}");
    assert_eq!(info(&mut view)["cursor"], 1);
}

#[test]
fn with_no_document_open_there_is_no_cursor() {
    let (mut view, _tmp) = viewing("x\n", 40, 20);
    ok(&mut view, "doc.close", json!({}));
    assert!(info(&mut view)["cursor"].is_null());
}
