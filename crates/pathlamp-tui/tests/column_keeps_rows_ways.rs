//! The other ways the column cursor is put on a character of a long chopped
//! line leave the screen as it is too (release 2, cursor-mode-end-told).

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;
use tempfile::TempDir;

/// A view of a chopped line of many pieces, each a row, some way down it.
fn down_a_long_line() -> (EventLoop, TempDir) {
    let words = "lorem ipsum dolor sit amet, consectetur adipiscing elit ";
    let text = format!("L1x\n\n{}\nend", words.repeat(12_000));
    let (mut view, dir) = selecting(&text, "a.txt", 20, 10);
    ok(&mut view, "view.wrap", json!({ "enabled": false }));
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": 25 }),
    );
    (view, dir)
}

fn rows(view: &mut EventLoop) -> Vec<String> {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    assert!(rows.iter().all(|row| !row.is_empty()), "{rows:#?}");
    rows
}

#[test]
fn a_selection_made_with_the_mouse_goes_on_by_keys_on_the_same_screen() {
    let (mut view, _dir) = down_a_long_line();
    drag(&mut view, (3, 4), (6, 7));
    let before = rows(&mut view);
    ok(&mut view, "sel.start", json!({}));
    assert_eq!(rows(&mut view), before);
}

#[test]
fn a_reload_in_the_cursor_mode_keeps_the_screen() {
    let (mut view, _dir) = down_a_long_line();
    let before = rows(&mut view);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    ok(&mut view, "doc.reload", json!({}));
    assert_eq!(rows(&mut view), before);
}

/// A line with a match of `zz word` that begins at the end of its first row and
/// goes on in the second, which is at the top of the screen; `more` is further down it.
fn under_the_start_of_a_match(more: &str) -> (EventLoop, TempDir) {
    let (some, rest) = ("aaa ".repeat(40), "aaa ".repeat(120));
    let text = format!("{}zz word {some}{more}{rest}", "aaa ".repeat(9));
    let (mut view, dir) = selecting(&text, "a.txt", 40, 10);
    ok(&mut view, "search.start", json!({ "pattern": "zz word" }));
    ok(&mut view, "search.accept", json!({}));
    for _ in 0..10 {
        if top(&mut view) == 0 {
            key(&mut view, "j");
        }
    }
    let shown = rows(&mut view);
    assert!(shown[0].starts_with("ord aaa"), "{shown:#?}");
    (view, dir)
}

#[test]
fn the_column_does_not_begin_on_a_match_that_begins_above_the_screen() {
    let (mut view, _dir) = under_the_start_of_a_match("");
    let before = rows(&mut view);
    let on = ok(&mut view, "view.cursor", json!({}));
    key(&mut view, "v");
    let now = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(now["index"], on["index"], "{now}");
    assert_eq!(rows(&mut view), before);
    // The first character of the row: a text line breaks at any.
    let row = now["index"].as_u64().unwrap();
    assert_eq!(now["col"], 40 * row + 1, "{now}");
}

#[test]
fn the_column_begins_on_the_first_match_that_begins_on_the_screen() {
    let (mut view, _dir) = under_the_start_of_a_match("zz word ");
    let before = rows(&mut view);
    key(&mut view, "v");
    let now = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(now["col"], 9 * 4 + 8 + 40 * 4 + 1, "{now}");
    assert_eq!(rows(&mut view), before);
}
