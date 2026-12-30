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
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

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
        vec![
            ("nav.back", json!({})),
            ("nav.back", json!({})),
            ("nav.forward", json!({})),
        ],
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

/// The motions of the view itself. (The column is on a line that does
/// not change: a reload finds a changed line again by its number, and
/// the column at its start.)
fn motions() -> Vec<(&'static str, Value)> {
    vec![
        ("view.goto", json!({"target": "line", "value": 20})),
        ("view.goto", json!({"target": "bottom"})),
        ("view.cursor", json!({"line": 7})),
        ("view.cursor", json!({"line": 21, "col": 30})),
        ("view.scroll", json!({"unit": "page", "count": 2})),
        ("view.hscroll", json!({"count": 5})),
    ]
}

#[test]
fn a_motion_of_the_view_after_a_reload_is_shown_as_alone() {
    for motion in motions() {
        assert_as_alone(&[], &[motion]);
    }
}

#[test]
fn a_motion_of_the_view_before_a_reload_in_one_request_is_kept_by_it() {
    for motion in motions() {
        let (mut alone, _dir, _) = viewer(&changed());
        batch(&mut alone, std::slice::from_ref(&motion));
        let wanted = state_of(&mut alone);
        let (mut view, _dir, path) = viewer(&text());
        std::fs::write(&path, changed()).unwrap();
        batch(&mut view, &[motion.clone(), reload(&path)]);
        assert_eq!(state_of(&mut view), wanted, "{motion:?}");
        // The session was told, so the next reload keeps it too.
        batch(&mut view, &[reload(&path)]);
        assert_eq!(state_of(&mut view), wanted, "{motion:?}, reloaded again");
    }
}

/// A line number is one of the text the reload brought, as in two
/// requests.
#[test]
fn a_motion_of_the_view_after_a_reload_counts_lines_in_the_new_text() {
    let goto = ("view.goto", json!({"target": "line", "value": 20}));
    let inserted = format!("new one\nnew two\n{}", text());
    let run = |together: bool| {
        let (mut view, _dir, path) = viewer(&text());
        std::fs::write(&path, &inserted).unwrap();
        if together {
            batch(&mut view, &[reload(&path), goto.clone()]);
        } else {
            batch(&mut view, &[reload(&path)]);
            batch(&mut view, std::slice::from_ref(&goto));
        }
        state_of(&mut view)
    };
    let now = run(true);
    assert_eq!(now.0["line"], 20, "{now:#?}");
    assert_eq!(now, run(false));
}

#[test]
fn a_jump_wins_over_a_motion_of_the_view_before_it() {
    let (_, _dir, path) = viewer(&text());
    let mut view = viewing_path(&path, SIZE, false);
    std::fs::write(&path, changed()).unwrap();
    let at = path.to_str().unwrap();
    batch(
        &mut view,
        &[
            ("view.goto", json!({"target": "line", "value": 20})),
            ("nav.goto", json!({"path": at, "line": 9})),
            reload(&path),
        ],
    );
    let now = state_of(&mut view);
    assert_eq!(now.0["line"], 9, "{now:#?}");
    assert!(now.2[0].starts_with("line-9 "), "{now:#?}");
}

#[test]
fn a_search_after_a_reload_to_a_match_on_the_screen_keeps_the_screen() {
    let setup = [
        ("search.start", json!({"pattern": "line-6"})),
        ("search.accept", json!({})),
        ("view.goto", json!({"target": "line", "value": 5})),
        ("view.cursor", json!({"line": 5, "col": 9})),
    ];
    assert_as_alone(&setup, &[("search.next", json!({}))]);
}

/// The gate a formatting job waits at before it makes its plan: open
/// until a test closes it.
#[derive(Clone)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn set(&self, open: bool) {
        *self.0.0.lock().unwrap() = open;
        self.0.1.notify_all();
    }

    fn wait(&self) {
        let mut open = self.0.0.lock().unwrap();
        while !*open {
            open = self.0.1.wait(open).unwrap();
        }
    }
}

fn wait_formatted(view: &mut EventLoop) {
    let waiting = Instant::now();
    while info(view)["format"]["formatted"] != json!(true) {
        assert!(
            waiting.elapsed() < Duration::from_secs(60),
            "the view never switched: {}",
            info(view)
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A large JSON file shown formatted, one record to a source line, with
/// the cursor on the third row of line 900's record and that row at the
/// top. As written the record is one row, so after a reload the cursor
/// stands on it, at the top: where a jump to the line goes.
fn formatted_inside_a_record() -> (EventLoop, TempDir, PathBuf, Gate) {
    let records: Vec<String> = (1..=8000)
        .map(|n| format!("{{\"seq\":{n},\"event\":\"record-{n}\",\"end\":1}}"))
        .collect();
    let text = format!("[\n{}\n]\n", records.join(",\n"));
    assert!(text.len() > 256 * 1024, "the file needs a job");
    let (dir, path) = file("big.json", &text);
    let mut view = viewing_path(&path, SIZE, false);
    let gate = Gate(Arc::new((Mutex::new(true), Condvar::new())));
    let at = gate.clone();
    view.session_mut().hold_formatting(move || at.wait());
    ok(&mut view, "view.format", json!({"enabled": true}));
    wait_formatted(&mut view);
    ok(
        &mut view,
        "nav.goto",
        json!({"path": path.to_str().unwrap(), "line": 900, "col": 14}),
    );
    let top = state_of(&mut view).2[0].clone();
    assert!(top.starts_with("    \"event\""), "{top}");
    (view, dir, path, gate)
}

/// The moves to the line the cursor is on.
fn to_the_line(path: &Path) -> Vec<(&'static str, Value)> {
    let at = path.to_str().unwrap();
    vec![
        ("nav.goto", json!({"path": at, "line": 900})),
        ("view.goto", json!({"target": "line", "value": 900})),
    ]
}

/// The view shows the rows with the cursor on the first of line 900's.
fn assert_on_the_first_row(view: &mut EventLoop, what: &str) {
    wait_formatted(view);
    let now = state_of(view);
    assert_eq!(now.0["line"], 900, "{what}: {now:#?}");
    let on_screen = now.0["index"].as_u64().unwrap() - now.1;
    let row = &now.2[usize::try_from(on_screen).unwrap()];
    assert!(row.starts_with("  {"), "{what}: {now:#?}");
}

#[test]
fn a_jump_to_the_place_the_view_stands_at_ends_the_place_held_for_the_plan() {
    for index in 0..2 {
        let (mut view, _dir, path, gate) = formatted_inside_a_record();
        let jump = to_the_line(&path)[index].clone();
        gate.set(false);
        ok(&mut view, "doc.reload", reload(&path).1);
        read_whole(&mut view);
        assert_eq!(info(&mut view)["format"]["reason"], json!("pending"));
        let before = state_of(&mut view);
        ok(&mut view, jump.0, jump.1.clone());
        assert_eq!(state_of(&mut view), before, "{jump:?} moves nothing");
        gate.set(true);
        assert_on_the_first_row(&mut view, &format!("{jump:?}"));
    }
}

#[test]
fn a_reload_and_a_jump_in_one_request_hold_no_place_for_the_plan() {
    for index in 0..2 {
        let (mut view, _dir, path, gate) = formatted_inside_a_record();
        let jump = to_the_line(&path)[index].clone();
        gate.set(false);
        batch(&mut view, &[reload(&path), jump.clone()]);
        read_whole(&mut view);
        assert_eq!(info(&mut view)["format"]["reason"], json!("pending"));
        gate.set(true);
        assert_on_the_first_row(&mut view, &format!("{jump:?}"));
    }
}

/// The second line of a paragraph joined into one row starts no row of
/// its own, and in the last paragraph no row starts after it either.
#[test]
fn a_reload_with_the_cursor_on_a_joined_line_of_the_last_paragraph_stays_there() {
    let text: Vec<String> = (1..=40)
        .map(|n| format!("para{n} alpha\nsecond{n} beta\n"))
        .collect();
    let (_dir, path) = file("notes.md", &text.join("\n"));
    let mut view = viewing_path(&path, SIZE, false);
    ok(
        &mut view,
        "search.start",
        json!({"pattern": "second40", "direction": "forward"}),
    );
    ok(&mut view, "search.accept", json!({}));
    let before = state_of(&mut view);
    assert_eq!(before.0["line"], 119, "{before:#?}");
    ok(&mut view, "doc.reload", reload(&path).1);
    assert_eq!(state_of(&mut view), before);
}

#[test]
fn a_reload_of_a_document_that_is_not_shown_moves_nothing() {
    let (mut view, dir, path) = viewer(&text());
    let other = dir.path().join("other.md");
    ok(
        &mut view,
        "doc.open",
        json!({"path": other.to_str().unwrap()}),
    );
    ok(
        &mut view,
        "nav.goto",
        json!({"path": path.to_str().unwrap(), "line": 5}),
    );
    ok(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 3}),
    );
    let before = state_of(&mut view);
    std::fs::write(&other, "new\n\n# Other\n").unwrap();
    batch(&mut view, &[reload(&other)]);
    assert_eq!(state_of(&mut view), before);
    batch(
        &mut view,
        &[
            reload(&other),
            ("view.goto", json!({"target": "line", "value": 20})),
        ],
    );
    assert_eq!(state_of(&mut view).0["line"], 20);
}
