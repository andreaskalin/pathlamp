//! `fs.resolve` through `Session::dispatch`.

use std::fs;

use codeless_core::Session;
use serde_json::{Value, json};

fn resolve(target: &str, from: &str) -> Value {
    Session::new()
        .dispatch("fs.resolve", json!({"target": target, "from": from}))
        .unwrap()
}

/// A project with `.git`, `docs/{README,architecture}.md`, `src/main.rs`,
/// `a b.md`, and `outside/o.md` next to it.
fn project(name: &str) -> std::path::PathBuf {
    let base = std::env::temp_dir().join(format!("codeless-fs-cmd-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    for dir in [".git", "docs", "src", "../outside"] {
        fs::create_dir_all(base.join("project").join(dir)).unwrap();
    }
    for file in [
        "docs/README.md",
        "docs/architecture.md",
        "src/main.rs",
        "a b.md",
        "../outside/o.md",
    ] {
        fs::write(base.join("project").join(file), "x\n").unwrap();
    }
    base
}

fn s(path: &std::path::Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn resolves_against_the_documents_directory() {
    let base = project("dir");
    let root = base.join("project");
    let r = resolve("architecture.md", s(&root.join("docs/README.md")));
    assert_eq!(r["path"], s(&root.join("docs/architecture.md")));
    assert_eq!(r["exists"], true);
    assert_eq!(r["outside_root"], false);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn resolves_against_the_project_root() {
    let base = project("root");
    let root = base.join("project");
    let r = resolve("docs/architecture.md", s(&root.join("src/main.rs")));
    assert_eq!(r["path"], s(&root.join("docs/architecture.md")));
    assert_eq!(r["exists"], true);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn line_suffix_and_anchor_are_exclusive() {
    let base = project("suffix");
    let from = s(&base.join("project/docs/README.md")).to_owned();
    let line = resolve("file.md#L10", &from);
    assert_eq!(line["pos"], json!({"line": 10, "col": 1}));
    assert!(line.get("anchor").is_none());
    let anchor = resolve("file.md#usage", &from);
    assert_eq!(anchor["anchor"], "usage");
    assert!(anchor.get("pos").is_none());
    let col = resolve("file.rs:12:5", &from);
    assert_eq!(col["pos"], json!({"line": 12, "col": 5}));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn percent_escapes_match_a_name_with_a_space() {
    let base = project("percent");
    let root = base.join("project");
    let r = resolve("a%20b.md", s(&root.join("docs/README.md")));
    assert_eq!(r["path"], s(&root.join("a b.md")));
    assert_eq!(r["exists"], true);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn outside_the_root_is_reported_and_still_resolved() {
    let base = project("outside");
    let root = base.join("project");
    let r = resolve("../../outside/o.md", s(&root.join("docs/README.md")));
    assert_eq!(r["exists"], true);
    assert_eq!(r["outside_root"], true);
    assert_eq!(r["path"], s(&root.join("docs/../../outside/o.md")));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_missing_target_is_not_an_error() {
    let base = project("missing");
    let r = resolve("nope.md", s(&base.join("project/docs/README.md")));
    assert_eq!(r["exists"], false);
    fs::remove_dir_all(base).unwrap();
}
