//! `doc.links check=true` through `Session::dispatch`, on a throwaway
//! project: the registered link resolver decides what is broken.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use pathlamp_core::Session;

/// A project with `.git` and `main.md`. Links, in order: l1 other.md,
/// l2 gone.md, l3 #intro, l4 #nowhere, l5 other.md#second,
/// l6 other.md#missing, l7 src.rs#nothing, l8 an unreachable URL,
/// l9 mailto:, l10 a footnote reference.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-links-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::write(
        base.join("main.md"),
        "# Intro\n\n[one](other.md) [two](gone.md) [three](#intro) [four](#nowhere)\n\
         [five](other.md#second) [six](other.md#missing) [seven](src.rs#nothing)\n\
         [eight](http://127.0.0.1:1/never) [nine](mailto:a@b.c) note[^n]\n\n[^n]: body\n",
    )
    .unwrap();
    fs::write(base.join("other.md"), "# First\n\n# Second\n").unwrap();
    fs::write(base.join("src.rs"), "fn main() {}\n").unwrap();
    (temp, base)
}

fn links(name: &str, params: impl FnOnce(&str) -> Value) -> Vec<Value> {
    let (_dir, base) = project(name);
    let path = base.join("main.md").to_string_lossy().into_owned();
    let result = Session::new().dispatch("doc.links", params(&path)).unwrap();
    result["links"].as_array().unwrap().clone()
}

fn broken(links: &[Value]) -> Vec<Option<bool>> {
    links.iter().map(|l| l["broken"].as_bool()).collect()
}

#[test]
fn a_link_to_an_existing_file_is_not_broken_and_to_a_missing_one_is() {
    let links = links("files", |p| json!({"path": p, "check": true}));
    assert_eq!(links[0]["broken"], false);
    assert_eq!(links[1]["broken"], true);
}

#[test]
fn without_check_no_link_has_broken() {
    for params in [
        |p: &str| json!({"path": p}),
        |p: &str| json!({"path": p, "check": false}),
    ] {
        let links = links("unchecked", params);
        assert_eq!(links.len(), 10);
        assert!(links.iter().all(|l| l.get("broken").is_none()));
    }
}

#[test]
fn an_anchor_is_checked_against_the_headings_of_its_target() {
    let links = links("anchors", |p| json!({"path": p, "check": true}));
    let flags: Vec<_> = broken(&links);
    assert_eq!(flags[2], Some(false), "#intro in the same document");
    assert_eq!(flags[3], Some(true), "#nowhere in the same document");
    assert_eq!(flags[4], Some(false), "other.md#second");
    assert_eq!(flags[5], Some(true), "other.md#missing");
    assert_eq!(flags[6], Some(false), "a slug on a non-markdown file");
}

#[test]
fn external_urls_and_footnotes_are_never_broken() {
    let links = links("external", |p| json!({"path": p, "check": true}));
    assert_eq!(broken(&links)[7..], [Some(false); 3]);
}

#[test]
fn links_of_the_current_document_can_be_checked() {
    let (_dir, base) = project("current");
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({"path": base.join("main.md")}))
        .unwrap();
    let result = session
        .dispatch("doc.links", json!({"check": true}))
        .unwrap();
    assert_eq!(result["links"][1]["broken"], true);
}
