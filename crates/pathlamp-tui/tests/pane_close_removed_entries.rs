//! The place left for the help or the directory pane, and the place of a
//! search, when a document that cannot be opened again was closed
//! meanwhile: its entries leave the history (P103, `docs/decisions.md`),
//! so the entries after them have other numbers.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;
mod pane_close_common;

use column_motions_common::*;
use mouse_select_common::*;
use pane_close_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

const RESULTS_BEHIND: [(&str, usize); 2] = [
    ("an entry fewer", 20),
    // The entries beside the list are then at the same place: one entry.
    ("two entries fewer", 4),
];

/// A viewer with the cursor on the fourth row of the line `L`, and in the
/// history before it a results list, reached from `line`; and the list's
/// path.
fn after_a_list(line: usize) -> (EventLoop, tempfile::TempDir, String) {
    let (mut view, tmp) = prepared(false, Top::Line, false);
    let path = path_of(&mut view);
    ok(&mut view, "nav.goto", json!({ "path": path, "line": 20 }));
    ok(&mut view, "nav.goto", json!({ "path": path, "line": line }));
    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": "plain" }),
    );
    let list = path_of(&mut view);
    assert_ne!(list, path, "the premise: a results list");
    let l = line_of_l(false);
    ok(&mut view, "nav.goto", json!({ "path": path, "line": l }));
    column_on(&mut view);
    assert_eq!(place(&mut view, l, COL), (l, COL));
    column_off(&mut view);
    assert!(seen(&mut view).cursor_row().starts_with("Lw19"));
    (view, tmp, list)
}

fn close(view: &mut EventLoop, path: &str) {
    let count = |view: &mut EventLoop| {
        ok(view, "nav.history", json!({}))["entries"]
            .as_array()
            .unwrap()
            .len()
    };
    let before = count(view);
    ok(view, "doc.close", json!({ "path": path }));
    assert!(count(view) < before, "the premise: entries are removed");
}

#[test]
fn the_help_left_after_a_list_was_closed_gives_the_place_back() {
    for (what, line) in RESULTS_BEHIND {
        let (mut view, _tmp, list) = after_a_list(line);
        let before = seen(&mut view);
        f1(&mut view);
        close(&mut view, &list);
        q(&mut view);
        assert_eq!(seen(&mut view), before, "{what}");
    }
}

#[test]
fn the_pane_closed_after_a_list_was_closed_gives_the_place_back() {
    for (what, line) in RESULTS_BEHIND {
        let (mut view, _tmp, list) = after_a_list(line);
        let before = seen(&mut view);
        dash(&mut view);
        close(&mut view, &list);
        dash(&mut view);
        assert_eq!(seen(&mut view), before, "{what}");
    }
}

#[test]
fn the_pane_closed_after_a_list_was_closed_and_the_file_reloaded_keeps_the_text_on_its_row() {
    for (what, line) in RESULTS_BEHIND {
        let (mut view, _tmp, list) = after_a_list(line);
        let path = path_of(&mut view);
        let before = seen(&mut view);
        dash(&mut view);
        close(&mut view, &list);
        let old = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("new one\nnew two\n{old}")).unwrap();
        ok(&mut view, "doc.reload", json!({ "path": path }));
        dash(&mut view);
        let after = seen(&mut view);
        assert_eq!(after.line, before.line + 2, "{what}");
        assert_eq!(after.cursor_row(), before.cursor_row(), "{what}");
        assert_eq!(after.screen_row(), before.screen_row(), "{what}");
    }
}

#[test]
fn the_help_closed_while_the_pane_shows_the_directory_leaves_the_place() {
    let (mut view, _tmp) = prepared(false, Top::Line, false);
    let path = path_of(&mut view);
    let l = line_of_l(false);
    f1(&mut view);
    ok(&mut view, "nav.goto", json!({ "path": path, "line": l }));
    column_on(&mut view);
    assert_eq!(place(&mut view, l, COL), (l, COL));
    column_off(&mut view);
    let before = seen(&mut view);
    dash(&mut view);
    close(&mut view, "help:keys");
    dash(&mut view);
    assert_eq!(seen(&mut view), before);
}

#[test]
fn in_the_cursor_mode_the_next_match_after_a_list_was_closed_is_shown_as_without_closing_it() {
    let shown = |closed: bool| {
        let (mut view, _tmp, list) = after_a_list(20);
        column_on(&mut view);
        for name in ["/", "p", "l", "a", "i", "n", "space", "2", "enter"] {
            key(&mut view, name);
        }
        if closed {
            close(&mut view, &list);
        }
        let mut screens = Vec::new();
        for _ in 0..9 {
            key(&mut view, "n");
            screens.push(seen(&mut view));
        }
        screens
    };
    assert_eq!(shown(true), shown(false));
}

#[test]
fn in_the_cursor_mode_a_search_typed_after_a_list_was_closed_is_shown_as_without_closing_it() {
    let shown = |closed: bool| {
        let (mut view, _tmp, list) = after_a_list(20);
        column_on(&mut view);
        if closed {
            close(&mut view, &list);
        }
        let mut screens = Vec::new();
        for name in ["/", "2", "7", "backspace", "backspace", "esc"] {
            key(&mut view, name);
            screens.push(seen(&mut view));
        }
        screens
    };
    assert_eq!(shown(true), shown(false));
}

#[test]
fn the_history_pane_lists_the_entries_left_and_enter_goes_to_the_one_chosen() {
    let (mut view, _tmp, list) = after_a_list(20);
    ok(&mut view, "pane.open", json!({ "name": "history" }));
    close(&mut view, &list);

    let entries = ok(&mut view, "nav.history", json!({}))["entries"].clone();
    let entries = entries.as_array().unwrap();
    let rows = seen(&mut view).rows;
    let listed = rows.iter().filter(|row| row.contains(".txt:")).count();
    assert_eq!(listed, entries.len(), "{rows:?}");
    let last = entries.len() - 1;
    for index in (0..=last).rev() {
        ok(&mut view, "pane.focus", json!({ "name": "history" }));
        ok(&mut view, "pane.move", json!({ "index": index }));
        key(&mut view, "enter");
        let line = entries[index]["location"]["pos"]["line"].as_u64().unwrap();
        assert_eq!(seen(&mut view).line as u64, line, "entry {index}");
    }
}

/// The help closed with `doc.close`, not left with `q`: the place it was
/// opened from is shown as `nav.back` shows it.
#[test]
fn the_help_closed_by_command_shows_the_place_as_back_does() {
    for md in FIXTURES {
        for top in [Top::Line, Top::Middle] {
            for mode in [false, true] {
                for width in [None, Some(22)] {
                    let after = |method: &str| {
                        let (mut view, _tmp) = prepared(md, top, mode);
                        f1(&mut view);
                        assert!(in_help(&mut view), "the premise");
                        if let Some(width) = width {
                            resize(&mut view, width);
                        }
                        ok(&mut view, method, json!({}));
                        let at = seen(&mut view);
                        // A motion from there, and a jump and back.
                        key(&mut view, "j");
                        let moved = seen(&mut view);
                        let path = path_of(&mut view);
                        ok(&mut view, "nav.goto", json!({ "path": path, "line": 20 }));
                        ok(&mut view, "nav.back", json!({}));
                        (at, moved, seen(&mut view))
                    };
                    let what = format!("{} {top:?} mode {mode} {width:?}", name(md));
                    let closed = after("doc.close");
                    assert!(closed.0.cursor_row().contains("Lw19"), "{what}: {closed:?}");
                    assert_eq!(closed, after("nav.back"), "{what}");
                }
            }
        }
    }
}
