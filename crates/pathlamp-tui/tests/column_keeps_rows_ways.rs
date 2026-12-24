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
