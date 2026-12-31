//! The choice of a link and the mouse: the wheel leaves it, a click ends
//! it.

mod mouse_common;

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
    let entry = cursor(&mut view);
    ok(&mut view, "view.follow", json!({}));
    let shown = screen(&mut view).join("\n");
    assert!(shown.contains("plain"), "doc.md is first: {shown}");
    // By its key the pane opens the entry its cursor is on.
    let (mut view, _tmp) = viewing(TEXT, 80, 10);
    ok(&mut view, "pane.open", json!({"name": "dir"}));
    ok(&mut view, "view.goto", json!({"target": "top"}));
    choose(&mut view);
    wheel(&mut view, true, 3, 4);
    assert_eq!(cursor(&mut view), entry, "premise: as above");
    key(&mut view, "enter");
    let shown = screen(&mut view).join("\n");
    assert!(shown.contains("body of other"), "{shown}");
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

/// The wheel leaves the choice and, with a selection, the place of the
/// cursor. To follow is no motion, so nothing goes back to that place in a
/// document: with the link off the screen there is nothing to follow, and
/// wheeled back it is the one chosen, also after what asked at the place.
#[test]
fn after_the_wheel_the_chosen_link_is_followed_when_it_is_on_the_screen() {
    for (column, ask) in [
        (false, None),
        (true, None),
        (true, Some(("sel.yank", json!({"target": "line"})))),
    ] {
        let (mut view, _tmp) = viewing(TEXT, 40, 10);
        ok(&mut view, "view.column", json!({"enabled": column}));
        ok(&mut view, "sel.start", json!({"mode": "line"}));
        choose(&mut view);
        let turn = |view: &mut EventLoop, down: bool| {
            for _ in 0..8 {
                wheel(view, down, 5, 4);
            }
        };
        turn(&mut view, true);
        assert_ne!(info(&mut view)["top"], 0, "premise: scrolled away");
        if let Some((method, params)) = &ask {
            let _ = dispatch(&mut view, method, params.clone());
        }
        none_chosen(&mut view);
        turn(&mut view, false);
        dispatch(&mut view, "view.follow", json!({}))
            .unwrap_or_else(|error| panic!("{column} {ask:?}: {error}"));
        let shown = screen(&mut view).join("\n");
        assert!(shown.contains("body of other"), "{column} {ask:?}: {shown}");
    }
}

/// In a list the follow goes back to the place the wheel left, and takes
/// the entry chosen if it is on the screen there, else the entry of the
/// cursor at that place.
#[test]
fn in_a_list_following_after_the_wheel_goes_back_and_keeps_the_choice() {
    let text: String = (1..=40).map(|n| format!("x{n}\n")).collect();
    for (column, chosen_entries, line) in [(false, 3, 3), (true, 3, 3), (true, 0, 1)] {
        let (mut view, _tmp) = viewing(&text, 40, 10);
        let pattern = json!({"pattern": "x", "mode": "regex"});
        ok(&mut view, "search.filter_lines", pattern);
        ok(&mut view, "view.column", json!({"enabled": column}));
        ok(&mut view, "sel.start", json!({"mode": "line"}));
        for _ in 0..chosen_entries {
            choose(&mut view);
        }
        for _ in 0..20 {
            wheel(&mut view, true, 5, 4);
        }
        assert_ne!(info(&mut view)["top"], 0, "premise: scrolled away");
        dispatch(&mut view, "view.follow", json!({}))
            .unwrap_or_else(|error| panic!("{column} {chosen_entries}: {error}"));
        let at = ok(&mut view, "session.info", json!({}))["location"]["pos"]["line"].clone();
        assert_eq!(at, line, "{column} {chosen_entries}");
    }
}
