//! What else Escape from the command prompt and the finders gives back
//! (release 2, command-prompt-keeps-column): the screen from before the
//! prompt, whatever a script, a reload or a new size did meanwhile.
//! `prompt_keeps_column.rs` has the session's column.

mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_column_common;

use std::path::Path;

use mouse_select_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use prompt_keeps_column_common::*;
use serde_json::json;
use tempfile::TempDir;

/// Thirty lines that wrap in three rows each.
fn wrapped() -> String {
    (1..=30)
        .map(|n| format!("line {n} {}\n", "zz word ".repeat(9)))
        .collect()
}

/// The top of the screen is the second row of a wrapped line.
fn under_a_cut_line() -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(&wrapped(), "a.md", 30, 10);
    std::fs::write(dir.path().join("b.txt"), "other\n".repeat(40)).unwrap();
    ok(
        &mut view,
        "view.goto",
        json!({ "target": "line", "value": 9 }),
    );
    scroll(&mut view, 10);
    (view, dir)
}

fn scroll(view: &mut EventLoop, count: i64) {
    ok(
        view,
        "view.scroll",
        json!({ "unit": "line", "count": count }),
    );
}

/// The screen and the session's place after `meanwhile` in a prompt and
/// Escape, for those before it.
fn assert_given_back(meanwhile: impl Fn(&mut EventLoop, &Path)) {
    for way in WAYS {
        let (mut view, dir) = under_a_cut_line();
        let seen = |view: &mut EventLoop| (document_rows(view), place(view));
        let before = seen(&mut view);
        open(&mut view, way);
        meanwhile(&mut view, dir.path());
        key(&mut view, "esc");
        assert_eq!(seen(&mut view), before, "{way}");
    }
}

#[test]
fn the_document_scrolled_meanwhile() {
    assert_given_back(|view, _| scroll(view, 15));
}

#[test]
fn a_reload_after_a_scroll() {
    assert_given_back(|view, dir| {
        scroll(view, 15);
        reload(view, dir, &format!("{}last\n", wrapped()));
    });
}

#[test]
fn a_script_that_went_to_another_document_after_a_scroll() {
    assert_given_back(|view, dir| {
        scroll(view, 15);
        ok(view, "nav.goto", json!({ "path": dir.join("b.txt") }));
    });
}

#[test]
fn another_size_and_back() {
    let size = |view: &mut EventLoop, width, height| {
        let size = Size { width, height };
        view.sender().send(Event::Resize(size)).unwrap();
        view.turn().unwrap();
    };
    assert_given_back(|view, _| {
        size(view, 50, 6);
        size(view, 30, 10);
    });
}

#[test]
fn a_document_closed_and_opened_again_with_lines_added_above() {
    for way in WAYS {
        let (mut view, dir) = on_second_match(false);
        let path = dir.path().join("a.md");
        open(&mut view, way);
        ok(&mut view, "doc.close", json!({ "path": path }));
        std::fs::write(&path, format!("new\n\n{TEXT}")).unwrap();
        ok(&mut view, "doc.open", json!({ "path": path }));
        key(&mut view, "esc");
        let at = place(&mut view);
        assert_eq!((&at["line"], &at["col"]), (&json!(3), &json!(9)), "{way}");
    }
}

/// The record of line 4 is shown, `before` is done, and a script goes away
/// while the prompt is open.
fn assert_the_record_is_back(before: impl Fn(&mut EventLoop)) {
    let table = "| name | age |\n|---|---|\n| Ann | 1 |\n| Bob | 2 |\n\nend\n";
    let mut different = Vec::new();
    for way in ["command", "files", "headings"] {
        for elsewhere in ["a.md", "b.txt"] {
            let (mut view, dir) = selecting(table, "a.md", 40, 12);
            std::fs::write(dir.path().join("b.txt"), "other\n").unwrap();
            ok(&mut view, "view.cursor", json!({ "line": 4 }));
            ok(&mut view, "view.record", json!({ "enabled": true }));
            let shown = document_rows(&mut view);
            before(&mut view);
            ok(&mut view, "prompt.open", json!({ "kind": way }));
            let path = dir.path().join(elsewhere);
            ok(&mut view, "nav.goto", json!({ "path": path, "line": 1 }));
            assert_ne!(document_rows(&mut view), shown);
            key(&mut view, "esc");
            let after = document_rows(&mut view);
            if after != shown {
                different.push(format!("{way}, {elsewhere}: {after}"));
            }
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

#[test]
fn the_record_view_a_script_left() {
    assert_the_record_is_back(|_| {});
}

#[test]
fn the_record_view_that_a_search_prompt_had_closed() {
    assert_the_record_is_back(|view| {
        key(view, "/");
        type_in(view, "n");
    });
}

/// Nothing else happens: the search alone had closed the record view.
#[test]
fn the_record_view_after_a_search_prompt_and_no_script() {
    let table = "| name | age |\n|---|---|\n| Ann | 1 |\n| Bob | 2 |\n\nend\n";
    for typed in ["n", "nd"] {
        for way in ["command", "files", "headings"] {
            let (mut view, _dir) = selecting(table, "a.md", 40, 12);
            ok(&mut view, "view.cursor", json!({ "line": 4 }));
            ok(&mut view, "view.record", json!({ "enabled": true }));
            let shown = document_rows(&mut view);
            key(&mut view, "/");
            type_in(&mut view, typed);
            ok(&mut view, "prompt.open", json!({ "kind": way }));
            key(&mut view, "esc");
            assert_eq!(document_rows(&mut view), shown, "{way}, {typed}");
        }
    }
}

/// A script went to another document while the search prompt was open: that
/// is where the next prompt is opened.
#[test]
fn a_document_that_was_not_the_one_searched() {
    for way in ["command", "files", "headings"] {
        let (mut view, dir) = under_a_cut_line();
        key(&mut view, "/");
        type_in(&mut view, "zz");
        let path = dir.path().join("b.txt");
        ok(&mut view, "nav.goto", json!({ "path": path, "line": 12 }));
        let seen = |view: &mut EventLoop| json!([info(view), cursor(view), place(view)]);
        let before = seen(&mut view);
        ok(&mut view, "prompt.open", json!({ "kind": way }));
        scroll(&mut view, 20);
        key(&mut view, "esc");
        assert_eq!(seen(&mut view), before, "{way}");
        // The session and the view agree on the line.
        ok(&mut view, "mark.set", json!({ "name": "q" }));
        let marks = ok(&mut view, "mark.list", json!({}));
        assert_eq!(marks["marks"][0]["location"]["pos"]["line"], 12, "{way}");
    }
}

/// As after the search prompt, a command that says whether the record view
/// is on wins.
#[test]
fn a_record_view_that_a_script_turned_off_stays_off() {
    let table = "| name | age |\n|---|---|\n| Ann | 1 |\n| Bob | 2 |\n\nend\n";
    for over_search in [false, true] {
        for way in ["command", "files", "headings"] {
            let (mut view, _dir) = selecting(table, "a.md", 40, 12);
            ok(&mut view, "view.cursor", json!({ "line": 4 }));
            let without = document_rows(&mut view);
            ok(&mut view, "view.record", json!({ "enabled": true }));
            if over_search {
                key(&mut view, "/");
            }
            ok(&mut view, "prompt.open", json!({ "kind": way }));
            ok(&mut view, "view.record", json!({ "enabled": false }));
            key(&mut view, "esc");
            assert_eq!(document_rows(&mut view), without, "{way}, {over_search}");
        }
    }
}
