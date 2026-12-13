//! `fs.root` through `Session::dispatch`: the project root of a path,
//! of the current document, or of the working directory.

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use serde_json::{Value, json};

/// A project with a `.git` directory and `src/main.rs`, canonical.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-fs-root-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("src")).unwrap();
    fs::write(base.join("src/main.rs"), "fn main() {}\n").unwrap();
    (temp, base)
}

fn root(session: &mut Session, params: Value) -> String {
    session.dispatch("fs.root", params).unwrap()["root"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn the_root_of_a_path_is_the_nearest_ancestor_with_git() {
    let (_dir, base) = project("path");
    let file = base.join("src/main.rs");
    let mut session = Session::new();
    assert_eq!(
        root(&mut session, json!({"path": file})),
        base.to_str().unwrap()
    );
    assert_eq!(
        root(&mut session, json!({"path": base.join("src")})),
        base.to_str().unwrap()
    );
}

#[test]
fn without_a_path_the_root_is_that_of_the_current_document() {
    let (_dir, base) = project("document");
    let file = base.join("src/main.rs");
    let mut session = Session::new();
    session.dispatch("nav.goto", json!({"path": file})).unwrap();
    assert_eq!(root(&mut session, json!({})), base.to_str().unwrap());
}

#[test]
fn without_a_path_or_document_the_root_is_that_of_the_working_directory() {
    let mut session = Session::new();
    let found = PathBuf::from(root(&mut session, json!({})));
    let here = fs::canonicalize(std::env::current_dir().unwrap()).unwrap();
    assert!(here.starts_with(&found), "{found:?} is not above {here:?}");
    assert!(found.join(".git").exists(), "{found:?} holds no .git");
}
