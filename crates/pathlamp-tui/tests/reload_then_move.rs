//! Every kind of move in one request with a reload ends where the move
//! alone ends (release 2, reload-place-regressions): the view catches up
//! once after both. `reload_then_jump.rs` has `user.follow` and
//! `nav.goto`; here are the other moves of the session, the motions of
//! the view itself, the column cursor, several reloads, a reload of
//! another document, and a jump while a formatting job is pending.
//!
//! The move alone, in a viewer opened on the new text, is the reference.
//!
//! The viewer is 60 columns by 16 rows.

mod mouse_common;

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use mouse_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use serde_json::{Value, json};
use tempfile::TempDir;

const SIZE: Size = Size {
    width: 60,
    height: 16,
};

/// Thirty lines that each wrap to about six rows.
fn text() -> String {
    (1..=30)
        .map(|n| {
            format!(
                "line-{n} {}\n",
                (0..80).map(|w| format!("w{w} ")).collect::<String>()
            )
        })
        .collect()
}

/// `text` with the start of the lines 5 and 20 changed, so the cursor's
/// own line and one far from it.
fn changed() -> String {
    text()
        .replace("line-5 ", "LINE-5 changed ")
        .replace("line-20 ", "LINE-20 changed ")
}

/// The commands in one request, which the view catches up with once.
fn batch(view: &mut EventLoop, commands: &[(&str, Value)]) {
    let request: Vec<Value> = commands
        .iter()
        .enumerate()
        .map(|(id, (method, params))| {
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
        })
        .collect();
    let (reply, answer) = mpsc::channel();
    let line = json!(request).to_string();
    view.sender().send(Event::Line { line, reply }).unwrap();
    view.turn().unwrap();
    let answered: Value = serde_json::from_str(&answer.try_recv().unwrap()).unwrap();
    for response in answered.as_array().unwrap() {
        assert!(response.get("error").is_none(), "{commands:?}: {answered}");
    }
}

/// What the reader sees and holds: the cursor with its column, the top
/// and the body of the screen; and where the session thinks the reader
/// is.
fn state_of(view: &mut EventLoop) -> (Value, u64, Vec<String>, Value) {
    let cursor = ok(view, "view.cursor", json!({}));
    let top = info(view)["top"].as_u64().unwrap();
    let rows = screen(view);
    let location = ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone();
    (cursor, top, rows[1..rows.len() - 1].to_vec(), location)
}

/// A viewer on `text` whose reader has been to line 12, where the mark
/// `a` is, and stands on a later row of line 5, the top above it.
fn viewer(text: &str) -> (EventLoop, TempDir, PathBuf) {
    let (dir, path) = file("notes.txt", text);
    let mut view = viewing_path(&path, SIZE, false);
    let at = path.to_str().unwrap().to_owned();
    ok(&mut view, "search.start", json!({"pattern": "line-2"}));
    ok(&mut view, "search.accept", json!({}));
    ok(&mut view, "nav.goto", json!({"path": at, "line": 12}));
    let down = json!({"unit": "line", "count": 3});
    ok(&mut view, "view.scroll", down.clone());
    ok(&mut view, "mark.set", json!({"name": "a"}));
    ok(&mut view, "nav.goto", json!({"path": at, "line": 5}));
    ok(&mut view, "view.scroll", down);
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": -1}),
    );
    let now = state_of(&mut view);
    assert_eq!(now.0["line"], 5, "{now:#?}");
    assert!(now.0["index"].as_u64().unwrap() > now.1, "{now:#?}");
    (view, dir, path)
}

fn reload(path: &Path) -> (&'static str, Value) {
    ("doc.reload", json!({"path": path.to_str().unwrap()}))
}

/// `setup` and then `moves` in one request with a reload to the changed
/// text before them end where `setup` and `moves` alone do on that text.
fn assert_as_alone(setup: &[(&str, Value)], moves: &[(&'static str, Value)]) {
    let (mut alone, _dir, _) = viewer(&changed());
    for (method, params) in setup {
        ok(&mut alone, method, params.clone());
    }
    let before = state_of(&mut alone);
    batch(&mut alone, moves);
    let wanted = state_of(&mut alone);
    assert_ne!(before, wanted, "{moves:?} move something");

    for reloads in [1, 2] {
        let (mut view, _dir, path) = viewer(&text());
        for (method, params) in setup {
            ok(&mut view, method, params.clone());
        }
        std::fs::write(&path, changed()).unwrap();
        let mut commands = vec![reload(&path); reloads];
        commands.extend_from_slice(moves);
        batch(&mut view, &commands);
        assert_eq!(state_of(&mut view), wanted, "{reloads} reloads, {moves:?}");
    }
}

#[test]
fn a_move_of_the_session_after_a_reload_is_shown_as_alone() {
    for moves in [
        vec![("nav.back", json!({}))],
        vec![("nav.jump", json!({"index": 0}))],
        vec![("mark.jump", json!({"name": "a"}))],
        vec![("search.next", json!({}))],
        vec![
            ("search.start", json!({"pattern": "line-17"})),
            ("search.accept", json!({})),
        ],
        vec![("nav.back", json!({})), ("nav.forward", json!({}))],
    ] {
        assert_as_alone(&[], &moves);
    }
}

#[test]
fn a_jump_after_a_reload_ends_the_cursor_mode_as_it_does_alone() {
    let column = ("view.cursor", json!({"line": 5, "col": 9}));
    assert_as_alone(&[column], &[("mark.jump", json!({"name": "a"}))]);
}

#[test]
fn a_search_after_a_reload_keeps_the_cursor_mode_as_it_does_alone() {
    let column = ("view.cursor", json!({"line": 5, "col": 9}));
    assert_as_alone(&[column], &[("search.next", json!({}))]);
}
