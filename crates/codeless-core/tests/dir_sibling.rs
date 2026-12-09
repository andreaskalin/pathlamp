//! `dir.sibling` through `Session::dispatch`, on a throwaway directory.

use std::fs;
use std::path::PathBuf;

use codeless_core::Session;
use serde_json::{Value, json};

/// `sub/`, `a.md`, `b.md`, `c.png`, `d.bin` (a NUL byte), `e.md` and
/// the hidden `.h.md`.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("codeless-sibling-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join("sub")).unwrap();
    for md in ["a.md", "b.md", "e.md", ".h.md"] {
        fs::write(base.join(md), "# t\n").unwrap();
    }
    fs::write(base.join("c.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    fs::write(base.join("d.bin"), b"\x00\x01\x02\x03").unwrap();
    (temp, base)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn viewing(name: &str, file: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let (dir, base) = project(name);
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": base.join(file)}));
    (dir, session, base)
}

fn current(session: &mut Session) -> String {
    call(session, "session.info", json!({}))["location"]["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn step(session: &mut Session, direction: &str) -> Value {
    call(session, "dir.sibling", json!({"direction": direction}))
}

#[test]
fn next_opens_the_following_file_and_returns_the_location() {
    let (_dir, mut session, base) = viewing("next", "a.md");
    let result = step(&mut session, "next");
    assert_eq!(
        result["location"]["path"],
        json!(base.join("b.md").to_string_lossy())
    );
    assert_eq!(current(&mut session), base.join("b.md").to_string_lossy());
}

#[test]
fn next_opens_no_directory_document() {
    let (_dir, mut session, base) = viewing("nodir", "a.md");
    step(&mut session, "next");
    let info = call(&mut session, "doc.info", json!({}));
    assert_ne!(info["kind"], "directory");
    let err = session
        .dispatch("dir.find", json!({"text": "b", "direction": "next"}))
        .unwrap_err();
    assert_eq!(err.code(), 1001, "no directory document in {base:?}");
}

#[test]
fn prev_returns_to_the_preceding_file() {
    let (_dir, mut session, base) = viewing("prev", "b.md");
    let result = step(&mut session, "prev");
    assert_eq!(
        result["location"]["path"],
        json!(base.join("a.md").to_string_lossy())
    );
}

#[test]
fn directories_images_and_binary_files_are_stepped_over() {
    let (_dir, mut session, base) = viewing("over", "b.md");
    step(&mut session, "next");
    assert_eq!(current(&mut session), base.join("e.md").to_string_lossy());
    step(&mut session, "prev");
    assert_eq!(current(&mut session), base.join("b.md").to_string_lossy());
}

#[test]
fn past_the_last_or_before_the_first_file_is_1002_no_sibling() {
    let (_dir, mut session, _) = viewing("end", "e.md");
    let err = session
        .dispatch("dir.sibling", json!({"direction": "next"}))
        .unwrap_err();
    assert_eq!((err.code(), err.kind()), (1002, "dir.no_sibling"));
    let (_dir, mut session, _) = viewing("start", "a.md");
    let err = session
        .dispatch("dir.sibling", json!({"direction": "prev"}))
        .unwrap_err();
    assert_eq!((err.code(), err.kind()), (1002, "dir.no_sibling"));
}

#[test]
fn it_pushes_the_file_it_left_and_back_returns_to_it() {
    let (_dir, mut session, base) = viewing("history", "a.md");
    step(&mut session, "next");
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], json!(base.join("a.md").to_string_lossy()));
}

#[test]
fn the_order_of_an_open_directory_listing_decides() {
    let (_dir, mut session, base) = viewing("order", "b.md");
    call(&mut session, "dir.open", json!({"path": base}));
    call(
        &mut session,
        "dir.sort",
        json!({"by": "name", "reverse": true}),
    );
    call(&mut session, "nav.goto", json!({"path": base.join("b.md")}));
    step(&mut session, "next");
    assert_eq!(current(&mut session), base.join("a.md").to_string_lossy());
}

#[test]
fn a_current_dotfile_is_found_and_hidden_off_hides_it_from_other_files() {
    let (_dir, mut session, base) = viewing("dot", ".h.md");
    step(&mut session, "next");
    assert_eq!(current(&mut session), base.join("a.md").to_string_lossy());
    let err = session
        .dispatch("dir.sibling", json!({"direction": "prev"}))
        .unwrap_err();
    assert_eq!(err.kind(), "dir.no_sibling");
}

#[test]
fn a_directory_or_results_document_is_1003_not_a_file() {
    let (_dir, mut session, base) = viewing("kinds", "a.md");
    call(&mut session, "dir.open", json!({"path": base}));
    let err = session
        .dispatch("dir.sibling", json!({"direction": "next"}))
        .unwrap_err();
    assert_eq!((err.code(), err.kind()), (1003, "dir.not_a_file"));
    call(&mut session, "nav.goto", json!({"path": base.join("a.md")}));
    call(
        &mut session,
        "search.filter_lines",
        json!({"path": base.join("a.md"), "pattern": "t"}),
    );
    let kind = call(&mut session, "doc.info", json!({}))["kind"].clone();
    assert_eq!(kind, "results");
    let err = session
        .dispatch("dir.sibling", json!({"direction": "next"}))
        .unwrap_err();
    assert_eq!((err.code(), err.kind()), (1003, "dir.not_a_file"));
}

#[test]
fn with_no_document_it_is_1001() {
    let mut session = Session::new();
    let err = session
        .dispatch("dir.sibling", json!({"direction": "next"}))
        .unwrap_err();
    assert_eq!((err.code(), err.kind()), (1001, "nav.no_document"));
}

#[test]
fn a_current_file_deleted_meanwhile_is_1001_no_entry() {
    let (_dir, mut session, base) = viewing("gone", "a.md");
    fs::remove_file(base.join("a.md")).unwrap();
    let err = session
        .dispatch("dir.sibling", json!({"direction": "next"}))
        .unwrap_err();
    assert_eq!((err.code(), err.kind()), (1001, "dir.no_entry"));
}
