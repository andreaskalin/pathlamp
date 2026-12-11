//! `doc.outline path=<p>` answers from the open document named `p`
//! (a file, or the id of a generated document), as `doc.text` does;
//! a path that is not open is parsed from disk. The diff documents'
//! cases are in `git_diff_outline.rs`.

use std::fs;

use codeless_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A directory with `files` written in it; its canonical path.
fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("codeless-outline-open-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(dir.join(".git")).unwrap();
    for (name, content) in files {
        fs::write(dir.join(name), content).unwrap();
    }
    (temp, dir)
}

fn path_of(dir: &std::path::Path, name: &str) -> String {
    dir.join(name).to_str().unwrap().to_owned()
}

fn texts(outline: &Value) -> Vec<String> {
    outline["headings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap().to_owned())
        .collect()
}

// Criterion 2: a results document has no headings, not an error.

#[test]
fn a_results_document_s_outline_by_its_id_has_no_headings() {
    let (_temp, dir) = project(&[("a.rs", "fn main() {}\n"), ("other.md", "# Other\n")]);
    let mut session = Session::new();
    let handle = call(
        &mut session,
        "search.tree",
        json!({"pattern": "fn main", "path": dir.to_str().unwrap()}),
    );
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(std::time::Duration::from_secs(20)))
        .unwrap();
    call(
        &mut session,
        "doc.open",
        json!({"path": path_of(&dir, "other.md")}),
    );
    let outline = call(
        &mut session,
        "doc.outline",
        json!({"path": "results:search.tree"}),
    );
    assert_eq!(outline, json!({"headings": [], "complete": true}));
}

// Criterion 3: an open markdown file changed on disk and not reloaded.

#[test]
fn an_open_markdown_file_s_outline_by_path_is_the_open_revision_s() {
    let (_temp, dir) = project(&[("a.md", "# Old\n")]);
    let path = path_of(&dir, "a.md");
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": path}));
    fs::write(&path, "# New\n\n## Newer\n").unwrap();
    let outline = call(&mut session, "doc.outline", json!({"path": path}));
    assert_eq!(texts(&outline), ["Old"], "{outline}");
    call(&mut session, "doc.reload", json!({"path": path}));
    let outline = call(&mut session, "doc.outline", json!({"path": path}));
    assert_eq!(texts(&outline), ["New", "Newer"], "{outline}");
}

// Criterion 4: a path that is not open is parsed from disk, a source
// file's outline is the same open or not.

#[test]
fn a_markdown_file_that_is_not_open_is_parsed_from_disk() {
    let (_temp, dir) = project(&[("a.md", "# One\n"), ("b.md", "# Two\n")]);
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": path_of(&dir, "b.md")}),
    );
    let outline = call(
        &mut session,
        "doc.outline",
        json!({"path": path_of(&dir, "a.md")}),
    );
    assert_eq!(texts(&outline), ["One"], "{outline}");
}

#[test]
fn a_source_file_s_outline_is_the_same_open_or_not() {
    let (_temp, dir) = project(&[("a.rs", "fn alpha() {}\nfn beta() {}\n"), ("b.md", "# B\n")]);
    let path = path_of(&dir, "a.rs");
    let mut session = Session::new();
    let closed = call(&mut session, "doc.outline", json!({"path": path}));
    assert_eq!(texts(&closed), ["alpha", "beta"], "{closed}");
    call(
        &mut session,
        "doc.open",
        json!({"path": path_of(&dir, "b.md")}),
    );
    call(&mut session, "doc.open", json!({"path": path}));
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    call(
        &mut session,
        "doc.open",
        json!({"path": path_of(&dir, "b.md")}),
    );
    let open = call(&mut session, "doc.outline", json!({"path": path}));
    assert_eq!(texts(&open), ["alpha", "beta"], "{open}");
}

#[test]
fn a_results_document_is_not_read_as_markdown_whatever_its_lines_look_like() {
    let (_temp, dir) = project(&[("# notes.txt", "needle\n"), ("other.md", "# Other\n")]);
    let mut session = Session::new();
    let handle = call(
        &mut session,
        "search.tree",
        json!({"pattern": "needle", "path": dir.to_str().unwrap()}),
    );
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(std::time::Duration::from_secs(20)))
        .unwrap();
    let text = call(&mut session, "doc.text", json!({}))["text"].to_string();
    assert!(text.contains("# notes.txt"), "the fixture: {text}");
    let by_id = call(
        &mut session,
        "doc.outline",
        json!({"path": "results:search.tree"}),
    );
    assert_eq!(by_id, json!({"headings": [], "complete": true}));
    let current = call(&mut session, "doc.outline", json!({}));
    assert_eq!(current, json!({"headings": [], "complete": true}));
}

#[test]
fn the_help_document_keeps_its_headings_when_named_by_its_id() {
    let (_temp, dir) = project(&[("other.md", "# Other\n")]);
    let mut session = Session::new();
    call(&mut session, "help.open", json!({}));
    let current = call(&mut session, "doc.outline", json!({}));
    assert!(!texts(&current).is_empty(), "the help has headings");
    call(
        &mut session,
        "doc.open",
        json!({"path": path_of(&dir, "other.md")}),
    );
    let by_id = call(&mut session, "doc.outline", json!({"path": "help:keys"}));
    assert_eq!(by_id, current);
}
