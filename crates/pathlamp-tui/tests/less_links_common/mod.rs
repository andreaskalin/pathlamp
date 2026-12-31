//! Shared by the tests of the less profile's keys for links and lists:
//! a viewer on a directory of its own, keys fed as typed, and what they
//! ran.
//!
//! The viewer is 40 columns by 8 rows: the breadcrumbs bar, 6 rows of
//! document and the status line.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::no_watch;

pub const SIZE: Size = Size {
    width: 40,
    height: 8,
};

/// Three links, each a row with a blank row between them, and rows below
/// them to scroll to.
pub const THREE: &str = "[a](a.md)\n\n[b](b.md)\n\n[c](c.md)\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n";

/// One link on the first row, and four screens of text below it.
pub const AT_THE_TOP: &str =
    "[a](a.md)\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n\np7\n\np8\n\np9\n\np10\n\np11\n";

/// A file whose `x` lines, 1, 3 and 5, are the entries of a list.
pub const LINES: &str = "x one\nno\nx two\nno\nx three\n";

pub fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A directory holding `start.md` of `text` and the files it links to,
/// `a.md`, `b.md` and `c.md`, of several lines each.
pub fn files(name: &str, text: &str) -> (TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-less-links-")
        .tempdir()
        .unwrap();
    for other in ["a", "b", "c"] {
        std::fs::write(
            tmp.path().join(format!("{other}.md")),
            format!("# {other}\n\nq1\n\nq2\n\nq3\n\nq4\n\nq5\n\nq6\n"),
        )
        .unwrap();
    }
    let start = tmp.path().join(name);
    std::fs::write(&start, text).unwrap();
    (tmp, start)
}

fn start(mut session: Session, path: &std::path::Path, profile: &str) -> EventLoop {
    no_watch::unwatched(&mut session);
    session.set_cache_dir(None);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    view
}

/// A viewer in `profile` on `name` holding `text`.
pub fn opened(name: &str, text: &str, profile: &str) -> (EventLoop, TempDir) {
    let (tmp, path) = files(name, text);
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    (start(session, &path, profile), tmp)
}

/// A viewer in the less profile on `start.md` holding `text`.
pub fn less(text: &str) -> (EventLoop, TempDir) {
    opened("start.md", text, "less")
}

/// A viewer in `profile` on `start.md`, with `config` as the user's
/// configuration file.
pub fn configured(text: &str, profile: &str, config: &str) -> (EventLoop, TempDir) {
    let (tmp, path) = files("start.md", text);
    let file = tmp.path().join("config.toml");
    std::fs::write(&file, config).unwrap();
    let config = load(ConfigSpec {
        file: Some(file),
        ..ConfigSpec::default()
    });
    let session = Session::with_config(&[pathlamp_tui::register], config);
    (start(session, &path, profile), tmp)
}

pub fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

pub fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

/// Types `keys` in one call and returns the command strings they ran,
/// each with `!` and the error's kind when it was refused.
pub fn key(view: &mut EventLoop, keys: &str) -> Vec<String> {
    let fed = ok(view, "keys.feed", json!({ "keys": keys, "wait": true }));
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|ran| {
            let command = ran["command"].as_str().unwrap();
            match ran.get("error") {
                Some(error) => format!("{command} !{}", error["data"]["kind"].as_str().unwrap()),
                None => command.to_owned(),
            }
        })
        .collect()
}

pub const LINE_DOWN: &str = "view.scroll unit=line";
pub const FOLLOW: &str = "view.follow";

/// The document, by the last part of its path (`results` for a list of
/// results), and the line the session is at.
pub fn at(view: &mut EventLoop) -> (String, u64) {
    let location = ok(view, "session.info", json!({}))["location"].clone();
    let path = location["path"].as_str().unwrap();
    let name = if path.starts_with("results:") {
        "results"
    } else {
        path.rsplit('/').next().unwrap()
    };
    (name.to_owned(), location["pos"]["line"].as_u64().unwrap())
}

/// The name of the current document, as [`at`] gives it.
pub fn current(view: &mut EventLoop) -> String {
    at(view).0
}

pub fn top(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["top"].as_u64().unwrap()
}

/// The layout line the cursor is on, from 0.
pub fn row(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

/// Presses `j` until the first row shown is `wanted`.
pub fn scroll_to_top(view: &mut EventLoop, wanted: u64) {
    for _ in 0..40 {
        if top(view) == wanted {
            return;
        }
        key(view, "j");
    }
    panic!("the top is {}, not {wanted}", top(view));
}

/// Scrolls as the wheel does, which leaves a choice, until the first row
/// shown is `wanted`.
pub fn wheel_to_top(view: &mut EventLoop, wanted: u64) {
    for _ in 0..40 {
        let now = top(view);
        if now == wanted {
            return;
        }
        wheel_line(view, if now < wanted { 1 } else { -1 });
    }
    panic!("the top is {}, not {wanted}", top(view));
}

/// What a step of the wheel runs, `count` of them.
pub fn wheel_line(view: &mut EventLoop, count: i64) {
    let step = json!({"unit": "line", "count": count, "keep_selection": true});
    ok(view, "view.scroll", step);
}

/// A selection of the first two characters of source line `line`, with
/// no column cursor.
pub fn select_text(view: &mut EventLoop, line: u64) {
    ok(
        view,
        "sel.set",
        json!({"range": {
            "start": {"line": line, "col": 1},
            "end": {"line": line, "col": 3},
        }}),
    );
}

/// The rows of the document on the screen.
pub fn body(view: &mut EventLoop) -> String {
    let lines: Vec<String> =
        serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap();
    lines[1..lines.len() - 1].join("\n")
}

/// `keys`, which must be `enter` in the end, followed a link to `name`.
#[track_caller]
pub fn follows(view: &mut EventLoop, keys: &str, name: &str) {
    let ran = key(view, keys);
    assert_eq!(
        ran.last().map(String::as_str),
        Some(FOLLOW),
        "`{keys}` ran {ran:?}"
    );
    assert_eq!(current(view), name, "`{keys}` ran {ran:?}");
}

/// `keys`, which must be `enter` in the end, moved a line down in the
/// document they were typed in.
#[track_caller]
pub fn goes_down(view: &mut EventLoop, keys: &str) {
    let before = current(view);
    let ran = key(view, keys);
    assert_eq!(
        ran.last().map(String::as_str),
        Some(LINE_DOWN),
        "`{keys}` ran {ran:?}"
    );
    assert_eq!(current(view), before, "`{keys}` ran {ran:?}");
}

/// Selects the next link by the command, which needs no key.
pub fn select_link(view: &mut EventLoop) {
    ok(
        view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
}

/// A viewer in `profile` on the list of the `x` lines of [`LINES`], in
/// `lines.txt`, made by the key of the less profile or by the command.
pub fn filtered(profile: &str) -> (EventLoop, TempDir) {
    let (mut view, tmp) = opened("lines.txt", LINES, profile);
    if profile == "less" {
        key(&mut view, "& x enter");
    } else {
        ok(
            &mut view,
            "search.filter_lines",
            json!({"pattern": "x", "mode": "regex"}),
        );
    }
    assert_eq!(at(&mut view), ("results".to_owned(), 1), "premise");
    (view, tmp)
}

/// A viewer in `profile` on the results of a project search for `fn `:
/// line 1 names `m.rs`, lines 2 and 3 are its lines 1 and 2.
pub fn searched(profile: &str) -> (EventLoop, TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-less-links-tree-")
        .tempdir()
        .unwrap();
    let root = tmp.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join("m.rs"), "fn one() {}\nfn two() {}\n").unwrap();
    let start_at = root.join("start.txt");
    std::fs::write(&start_at, "nothing\n").unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("search.finished");
    let mut view = start(session, &start_at, profile);
    ok(
        &mut view,
        "search.tree",
        json!({"pattern": "fn ", "path": root}),
    );
    while finished.try_recv().is_err() {
        view.turn().unwrap();
    }
    view.draw().unwrap();
    assert_eq!(at(&mut view), ("results".to_owned(), 1), "premise");
    (view, tmp)
}

/// A viewer in `profile` on a directory with `sub/inner.md` and `n.md`.
pub fn listing(profile: &str) -> (EventLoop, TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-less-links-dir-")
        .tempdir()
        .unwrap();
    let root = tmp.path().canonicalize().unwrap();
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("sub/inner.md"), "# inner\n").unwrap();
    std::fs::write(root.join("n.md"), "# n\n\nq1\n\nq2\n\nq3\n\nq4\n").unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    (start(session, &root, profile), tmp)
}
