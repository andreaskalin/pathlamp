//! Lazy highlighting of an open document's code blocks: a job started
//! through `Session::highlight`, whose results arrive as `doc.progressed`
//! events, nearest the viewport first. No test sleeps: they wait on the
//! job, or on the worker's waker.

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use codeless_command::Event;
use codeless_core::Session;
use codeless_core::jobs::State;
use serde_json::{Value, json};

/// Lines of code in the large fixture's one block.
const LARGE: usize = 3000;

/// The document line (1-based) of code line `i` (0-based) in the large
/// fixture: after `# Large`, a blank line and the opening fence.
fn doc_line(i: usize) -> usize {
    i + 4
}

fn write(name: &str, content: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("codeless-highlight-")
        .tempdir()
        .unwrap();
    let path = temp.path().join(name);
    std::fs::write(&path, content).unwrap();
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    (temp, path)
}

/// A markdown file with one Rust block of [`LARGE`] lines.
fn large(name: &str) -> (tempfile::TempDir, String) {
    let mut md = String::from("# Large\n\n```rust\n");
    for i in 0..LARGE {
        md.push_str(&format!("fn f{i}() -> u32 {{ let s = \"{i}\"; {i} }}\n"));
    }
    md.push_str("```\n");
    write(name, &md)
}

fn open(session: &mut Session, path: &str) {
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
}

fn state(session: &mut Session, job: &str) -> Value {
    session
        .dispatch("job.status", json!({ "job": job }))
        .unwrap()["state"]
        .clone()
}

fn progressed(events: &Receiver<Event>) -> Vec<Value> {
    events
        .try_iter()
        .filter(|e| e.name == "doc.progressed")
        .map(|e| e.data["progress"].clone())
        .collect()
}

#[test]
fn highlighting_returns_a_job_handle_before_the_file_is_highlighted() {
    let mut session = Session::new();
    let (_dir, path) = large("handle.md");
    open(&mut session, &path);
    let events = session.registry().bus().subscribe("doc.progressed");
    let handle = session.highlight(None, None).unwrap();
    assert_eq!(handle.state, State::Running);
    assert_eq!(state(&mut session, &handle.job), "running");
    let at_return = progressed(&events).len();
    let result = session.wait_job(&handle.job, None).unwrap();
    let total = at_return + progressed(&events).len();
    assert!(at_return < total, "{at_return} of {total} chunks before");
    assert_eq!(result["path"], path);
    assert_eq!(result["lines"], LARGE);
    assert_eq!(state(&mut session, &handle.job), "done");
}

#[test]
fn results_are_token_spans_at_document_offsets() {
    let mut session = Session::new();
    let md = "Text\n\n```rust\nfn main() {}\n```\n\n```nosuchlang\nfn x\n```\n";
    let (_dir, path) = write("small.md", md);
    open(&mut session, &path);
    let events = session.registry().bus().subscribe("doc.progressed");
    let handle = session.highlight(Some(&path), None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    let chunks = progressed(&events);
    assert_eq!(chunks.len(), 1, "the unknown language is not highlighted");
    let chunk = &chunks[0];
    assert_eq!(chunk["path"], path);
    assert_eq!(chunk["revision"], 1);
    assert_eq!(chunk["first_line"], 4);
    assert_eq!(chunk["last_line"], 4);
    let fn_at = md.find("fn main").unwrap();
    assert!(
        chunk["tokens"]
            .as_array()
            .unwrap()
            .contains(&json!({"start": fn_at, "end": fn_at + 2, "class": "token.keyword"})),
        "{chunk}"
    );
}

#[test]
fn a_viewport_near_the_end_is_highlighted_before_the_start() {
    let mut session = Session::new();
    let (_dir, path) = large("viewport.md");
    open(&mut session, &path);
    let events = session.registry().bus().subscribe("doc.progressed");
    let viewport = doc_line(2900)..doc_line(2950);
    let handle = session.highlight(None, Some(viewport.clone())).unwrap();
    session.wait_job(&handle.job, None).unwrap();
    let chunks = progressed(&events);
    let covers = |chunk: &Value, line: usize| {
        chunk["first_line"].as_u64().unwrap() as usize <= line
            && line <= chunk["last_line"].as_u64().unwrap() as usize
    };
    let near_end = chunks.iter().position(|c| covers(c, viewport.start));
    let near_start = chunks.iter().position(|c| covers(c, doc_line(0)));
    assert_eq!(near_end, Some(0), "the viewport's chunk comes first");
    assert!(near_start > near_end, "{near_start:?}");
    let lines: u64 = chunks
        .iter()
        .map(|c| c["last_line"].as_u64().unwrap() - c["first_line"].as_u64().unwrap() + 1)
        .sum();
    assert_eq!(lines, LARGE as u64, "every line once");
}

#[test]
fn closing_the_document_cancels_its_highlighting() {
    let mut session = Session::new();
    let (woken, wake) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    let (_dir, path) = large("close.md");
    open(&mut session, &path);
    let handle = session.highlight(None, None).unwrap();
    session.dispatch("doc.close", json!({})).unwrap();
    let after = session.registry().bus().subscribe("doc.*");
    assert_eq!(state(&mut session, &handle.job), "cancelled");
    // The worker has ended once it wakes the loop.
    wake.recv_timeout(Duration::from_secs(120)).unwrap();
    session.collect_jobs();
    assert_eq!(state(&mut session, &handle.job), "cancelled");
    let late: Vec<String> = after.try_iter().map(|e| e.name).collect();
    assert!(late.is_empty(), "{late:?}");
}

#[test]
fn highlighting_a_document_again_cancels_the_first_job() {
    let mut session = Session::new();
    let (_dir, path) = large("again.md");
    open(&mut session, &path);
    let first = session.highlight(None, None).unwrap();
    let second = session.highlight(None, Some(1..2)).unwrap();
    assert_eq!(state(&mut session, &first.job), "cancelled");
    session.wait_job(&second.job, None).unwrap();
    assert_eq!(state(&mut session, &second.job), "done");
}

#[test]
fn highlighting_needs_an_open_document() {
    let mut session = Session::new();
    let error = session.highlight(None, None).unwrap_err();
    assert_eq!(error.kind(), "doc.no_current");
    let error = session
        .highlight(Some("/no/such/file.md"), None)
        .unwrap_err();
    assert_eq!(error.kind(), "doc.not_open");
}

#[test]
fn highlighting_again_cancels_that_documents_job_not_another() {
    let mut session = Session::new();
    let (_dir, other) = write("other.md", "```rust\nfn a() {}\n```\n");
    let (_dir, path) = large("which.md");
    open(&mut session, &other);
    let done = session.highlight(Some(&other), None).unwrap();
    session.wait_job(&done.job, None).unwrap();
    open(&mut session, &path);
    let first = session.highlight(Some(&path), None).unwrap();
    let second = session.highlight(Some(&path), Some(1..2)).unwrap();
    assert_eq!(state(&mut session, &first.job), "cancelled");
    session.wait_job(&second.job, None).unwrap();
}

#[test]
fn cancelling_the_job_stops_its_chunks() {
    let mut session = Session::new();
    let (woken, wake) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    let (_dir, path) = large("cancel.md");
    open(&mut session, &path);
    let events = session.registry().bus().subscribe("doc.progressed");
    let handle = session.highlight(None, None).unwrap();
    session
        .dispatch("job.cancel", json!({ "job": handle.job }))
        .unwrap();
    wake.recv_timeout(Duration::from_secs(120)).unwrap();
    session.collect_jobs();
    let lines: u64 = progressed(&events)
        .iter()
        .map(|c| c["last_line"].as_u64().unwrap() - c["first_line"].as_u64().unwrap() + 1)
        .sum();
    assert!(lines < LARGE as u64, "{lines} lines after cancelling");
}
