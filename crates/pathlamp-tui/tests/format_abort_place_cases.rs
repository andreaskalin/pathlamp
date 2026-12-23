//! More cases of format-and-abort-place (release 2), beside the
//! acceptance tests of `format_abort_place.rs`: what a `view.format` that
//! changes no rows still remembers, and what may come between
//! `search.start` and `search.abort` by command.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};
use tempfile::TempDir;

const SIZE: Size = Size {
    width: 30,
    height: 12,
};

/// 60 lines of three rows or so; every seventh starts with `zz`.
fn lines() -> String {
    (1..=60)
        .map(|n| {
            let tag = if n % 7 == 0 { "zz" } else { "plain" };
            format!("{tag} {n} {}\n", "word ".repeat(12))
        })
        .collect()
}

/// The screen without the status line, the top, the sideways scroll and
/// the cursor with its column.
fn place(view: &mut EventLoop) -> Value {
    let mut rows = screen(view);
    rows.pop();
    let info = info(view);
    json!([
        rows,
        info["top"],
        info["hscroll"],
        ok(view, "view.cursor", json!({}))
    ])
}

/// A viewer on [`lines`] with the cursor on row 17, inside a line, and
/// the top inside another.
fn reading(column: bool) -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewing_file("a.txt", &lines(), SIZE, false);
    if column {
        ok(&mut view, "view.column", json!({"enabled": true}));
    }
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 17}),
    );
    (view, tmp)
}

fn run(view: &mut EventLoop, commands: &[(&str, Value)]) {
    for (method, params) in commands {
        ok(view, method, params.clone());
    }
}

fn start(pattern: &str) -> (&'static str, Value) {
    ("search.start", json!({"pattern": pattern}))
}

fn abort() -> (&'static str, Value) {
    ("search.abort", json!({}))
}

fn session_pos(view: &mut EventLoop) -> Value {
    ok(view, "session.info", json!({}))["location"]["pos"].clone()
}

#[test]
fn a_format_that_changes_nothing_is_still_the_readers_choice() {
    let text = format!("[{}]\n", vec!["{\"a\":1,\"b\":2}"; 60].join(","));
    for (auto, other, chosen) in [("never", "always", false), ("always", "never", true)] {
        let (mut view, _tmp) = viewing_file("a.json", "{}\n", SIZE, false);
        let set = |value: &str| {
            (
                "config.set",
                json!({"name": "format.auto", "value": value.to_owned()}),
            )
        };
        run(&mut view, &[set(auto)]);
        let (_dir, path) = file("b.json", &text);
        run(&mut view, &[("doc.open", json!({"path": path}))]);
        assert_eq!(info(&mut view)["format"]["formatted"], chosen, "{auto}");
        run(&mut view, &[("view.format", json!({"enabled": chosen}))]);
        run(&mut view, &[set(other)]);
        assert_eq!(info(&mut view)["format"]["formatted"], chosen, "{auto}");
    }
}

#[test]
fn a_format_of_a_text_that_is_not_valid_still_says_so() {
    let (mut view, _tmp) = viewing_file("a.json", "{\"a\": 1,\n", SIZE, false);
    let format = |view: &mut EventLoop, on: bool| ok(view, "view.format", json!({"enabled": on}));
    format(&mut view, false);
    let refused = format(&mut view, true);
    assert_eq!(refused["enabled"], true);
    assert_eq!(refused["reason"], "invalid");
    assert_eq!(format(&mut view, false)["enabled"], false);
}

/// `search.abort` goes back to where the search began "exactly"
/// (`docs/commands.md`).
#[test]
fn an_abort_undoes_a_scroll_and_a_jump_within_the_document() {
    for column in [false, true] {
        for between in [
            ("view.scroll", json!({"unit": "line", "count": 40})),
            ("view.scroll", json!({"unit": "line", "count": -1})),
            ("view.goto", json!({"target": "bottom"})),
            ("search.next", json!({})),
        ] {
            let (mut view, _tmp) = reading(column);
            let before = place(&mut view);
            run(&mut view, &[start("zz 28"), between.clone(), abort()]);
            assert_eq!(place(&mut view), before, "{column} {between:?}");
        }
    }
    let (mut view, _tmp) = reading(false);
    let before = place(&mut view);
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
    let jump = ("nav.goto", json!({"path": path, "line": 50}));
    run(&mut view, &[start("zz 28"), jump, abort()]);
    assert_eq!(place(&mut view), before);
}

/// A jump leaves the cursor mode; going back does not turn it on.
#[test]
fn an_abort_after_a_jump_that_ended_the_cursor_mode_leaves_it_off() {
    let (mut view, _tmp) = reading(true);
    let before = place(&mut view);
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
    let jump = ("nav.goto", json!({"path": path, "line": 50}));
    run(&mut view, &[start("zz 28"), jump, abort()]);
    let after = place(&mut view);
    assert_eq!((&after[0], &after[1]), (&before[0], &before[1]));
    assert_eq!(after[3]["index"], before[3]["index"]);
    assert_eq!(after[3]["line"], before[3]["line"]);
    assert!(after[3]["col"].is_null(), "{}", after[3]);
}

#[test]
fn the_cursor_mode_turned_on_during_the_search_stays_on_and_agrees() {
    let (mut view, _tmp) = reading(false);
    let before = place(&mut view);
    let on = ("view.column", json!({"enabled": true}));
    run(&mut view, &[start("zz 28"), on, abort()]);
    let after = place(&mut view);
    assert_eq!(
        (&after[1], &after[3]["index"]),
        (&before[1], &before[3]["index"])
    );
    assert!(!after[3]["col"].is_null(), "{}", after[3]);
    let pos = session_pos(&mut view);
    assert_eq!(
        (&pos["line"], &pos["col"]),
        (&after[3]["line"], &after[3]["col"])
    );
}

/// The text the reader was on, on its row of the screen.
#[test]
fn an_abort_after_a_new_layout_goes_to_the_same_text() {
    for column in [false, true] {
        let (mut view, _tmp) = reading(column);
        let before = place(&mut view);
        let wrap = |on: bool| ("view.wrap", json!({"enabled": on}));
        run(&mut view, &[start("zz 28"), wrap(false), abort()]);
        assert_eq!(place(&mut view)[3]["line"], before[3]["line"]);
        run(&mut view, &[wrap(true)]);
        assert_eq!(place(&mut view), before, "{column}");
    }
}

#[test]
fn an_abort_after_a_reload_with_lines_added_above_goes_to_the_same_text() {
    for column in [false, true] {
        let (mut view, tmp) = reading(column);
        let before = place(&mut view);
        run(&mut view, &[start("zz 28")]);
        std::fs::write(tmp.path().join("a.txt"), format!("new\nnew\n{}", lines())).unwrap();
        run(&mut view, &[("doc.reload", json!({})), abort()]);
        let after = place(&mut view);
        assert_eq!(after[0], before[0], "{column}");
        let moved = |value: &Value| value["index"].as_u64().unwrap();
        assert_eq!(moved(&after[3]), moved(&before[3]) + 2, "{column}");
        assert_eq!(session_pos(&mut view)["line"], after[3]["line"]);
    }
}

/// Accepting a match at the place itself is no way back: the view stays
/// where the match was shown.
#[test]
fn a_match_accepted_where_the_search_began_stays_as_shown() {
    let (mut view, _tmp) = reading(false);
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
    run(
        &mut view,
        &[
            ("nav.goto", json!({"path": path, "line": 28})),
            ("view.scroll", json!({"unit": "line", "count": 1})),
            ("view.scroll", json!({"unit": "line", "count": -1})),
            start("zz 28"),
        ],
    );
    let shown = place(&mut view);
    run(&mut view, &[("search.accept", json!({}))]);
    assert_eq!(place(&mut view), shown);
}

/// A search begun later, from another place on the same line, goes back
/// to its own.
#[test]
fn each_search_goes_back_to_where_it_began() {
    let (mut view, _tmp) = reading(false);
    run(&mut view, &[start("zz 28"), abort()]);
    let down = ("view.scroll", json!({"unit": "half_page", "count": 1}));
    run(&mut view, &[start("zz 28"), ("search.accept", json!({}))]);
    run(&mut view, &[down]);
    let before = place(&mut view);
    run(&mut view, &[start("zz 7"), abort()]);
    assert_eq!(place(&mut view), before);
}

/// Another document shown ends the place; the search goes back to its
/// line still.
#[test]
fn an_abort_after_another_document_was_shown_goes_back_to_the_line() {
    let (mut view, tmp) = reading(false);
    let line = place(&mut view)[3]["line"].clone();
    let other = tmp.path().join("other.md");
    run(
        &mut view,
        &[
            start("zz 28"),
            ("nav.goto", json!({"path": other})),
            ("nav.back", json!({})),
            abort(),
        ],
    );
    assert_eq!(place(&mut view)[3]["line"], line);
    assert_eq!(session_pos(&mut view)["line"], line);
}

/// A step to a block near the end puts it at the top of the screen, past
/// the last full screen; a search does not fill the screen again.
#[test]
fn an_abort_keeps_a_top_past_the_last_full_screen() {
    for column in [false, true] {
        let (mut view, _tmp) = reading(column);
        let step = json!({"target": "line", "value": 60});
        run(&mut view, &[("view.goto", step)]);
        let last_full = top(&mut view);
        let block = json!({"target": "block", "direction": "prev"});
        let next = json!({"target": "block", "direction": "next"});
        run(&mut view, &[("view.goto", block), ("view.goto", next)]);
        assert!(top(&mut view) > last_full, "the premise: past it");
        let before = place(&mut view);
        run(&mut view, &[start("zz 28"), abort()]);
        assert_eq!(place(&mut view), before, "{column}");
    }
}

/// A match accepted, then a later row of its line.
#[test]
fn a_search_after_an_accepted_one_goes_back_within_the_line() {
    for next in ["nothing", "zz 7"] {
        let (mut view, _tmp) = reading(false);
        let down = ("view.scroll", json!({"unit": "line", "count": 1}));
        let accept = ("search.accept", json!({}));
        run(&mut view, &[start("zz 28"), accept, down]);
        let before = place(&mut view);
        run(&mut view, &[start(next)]);
        run(&mut view, &[abort()]);
        assert_eq!(place(&mut view), before, "{next}");
    }
}
