//! Where a search that is given up goes back to, when the document it
//! started in is no longer what it was: a place that is there.

mod places_support;

use pathlamp_core::Session;
use places_support::{assert_all_within, call, current};
use serde_json::{Value, json};

struct File {
    _dir: tempfile::TempDir,
    path: String,
}

fn rows(count: usize) -> String {
    (1..=count).map(|l| format!("row {l}\n")).collect()
}

/// A file of sixty lines, with a search begun at line 55, column 3, in a
/// view from line 50.
fn searching() -> (File, Session) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-abort-place-")
        .tempdir()
        .unwrap();
    let path = std::fs::canonicalize(dir.path()).unwrap().join("f.txt");
    std::fs::write(&path, rows(60)).unwrap();
    let path = path.to_string_lossy().into_owned();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    call(
        &mut session,
        "nav.goto",
        json!({"path": path, "line": 55, "col": 3}),
    );
    let at = json!({"line": 55, "col": 3, "top_line": 50});
    call(&mut session, "nav.update", at);
    call(&mut session, "search.start", json!({"pattern": "row 2"}));
    (File { _dir: dir, path }, session)
}

/// The file closed, written as `text` and opened again.
fn reopen_as(file: &File, session: &mut Session, text: &str) {
    call(session, "doc.close", json!({"path": file.path}));
    std::fs::write(&file.path, text).unwrap();
    call(session, "doc.open", json!({"path": file.path}));
}

fn abort_in_a_file_opened_again_as(text: &str) {
    let (file, mut session) = searching();
    reopen_as(&file, &mut session, text);

    let reached: Value = call(&mut session, "search.abort", json!({}));

    assert_eq!(reached["path"], file.path.as_str(), "{reached}");
    assert_eq!(current(&mut session), reached);
    assert_all_within(&mut session);
}

#[test]
fn abort_in_a_file_opened_again_shorter_goes_to_a_place_within_it() {
    abort_in_a_file_opened_again_as(&rows(2));
}

#[test]
fn abort_in_a_file_opened_again_empty_goes_to_a_place_within_it() {
    abort_in_a_file_opened_again_as("");
}

/// A new search aborts the one in progress as `search.abort` does.
#[test]
fn a_new_search_after_the_file_was_opened_again_shorter_starts_within_it() {
    let (file, mut session) = searching();
    reopen_as(&file, &mut session, &rows(2));

    let found = call(&mut session, "search.start", json!({"pattern": "zz"}));

    assert_eq!(found["match"], Value::Null, "{found}");
    assert_all_within(&mut session);
    call(&mut session, "search.abort", json!({}));
    assert_all_within(&mut session);
}

/// Passes before the fix, and guards it: in a file that is as it was,
/// abort restores the place and the view exactly.
#[test]
fn abort_in_an_unchanged_file_restores_the_exact_place_and_view() {
    for reopen in [false, true] {
        let (file, mut session) = searching();
        let start = json!({
            "path": file.path,
            "pos": {"offset": 371, "line": 55, "col": 3},
            "view": {"top_line": 50, "hscroll": 0},
        });
        assert_ne!(current(&mut session), start, "the search moved");
        if reopen {
            reopen_as(&file, &mut session, &rows(60));
        }

        let reached = call(&mut session, "search.abort", json!({}));

        assert_eq!(reached, start, "opened again: {reopen}");
        assert_eq!(current(&mut session), start, "opened again: {reopen}");
    }
}
