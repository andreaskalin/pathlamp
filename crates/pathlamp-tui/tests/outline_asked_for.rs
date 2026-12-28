//! For which documents the viewer asks `doc.outline` by itself (release 5,
//! document-shared-with-the-view, criterion 2): once for one that may have
//! headings, never for a kind that has none, where the command had the whole
//! document copied to say so.
//!
//! The command is replaced by one that notes the paths it is asked for.

#[cfg(unix)]
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;
mod job_gate_common;

use std::cell::RefCell;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use git_support::BlameFixture;
use job_gate_common::*;
use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_term::ColorDepth;
use pathlamp_tui::EventLoop;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

thread_local! {
    /// The paths asked for; the loop runs on the test's thread.
    static ASKED: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct Asked {
    path: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct Nothing {
    headings: Vec<Value>,
    complete: bool,
}

fn noting(registry: &mut Registry) -> Result<(), RegisterError> {
    assert!(registry.unregister("doc.outline"));
    registry.register(
        CommandSpec::new(
            "doc.outline",
            Layer::Primitive,
            Stability::Unstable,
            "Notes that it was asked.",
        ),
        |asked: Asked| -> Result<Nothing, Error> {
            ASKED.with_borrow_mut(|all| all.push(asked.path));
            Ok(Nothing {
                headings: Vec::new(),
                complete: true,
            })
        },
    )
}

/// How often `doc.outline` was asked since this was last called.
fn asked() -> usize {
    ASKED.with_borrow_mut(std::mem::take).len()
}

fn directory(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-outline-asked-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    (tmp, dir)
}

fn viewer(path: &Path) -> EventLoop {
    let mut session = Session::with_extensions(&[pathlamp_tui::register, noting]);
    session.set_cache_dir(None);
    viewing(session, path.to_str().unwrap(), ColorDepth::Rgb)
}

#[test]
fn the_outline_of_a_document_that_may_have_one_is_asked_for() {
    let files = [
        ("notes.md", "# One\n"),
        ("code.rs", "fn one() {}\n"),
        ("data.json", "{\"a\": 1}\n"),
        // Of kind `text`, and data by what it holds.
        ("data.txt", "{\"a\": 1}\n"),
    ];
    let (_tmp, dir) = directory(&files);
    for (name, _) in files {
        let mut view = viewer(&dir.join(name));
        assert!(asked() >= 1, "{name}");
        ok(&mut view, "doc.reload", json!({}));
        assert!(asked() >= 1, "{name}, reloaded");
    }
}

/// Opened, reloaded, and come back to from a document that has headings.
#[test]
fn the_outline_of_a_kind_that_has_none_is_not_asked_for() {
    let files = [("table.csv", "a,b\n1,2\n"), ("words.txt", "some words\n")];
    let (_tmp, dir) = directory(&files);
    std::fs::write(dir.join("notes.md"), "# One\n").unwrap();
    let mut asked_for = Vec::new();
    for (name, _) in files {
        let mut view = viewer(&dir.join(name));
        let opened = asked();
        ok(&mut view, "doc.reload", json!({}));
        let reloaded = asked();
        ok(&mut view, "doc.open", json!({"path": dir.join("notes.md")}));
        assert!(asked() >= 1, "the premise: asked for the other");
        ok(&mut view, "nav.back", json!({}));
        asked_for.push((name, [opened, reloaded, asked()]));
    }
    // A results list, of the file shown last.
    let mut view = viewer(&dir.join("words.txt"));
    asked();
    ok(
        &mut view,
        "search.filter_lines",
        json!({"pattern": "words"}),
    );
    assert_eq!(ok(&mut view, "doc.info", json!({}))["kind"], "results");
    asked_for.push(("results", [asked(), 0, 0]));
    let none = asked_for.iter().all(|(_, times)| *times == [0, 0, 0]);
    assert!(
        none,
        "asked for at the opening, a reload and back: {asked_for:?}"
    );
}

#[cfg(unix)]
#[test]
fn the_outline_of_a_blame_is_not_asked_for() {
    let fixture = BlameFixture::new("tui-outline-asked");
    let file = fixture.repo.path("escape.txt");
    let mut view = viewer(Path::new(&file));
    asked();
    ok(&mut view, "git.blame", json!({ "path": file }));
    settle(&mut view, "git.blame");
    assert_eq!(ok(&mut view, "doc.info", json!({}))["kind"], "blame");
    assert_eq!(asked(), 0, "times that `doc.outline` was asked for a blame");
}
