//! The history pane after a file was opened with `doc.open`, which is
//! not a jump and adds no history entry: Enter (`pane.pick`) goes to the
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
    assert!(
        screen(view).iter().any(|row| row.contains("row")),
        "the document shows"
    );
}

#[test]
fn enter_on_the_current_entry_after_doc_open_of_another_file_shows_that_entry() {
    let mut f = viewing();
    let view = &mut f.view;
    pane_on(view, 4);
    ok(view, "doc.open", json!({"path": f.other}));
    ok(view, "pane.focus", json!({"name": "history"}));
    let listed = history(view).0[4].clone();
    assert_eq!(listed, named(&f.paths[4], 50));

    enter_shows(view, 4, listed);
}

#[test]
fn enter_on_an_earlier_entry_after_doc_open_of_another_file_shows_that_entry() {
    let mut f = viewing();
    let view = &mut f.view;
    pane_on(view, 4);
    ok(view, "doc.open", json!({"path": f.other}));
    ok(view, "pane.focus", json!({"name": "history"}));
    ok(view, "pane.move", json!({"index": 1}));

    enter_shows(view, 1, named(&f.paths[1], 20));
}

#[test]
fn enter_on_the_current_entry_after_a_directory_was_opened_shows_that_entry() {
    let mut f = viewing();
    let view = &mut f.view;
    pane_on(view, 4);
    ok(view, "doc.open", json!({"path": f.dir}));
    ok(view, "pane.focus", json!({"name": "history"}));
    let listed = history(view).0[4].clone();

    enter_shows(view, 4, listed);
}

#[test]
fn enter_on_the_current_entry_after_a_file_was_opened_beside_the_directory_pane_shows_it() {
    let mut f = viewing();
    let view = &mut f.view;
    // The directory pane makes the directory the current location with a
    // jump: the history then has the directory as its last entry.
    ok(view, "pane.toggle", json!({"name": "dir"}));
    ok(view, "doc.open", json!({"path": f.other}));
    pane_on(view, -1);
    let (entries, _) = history(view);
    let last = entries.len() - 1;
    assert_ne!(
        entries[last].0,
        f.other.to_str().unwrap(),
        "no entry for it"
    );

    enter_shows(view, last, entries[last].clone());
}

#[test]
fn a_file_entered_from_the_directory_pane_is_an_entry_the_history_pane_goes_to() {
    let mut f = viewing();
    let view = &mut f.view;
    ok(view, "pane.toggle", json!({"name": "dir"}));
    ok(view, "dir.enter", json!({}));
    assert!(shown(view).0.ends_with(".txt"), "a file of the listing");
    pane_on(view, -1);
    let (entries, _) = history(view);
    let last = entries.len() - 1;

    enter_shows(view, last, entries[last].clone());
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
