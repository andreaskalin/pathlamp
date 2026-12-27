//! What the tests of `doc.draw` share: a session with a text open, and the
//! result of the job.

#![allow(dead_code)]

use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

pub const DIAGRAM: &str = "flowchart TD\n    a[Alpha] --> b[Beta]\n";

pub fn file(text: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-doc-draw-formula-")
        .tempdir()
        .unwrap();
    let path = temp.path().join("notes.md");
    std::fs::write(&path, text).unwrap();
    let path = path.to_string_lossy().into_owned();
    (temp, path)
}

/// A session with `text` open as the current document.
pub fn opened(text: &str) -> (Session, tempfile::TempDir) {
    let (temp, path) = file(text);
    let mut session = Session::new();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    (session, temp)
}

/// The result of the job `doc.draw` starts.
#[track_caller]
pub fn draw(session: &mut Session, params: Value) -> Value {
    let handle = session
        .dispatch("doc.draw", params.clone())
        .unwrap_or_else(|e| panic!("doc.draw {params}: {e:?}"));
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle_job(&handle).expect("a job's handle").to_owned();
    session.wait_job(&job, None).unwrap()
}

pub fn unsupported(block: &str) -> Value {
    json!({"block": block, "reason": "unsupported"})
}
