//! `nav.breadcrumbs` through `Session::dispatch`, on a throwaway project.

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use serde_json::{Value, json};

const DOC: &str =
    "intro\n\n# One\n\ntext\n\n## Two\n\ntext\n\n### Three\n\nmore\n\n## Four\n\nend\n\n# Five\n";

/// `.git/`, `a/b/c/doc.md` and `a/b/c/code.rs`.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-crumbs-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("a/b/c")).unwrap();
    fs::write(base.join("a/b/c/doc.md"), DOC).unwrap();
    fs::write(
        base.join("a/b/c/code.rs"),
        "# not a heading\nfn main() {}\n",
    )
    .unwrap();
    (temp, base)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn names(crumbs: &Value) -> Vec<String> {
    crumbs["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap().to_owned())
        .collect()
}

fn trail(crumbs: &Value) -> Vec<(u64, String, String)> {
    crumbs["heading_trail"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            (
                h["level"].as_u64().unwrap(),
                h["text"].as_str().unwrap().to_owned(),
                h["slug"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn at_line(session: &mut Session, line: usize) -> Value {
    call(session, "nav.update", json!({"line": line}));
    call(session, "nav.breadcrumbs", json!({}))
}

fn opened(name: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let (dir, base) = project(name);
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("a/b/c/doc.md")}),
    );
    (dir, session, base)
}

#[test]
fn a_document_three_directories_down_has_four_segments_and_the_document() {
    let (_dir, mut session, base) = opened("segments");
    let crumbs = call(&mut session, "nav.breadcrumbs", json!({}));
    let root = base.file_name().unwrap().to_str().unwrap();
    assert_eq!(names(&crumbs), [root, "a", "b", "c", "doc.md"]);
    let segments = crumbs["segments"].as_array().unwrap();
    assert_eq!(segments[0]["path"], base.to_str().unwrap());
    assert_eq!(
        segments[4]["path"],
        base.join("a/b/c/doc.md").to_str().unwrap()
    );
}

#[test]
fn the_trail_is_the_enclosing_headings_outermost_first() {
    let (_dir, mut session, _) = opened("trail");
    let crumbs = at_line(&mut session, 8);
    assert_eq!(
        trail(&crumbs),
        [
            (1, "One".to_owned(), "one".to_owned()),
            (2, "Two".to_owned(), "two".to_owned())
        ]
    );
}

#[test]
fn a_deeper_heading_extends_the_trail_and_a_sibling_replaces_its_predecessor() {
    let (_dir, mut session, _) = opened("nesting");
    let deep = at_line(&mut session, 12);
    assert_eq!(
        trail(&deep).iter().map(|t| t.0).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    let sibling = at_line(&mut session, 16);
    assert_eq!(
        trail(&sibling)
            .iter()
            .map(|t| t.1.as_str())
            .collect::<Vec<_>>(),
        ["One", "Four"]
    );
    let next = at_line(&mut session, 19);
    assert_eq!(
        trail(&next)
            .iter()
            .map(|t| t.1.as_str())
            .collect::<Vec<_>>(),
        ["Five"]
    );
}

#[test]
fn the_trail_is_empty_above_the_first_heading() {
    let (_dir, mut session, _) = opened("above");
    assert!(trail(&at_line(&mut session, 1)).is_empty());
}

#[test]
fn the_heading_line_itself_is_inside_its_heading() {
    let (_dir, mut session, _) = opened("on-heading");
    assert_eq!(trail(&at_line(&mut session, 3)).len(), 1);
}

#[test]
fn a_source_document_has_segments_and_no_trail() {
    let (_dir, base) = project("source");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("a/b/c/code.rs")}),
    );
    let crumbs = call(&mut session, "nav.breadcrumbs", json!({}));
    assert_eq!(names(&crumbs).last().unwrap(), "code.rs");
    assert!(trail(&crumbs).is_empty());
}

#[test]
fn a_directory_document_has_segments_and_an_empty_trail() {
    let (_dir, base) = project("dir");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base.join("a/b")}));
    let crumbs = call(&mut session, "nav.breadcrumbs", json!({}));
    let root = base.file_name().unwrap().to_str().unwrap();
    assert_eq!(names(&crumbs), [root, "a", "b"]);
    assert!(trail(&crumbs).is_empty());
}

#[test]
fn the_project_root_directory_is_one_segment() {
    let (_dir, base) = project("rootdir");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    let crumbs = call(&mut session, "nav.breadcrumbs", json!({}));
    assert_eq!(crumbs["segments"].as_array().unwrap().len(), 1);
}

#[test]
fn with_no_document_open_it_is_error_1001() {
    let mut session = Session::new();
    let e = session.dispatch("nav.breadcrumbs", json!({})).unwrap_err();
    assert_eq!((e.code(), e.kind()), (1001, "nav.no_document"));
}

#[test]
fn parameters_are_rejected() {
    let (_dir, mut session, _) = opened("params");
    let e = session
        .dispatch("nav.breadcrumbs", json!({"line": 3}))
        .unwrap_err();
    assert_eq!(e.code(), -32602);
}
