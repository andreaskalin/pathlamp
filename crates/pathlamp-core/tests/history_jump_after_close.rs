//! A jump from a place in another file than the history's current entry
//! (after `doc.close` of the current file, then any jump or open) records
//! the place left as an entry of its own before the destination (P102,
//! `docs/decisions.md`): `nav.back` returns to it, and the closed file's
//! entry is kept behind it.
//!
//! The files are `f0.txt` .. `f3.txt` of sixty lines in a temporary
//! directory.

use pathlamp_core::Session;
use serde_json::{Value, json};

const LINES: usize = 60;

struct Files {
    _dir: tempfile::TempDir,
    paths: Vec<String>,
}

fn files() -> Files {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-jump-after-close-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let text: String = (1..=LINES).map(|n| format!("row {n}\n")).collect();
    let paths = (0..4)
        .map(|n| {
            let path = root.join(format!("f{n}.txt"));
            std::fs::write(&path, &text).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect();
    Files { _dir: dir, paths }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn place(location: &Value) -> (String, u64) {
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

fn shown(session: &mut Session) -> (String, u64) {
    let location = call(session, "session.info", json!({}))["location"].clone();
    place(&location)
}

fn history(session: &mut Session) -> (Vec<(String, u64)>, u64) {
    let list = call(session, "nav.history", json!({}));
    let entries = list["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| place(&e["location"]))
        .collect();
    (entries, list["index"].as_u64().unwrap())
}

/// `f0`, `f1` and `f2` visited by `nav.goto` (the history is
/// `[f0:1, f1:10, f2:20]`, at the last), then `f2` closed: the document
/// shown is another one, the history's current entry is still `f2`'s.
fn closed_the_current_file(files: &Files) -> Session {
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": files.paths[0]}));
    for (file, line) in [(1, 10), (2, 20)] {
        call(
            &mut session,
            "nav.goto",
            json!({"path": files.paths[file], "line": line}),
        );
    }
    call(&mut session, "doc.close", json!({"path": files.paths[2]}));
    session
}

/// Does `jump` on a session in that state, and checks the history: the
/// entries as before, then the place left, then the destination, and
/// that Back, Back, Forward and Forward go through them, showing each.
fn check_jump(files: &Files, jump: impl FnOnce(&mut Session) -> (String, u64)) {
    let mut session = closed_the_current_file(files);
    let (before, _) = history(&mut session);
    let left = shown(&mut session);
    assert_ne!(left.0, files.paths[2], "f2 was closed");

    let destination = jump(&mut session);

    let mut expected = before.clone();
    expected.push(left.clone());
    expected.push(destination.clone());
    let (listed, index) = history(&mut session);
    assert_eq!(listed, expected, "the place left is an entry of its own");
    assert_eq!(index as usize, expected.len() - 1);
    assert_eq!(shown(&mut session), destination);

    call(&mut session, "nav.back", json!({}));
    assert_eq!(shown(&mut session), left, "back returns to the place left");
    call(&mut session, "nav.back", json!({}));
    assert_eq!(
        shown(&mut session),
        before[2],
        "the closed file's entry is kept behind it"
    );
    assert_eq!(history(&mut session).0, expected);

    call(&mut session, "nav.forward", json!({}));
    assert_eq!(shown(&mut session), left);
    call(&mut session, "nav.forward", json!({}));
    assert_eq!(shown(&mut session), destination);
    assert_eq!(history(&mut session), (expected, index));
}

#[test]
fn goto_another_file_after_doc_close_records_the_place_left() {
    let files = files();
    check_jump(&files, |session| {
        call(
            session,
            "nav.goto",
            json!({"path": files.paths[3], "line": 5}),
        );
        (files.paths[3].clone(), 5)
    });
}

#[test]
fn goto_within_the_document_shown_after_doc_close_records_the_place_left() {
    let files = files();
    check_jump(&files, |session| {
        let (path, _) = shown(session);
        call(session, "nav.goto", json!({"path": path, "line": 40}));
        (path, 40)
    });
}

#[test]
fn doc_open_of_another_file_after_doc_close_records_the_place_left() {
    let files = files();
    check_jump(&files, |session| {
        call(session, "doc.open", json!({"path": files.paths[3]}));
        shown(session)
    });
}

#[test]
fn goto_after_doc_close_and_back_discards_only_the_entries_ahead() {
    let files = files();
    let mut session = closed_the_current_file(&files);
    // Back from the closed file's entry to f1:10, then f1 is closed too:
    // the history is at f1:10, the document shown is f0's or none.
    call(&mut session, "nav.back", json!({}));
    call(&mut session, "doc.close", json!({"path": files.paths[1]}));
    let (before, index) = history(&mut session);
    assert_eq!(index, 1);
    let left = shown(&mut session);
    assert_ne!(left.0, files.paths[1]);

    call(
        &mut session,
        "nav.goto",
        json!({"path": files.paths[3], "line": 5}),
    );

    let (listed, index) = history(&mut session);
    assert_eq!(
        listed,
        [
            before[0].clone(),
            before[1].clone(),
            left,
            (files.paths[3].clone(), 5)
        ]
    );
    assert_eq!(index, 3);
}
