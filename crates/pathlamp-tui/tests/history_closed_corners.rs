//! The corners of Escape from the prompt and the file finder, and of the
//! history pane, after a script changed what the history holds
//! (P102, P103 in `docs/decisions.md`).
//!
//! The viewer is 80 columns by 15 rows. The history is `f1.txt` ..
//! `f5.txt` of sixty lines, oldest first, each left with its cursor on
//! line `10 * n`; the session is at the last. `g.txt` is a sixth file
//! that is in no history entry. The directory has a `.git` directory, so
//! that it is a project for the file finder.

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
    _tmp: tempfile::TempDir,
}

fn viewing() -> Fixture {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-closed-corners-")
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
    std::fs::create_dir_all(dir.join(".git")).unwrap();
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

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap()
}

/// What the history pane must list: `nav.history`, as `name:line`.
fn listed_by_nav_history(view: &mut EventLoop) -> Vec<String> {
    history(view)
        .0
        .iter()
        .map(|(path, line)| format!("{}:{line}", name(path)))
        .collect()
}

fn assert_pane_lists_the_history(view: &mut EventLoop, context: &str) {
    let rows = screen(view);
    for entry in listed_by_nav_history(view) {
        assert!(
            rows.iter()
                .any(|row| row.contains(&format!("{entry} ")) || row.ends_with(&entry)),
            "{context}: the pane lists `{entry}` as nav.history does: {rows:#?}"
        );
    }
}

#[test]
fn the_open_history_pane_lists_what_nav_history_lists_after_a_reload_of_a_file_not_shown() {
    let mut f = viewing();
    let view = &mut f.view;
    ok(view, "pane.open", json!({"name": "history"}));
    assert_pane_lists_the_history(view, "before the reload");
    let before = listed_by_nav_history(view);
    let text: String = (1..=5)
        .map(|n| format!("new {n}\n"))
        .chain((1..=60).map(|n| format!("row {n}\n")))
        .collect();
    std::fs::write(&f.paths[1], text).unwrap();

    ok(view, "doc.reload", json!({"path": f.paths[1]}));

    let after = listed_by_nav_history(view);
    assert_ne!(after, before, "the lines of the entries of f2 moved");
    assert_pane_lists_the_history(view, "after the reload");
}

/// `f1:1`, then `f2:20`, then `doc.close` of `f2`: `f1` is shown, the
/// history is at the entry of `f2`. A script then goes to `g.txt`, with
/// the prompt open; Escape must show `f1`, the place the prompt was
/// opened at.
fn closed_current(f: &mut Fixture) {
    let view = &mut f.view;
    ok(view, "doc.close", json!({"path": f.paths[4]}));
    ok(view, "doc.close", json!({"path": f.paths[3]}));
    ok(view, "doc.close", json!({"path": f.paths[2]}));
    ok(view, "nav.jump", json!({"index": 1}));
    ok(view, "doc.close", json!({"path": f.paths[1]}));
    assert_eq!(
        ok(view, "doc.info", json!({}))["path"],
        f.paths[0].to_str().unwrap()
    );
}

fn escape_after_a_script_went_elsewhere(kind: &str) {
    let mut f = viewing();
    closed_current(&mut f);
    let view = &mut f.view;
    let opened_at = shown(view);
    let entries = history(view).0;
    ok(view, "prompt.open", json!({"kind": kind}));

    ok(view, "nav.goto", json!({"path": f.other, "line": 3}));
    assert_eq!(shown(view).0, f.other.to_str().unwrap());
    let escaped = dispatch(view, "prompt.abort", json!({}));

    assert!(escaped.is_ok(), "{kind}: {escaped:?}");
    assert_eq!(shown(view), opened_at, "{kind}: back where it was opened");
    assert!(
        history(view).0.starts_with(&entries[..2]),
        "{kind}: no entry lost"
    );
}

#[test]
fn escape_from_the_command_prompt_after_close_and_a_script_jump_goes_back_where_it_was_opened() {
    escape_after_a_script_went_elsewhere("command");
}

#[test]
fn escape_from_the_file_finder_after_close_and_a_script_jump_goes_back_where_it_was_opened() {
    escape_after_a_script_went_elsewhere("files");
}

/// A document with no file behind it is opened (`make`), the prompt is
/// opened over it, a script closes it, and Escape goes to the place the
/// prompt was opened at: the history has nothing for the document any
/// more (P103).
fn escape_after_the_document_was_closed_by_a_script(kind: &str, document: &str) {
    let mut f = viewing();
    let view = &mut f.view;
    match document {
        "help" => {
            ok(view, "help.open", json!({}));
        }
        _ => {
            ok(
                view,
                "search.filter_lines",
                json!({"path": f.paths[3], "pattern": "row"}),
            );
        }
    }
    let id = ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned();
    let opened_at = shown(view);
    assert_eq!(opened_at.0, id);
    ok(view, "prompt.open", json!({"kind": kind}));

    ok(view, "doc.close", json!({"path": id}));
    let escaped = dispatch(view, "prompt.abort", json!({}));

    let context = format!("{kind} over {document}");
    assert!(escaped.is_ok(), "{context}: {escaped:?}");
    let back_at_the_place_before = (f.paths[4].to_str().unwrap().to_owned(), 50);
    assert_eq!(shown(view), back_at_the_place_before, "{context}");
    assert!(
        history(view).0.iter().all(|e| e.0 != id),
        "{context}: no entry for the closed document"
    );
}

#[test]
fn escape_from_the_command_prompt_after_a_script_closed_the_help_goes_back_where_it_was_opened() {
    escape_after_the_document_was_closed_by_a_script("command", "help");
}

#[test]
fn escape_from_the_file_finder_after_a_script_closed_the_help_goes_back_where_it_was_opened() {
    escape_after_the_document_was_closed_by_a_script("files", "help");
}

#[test]
fn escape_from_the_command_prompt_after_a_script_closed_a_results_list_goes_back() {
    escape_after_the_document_was_closed_by_a_script("command", "results");
}

#[test]
fn escape_from_the_file_finder_after_a_script_closed_a_results_list_goes_back() {
    escape_after_the_document_was_closed_by_a_script("files", "results");
}

/// What a script does between the opening of the prompt and Escape.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Script {
    /// Closes the other document.
    Closes,
    /// Closes it and then goes to `f2.txt`.
    ClosesAndJumps,
}

/// Where the entry of the closed document is in the history, seen from
/// the entry of `g.txt`, the one the session is at.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Before,
    Ahead,
}

/// The history gets an entry for `document` and one for `f1` at line 30,
/// then one for `g`; `doc.close` of `g` shows `f1` at its start, the
/// history still at the entry of `g`. The prompt is opened there, a
/// script closes `document`, and Escape goes to where the prompt was
/// opened, not to an older entry of `f1`.
fn escape_after_close_left_the_history_at_another_file(
    kind: &str,
    document: &str,
    side: Side,
    script: Script,
) {
    let context = format!("{kind}, {document} {side:?}, the script {script:?}");
    let mut f = viewing();
    let view = &mut f.view;
    let (f1, g) = (f.paths[0].clone(), f.other.clone());
    let make = |view: &mut EventLoop| {
        match document {
            "help" => ok(view, "help.open", json!({})),
            _ => ok(
                view,
                "search.filter_lines",
                json!({"path": f.paths[3], "pattern": "row"}),
            ),
        };
        ok(view, "doc.info", json!({}))["path"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let id = match side {
        Side::Before => {
            let id = make(view);
            ok(view, "nav.goto", json!({"path": f1, "line": 30}));
            ok(view, "nav.goto", json!({"path": g, "line": 5}));
            id
        }
        Side::Ahead => {
            ok(view, "nav.goto", json!({"path": f1, "line": 30}));
            ok(view, "nav.goto", json!({"path": g, "line": 5}));
            let id = make(view);
            // There and back by index, so that `f1` is opened more
            // recently than the document when `g` is closed.
            let (_, at) = history(view);
            ok(view, "nav.jump", json!({"index": at - 2}));
            ok(view, "nav.jump", json!({"index": at - 1}));
            id
        }
    };
    ok(view, "doc.close", json!({"path": g}));
    let opened_at = shown(view);
    assert_eq!(opened_at, (f1.to_str().unwrap().to_owned(), 1), "{context}");
    let rows = screen(view);
    ok(view, "prompt.open", json!({"kind": kind}));

    ok(view, "doc.close", json!({"path": id}));
    if script == Script::ClosesAndJumps {
        ok(view, "nav.goto", json!({"path": f.paths[1], "line": 3}));
    }
    let escaped = dispatch(view, "prompt.abort", json!({}));

    assert!(escaped.is_ok(), "{context}: {escaped:?}");
    assert_eq!(shown(view), opened_at, "{context}: where it was opened");
    assert_eq!(screen(view)[0..13], rows[0..13], "{context}");
    assert!(
        history(view).0.iter().all(|e| e.0 != id),
        "{context}: no entry for the closed document"
    );
}

#[test]
fn escape_after_a_close_of_the_current_file_and_of_the_help_goes_where_the_prompt_was_opened() {
    for kind in ["command", "files"] {
        escape_after_close_left_the_history_at_another_file(
            kind,
            "help",
            Side::Before,
            Script::Closes,
        );
    }
}

#[test]
fn escape_after_a_close_of_the_current_file_and_of_a_results_list_goes_where_it_was_opened() {
    escape_after_close_left_the_history_at_another_file(
        "command",
        "results",
        Side::Before,
        Script::Closes,
    );
}

#[test]
fn escape_after_a_close_of_a_document_ahead_in_the_history_goes_where_it_was_opened() {
    for document in ["help", "results"] {
        escape_after_close_left_the_history_at_another_file(
            "command",
            document,
            Side::Ahead,
            Script::Closes,
        );
    }
}

#[test]
fn escape_after_a_close_of_the_help_and_a_script_jump_goes_where_the_prompt_was_opened() {
    escape_after_close_left_the_history_at_another_file(
        "command",
        "help",
        Side::Before,
        Script::ClosesAndJumps,
    );
}
