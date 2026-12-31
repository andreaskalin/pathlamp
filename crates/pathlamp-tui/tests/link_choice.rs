//! The choice of a link made with `view.goto target=link`: what ends it
//! and what leaves it, by the commands.

mod less_links_common;
mod no_watch;

use less_links_common::*;
use serde_json::json;

/// `view.follow` finds nothing chosen: it has nothing to follow in a
/// document.
#[track_caller]
fn none_chosen(view: &mut pathlamp_tui::EventLoop) {
    let error = dispatch(view, "view.follow", json!({})).expect_err("no link is chosen");
    assert_eq!(error["data"]["kind"], "view.no_link", "{error}");
}

#[test]
fn clear_link_ends_the_choice_and_is_no_error_without_one() {
    let (mut view, _tmp) = less(THREE);
    ok(&mut view, "view.clear_link", json!({}));
    select_link(&mut view);
    ok(&mut view, "view.clear_link", json!({}));
    none_chosen(&mut view);
}

/// Rows to move over, with links on the first screen.
const LONG: &str =
    "# One\n\n[a](a.md)\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n\n# Two\n\np7\n\np8\n\np9\n";

#[test]
fn a_motion_ends_the_choice_also_one_that_moves_nothing() {
    for (method, params) in [
        ("view.scroll", json!({"unit": "line"})),
        ("view.scroll", json!({"unit": "line", "count": -1})),
        ("view.scroll", json!({"unit": "page"})),
        ("view.scroll", json!({"unit": "line", "count": 0})),
        ("view.goto", json!({"target": "top"})),
        ("view.goto", json!({"target": "bottom"})),
        ("view.goto", json!({"target": "line", "value": 1})),
        ("view.goto", json!({"target": "percent", "value": 50})),
        (
            "view.goto",
            json!({"target": "heading", "direction": "next"}),
        ),
        ("view.goto", json!({"target": "block", "direction": "next"})),
        ("view.goto", json!({"target": "hunk", "direction": "next"})),
        ("view.goto", json!({"target": "char", "direction": "next"})),
        ("view.goto", json!({"target": "word", "direction": "next"})),
        (
            "view.goto",
            json!({"target": "word_end", "direction": "next"}),
        ),
        ("view.goto", json!({"target": "row", "direction": "next"})),
        ("view.goto", json!({"target": "line_start"})),
        ("view.goto", json!({"target": "line_end"})),
        (
            "view.goto",
            json!({"target": "find", "direction": "next", "value": "p"}),
        ),
        (
            "view.goto",
            json!({"target": "till", "direction": "next", "value": "p"}),
        ),
        (
            "view.goto",
            json!({"target": "result", "direction": "next"}),
        ),
        ("view.cursor", json!({"line": 3})),
        ("view.cursor", json!({"index": 0})),
        ("view.cursor", json!({"col": 2})),
        ("view.record_step", json!({"count": 1})),
    ] {
        let (mut view, _tmp) = less(LONG);
        if [
            "char",
            "word",
            "word_end",
            "row",
            "line_start",
            "line_end",
            "find",
            "till",
        ]
        .contains(&params["target"].as_str().unwrap_or_default())
            || params.get("col").is_some()
        {
            ok(&mut view, "view.column", json!({"enabled": true}));
        }
        select_link(&mut view);
        // A hunk and a result are not there to go to.
        let _ = dispatch(&mut view, method, params.clone());
        let error = dispatch(&mut view, "view.follow", json!({}));
        assert!(error.is_err(), "{method} {params}: {error:?}");
    }
}

#[test]
fn what_only_scrolls_or_only_asks_leaves_the_choice() {
    for (method, params) in [
        (
            "view.scroll",
            json!({"unit": "line", "keep_selection": true}),
        ),
        ("view.hscroll", json!({"count": 1})),
        ("view.cursor", json!({})),
        ("view.info", json!({})),
    ] {
        let (mut view, _tmp) = less(LONG);
        select_link(&mut view);
        ok(&mut view, method, params.clone());
        ok(&mut view, "view.follow", json!({}));
        assert_eq!(current(&mut view), "a.md", "{method} {params}");
    }
}

#[test]
fn a_jump_ends_the_choice() {
    for (method, params) in [
        ("search.next", json!({})),
        ("mark.jump", json!({"name": "m"})),
        ("nav.goto", json!({"path": "start.md", "line": 3})),
    ] {
        let (mut view, _tmp) = less(LONG);
        ok(&mut view, "mark.set", json!({"name": "m"}));
        ok(&mut view, "search.start", json!({"pattern": "p1"}));
        ok(&mut view, "search.accept", json!({}));
        select_link(&mut view);
        ok(&mut view, method, params);
        none_chosen(&mut view);
    }
}

#[test]
fn a_followed_link_and_back_leave_nothing_chosen() {
    let (mut view, _tmp) = less(THREE);
    select_link(&mut view);
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(current(&mut view), "a.md");
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(current(&mut view), "start.md");
    none_chosen(&mut view);
}

#[test]
fn search_clear_ends_the_choice() {
    let (mut view, _tmp) = less(THREE);
    select_link(&mut view);
    ok(&mut view, "search.clear", json!({}));
    none_chosen(&mut view);
}

// ----- lists: after moving on, the entry the reader is on opens

/// `target=link`, then the cursor on layout row `row`, then `view.follow`.
fn choose_move_follow(view: &mut pathlamp_tui::EventLoop, row: u64) {
    select_link(view);
    ok(view, "view.cursor", json!({ "index": row }));
    ok(view, "view.follow", json!({}));
}

#[test]
fn in_a_list_the_entry_at_the_cursor_opens_after_moving_on() {
    let (mut view, _tmp) = filtered("less");
    choose_move_follow(&mut view, 1);
    assert_eq!(at(&mut view), ("lines.txt".to_owned(), 3));
}

#[test]
fn in_a_directory_the_entry_at_the_cursor_opens_after_moving_on() {
    let (mut view, _tmp) = listing("less");
    choose_move_follow(&mut view, 1);
    assert_eq!(current(&mut view), "n.md");
}

/// An image opens nothing, so the reader has not moved.
#[test]
fn a_hint_that_opens_nothing_puts_back_the_choice_before() {
    let (mut view, tmp) = less("[a](a.md)\n\n[b](b.png)\n");
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01";
    std::fs::write(tmp.path().join("b.png"), png).unwrap();
    select_link(&mut view);
    let shown = ok(&mut view, "hints.show", json!({}));
    let label = shown["labels"][1]["label"].as_str().unwrap().to_owned();
    for typed in label.chars() {
        let followed = ok(&mut view, "hints.type", json!({"key": typed.to_string()}));
        assert_eq!(followed["kind"], "image", "the premise");
    }
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(current(&mut view), "a.md");
}
