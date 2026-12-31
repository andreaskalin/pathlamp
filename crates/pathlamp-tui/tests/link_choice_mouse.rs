//! The choice of a link and the mouse: the wheel leaves it, a click ends
//! it.

mod mouse_common;
mod no_watch;

use mouse_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// A link on the first row, and two screens of text below it.
const TEXT: &str =
    "[a](other.md)\n\nplain\n\n[b](third.md)\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n\np7\n";

fn choose(view: &mut EventLoop) {
    ok(
        view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
}

#[track_caller]
fn none_chosen(view: &mut EventLoop) {
    let error = dispatch(view, "view.follow", json!({})).expect_err("no link is chosen");
    assert_eq!(error["data"]["kind"], "view.no_link", "{error}");
}

#[test]
fn the_wheel_over_the_document_leaves_the_choice() {
    let (mut view, _tmp) = viewing(TEXT, 40, 10);
    choose(&mut view);
    for down in [true, false] {
        for _ in 0..5 {
            wheel(&mut view, down, 5, 4);
        }
        assert_eq!(info(&mut view)["top"] != 0, down, "premise: it scrolled");
    }
    ok(&mut view, "view.follow", json!({}));
    assert!(screen(&mut view).join("\n").contains("body of other"));
}

/// The pane's cursor goes on by the wheel; the entry chosen stays it.
#[test]
fn the_wheel_over_the_focused_directory_pane_leaves_the_choice() {
    let (mut view, _tmp) = viewing(TEXT, 80, 10);
    ok(&mut view, "pane.open", json!({"name": "dir"}));
    ok(&mut view, "view.goto", json!({"target": "top"}));
    choose(&mut view);
    let cursor = |view: &mut EventLoop| ok(view, "view.cursor", json!({}))["index"].clone();
    let chosen = cursor(&mut view);
    wheel(&mut view, true, 3, 4);
    assert_ne!(
        cursor(&mut view),
        chosen,
        "premise: the pane's cursor moved"
    );
    ok(&mut view, "view.follow", json!({}));
    let shown = screen(&mut view).join("\n");
    assert!(shown.contains("plain"), "doc.md is first: {shown}");
}

#[test]
fn a_click_on_text_ends_the_choice() {
    let (mut view, _tmp) = viewing(TEXT, 40, 10);
    choose(&mut view);
    let (col, row) = cell_of(&mut view, "plain", 1);
    click(&mut view, col, row);
    none_chosen(&mut view);
}

/// It moves nothing.
#[test]
fn a_click_that_only_ends_a_selection_leaves_the_choice() {
    let (mut view, _tmp) = viewing(TEXT, 40, 10);
    view.sender()
        .send(pathlamp_tui::Event::Focus {
            gained: true,
            at: None,
        })
        .unwrap();
    view.turn().unwrap();
    ok(
        &mut view,
        "sel.set",
        json!({"range": {"start": {"line": 3, "col": 1}, "end": {"line": 3, "col": 3}}}),
    );
    choose(&mut view);
    let (col, row) = cell_of(&mut view, "plain", 4);
    click(&mut view, col, row);
    dispatch(&mut view, "sel.get", json!({})).expect_err("premise: the selection ended");
    ok(&mut view, "view.follow", json!({}));
}
