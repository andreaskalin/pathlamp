//! Marks in a file that is closed, made shorter and opened again, with and
//! without a reload after: `mark.get`, `mark.list` and `mark.jump` give a
//! place within the file, its line, column and offset agreeing.
//!
//! The file is the only one the session has open, so that opening it again
//! leaves no place behind and `'` is still the one in it.

mod places_support;

use pathlamp_core::Session;
use places_support::{call, current, outside};
use serde_json::{Value, json};

/// The marks set: a local one, a global one, and `'`, all at line 55,
/// column 3. `'` is read first and jumped to first: a jump sets it anew.
const MARKS: [&str; 3] = ["'", "a", "B"];

struct File {
    _dir: tempfile::TempDir,
    path: String,
}

/// `lines` lines, `row 1` and on.
fn rows(lines: usize) -> String {
    (1..=lines).map(|l| format!("row {l}\n")).collect()
}

impl File {
    fn write(&self, text: &str) {
        std::fs::write(&self.path, text).unwrap();
    }
}

/// A file of sixty lines, open, with [`MARKS`] at line 55, column 3, and
/// the cursor at line 1.
fn marked() -> (File, Session) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-mark-shorter-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let file = File {
        path: root.join("f.txt").to_string_lossy().into_owned(),
        _dir: dir,
    };
    file.write(&rows(60));
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": file.path}));
    let goto = json!({"path": file.path, "line": 55, "col": 3});
    call(&mut session, "nav.goto", goto);
    call(&mut session, "mark.set", json!({"name": "a"}));
    call(&mut session, "mark.set", json!({"name": "B"}));
    let goto = json!({"path": file.path, "line": 1});
    call(&mut session, "nav.goto", goto);
    (file, session)
}

fn close(session: &mut Session, file: &File) {
    call(session, "doc.close", json!({"path": file.path}));
}

fn open(session: &mut Session, file: &File) {
    call(session, "doc.open", json!({"path": file.path}));
}

/// [`marked`], then the file closed, written as `text` and opened again.
fn reopened(text: &str) -> (File, Session) {
    let (file, mut session) = marked();
    close(&mut session, &file);
    file.write(text);
    open(&mut session, &file);
    (file, session)
}

fn reload(session: &mut Session, file: &File) {
    call(session, "doc.reload", json!({"path": file.path}));
}

fn get(session: &mut Session, name: &str) -> Value {
    call(session, "mark.get", json!({ "name": name }))
}

/// `mark.get` of each of [`MARKS`] and every location `mark.list` gives
/// are places in the file.
fn assert_read_within(session: &mut Session) {
    let mut wrong = Vec::new();
    for name in MARKS {
        let location = get(session, name);
        wrong.extend(outside(session, &location).map(|w| format!("mark.get {name}: {w}")));
    }
    let listed = call(session, "mark.list", json!({}));
    let listed = listed["marks"].as_array().unwrap();
    assert_eq!(listed.len(), 2, "a and B: {listed:?}");
    for mark in listed {
        let name = &mark["name"];
        let found = outside(session, &mark["location"]);
        wrong.extend(found.map(|w| format!("mark.list {name}: {w}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `mark.jump` to each of [`MARKS`] goes to a place in the file.
fn assert_jumps_within(session: &mut Session) {
    let mut wrong = Vec::new();
    for name in MARKS {
        let reached = call(session, "mark.jump", json!({ "name": name }));
        assert_eq!(current(session), reached, "mark.jump {name}");
        let found = outside(session, &reached);
        wrong.extend(found.map(|w| format!("mark.jump {name}: {w}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The case the property `history_places_props` found, as it shrank it.
#[test]
fn the_quote_mark_after_a_reload_of_a_file_opened_again_shorter_is_within_it() {
    let (file, mut session) = marked();
    file.write(&rows(2));
    // The session still has the sixty lines: these are places in them.
    call(
        &mut session,
        "nav.goto",
        json!({"path": file.path, "line": 7}),
    );
    call(
        &mut session,
        "nav.goto",
        json!({"path": file.path, "line": 1}),
    );
    close(&mut session, &file);
    open(&mut session, &file);
    call(
        &mut session,
        "nav.update",
        json!({"line": 1, "top_line": 1}),
    );
    call(&mut session, "doc.reload", json!({}));

    let reached = call(&mut session, "mark.jump", json!({"name": "'"}));

    assert_eq!(outside(&mut session, &reached), None);
}

#[test]
fn the_marks_of_a_file_opened_again_shorter_are_read_within_it() {
    let (_file, mut session) = reopened(&rows(2));

    assert_read_within(&mut session);
}

#[test]
fn a_jump_to_a_mark_after_a_reload_of_a_file_opened_again_shorter_is_within_it() {
    let (file, mut session) = reopened(&rows(2));
    reload(&mut session, &file);

    assert_jumps_within(&mut session);
}

#[test]
fn the_marks_are_read_within_the_file_after_a_reload() {
    let (file, mut session) = reopened(&rows(2));
    reload(&mut session, &file);

    assert_read_within(&mut session);
}

#[test]
fn the_marks_stay_within_the_file_over_two_reloads() {
    let (file, mut session) = reopened(&rows(2));
    reload(&mut session, &file);
    reload(&mut session, &file);

    assert_jumps_within(&mut session);
    assert_read_within(&mut session);
}

#[test]
fn the_marks_of_a_file_opened_again_empty_are_within_it_before_and_after_a_reload() {
    let (file, mut session) = reopened("");

    assert_read_within(&mut session);
    reload(&mut session, &file);
    assert_read_within(&mut session);
    assert_jumps_within(&mut session);
}

/// The file is opened again by the jump to one of its marks, not by
/// `doc.open`.
#[test]
fn the_marks_of_a_file_a_mark_jump_opened_again_shorter_are_within_it_after_a_reload() {
    let (file, mut session) = marked();
    close(&mut session, &file);
    file.write(&rows(2));
    call(&mut session, "mark.jump", json!({"name": "B"}));
    reload(&mut session, &file);

    assert_jumps_within(&mut session);
}
