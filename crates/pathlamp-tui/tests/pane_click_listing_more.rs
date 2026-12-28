//! A click in the directory pane that has not the focus, beyond a plain
//! listing: names that wrap, a directory changed on the disk since the pane
//! listed it, the place under the last entry, and what the click leaves in
//! the session and its history.

mod mouse_common;
#[allow(dead_code)]
mod pane_click_listing_common;

use std::path::Path;

use pane_click_listing_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

/// The name of the entry the session has the cursor on, from the status line.
fn chosen(view: &mut EventLoop) -> String {
    let status = status(view);
    let path = status.split_whitespace().next().unwrap();
    Path::new(path)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

fn focus_on(view: &mut EventLoop, name: &str) {
    ok(view, "pane.focus", json!({ "name": name }));
}

fn location(view: &mut EventLoop) -> Value {
    ok(view, "session.info", json!({}))["location"].clone()
}

/// The history without the views of its entries.
fn history(view: &mut EventLoop) -> (Value, Vec<(Value, Value)>) {
    let list = ok(view, "nav.history", json!({}));
    let entries = list["entries"].as_array().unwrap().iter();
    let entries = entries.map(|entry| {
        let at = &entry["location"];
        (at["path"].clone(), at["pos"]["line"].clone())
    });
    (list["index"].clone(), entries.collect())
}

#[test]
fn a_click_on_any_row_of_wrapped_names_leaves_the_pane() {
    let dir = listed();
    // Three rows each, among the names of one row.
    for index in [3, 6, 9, 12, 20] {
        let long = format!("{}{}", name(index), "x".repeat(45));
        std::fs::write(dir.path().join(long), "x\n").unwrap();
    }
    let mut failures = Vec::new();
    for margin in [0, 2] {
        for down in [0, 4, 5, 6, 11, 15] {
            for row in 0..ROWS {
                let mut view = beside_file(&dir, margin, 0, 4);
                focus_on(&mut view, "dir");
                ok(&mut view, "view.wrap", json!({}));
                ok(&mut view, "view.goto", json!({"target": "top"}));
                ok(&mut view, "view.cursor", json!({"index": 0}));
                for _ in 0..down {
                    ok(&mut view, "view.scroll", json!({"unit": "line"}));
                }
                // The entry of the row, as a click in the focused pane has it.
                click(&mut view, COL, FIRST + row);
                let entry = chosen(&mut view);
                let index = top(&mut view) + 4;
                ok(&mut view, "view.cursor", json!({ "index": index }));
                let before = listing(&mut view);
                focus_on(&mut view, "document");
                assert_eq!(listing(&mut view), before);

                click(&mut view, COL, FIRST + row);

                let now = (listing(&mut view), chosen(&mut view));
                if now != (before.clone(), entry.clone()) {
                    failures.push(format!(
                        "margin {margin}, {down} down, row {row}: on {}, not {entry}, from {} to {}",
                        now.1, before[0], now.0[0]
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_click_selects_the_entry_clicked_when_the_directory_has_changed() {
    type Change = fn(&Path);
    let added: Change = |dir| std::fs::write(dir.join("a_new"), "x\n").unwrap();
    let removed: Change = |dir| std::fs::remove_file(dir.join(name(2))).unwrap();
    for (what, change) in [("added", added), ("removed", removed)] {
        let dir = listed();
        let mut view = beside_file(&dir, 2, 10, 14);
        change(dir.path());
        assert_eq!(listing(&mut view), listing_from(10), "{what}, not seen yet");

        click(&mut view, COL, FIRST + 6);

        assert_eq!(chosen(&mut view), name(16), "{what}");
        assert_eq!(listing(&mut view), listing_from(10), "{what}");
    }
}

#[test]
fn a_click_on_an_entry_that_is_gone_only_focuses_the_pane() {
    let dir = listed();
    let mut view = beside_file(&dir, 2, 10, 14);
    std::fs::remove_file(dir.path().join(name(16))).unwrap();

    click(&mut view, COL, FIRST + 6);

    assert_eq!(focus(&mut view), "dir");
    assert_eq!(chosen(&mut view), name(FILE), "as without a click");
}

#[test]
fn a_click_below_the_last_entry_does_nothing() {
    let dir = tempfile::tempdir().unwrap();
    for index in 0..3 {
        std::fs::write(dir.path().join(name(index)), "x\n").unwrap();
    }
    let size = pathlamp_tui::Size {
        width: 60,
        height: 12,
    };
    let mut view = viewing_path(&dir.path().join(name(1)), size, true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    focus_on(&mut view, "document");
    let before = state(&mut view);

    click(&mut view, COL, FIRST + 3);

    assert_eq!(state(&mut view), before);
}

#[test]
fn a_double_click_selects_the_entry_and_opens_nothing() {
    let dir = listed();
    let mut view = beside_file(&dir, 2, 10, 14);
    for _ in 0..2 {
        click(&mut view, COL, FIRST + 1);
    }
    assert_eq!(focus(&mut view), "dir");
    assert_eq!(chosen(&mut view), name(11));
    assert_eq!(listing(&mut view), listing_from(10));
}

#[test]
fn a_click_leaves_the_history_of_the_focus_and_the_cursor_moved() {
    let dir = listed();
    let mut keys = beside_file(&dir, 2, 10, 14);
    focus_on(&mut keys, "dir");
    ok(&mut keys, "view.cursor", json!({"index": 16}));
    let mut view = beside_file(&dir, 2, 10, 14);

    click(&mut view, COL, FIRST + 6);

    assert_eq!(history(&mut view), history(&mut keys));

    // Back to the file at its place, and forward to the row clicked.
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(current(&mut view), name(FILE));
    assert_eq!((top(&mut view), cursor(&mut view)), (20, 25));
    ok(&mut view, "nav.forward", json!({}));
    assert_eq!(chosen(&mut view), name(16));
    assert_eq!(listing(&mut view), listing_from(10));
}

#[test]
fn the_session_has_the_place_the_pane_shows_after_a_click() {
    let dir = listed();
    let mut view = beside_file(&dir, 2, 10, 14);

    click(&mut view, COL, FIRST + 6);

    let at = location(&mut view);
    assert_eq!(at["pos"]["line"], 17);
    assert_eq!(at["view"]["top_line"], 11);
    assert_eq!(at["view"]["cursor_row"], 6);
}
