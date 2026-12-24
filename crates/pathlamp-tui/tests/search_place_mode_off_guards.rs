//! What is right already around search-place-mode-off (release 2), and
//! must stay so: the same with the cursor mode on, `n` and `N`, Enter,
//! the sideways scroll, typing after a new layout, and the prompts of
//! panes (`&` filter and find).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 12;

/// Lines 1 to 60, every third of them long enough for several rows.
fn lines() -> String {
    (1..=60)
        .map(|n| match n % 3 {
            0 => format!("long {n} {}\n", "alpha beta gamma delta ".repeat(5)),
            _ => format!("short {n}\n"),
        })
        .collect()
}

fn viewer(rows: i64) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    scroll(&mut view, rows);
    (view, dir)
}

fn scroll(view: &mut EventLoop, rows: i64) {
    ok(
        view,
        "view.scroll",
        json!({ "unit": "line", "count": rows }),
    );
}

/// The top, the cursor's row, the sideways scroll, the cursor and the
/// rows of the document.
fn shown(view: &mut EventLoop) -> (Value, Vec<String>) {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    let info = info(view);
    let place = json!([info["top"], info["cursor"], info["hscroll"], report(view)]);
    (place, rows)
}

fn line(view: &mut EventLoop) -> u64 {
    report(view)["line"].as_u64().unwrap()
}

fn type_in(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

/// The cursor on a later row of line 30, in the cursor mode.
fn column_viewer(scrolled: i64) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(&lines(), "a.txt", WIDTH, HEIGHT);
    place(&mut view, 30, 100);
    scroll(&mut view, scrolled);
    (view, dir)
}

#[test]
fn with_the_cursor_mode_on_opening_and_escape_keep_the_screen() {
    for scrolled in [0, 3, 8] {
        for how in ["/", "?"] {
            for typed in ["", "short 4", "qqq"] {
                let (mut view, _dir) = column_viewer(scrolled);
                let before = shown(&mut view);
                key(&mut view, how);
                assert_eq!(shown(&mut view).0, before.0, "{scrolled} {how}");
                type_in(&mut view, typed);
                key(&mut view, "esc");
                assert_eq!(shown(&mut view), before, "{scrolled} {how}{typed}");
            }
        }
    }
}

#[test]
fn with_the_cursor_mode_on_escape_after_a_new_layout_is_where_it_alone_leaves() {
    let resize = |view: &mut EventLoop| {
        ok(view, "view.resize", json!({ "width": 25, "height": 12 }));
    };
    let unwrap = |view: &mut EventLoop| {
        ok(view, "view.wrap", json!({ "enabled": false }));
    };
    for change in [&resize as &dyn Fn(&mut EventLoop), &unwrap] {
        let (mut alone, _dir) = column_viewer(3);
        change(&mut alone);
        let wanted = shown(&mut alone);
        for typed in ["qqq", "short 49"] {
            let (mut view, _dir) = column_viewer(3);
            key(&mut view, "/");
            type_in(&mut view, typed);
            change(&mut view);
            key(&mut view, "esc");
            assert_eq!(shown(&mut view), wanted, "/{typed}");
        }
    }
}

/// With the cursor mode off the last character typed after a new layout
/// goes where the whole line typed in that layout goes.
#[test]
fn a_character_typed_after_a_new_layout_goes_as_if_the_layout_was_first() {
    let narrow = |view: &mut EventLoop| {
        ok(view, "view.resize", json!({ "width": 25, "height": 12 }));
    };
    let numbers = |view: &mut EventLoop| {
        ok(
            view,
            "config.set",
            json!({ "name": "view.line_numbers", "value": true }),
        );
    };
    for change in [&narrow as &dyn Fn(&mut EventLoop), &numbers] {
        for rows in [5, 30, 59] {
            let (mut view, _dir) = viewer(rows);
            key(&mut view, "/");
            type_in(&mut view, "short 4");
            change(&mut view);
            key(&mut view, "9");
            let now = shown(&mut view);
            let (mut first, _dir) = viewer(rows);
            change(&mut first);
            key(&mut first, "/");
            type_in(&mut first, "short 49");
            assert_eq!(now, shown(&mut first), "row {rows}");
        }
    }
}

/// From the middle of a wrapped line, a match off the screen.
#[test]
fn enter_goes_to_the_match_and_back_returns_to_the_line() {
    for rows in [30, 31, 59] {
        let (mut view, _dir) = viewer(rows);
        let from = line(&mut view);
        key(&mut view, "/");
        type_in(&mut view, "short 49");
        key(&mut view, "enter");
        assert_eq!(line(&mut view), 49, "row {rows}");
        assert!(shown(&mut view).1[0].starts_with("short 49"), "row {rows}");
        ok(&mut view, "nav.back", json!({}));
        assert_eq!(line(&mut view), from, "row {rows}");
    }
}

#[test]
fn n_and_shift_n_step_through_the_matches_as_before() {
    let (mut view, _dir) = viewer(59);
    assert_eq!(line(&mut view), 30);
    key(&mut view, "/");
    type_in(&mut view, "short");
    key(&mut view, "enter");
    assert_eq!(line(&mut view), 31);
    key(&mut view, "n");
    assert_eq!(line(&mut view), 32);
    key(&mut view, "N");
    key(&mut view, "N");
    assert_eq!(line(&mut view), 29);
}

/// A sideways scrolled screen, with a match on the way that scrolls it
/// back.
#[test]
fn escape_gives_back_the_sideways_scroll() {
    let (mut view, _dir) = viewer(0);
    ok(&mut view, "view.wrap", json!({ "enabled": false }));
    scroll(&mut view, 17);
    ok(&mut view, "view.hscroll", json!({ "offset": 6 }));
    let before = shown(&mut view);
    for typed in ["short 49", "delta", "qqq"] {
        key(&mut view, "/");
        type_in(&mut view, typed);
        key(&mut view, "esc");
        assert_eq!(shown(&mut view), before, "/{typed}");
    }
}

/// The find and filter (`&`) prompts of a pane leave the document.
#[test]
fn the_prompts_of_a_pane_leave_the_document_where_it_is() {
    let text: String = (1..=30)
        .map(|n| format!("## Part {n}\n\n{}\n\n", "alpha beta gamma delta ".repeat(5)))
        .collect();
    for kind in ["find", "filter"] {
        let (mut view, _dir) = selecting(&text, "a.md", 60, HEIGHT);
        scroll(&mut view, 9);
        ok(&mut view, "pane.toggle", json!({ "name": "toc" }));
        ok(&mut view, "pane.focus", json!({ "name": "toc" }));
        let before = shown(&mut view);
        ok(&mut view, "prompt.open", json!({ "kind": kind }));
        ok(&mut view, "prompt.abort", json!({}));
        assert_eq!(shown(&mut view), before, "{kind}");
    }
}
