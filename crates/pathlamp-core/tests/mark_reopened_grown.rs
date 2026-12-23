//! Marks in a file that grew while it was closed: once it is open again
//! they are at the line and column they had, with the offset those have in
//! the new text, and a reload keeps them on the line they are on then.
//!
//! The file is the only one the session has open, so that opening it again
//! leaves no place behind and `'` is still the one in it.

mod places_support;

use pathlamp_core::Session;
use places_support::{call, outside};
use serde_json::{Value, json};

const MARKS: [&str; 3] = ["'", "a", "B"];

/// Sixty lines, `row 1` and on.
fn rows() -> String {
    (1..=60).map(|l| format!("row {l}\n")).collect()
}

/// A session with [`MARKS`] at line 55, column 3, of a file that was
/// closed, got three lines above them and was opened again; the directory
/// it is in, and its path.
fn reopened_grown() -> (tempfile::TempDir, String, Session) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-mark-grown-")
        .tempdir()
        .unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let path = root.join("f.txt").to_string_lossy().into_owned();
    std::fs::write(&path, rows()).unwrap();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": path}));
    let goto = json!({"path": path, "line": 55, "col": 3});
    call(&mut session, "nav.goto", goto);
    call(&mut session, "mark.set", json!({"name": "a"}));
    call(&mut session, "mark.set", json!({"name": "B"}));
    call(&mut session, "nav.goto", json!({"path": path, "line": 1}));
    call(&mut session, "doc.close", json!({"path": path}));
    std::fs::write(&path, format!("new 1\nnew 2\nnew 3\n{}", rows())).unwrap();
    call(&mut session, "doc.open", json!({"path": path}));
    (dir, path, session)
}

/// `mark.get` of each of [`MARKS`], and `mark.list`, give `line`, column 3,
/// with the offset that has in the file.
fn assert_marks_at(session: &mut Session, line: usize) {
    let mut found: Vec<(String, Value)> = Vec::new();
    for name in MARKS {
        let location = call(session, "mark.get", json!({ "name": name }));
        found.push((format!("mark.get {name}"), location));
    }
    let listed = call(session, "mark.list", json!({}));
    for mark in listed["marks"].as_array().unwrap() {
        let what = format!("mark.list {}", mark["name"]);
        found.push((what, mark["location"].clone()));
    }
    assert_eq!(found.len(), 5, "three read, a and B listed: {found:?}");
    for (what, location) in found {
        let pos = &location["pos"];
        assert_eq!(
            (&pos["line"], &pos["col"]),
            (&json!(line), &json!(3)),
            "{what}"
        );
        assert_eq!(outside(session, &location), None, "{what}");
    }
}

#[test]
fn the_marks_of_a_file_that_grew_while_closed_keep_line_and_column_with_the_offset_of_its_text() {
    let (_dir, _path, mut session) = reopened_grown();

    assert_marks_at(&mut session, 55);
}

#[test]
fn a_reload_keeps_the_marks_on_the_line_they_were_on_when_the_file_was_opened_again() {
    let (_dir, path, mut session) = reopened_grown();

    call(&mut session, "doc.reload", json!({}));
    assert_marks_at(&mut session, 55);

    std::fs::write(&path, format!("a\nb\nnew 1\nnew 2\nnew 3\n{}", rows())).unwrap();
    call(&mut session, "doc.reload", json!({}));
    assert_marks_at(&mut session, 57);
}
