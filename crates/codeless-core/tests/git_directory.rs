//! Where a git command runs: in the directory a directory document
//! lists, and not in the "directory" of a document that has no file.

#![cfg(unix)]

mod git_support;

use std::time::Duration;

use codeless_core::Session;
use codeless_core::command::Error;
use git_support::Fixture;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn show(session: &mut Session, id: &str) -> Result<Value, Error> {
    let handle = session.dispatch("git.show", json!({ "id": id }))?;
    let job = handle["job"].as_str().unwrap().to_owned();
    session.wait_job(&job, Some(TIMEOUT))
}

#[test]
fn from_a_directory_document_git_runs_in_that_directory() {
    let fixture = Fixture::new("dir-document");
    let mut session = Session::new();
    let root = fixture.repo.root().display().to_string();
    let opened = call(&mut session, "doc.open", json!({ "path": root }));
    assert_eq!(opened["kind"], "directory", "{opened}");
    let shown = show(&mut session, &fixture.second).unwrap_or_else(|e| panic!("git.show: {e:?}"));
    assert_eq!(
        shown["path"],
        format!("git:show:{}", fixture.second),
        "{shown}"
    );
}

#[test]
fn from_a_file_document_git_runs_in_the_file_s_directory() {
    let fixture = Fixture::new("file-document");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture.repo.path("notes.txt")}),
    );
    let shown = show(&mut session, &fixture.second).unwrap_or_else(|e| panic!("git.show: {e:?}"));
    assert_eq!(shown["parents"], json!([fixture.root]), "{shown}");
}

#[test]
fn from_a_results_document_git_runs_in_the_working_directory() {
    let fixture = Fixture::new("results-document");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture.repo.path("notes.txt")}),
    );
    let filtered = call(
        &mut session,
        "search.filter_lines",
        json!({"pattern": "one"}),
    );
    assert_eq!(filtered["document"]["kind"], "results", "{filtered}");
    // `results:filter_lines:<path>` has a parent that is no directory: git
    // told to run there would fail with "cannot change to". In the working
    // directory the id is unknown (or there is no repository).
    let error = show(&mut session, &"1".repeat(40)).unwrap_err();
    assert_ne!(error.kind(), "git.failed", "{error:?}");
}
