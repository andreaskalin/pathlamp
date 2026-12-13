//! `nav.goto` with relative paths, through `Session::dispatch`: beside
//! the current document first, then the project root.

use std::fs;
use std::path::PathBuf;

use pathlamp_command::code;
use pathlamp_core::Session;
use serde_json::{Value, json};

/// A project (it has `.git`) with `README.md` and `docs/x.md` at the
/// root, `a/README.md`, `a/b/doc.md` and `crates/c.md`.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-goto-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    for dir in [".git", "docs", "a/b", "crates"] {
        fs::create_dir_all(base.join(dir)).unwrap();
    }
    for (file, text) in [
        ("README.md", "# root readme\n"),
        ("docs/x.md", "# root docs x\n"),
        ("a/README.md", "# a readme\n"),
        ("a/b/doc.md", "# doc\n"),
        ("crates/c.md", "# c\n"),
    ] {
        fs::write(base.join(file), text).unwrap();
    }
    (temp, base)
}

fn open(session: &mut Session, path: PathBuf) {
    session.dispatch("doc.open", json!({"path": path})).unwrap();
}

fn goto(session: &mut Session, path: &str) -> Result<Value, pathlamp_command::Error> {
    session.dispatch("nav.goto", json!({"path": path}))
}

#[test]
fn a_relative_path_is_taken_beside_the_document_before_the_root() {
    let (_dir, base) = project("beside");
    let mut session = Session::new();
    open(&mut session, base.join("a/b/doc.md"));
    let at = goto(&mut session, "../README.md").unwrap();
    assert_eq!(at["path"], base.join("a/README.md").to_str().unwrap());
}

#[test]
fn a_relative_path_not_beside_the_document_is_taken_under_the_root() {
    let (_dir, base) = project("root");
    let mut session = Session::new();
    open(&mut session, base.join("crates/c.md"));
    let at = goto(&mut session, "docs/x.md").unwrap();
    assert_eq!(at["path"], base.join("docs/x.md").to_str().unwrap());
}

#[test]
fn a_missing_relative_path_is_not_found_and_names_the_path_beside_the_document() {
    let (_dir, base) = project("missing");
    let mut session = Session::new();
    open(&mut session, base.join("crates/c.md"));
    let error = goto(&mut session, "nope.md").unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert!(
        error
            .message()
            .contains(base.join("crates/nope.md").to_str().unwrap()),
        "{}",
        error.message()
    );
}

#[test]
fn an_absolute_path_is_taken_as_it_is() {
    let (_dir, base) = project("absolute");
    let mut session = Session::new();
    open(&mut session, base.join("crates/c.md"));
    let at = goto(&mut session, base.join("README.md").to_str().unwrap()).unwrap();
    assert_eq!(at["path"], base.join("README.md").to_str().unwrap());
}

#[test]
fn a_relative_path_from_a_directory_listing_is_taken_inside_it() {
    let (_dir, base) = project("dir-inside");
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::write(base.join("sub/a.txt"), "inside\n").unwrap();
    let mut session = Session::new();
    session
        .dispatch("dir.open", json!({"path": base.join("sub")}))
        .unwrap();
    let at = goto(&mut session, "a.txt").unwrap();
    assert_eq!(at["path"], base.join("sub/a.txt").to_str().unwrap());
}
