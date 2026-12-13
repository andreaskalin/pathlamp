//! `doc.opened` is published wherever a document enters the open set:
//! `nav.goto`, `dir.enter` and `nav.follow` as well as `doc.open`; once
//! per entry, none for a document that is open already.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use pathlamp_command::Event;
use pathlamp_core::Session;
use serde_json::{Value, json};

/// A project with `main.md` (its first link, `l1`, points at
/// `other.md`), `other.md`, `src.rs` and the directory `sub`.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-opened-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::write(base.join("main.md"), "# Intro\n\n[one](other.md)\n").unwrap();
    fs::write(base.join("other.md"), "# Other\n").unwrap();
    fs::write(base.join("src.rs"), "fn main() {}\n").unwrap();
    (temp, base)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A session with `main.md` open and a subscriber to `doc.*` attached
/// after that.
fn opened(name: &str) -> (tempfile::TempDir, Session, PathBuf, Receiver<Event>) {
    let (dir, base) = project(name);
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("main.md")}),
    );
    let rx = session.registry().bus().subscribe("doc.opened");
    (dir, session, base, rx)
}

fn paths(rx: &Receiver<Event>) -> Vec<Value> {
    rx.try_iter()
        .map(|event| event.data["path"].clone())
        .collect()
}

#[test]
fn goto_a_file_not_open_publishes_one_doc_opened() {
    let (_dir, mut session, base, rx) = opened("goto");
    call(&mut session, "nav.goto", json!({"path": "src.rs"}));
    assert_eq!(paths(&rx), [json!(base.join("src.rs"))]);
}

#[test]
fn following_a_link_to_a_local_file_publishes_one_doc_opened() {
    let (_dir, mut session, base, rx) = opened("follow");
    call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_eq!(paths(&rx), [json!(base.join("other.md"))]);
}

#[test]
fn dir_enter_on_a_file_entry_publishes_one_doc_opened() {
    let (_dir, mut session, base, rx) = opened("enter");
    call(&mut session, "dir.open", json!({"path": base}));
    assert_eq!(paths(&rx), [json!(base)], "dir.open's own event");
    let line = call(&mut session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .lines()
        .position(|name| name == "src.rs")
        .unwrap()
        + 1;
    call(&mut session, "nav.update", json!({"line": line}));
    call(&mut session, "dir.enter", json!({}));
    assert_eq!(paths(&rx), [json!(base.join("src.rs"))]);
}

#[test]
fn moving_to_a_document_that_is_open_publishes_none() {
    let (_dir, mut session, base, rx) = opened("again");
    call(&mut session, "nav.goto", json!({"path": "src.rs"}));
    assert_eq!(paths(&rx).len(), 1);
    call(&mut session, "nav.goto", json!({"path": "main.md"}));
    call(&mut session, "nav.goto", json!({"path": "src.rs"}));
    call(&mut session, "nav.back", json!({}));
    assert_eq!(paths(&rx), Vec::<Value>::new());
    call(
        &mut session,
        "doc.close",
        json!({"path": base.join("src.rs")}),
    );
    call(&mut session, "nav.goto", json!({"path": "src.rs"}));
    assert_eq!(
        paths(&rx),
        [json!(base.join("src.rs"))],
        "closed, so a new open"
    );
}

#[test]
fn doc_open_still_publishes_once() {
    let (_dir, mut session, base, rx) = opened("docopen");
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("src.rs")}),
    );
    assert_eq!(paths(&rx), [json!(base.join("src.rs"))]);
}

#[test]
fn going_back_up_to_an_open_directory_publishes_none() {
    let (_dir, mut session, base, rx) = opened("up");
    call(&mut session, "dir.open", json!({"path": base}));
    assert_eq!(paths(&rx), [json!(base)], "dir.open's own event");
    let line = call(&mut session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .lines()
        .position(|name| name.trim_end_matches('/') == "sub")
        .unwrap()
        + 1;
    call(&mut session, "nav.update", json!({"line": line}));
    call(&mut session, "dir.enter", json!({}));
    assert_eq!(paths(&rx), [json!(base.join("sub"))], "a new open");
    call(&mut session, "dir.up", json!({}));
    assert_eq!(paths(&rx), Vec::<Value>::new(), "the parent is open");
}
