//! The history pane after a file was opened with `doc.open`, which is a
//! jump and adds a history entry (P102): Enter (`pane.pick`) goes to the
//! entry the pane's cursor is on, its file at its place, whatever the
//! document shown was.
//!
//! The viewer is 80 columns by 15 rows. The history is `f1.txt` ..
//! `f5.txt` of sixty lines, oldest first, each left with its cursor on
//! line `10 * n`; the session is at the last. `g.txt` is a sixth file that
//! is in no history entry.

mod no_watch;

use std::path::PathBuf;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

struct Fixture {
    view: EventLoop,
    paths: Vec<PathBuf>,
    other: PathBuf,
    dir: PathBuf,
    _tmp: tempfile::TempDir,
}

fn viewing() -> Fixture {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-history-stale-")
        .tempdir()
        .unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let text: String = (1..=60).map(|n| format!("row {n}\n")).collect();
    let paths: Vec<PathBuf> = (1..=5)
        .map(|n| {
            let path = dir.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path
        })
        .collect();
    let other = dir.join("g.txt");
    std::fs::write(&other, &text).unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 80,
        height: 15,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(paths[0].to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    for (n, path) in paths.iter().enumerate() {
        let line = 10 * (n + 1);
        if n > 0 {
            ok(&mut view, "nav.goto", json!({"path": path, "line": line}));
        }
        ok(
            &mut view,
            "nav.update",
            json!({"line": line, "top_line": line - 1}),
        );
    }
    Fixture {
        view,
        paths,
        other,
        dir,
        _tmp: tmp,
    }
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn feed(view: &mut EventLoop, keys: &str) -> Vec<String> {
    let result = ok(view, "keys.feed", json!({ "keys": keys }));
    result["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The file and line the session shows.
fn shown(view: &mut EventLoop) -> (String, u64) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

/// The entries of the history as (path, line), and the index it is at.
fn history(view: &mut EventLoop) -> (Vec<(String, u64)>, u64) {
    let list = ok(view, "nav.history", json!({}));
    let entries = list["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["location"]["path"].as_str().unwrap().to_owned(),
                e["location"]["pos"]["line"].as_u64().unwrap(),
            )
        })
        .collect();
    (entries, list["index"].as_u64().unwrap())
}

fn named(path: &std::path::Path, line: u64) -> (String, u64) {
    (path.to_str().unwrap().to_owned(), line)
}

/// Opens the history pane, focused, with its cursor on `entry`.
fn pane_on(view: &mut EventLoop, entry: i64) {
    ok(view, "pane.toggle", json!({"name": "history"}));
    ok(view, "pane.focus", json!({"name": "history"}));
    ok(view, "pane.move", json!({"index": entry}));
}

/// Enter in the pane: the entry the cursor is on must be what is shown.
fn enter_shows(view: &mut EventLoop, entry: usize, listed: (String, u64)) {
    assert_eq!(feed(view, "enter"), ["pane.pick"]);
    assert_eq!(
        shown(view),
        listed,
        "the entry {entry} as the pane listed it"
    );
    assert_eq!(
        history(view).1,
        entry as u64,
        "the history is at that entry"
    );
    let info = ok(view, "view.info", json!({}));
    assert_eq!(info["cursor"], listed.1, "the cursor is at its line");
    if listed.0.ends_with(".txt") {
        assert!(
            screen(view).iter().any(|row| row.contains("row")),
            "the document shows"
        );
    }
}

/// Enter on each entry of the history in turn shows that entry.
fn enter_on_each_entry(view: &mut EventLoop) {
    let count = history(view).0.len();
    ok(view, "pane.open", json!({"name": "history"}));
    for entry in 0..count {
        ok(view, "pane.focus", json!({"name": "history"}));
        ok(view, "pane.move", json!({"index": entry}));
        let listed = history(view).0[entry].clone();
        enter_shows(view, entry, listed);
    }
}

#[test]
fn enter_on_the_entry_the_cursor_is_on_right_after_doc_open_shows_that_entry() {
    let mut f = viewing();
    let view = &mut f.view;
    pane_on(view, 4);
    ok(view, "doc.open", json!({"path": f.other}));
    ok(view, "pane.focus", json!({"name": "history"}));
    let cursor = ok(view, "pane.move", json!({"count": 0, "direction": "next"}))["index"]
        .as_u64()
        .unwrap() as usize;
    let listed = history(view).0[cursor].clone();

    enter_shows(view, cursor, listed);
}

#[test]
fn the_history_pane_lists_the_file_opened_and_enter_on_every_entry_shows_it() {
    let mut f = viewing();
    let view = &mut f.view;
    pane_on(view, 4);
    ok(view, "doc.open", json!({"path": f.other}));
    let (entries, index) = history(view);
    assert_eq!(entries.len(), 6);
    assert_eq!(index, 5);
    assert_eq!(entries[5], named(&f.other, 1));
    assert!(
        screen(view).iter().any(|row| row.contains("*g.txt:1")),
        "the pane lists it as the current entry: {:?}",
        screen(view)
    );

    enter_on_each_entry(view);
}

#[test]
fn enter_on_every_entry_after_a_directory_was_opened_shows_that_entry() {
    let mut f = viewing();
    let view = &mut f.view;
    pane_on(view, 4);
    ok(view, "doc.open", json!({"path": f.dir}));
    assert_eq!(history(view).0.len(), 6);

    enter_on_each_entry(view);
}

#[test]
fn enter_on_every_entry_after_a_file_was_opened_beside_the_directory_pane_shows_it() {
    let mut f = viewing();
    let view = &mut f.view;
    // The directory pane makes the directory the current location with a
    // jump, and the file opened is a jump too.
    ok(view, "pane.toggle", json!({"name": "dir"}));
    ok(view, "doc.open", json!({"path": f.other}));
    assert_eq!(history(view).0.len(), 7);

    enter_on_each_entry(view);
}

#[test]
fn enter_on_the_current_entry_after_its_file_was_closed_shows_that_entry() {
    let mut f = viewing();
    let view = &mut f.view;
    ok(view, "doc.close", json!({"path": f.paths[4]}));
    pane_on(view, 4);
    let listed = history(view).0[4].clone();
    assert_eq!(listed, named(&f.paths[4], 50));

    enter_shows(view, 4, listed);
}

#[test]
fn enter_on_a_closed_file_of_the_history_reads_it_again_at_its_place() {
    let mut f = viewing();
    let view = &mut f.view;
    ok(view, "doc.close", json!({"path": f.paths[1]}));
    pane_on(view, 1);

    enter_shows(view, 1, named(&f.paths[1], 20));
}

#[test]
fn enter_on_a_file_that_is_gone_is_an_error_and_nothing_moves() {
    let mut f = viewing();
    let view = &mut f.view;
    ok(view, "doc.close", json!({"path": f.paths[1]}));
    std::fs::remove_file(&f.paths[1]).unwrap();
    pane_on(view, 1);
    let before = (shown(view), history(view));

    let error = dispatch(view, "pane.pick", json!({}));

    assert!(error.is_err(), "the entry's file cannot be read: {error:?}");
    assert_eq!((shown(view), history(view)), before);
}

/// A viewer of 30 columns by 10 rows on `path`, started as the program
/// starts it.
fn started(path: &std::path::Path) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 30,
        height: 10,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

/// What `nav.back` shows after the file `other` was left for: the
/// cursor and the screen, when the cursor was in the middle of a line
/// that wraps over several rows, and `leave` took the session to `other`.
fn back_from(leave: &str) -> (Value, Vec<String>) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-open-jump-")
        .tempdir()
        .unwrap();
    let dir = std::fs::canonicalize(tmp.path()).unwrap();
    let long: String = (1..=40).map(|n| format!("word{n} ")).collect();
    let text = format!("first\n{long}\nlast\n");
    let (a, b) = (dir.join("a.txt"), dir.join("b.txt"));
    std::fs::write(&a, text).unwrap();
    std::fs::write(&b, "other\n").unwrap();
    let mut view = started(&a);
    ok(&mut view, "view.column", json!({"enabled": true}));
    let placed = ok(&mut view, "view.cursor", json!({"line": 2, "col": 100}));
    assert_eq!(placed["line"], 2, "{placed}");

    ok(&mut view, leave, json!({"path": b}));
    let back = dispatch(&mut view, "nav.back", json!({}));
    let back = back.unwrap_or_else(|e| panic!("nav.back after {leave}: {e}"));
    assert_eq!(back["path"], a.to_str().unwrap());
    let dir_name = dir.file_name().unwrap().to_str().unwrap().to_owned();
    let screen = screen(&mut view)
        .iter()
        .map(|row| row.replace(&dir_name[dir_name.len() - 6..], "TMP"))
        .collect();
    (ok(&mut view, "view.cursor", json!({})), screen)
}

#[test]
fn back_after_doc_open_in_the_middle_of_a_wrapped_line_shows_what_back_after_a_jump_shows() {
    let jumped = back_from("nav.goto");
    let opened = back_from("doc.open");
    assert_eq!(opened.0, jumped.0, "the cursor");
    assert_eq!(opened.1, jumped.1, "the screen");
}

#[test]
fn starting_the_viewer_on_a_file_gives_one_entry() {
    let f = viewing();
    let mut view = started(&f.paths[2]);
    assert_eq!(history(&mut view), (vec![named(&f.paths[2], 1)], 0));
}

#[test]
fn starting_the_viewer_on_a_directory_gives_one_entry() {
    let f = viewing();
    let mut view = started(&f.dir);
    let (entries, index) = history(&mut view);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!((entries[0].0.as_str(), index), (f.dir.to_str().unwrap(), 0));
}

#[test]
fn the_directory_pane_opened_and_closed_gives_back_the_place_and_leaves_the_history() {
    let mut f = viewing();
    let view = &mut f.view;
    let place = shown(view);
    let (mut entries, _) = history(view);

    ok(view, "pane.open", json!({"name": "dir"}));
    ok(view, "pane.close", json!({"name": "dir"}));

    assert_eq!(shown(view), place, "the place is given back");
    // As before the decision: the pane's directory is an entry, and
    // closing the pane goes back to the place left, as another entry.
    entries.push((f.dir.to_str().unwrap().to_owned(), 5));
    entries.push(place);
    assert_eq!(history(view), (entries, 6));
}
