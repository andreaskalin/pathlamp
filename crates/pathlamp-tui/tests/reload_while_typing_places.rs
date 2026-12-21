//! A place that something other than typing gave the session is not lost
//! at a reload while a search is typed (reload-while-typing, release 2,
//! "Review before the merge": items 1 and 2).
//!
//! The fixture is the review's `a.txt`: 60 lines, some of them long, in a
//! 40-column viewer with the cursor mode on and the cursor at line 9,
//! column 50. The expected values are what `main` does (it has no typed
//! place: a reload keeps the place the session was given last).

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use serde_json::{Value, json};
use std::path::Path;

fn lines() -> String {
    (1..=60)
        .map(|n| match n % 3 {
            0 => format!("long {n} {}\n", "alpha beta gamma delta ".repeat(5)),
            1 if n % 5 == 0 => "\n".to_owned(),
            _ => format!("short {n}\n"),
        })
        .collect()
}

fn viewer(height: u16) -> (EventLoop, tempfile::TempDir, std::path::PathBuf) {
    let (dir, path) = file("a.txt", &lines());
    let mut view = viewing_path(&path, Size { width: 40, height }, true);
    ok(&mut view, "view.column", json!({ "enabled": true }));
    ok(&mut view, "view.cursor", json!({ "line": 9, "col": 50 }));
    (view, dir, path)
}

fn typed(view: &mut EventLoop, text: &str) {
    key(view, "/");
    let edit = json!({ "action": "insert", "text": text });
    ok(view, "prompt.edit", edit);
}

fn reload_with(view: &mut EventLoop, path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    ok(view, "doc.reload", json!({ "path": path }));
}

/// The cursor of the view as (line, col, top).
fn cursor_now(view: &mut EventLoop) -> (u64, u64, u64) {
    let cursor = ok(view, "view.cursor", json!({}));
    let top = ok(view, "view.info", json!({}))["top"].as_u64().unwrap();
    (
        cursor["line"].as_u64().unwrap(),
        cursor["col"].as_u64().unwrap(),
        top,
    )
}

/// The commands in one request, which the view catches up with once.
fn together(view: &mut EventLoop, commands: &[(&str, Value)]) {
    let request: Vec<Value> = (0..)
        .zip(commands)
        .map(|(id, (method, params))| {
            json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
        })
        .collect();
    let (reply, answer) = std::sync::mpsc::channel();
    let line = json!(request).to_string();
    view.sender().send(Event::Line { line, reply }).unwrap();
    view.turn().unwrap();
    let answered = answer.try_recv().unwrap();
    assert!(!answered.contains("\"error\""), "{answered}");
}

/// Item 1. A screen made lower while typing moves the cursor (its row is
/// kept on the screen: line 9 becomes line 6). A reload that changes a line
/// on the screen must not take the view back to where the search began
/// (line 9): the viewer that had the new text first, and was then made
/// lower, is at line 6, and so is `main`, which has no typed place. The top
/// is not compared: the changed text wraps to fewer rows, so a held screen
/// and one laid out in the new text first may differ by a row.
#[test]
fn a_lower_screen_then_a_reload_of_a_visible_line_keeps_the_place() {
    let changed = lines().replace("gamma", "gam");
    let lower = json!({ "width": 40, "height": 7 });

    let (mut first, _a, path) = viewer(12);
    reload_with(&mut first, &path, &changed);
    typed(&mut first, "zebra");
    ok(&mut first, "view.resize", lower.clone());
    let wanted = cursor_now(&mut first);
    assert_eq!(wanted.0, 6, "the fixture: a lower screen is at line 6");

    let (mut view, _b, path) = viewer(12);
    typed(&mut view, "zebra");
    ok(&mut view, "view.resize", lower);
    assert_eq!(cursor_now(&mut view).0, 6, "the fixture: line 6 before");
    reload_with(&mut view, &path, &changed);
    let after = cursor_now(&mut view);
    assert_eq!(after.0, wanted.0, "the line: {after:?}, not back at 9");
}

/// Item 2a. `nav.goto` and then `doc.reload` in one request, while a
/// search is typed and the history keeps its length (it was at the third of
/// three entries, so the goto replaces the last): the goto gave the session
/// line 20, and `main` stays there after the reload; the typed place
/// (line 3) must not take it back.
#[test]
fn a_goto_and_a_reload_in_one_request_while_typing_keep_the_goto() {
    let (mut view, _dir, path) = viewer(12);
    let goto = |line: u32| ("nav.goto", json!({ "path": path, "line": line }));
    for (method, params) in [goto(3), goto(10)] {
        ok(&mut view, method, params);
    }
    ok(&mut view, "view.cursor", json!({ "line": 3, "col": 1 }));
    typed(&mut view, "qqq");
    std::fs::write(&path, format!("{}tail\n", lines())).unwrap();
    let read = ("doc.reload", json!({ "path": path }));
    together(&mut view, &[goto(20), read]);
    let (line, col, _) = cursor_now(&mut view);
    assert_eq!((line, col), (20, 1), "main stays at the goto");
    let session = ok(&mut view, "session.info", json!({}));
    assert_eq!(session["location"]["pos"]["line"], json!(20));
}

/// Item 2b. `search.next` while typing moves the session on to a match
/// (the second `short 4x` line after the first, line 44) while the cursor
/// of the prompt stays at the typed one. A reload that takes the typed
/// match away leaves the session at that place in `main`: line 44.
#[test]
fn a_search_next_while_typing_then_a_reload_keeps_the_place_it_gave() {
    let (mut view, _dir, path) = viewer(12);
    typed(&mut view, "short 4");
    ok(&mut view, "search.next", json!({}));
    ok(&mut view, "search.next", json!({}));
    let session = ok(&mut view, "session.info", json!({}));
    assert_eq!(session["location"]["pos"]["line"], json!(44), "fixture");
    reload_with(&mut view, &path, &lines().replace("short 41", "shirt 41"));
    let (line, col, _) = cursor_now(&mut view);
    assert_eq!((line, col), (44, 1), "main: the place search.next gave");
}

/// Item 2b, the other reload of the review: a nearer match appears (line
/// 11 becomes `short 41 near`) and the place is still the one
/// `search.next` gave, line 46, as in `main`.
#[test]
fn a_search_next_while_typing_then_a_nearer_match_keeps_the_place_it_gave() {
    let (mut view, _dir, path) = viewer(12);
    typed(&mut view, "short 4");
    for _ in 0..3 {
        ok(&mut view, "search.next", json!({}));
    }
    let session = ok(&mut view, "session.info", json!({}));
    assert_eq!(session["location"]["pos"]["line"], json!(46), "fixture");
    let near = lines().replacen("short 11\n", "short 41 near\n", 1);
    reload_with(&mut view, &path, &near);
    let (line, col, _) = cursor_now(&mut view);
    assert_eq!((line, col), (46, 1), "main: the place search.next gave");
}

/// Item 2c. `doc.open` of the current file while typing puts the session
/// at the start of the file (line 1). A reload that removes the typed match
/// leaves the cursor there in `main`, not at the line the typed pattern
/// found.
#[test]
fn a_doc_open_of_the_same_file_while_typing_then_a_reload_keeps_the_start() {
    let (mut view, _dir, path) = viewer(12);
    typed(&mut view, "short 4");
    ok(&mut view, "doc.open", json!({ "path": path }));
    reload_with(&mut view, &path, &lines().replace("short 41", "shirt 41"));
    let (line, col, top) = cursor_now(&mut view);
    assert_eq!((line, col, top), (1, 1, 0), "main: where doc.open put it");
}

fn viewer_at(line: u64, col: u64) -> (EventLoop, tempfile::TempDir, std::path::PathBuf) {
    let (mut view, dir, path) = viewer(12);
    ok(
        &mut view,
        "view.cursor",
        json!({ "line": line, "col": col }),
    );
    (view, dir, path)
}

/// The cursor's line, and whether its row is on the screen (the body rows
/// are all but the status row).
fn line_and_shown(view: &mut EventLoop, height: u64) -> (u64, bool) {
    let cursor = ok(view, "view.cursor", json!({}));
    let top = ok(view, "view.info", json!({}))["top"].as_u64().unwrap();
    let row = cursor["index"].as_u64().unwrap();
    (
        cursor["line"].as_u64().unwrap(),
        (top..top + height - 1).contains(&row),
    )
}

/// Finding 1 of the review of the implementation. A resize that changes the
/// width and the height together is no motion by the reader: the cursor
/// stays on its line, as in `main`, and its row is on the screen. The sizes
/// are narrower and lower, narrower and lower and back, wider and lower.
fn resized_then_reloaded(pattern: &str, line: u64, col: u64, sizes: &[(u16, u16)]) {
    let changed = lines().replace("gamma", "gam");
    let (mut view, _dir, path) = viewer_at(line, col);
    key(&mut view, "/");
    if !pattern.is_empty() {
        let edit = json!({ "action": "insert", "text": pattern });
        ok(&mut view, "prompt.edit", edit);
    }
    for (width, height) in sizes {
        let size = json!({ "width": width, "height": height });
        ok(&mut view, "view.resize", size);
    }
    let height = u64::from(sizes.last().unwrap().1);
    reload_with(&mut view, &path, &changed);
    let (at, shown) = line_and_shown(&mut view, height);
    assert_eq!(at, line, "/{pattern} {sizes:?}: the line, as in main");
    assert!(
        shown,
        "/{pattern} {sizes:?}: the cursor's row is on the screen"
    );
}

#[test]
fn narrower_and_lower_then_a_reload_keeps_the_cursor_on_its_line() {
    resized_then_reloaded("zebra", 9, 50, &[(30, 7)]);
}

#[test]
fn narrower_and_lower_and_back_then_a_reload_keeps_the_cursor_on_its_line() {
    resized_then_reloaded("", 37, 59, &[(30, 7), (40, 12)]);
}

#[test]
fn wider_and_lower_then_a_reload_keeps_the_cursor_on_its_line() {
    resized_then_reloaded("zebra", 9, 50, &[(50, 7)]);
}

/// Finding 2. A horizontal scroll by the reader while typing (no match) is
/// the reader's own motion: a reload that changes the lines around the
/// cursor keeps it, as `main` does.
#[test]
fn a_horizontal_scroll_while_typing_survives_a_reload_of_changed_lines() {
    let (mut view, _dir, path) = viewer(12);
    typed(&mut view, "words");
    ok(&mut view, "view.hscroll", json!({ "count": 5 }));
    let hscroll = |view: &mut EventLoop| ok(view, "view.info", json!({}))["hscroll"].clone();
    assert_eq!(hscroll(&mut view), json!(5), "the fixture");
    reload_with(&mut view, &path, &lines().replace("gamma", "gam"));
    assert_eq!(hscroll(&mut view), json!(5), "main keeps the scroll");
}
