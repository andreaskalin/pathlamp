//! The job an outline starts, beyond its first run: it is started once
//! for a document and revision, also when it did not end `done`, and
//! again for a document that was closed and opened anew.

use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use pathlamp_core::Session;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The highlighting jobs `job.list` has, as `(job, state)`.
fn jobs(session: &mut Session) -> Vec<(String, String)> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == "doc.highlight")
        .map(|j| {
            (
                j["job"].as_str().unwrap().to_owned(),
                j["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// Holds every highlighting job of `session` at its start, until the
/// sender returned is dropped.
fn hold(session: &mut Session) -> Sender<()> {
    let (open, opened) = mpsc::channel::<()>();
    let opened = Mutex::new(opened);
    session.hold_highlighting(move || {
        let _ = opened.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    open
}

fn nothing_yet() -> Value {
    json!({"headings": [], "complete": false})
}

fn pair(job: &str, state: &str) -> (String, String) {
    (job.to_owned(), state.to_owned())
}

#[test]
fn an_outline_asked_again_after_its_job_was_cancelled_starts_no_second_job() {
    let mut session = Session::new();
    let _gate = hold(&mut session);
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture("code/symbols.rs")}),
    );
    call(&mut session, "doc.outline", json!({}));
    assert_eq!(jobs(&mut session), [pair("j1", "running")]);
    call(&mut session, "job.cancel", json!({"job": "j1"}));
    assert_eq!(call(&mut session, "doc.outline", json!({})), nothing_yet());
    assert_eq!(
        call(&mut session, "sym.outline", json!({}))["complete"],
        false
    );
    assert_eq!(jobs(&mut session), [pair("j1", "cancelled")]);
}

#[test]
fn a_highlight_after_the_outlines_job_was_cancelled_still_completes_the_outline() {
    let mut session = Session::new();
    let gate = hold(&mut session);
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture("code/symbols.rs")}),
    );
    call(&mut session, "doc.outline", json!({}));
    call(&mut session, "job.cancel", json!({"job": "j1"}));
    let second = session.highlight(None, None).unwrap();
    drop(gate);
    session
        .wait_job(&second.job, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(
        call(&mut session, "doc.outline", json!({}))["complete"],
        true
    );
}

#[test]
fn a_document_closed_and_opened_again_gets_a_job_for_its_outline_again() {
    let mut session = Session::new();
    let path = fixture("code/symbols.rs");
    call(&mut session, "doc.open", json!({"path": path}));
    call(&mut session, "doc.outline", json!({}));
    session
        .wait_job("j1", Some(Duration::from_secs(30)))
        .unwrap();
    call(&mut session, "doc.close", json!({}));
    call(&mut session, "doc.open", json!({"path": path}));
    assert_eq!(call(&mut session, "doc.outline", json!({})), nothing_yet());
    session
        .wait_job("j2", Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(
        call(&mut session, "doc.outline", json!({}))["complete"],
        true
    );
    assert_eq!(jobs(&mut session), [pair("j1", "done"), pair("j2", "done")]);
}

#[test]
fn asking_after_the_job_has_finished_leaves_it_the_only_job_and_done() {
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": fixture("code/symbols.rs")}),
    );
    call(&mut session, "doc.outline", json!({}));
    session
        .wait_job("j1", Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(
        call(&mut session, "doc.outline", json!({}))["complete"],
        true
    );
    call(&mut session, "sym.outline", json!({}));
    assert_eq!(jobs(&mut session), [pair("j1", "done")]);
}
