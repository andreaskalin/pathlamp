//! Where Enter on an empty search line starts from, and what it leaves
//! when it has nothing to go to (`search_empty_line.rs` has the rest).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::{here, place};
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Forty lines, `needle` twice on line 15 and once on 5, 25 and 35.
fn text() -> String {
    (1..=40)
        .map(|n| match n {
            15 => "row 15 needle needle\n".to_owned(),
            5 | 25 | 35 => format!("row {n} needle\n"),
            _ => format!("row {n}\n"),
        })
        .collect()
}

const TABLE: &str = "\
# Title

| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc |
|---|---|---|
| row1-aaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc |

after the table
";

fn search(view: &mut EventLoop, how: &str, pattern: &str) {
    key(view, how);
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": pattern }),
    );
    key(view, "enter");
}

fn repeat(view: &mut EventLoop, how: &str) {
    key(view, how);
    key(view, "enter");
}

fn at(view: &mut EventLoop) -> (u64, u64) {
    let pos = ok(view, "session.info", json!({}))["location"]["pos"].clone();
    (pos["line"].as_u64().unwrap(), pos["col"].as_u64().unwrap())
}

/// The document's rows, without the breadcrumbs and the status line, the
/// cursor, the session's place and the history.
fn shown(view: &mut EventLoop) -> Value {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    let cursor = ok(view, "view.cursor", json!({}));
    let place = ok(view, "session.info", json!({}))["location"].clone();
    json!([rows, cursor, place, ok(view, "nav.history", json!({}))])
}

/// Opens the prompt `how` and has `prompt.accept` refuse its empty line:
/// the kind of the error, which `search.next` gives too.
fn refused(view: &mut EventLoop, how: &str) -> Value {
    key(view, how);
    let error = dispatch(view, "prompt.accept", json!({})).unwrap_err();
    let of_next = dispatch(view, "search.next", json!({})).unwrap_err();
    assert_eq!(error, of_next, "{how}");
    assert!(dispatch(view, "prompt.abort", json!({})).is_err(), "{how}");
    error["message"].clone()
}

#[test]
fn an_empty_line_goes_on_from_the_match_the_reader_is_at() {
    let (mut view, _dir) = selecting_wide(&text(), "a.txt");
    search(&mut view, "/", "needle");
    assert_eq!(at(&mut view), (5, 7));

    let mut places = Vec::new();
    for how in ["/", "/", "/", "?", "?", "?"] {
        repeat(&mut view, how);
        places.push(at(&mut view));
    }

    assert_eq!(
        places,
        [(15, 8), (15, 15), (25, 8), (15, 15), (15, 8), (5, 7)]
    );
}

#[test]
fn an_empty_line_with_nothing_to_repeat_leaves_the_cursor_mode_as_it_was() {
    for how in ["/", "?"] {
        let (mut view, _dir) = selecting_wide(&text(), "a.txt");
        place(&mut view, 22, 3);
        let before = shown(&mut view);

        refused(&mut view, how);

        assert_eq!(shown(&mut view), before, "{how}");
        assert_eq!(here(&mut view), (22, 3), "{how}");
    }
}

#[test]
fn an_empty_line_with_nothing_to_repeat_leaves_the_record_view_as_it_was() {
    let (mut view, _dir): (EventLoop, TempDir) = selecting(TABLE, "a.md", 40, 12);
    ok(&mut view, "view.cursor", json!({ "line": 5 }));
    ok(&mut view, "view.record", json!({ "enabled": true }));
    let before = shown(&mut view);

    refused(&mut view, "/");

    assert_eq!(shown(&mut view), before);
}

#[test]
fn a_pattern_that_no_longer_matches_moves_nothing_and_keeps_the_direction() {
    let (mut view, dir) = selecting_wide(&text(), "a.txt");
    search(&mut view, "/", "needle");
    let path = dir.path().join("a.txt");
    std::fs::write(&path, text().replace("needle", "thread")).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    place(&mut view, 22, 3);
    let before = shown(&mut view);

    let said = refused(&mut view, "?");

    assert_eq!(said, "the pattern has no match");
    assert_eq!(shown(&mut view), before);
    std::fs::write(&path, text()).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    ok(&mut view, "search.next", json!({}));
    assert_eq!(at(&mut view), (25, 8), "n still goes forward");
}
