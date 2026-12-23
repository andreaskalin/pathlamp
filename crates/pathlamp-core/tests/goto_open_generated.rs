//! `nav.goto` with the path of an open document that has no file (a
//! results list, the help, what a git command made) goes to it, as
//! `doc.open` with that path shows it.

#![cfg(unix)]

mod git_support;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use git_support::BlameFixture;
use pathlamp_command::{Error, code};
use pathlamp_core::Session;
use serde_json::{Value, json};

const LINES: usize = 60;

/// A temporary directory with `f0.txt` and `f1.txt` of sixty lines.
struct Files {
    _dir: tempfile::TempDir,
    root: PathBuf,
    paths: Vec<String>,
}

fn files() -> Files {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-goto-generated-")
        .tempdir()
        .unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let text: String = (1..=LINES).map(|n| format!("row {n}\n")).collect();
    let paths = (0..2)
        .map(|n| {
            let path = root.join(format!("f{n}.txt"));
            fs::write(&path, &text).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect();
    Files {
        _dir: dir,
        root,
        paths,
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn refused(session: &mut Session, method: &str, params: Value) -> Error {
    session.dispatch(method, params.clone()).expect_err(method)
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

fn close(session: &mut Session, path: &str) {
    call(session, "doc.close", json!({ "path": path }));
}

fn current(session: &mut Session) -> String {
    session.current_document().unwrap().path.clone()
}

fn location(session: &mut Session) -> Value {
    call(session, "session.info", json!({}))["location"].clone()
}

fn history(session: &mut Session) -> Vec<Value> {
    let list = call(session, "nav.history", json!({}));
    list["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["location"].clone())
        .collect()
}

fn text_of(session: &mut Session, path: &str) -> String {
    call(session, "doc.text", json!({ "path": path }))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The results list of the sixty matching lines of `f1.txt`, current.
fn results(session: &mut Session, files: &Files) -> String {
    call(
        session,
        "search.filter_lines",
        json!({"path": files.paths[1], "pattern": "row"}),
    );
    let id = current(session);
    assert!(id.starts_with("results:"), "{id}");
    id
}

fn help(session: &mut Session) -> String {
    call(session, "help.open", json!({}));
    current(session)
}

fn job(session: &mut Session, method: &str, params: Value) -> String {
    let handle = call(session, method, params);
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(Duration::from_secs(20)))
        .unwrap();
    current(session)
}

/// With `f0.txt` current after the document `id` was made, `nav.goto` to
/// line 3 of `id` shows it there and is a jump that Back undoes.
fn check_goes_there(session: &mut Session, files: &Files, id: &str) {
    open(session, &files.paths[0]);
    let left = location(session);
    let before = history(session);

    let at = call(session, "nav.goto", json!({"path": id, "line": 3}));
    assert_eq!(at["path"], id);
    assert_eq!(at["pos"]["line"], 3);
    assert_eq!(location(session), at);
    assert_eq!(current(session), id);
    let after = history(session);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    assert_eq!(after.last(), Some(&at));

    assert_eq!(call(session, "nav.back", json!({})), left);
    assert_eq!(current(session), files.paths[0]);
    assert_eq!(call(session, "nav.forward", json!({})), at);
}

#[test]
fn goto_a_line_of_an_open_results_list() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let id = results(&mut session, &files);
    check_goes_there(&mut session, &files, &id);
}

#[test]
fn goto_takes_col_and_offset_in_an_open_results_list() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let id = results(&mut session, &files);
    let text = text_of(&mut session, &id);
    let third: usize = text.split_inclusive('\n').take(2).map(str::len).sum();

    let at = call(
        &mut session,
        "nav.goto",
        json!({"path": id, "line": 3, "col": 2}),
    );
    assert_eq!(at["pos"], json!({"offset": third + 1, "line": 3, "col": 2}));

    let at = call(
        &mut session,
        "nav.goto",
        json!({"path": id, "offset": third}),
    );
    assert_eq!(at["path"], id.as_str());
    assert_eq!(at["pos"], json!({"offset": third, "line": 3, "col": 1}));
}

#[test]
fn goto_a_line_of_the_open_help() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let id = help(&mut session);
    check_goes_there(&mut session, &files, &id);
}

#[test]
fn goto_a_line_of_an_open_git_diff() {
    let files = files();
    let git = BlameFixture::new("goto-diff");
    git.repo.write("src/main.rs", b"fn main() {}\n");
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let id = job(
        &mut session,
        "git.diff",
        json!({"path": git.repo.path("src/main.rs")}),
    );
    assert!(id.starts_with("git:diff:"), "{id}");
    check_goes_there(&mut session, &files, &id);
}

#[test]
fn goto_a_line_of_an_open_git_blame() {
    let files = files();
    let git = BlameFixture::new("goto-blame");
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let id = job(
        &mut session,
        "git.blame",
        json!({"path": git.repo.path("src/main.rs")}),
    );
    assert!(id.starts_with("git:blame:"), "{id}");
    check_goes_there(&mut session, &files, &id);
}

#[test]
fn a_line_past_the_end_of_a_results_list_is_the_error_of_a_file() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let of_a_file = refused(
        &mut session,
        "nav.goto",
        json!({"path": files.paths[0], "line": 1000}),
    );
    assert_eq!(of_a_file.code(), code::INVALID_PARAMS);
    let id = results(&mut session, &files);
    open(&mut session, &files.paths[0]);
    let left = location(&mut session);
    let before = history(&mut session);

    let error = refused(&mut session, "nav.goto", json!({"path": id, "line": 1000}));
    assert_eq!(error.code(), of_a_file.code(), "{error:?}");
    assert_eq!(error.kind(), of_a_file.kind(), "{error:?}");
    assert_eq!(location(&mut session), left);
    assert_eq!(history(&mut session), before);
}

/// `doc.open` looks for an open document of the very name before it
/// looks for a file, so `nav.goto` does too.
#[test]
fn an_open_document_is_taken_before_a_file_of_its_name() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let id = help(&mut session);
    fs::write(files.root.join(&id), "a file\nof that name\n").unwrap();
    open(&mut session, &files.paths[0]);

    let at = call(&mut session, "nav.goto", json!({"path": id, "line": 2}));
    assert_eq!(at["path"], id.as_str());
    assert_eq!(current(&mut session), id);
}

#[test]
fn a_file_with_a_generated_looking_name_is_the_file_when_none_is_open() {
    let files = files();
    for name in ["results:x", "help:keys"] {
        fs::write(files.root.join(name), "a file\nof that name\n").unwrap();
        let mut session = Session::new();
        open(&mut session, &files.paths[0]);
        let at = call(&mut session, "nav.goto", json!({"path": name, "line": 2}));
        assert_eq!(at["path"], files.root.join(name).to_str().unwrap());
        assert_eq!(at["pos"]["line"], 2);
    }
}

#[test]
fn dot_slash_names_the_file_while_the_document_is_open() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let id = help(&mut session);
    fs::write(files.root.join(&id), "a file\n").unwrap();
    open(&mut session, &files.paths[0]);

    let typed = format!("./{id}");
    let at = call(&mut session, "nav.goto", json!({ "path": typed }));
    let path = at["path"].as_str().unwrap();
    assert!(
        path.starts_with(files.root.to_str().unwrap()),
        "{path} is not the file"
    );
}

#[test]
fn a_closed_results_list_is_an_error() {
    let files = files();
    let mut session = Session::new();
    open(&mut session, &files.paths[0]);
    let id = results(&mut session, &files);
    close(&mut session, &id);
    let left = location(&mut session);

    let by_open = refused(&mut session, "doc.open", json!({ "path": id }));
    let by_goto = refused(&mut session, "nav.goto", json!({"path": id, "line": 1}));
    assert_eq!(by_goto.code(), by_open.code(), "{by_goto:?}");
    assert_eq!(by_goto.kind(), by_open.kind(), "{by_goto:?}");
    assert_eq!(location(&mut session), left);
}

#[test]
fn goto_a_line_of_an_open_directory() {
    let files = files();
    let mut session = Session::new();
    let root = files.root.to_str().unwrap();
    open(&mut session, root);
    open(&mut session, &files.paths[0]);

    let at = call(&mut session, "nav.goto", json!({"path": root, "line": 2}));
    assert_eq!(at["path"], root);
    assert_eq!(at["pos"]["line"], 2);
}

#[test]
fn goto_in_markdown_and_source_files_is_unchanged() {
    let files = files();
    for (name, text) in [
        ("notes.md", "# Head\n\nwords\n"),
        ("main.rs", "fn main() {\n    let x = 1;\n}\n"),
    ] {
        let path = files.root.join(name);
        fs::write(&path, text).unwrap();
        let mut session = Session::new();
        open(&mut session, &files.paths[0]);
        let at = call(&mut session, "nav.goto", json!({"path": name, "line": 3}));
        assert_eq!(at["path"], path.to_str().unwrap());
        assert_eq!(at["pos"]["line"], 3);
        assert_eq!(history(&mut session).len(), 2);
    }
}
