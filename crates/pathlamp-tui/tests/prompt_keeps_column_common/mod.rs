//! Shared by the tests of what Escape from a prompt gives back of the
//! session's column (release 2, command-prompt-keeps-column).
#![allow(dead_code)]

use std::path::Path;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::mouse_select_common::*;

/// `zz` three times on line 1 (columns 3, 9 and 15) and once on line 3;
/// a heading for the heading finder.
pub const TEXT: &str = "a zz bb zz cc zz\n\nrow zz\n\n## Head\n\nend\n";

/// The prompts that give a held place back.
pub const WAYS: [&str; 3] = ["command", "files", "headings"];

pub fn open(view: &mut EventLoop, way: &str) {
    match way {
        "command" => key(view, ":"),
        way => drop(ok(view, "prompt.open", json!({ "kind": way }))),
    }
}

pub fn type_in(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

/// `/zz` Enter on [`TEXT`]: on the match at column 3 of line 1.
pub fn on_first_match() -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(TEXT, "a.md", 40, 12);
    key(&mut view, "/");
    type_in(&mut view, "zz");
    key(&mut view, "enter");
    assert_eq!(place(&mut view)["col"], 3);
    (view, dir)
}

/// [`on_first_match`], with the cursor mode on when `column`, and `n`: on
/// the match at column 9.
pub fn on_second_match(column: bool) -> (EventLoop, TempDir) {
    let (mut view, dir) = on_first_match();
    if column {
        ok(&mut view, "view.column", json!({ "enabled": true }));
    }
    key(&mut view, "n");
    assert_eq!(place(&mut view)["col"], 9);
    (view, dir)
}

/// The line, column and offset of a `session.info` answer.
pub fn position(info: &Value) -> Value {
    info["location"]["pos"].clone()
}

pub fn place(view: &mut EventLoop) -> Value {
    position(&ok(view, "session.info", json!({})))
}

/// The session's place after each of the keys `steps`.
pub fn stepped(view: &mut EventLoop, steps: &[&str]) -> Value {
    let places: Vec<Value> = steps
        .iter()
        .map(|step| {
            key(view, step);
            place(view)
        })
        .collect();
    json!(places)
}

/// The rows of the document, without the breadcrumbs and the status line.
pub fn document_rows(view: &mut EventLoop) -> Value {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    json!(rows)
}

/// Writes `text` to `a.md` and reloads it.
pub fn reload(view: &mut EventLoop, dir: &Path, text: &str) {
    std::fs::write(dir.join("a.md"), text).unwrap();
    ok(view, "doc.reload", json!({}));
}

/// The results of `commands`, sent as one batch array (`together`) or one
/// request each.
pub fn run(view: &mut EventLoop, commands: &[(&str, Value)], together: bool) -> Vec<Value> {
    let requests: Vec<Value> = commands
        .iter()
        .enumerate()
        .map(|(id, (method, params))| {
            json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
        })
        .collect();
    let mut send = |line: Value| -> Value {
        let (reply, answer) = mpsc::channel();
        view.sender()
            .send(Event::Line {
                line: line.to_string(),
                reply,
            })
            .unwrap();
        view.turn().unwrap();
        serde_json::from_str(&answer.try_recv().unwrap()).unwrap()
    };
    let answers: Vec<Value> = if together {
        send(json!(requests)).as_array().unwrap().clone()
    } else {
        requests.into_iter().map(send).collect()
    };
    answers
        .into_iter()
        .map(|answer| {
            assert!(answer.get("error").is_none(), "{answer}");
            answer["result"].clone()
        })
        .collect()
}

/// A Rust file where `beta` is defined on line 2 and called on line 5,
/// column 14, which the session is on after a search and `n`.
pub fn on_a_call(column: bool) -> (EventLoop, TempDir) {
    const MAIN_RS: &str = "fn alpha() {}\nfn beta() {}\n\nfn main() {\n    alpha(); beta();\n}\n";
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-keeps-column-")
        .tempdir()
        .unwrap();
    std::fs::create_dir_all(tmp.path().join(".git")).unwrap();
    let file = tmp.path().canonicalize().unwrap().join("main.rs");
    std::fs::write(&file, MAIN_RS).unwrap();
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    crate::mouse_common::no_watch::unwatched(&mut session);
    let size = Size {
        width: 60,
        height: 14,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), size);
    view.open(file.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    // The highlighting job of the file brings its symbols.
    loop {
        let jobs = ok(&mut view, "job.list", json!({}));
        let states: Vec<&Value> = jobs["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == "doc.highlight")
            .map(|job| &job["state"])
            .collect();
        if !states.is_empty() && states.iter().all(|state| *state != "running") {
            break;
        }
        std::thread::yield_now();
    }
    key(&mut view, "/");
    type_in(&mut view, "beta");
    key(&mut view, "enter");
    if column {
        ok(&mut view, "view.column", json!({ "enabled": true }));
    }
    key(&mut view, "n");
    let at = place(&mut view);
    assert_eq!((&at["line"], &at["col"]), (&json!(5), &json!(14)), "{at}");
    (view, tmp)
}

/// Every way, in a viewer of `before`: what `then` sees after the prompt
/// and without it. All that differ are told at once.
pub fn assert_as_without_a_prompt(
    before: impl Fn() -> (EventLoop, tempfile::TempDir),
    meanwhile: impl Fn(&mut EventLoop, &std::path::Path),
    then: impl Fn(&mut EventLoop) -> Value,
) {
    let mut different = Vec::new();
    for way in WAYS {
        for typed in ["", "zz"] {
            let (mut alone, dir) = before();
            meanwhile(&mut alone, dir.path());
            let wanted = then(&mut alone);
            let (mut view, dir) = before();
            open(&mut view, way);
            type_in(&mut view, typed);
            meanwhile(&mut view, dir.path());
            key(&mut view, "esc");
            let got = then(&mut view);
            if got != wanted {
                different.push(format!("{way} {typed:?}: {got} for {wanted}"));
            }
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

pub fn nothing(_: &mut EventLoop, _: &std::path::Path) {}

pub fn both_modes(test: impl Fn(bool)) {
    for column in [false, true] {
        test(column);
    }
}
