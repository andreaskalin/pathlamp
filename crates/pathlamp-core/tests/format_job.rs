//! The plan of a large JSON document is made by a job (code 6,
//! format-large-job): `Session::format` answers `Pending` with the
//! job's id at once, the job ends with `doc.finished` of `doc.format`,
//! and then the plan is there. A line longer than `format.max_line` is
//! `TooLong`, never formatted. Closing or reloading the document
//! cancels the job, and no plan of the old revision is used. A JSON
//! Lines file needs no job.
//!
//! A test holds the worker with `Session::hold_formatting`, so that
//! what a running job looks like does not depend on timing.

use std::sync::{Arc, Condvar, Mutex};

use pathlamp_core::{Format, Session};
use serde_json::{Value, json};

/// A gate a held worker waits at until the test opens it.
#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn wait(&self) {
        let (open, changed) = &*self.0;
        let mut open = open.lock().unwrap();
        while !*open {
            open = changed.wait(open).unwrap();
        }
    }

    fn open(&self) {
        let (open, changed) = &*self.0;
        *open.lock().unwrap() = true;
        changed.notify_all();
    }
}

/// More than `INLINE_BYTES` (256 KiB) on one line.
fn large_one_line() -> String {
    let items: Vec<String> = (0..12_000)
        .map(|n| format!("{{\"id\":{n},\"label\":\"item {n}\"}}"))
        .collect();
    let text = format!("[{}]\n", items.join(","));
    assert!(text.len() > 256 * 1024, "{}", text.len());
    text
}

fn write(name: &str, text: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-format-job-")
        .tempdir()
        .unwrap();
    let path = temp.path().join(name);
    std::fs::write(&path, text).unwrap();
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    (temp, path)
}

/// The cap these tests were written for: a one-line file over
/// `INLINE_BYTES` needs a job only if its line may be formatted at all,
/// and the default cap (64 KiB) is below `INLINE_BYTES`.
const MAX_LINE: u64 = 1_048_576;

fn capped(session: &mut Session) {
    session
        .dispatch(
            "config.set",
            json!({"name": "format.max_line", "value": MAX_LINE}),
        )
        .unwrap();
}

fn opened(path: &str) -> Session {
    let mut session = Session::new();
    capped(&mut session);
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    session
}

fn held(path: &str) -> (Session, Gate) {
    let mut session = Session::new();
    let gate = Gate::default();
    let at = gate.clone();
    session.hold_formatting(move || at.wait());
    capped(&mut session);
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    (session, gate)
}

fn pending(format: Format) -> String {
    match format {
        Format::Pending { job, .. } => job,
        other => panic!("not pending: {other:?}"),
    }
}

fn state(session: &mut Session, job: &str) -> Value {
    session.dispatch("job.status", json!({"job": job})).unwrap()["state"].clone()
}

#[test]
fn a_large_document_is_pending_with_a_job_and_ready_when_it_is_done() {
    let (_dir, path) = write("big.json", &large_one_line());
    let (mut session, gate) = held(&path);
    let finished = session.registry().bus().subscribe("doc.finished");
    let job = pending(session.format());
    assert_eq!(state(&mut session, &job), "running");
    // Asked again, it is the same job, not another.
    assert_eq!(pending(session.format()), job);
    gate.open();
    session.wait_job(&job, None).unwrap();
    match session.format() {
        Format::Ready(plan) => assert_eq!(plan.kind(), pathlamp_data::Kind::Json),
        other => panic!("not ready: {other:?}"),
    }
    let events: Vec<_> = finished.try_iter().collect();
    assert!(
        events
            .iter()
            .any(|e| e.data["command"] == "doc.format" && e.data["job"] == json!(job)),
        "{events:?}"
    );
}

#[test]
fn a_document_of_a_small_size_is_ready_at_once() {
    let (_dir, path) = write("small.json", "[1,2,3]\n");
    let mut session = opened(&path);
    assert!(matches!(session.format(), Format::Ready(_)));
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    assert_eq!(jobs["jobs"].as_array().map(Vec::len), Some(0), "{jobs}");
}

#[test]
fn a_large_invalid_document_is_invalid_when_the_job_is_done() {
    let mut text = large_one_line();
    text.insert_str(text.len() - 2, ",}");
    let (_dir, path) = write("bad.json", &text);
    let mut session = opened(&path);
    let job = pending(session.format());
    session.wait_job(&job, None).unwrap();
    match session.format() {
        Format::Invalid { kind, line, .. } => {
            assert_eq!(kind, pathlamp_data::Kind::Json);
            assert_eq!(line, 1);
        }
        other => panic!("not invalid: {other:?}"),
    }
}

#[test]
fn a_json_lines_file_needs_no_job_whatever_its_size() {
    let record = "{\"id\":1,\"level\":\"info\",\"msg\":\"request handled\"}\n";
    let (_dir, path) = write("big.jsonl", &record.repeat(10_000));
    let mut session = opened(&path);
    assert!(matches!(session.format(), Format::Ready(_)));
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    assert_eq!(jobs["jobs"].as_array().map(Vec::len), Some(0), "{jobs}");
}

#[test]
fn a_line_longer_than_the_cap_is_too_long_with_no_job() {
    let text = large_one_line();
    let (_dir, path) = write("big.json", &text);
    let mut session = Session::new();
    session
        .dispatch(
            "config.set",
            json!({"name": "format.max_line", "value": 100_000}),
        )
        .unwrap();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    match session.format() {
        Format::TooLong { bytes } => assert_eq!(bytes, text.len() - 1),
        other => panic!("not too long: {other:?}"),
    }
    let jobs = session.dispatch("job.list", json!({})).unwrap();
    assert_eq!(jobs["jobs"].as_array().map(Vec::len), Some(0), "{jobs}");
}

#[test]
fn a_small_document_with_a_line_over_the_cap_is_too_long() {
    let (_dir, path) = write("small.json", &format!("[\"{}\"]\n", "x".repeat(60)));
    let mut session = Session::new();
    session
        .dispatch(
            "config.set",
            json!({"name": "format.max_line", "value": 50}),
        )
        .unwrap();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    assert!(matches!(session.format(), Format::TooLong { bytes: 64 }));
}

#[test]
fn closing_the_document_cancels_the_job() {
    let (_dir, path) = write("big.json", &large_one_line());
    let (mut session, gate) = held(&path);
    let job = pending(session.format());
    session.dispatch("doc.close", json!({})).unwrap();
    assert_eq!(state(&mut session, &job), "cancelled");
    gate.open();
}

#[test]
fn reloading_the_document_cancels_the_job_and_the_old_plan_is_not_used() {
    let (_dir, path) = write("big.json", &large_one_line());
    let (mut session, gate) = held(&path);
    let old = pending(session.format());
    // The new revision is not valid JSON.
    let mut broken = large_one_line();
    broken.insert_str(0, "oops");
    std::fs::write(&path, broken).unwrap();
    session.dispatch("doc.reload", json!({})).unwrap();
    assert_eq!(state(&mut session, &old), "cancelled");
    let new = pending(session.format());
    assert_ne!(new, old);
    gate.open();
    session.wait_job(&new, None).unwrap();
    // The text no longer starts as JSON: it is not data at all, and
    // nothing of the old revision's plan is left.
    assert!(
        matches!(session.format(), Format::NotData | Format::Invalid { .. }),
        "the old plan was used"
    );
}

#[test]
fn a_cancelled_job_leaves_no_plan() {
    let (_dir, path) = write("big.json", &large_one_line());
    let (mut session, gate) = held(&path);
    let job = pending(session.format());
    session.dispatch("job.cancel", json!({"job": job})).unwrap();
    gate.open();
    // Asked again, a new job is made, as nothing was kept.
    let again = pending(session.format());
    assert_ne!(again, job);
}

/// Long enough that a worker that is not held has long finished.
fn a_while() {
    std::thread::sleep(std::time::Duration::from_millis(400));
}

#[test]
fn a_held_job_is_still_running_after_a_while_and_done_when_let_go() {
    let (_dir, path) = write("big.json", &large_one_line());
    let (mut session, gate) = held(&path);
    let job = pending(session.format());
    a_while();
    assert_eq!(state(&mut session, &job), "running");
    assert_eq!(pending(session.format()), job);
    gate.open();
    session.wait_job(&job, None).unwrap();
    assert!(matches!(session.format(), Format::Ready(_)));
}

#[test]
fn a_line_exactly_as_long_as_the_cap_is_formatted() {
    let line = format!("[\"{}\"]", "x".repeat(46));
    assert_eq!(line.len(), 50);
    let (_dir, path) = write("edge.json", &format!("{line}\n"));
    let mut session = Session::new();
    session
        .dispatch(
            "config.set",
            json!({"name": "format.max_line", "value": 50}),
        )
        .unwrap();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    assert!(matches!(session.format(), Format::Ready(_)));
}

#[test]
fn a_markdown_document_that_looks_like_json_is_not_data() {
    let (_dir, path) = write("notes.md", "{\"a\": 1}\n");
    let mut session = opened(&path);
    assert!(matches!(session.format(), Format::NotData));
    let (_dir, path) = write("main.rs", "fn main() {}\n");
    let mut session = opened(&path);
    assert!(matches!(session.format(), Format::NotData));
}

#[test]
fn an_invalid_document_says_the_line_and_column_where_it_stopped() {
    let (_dir, path) = write("bad.json", "{\n  \"a\": 1,\n  \"b\": ?\n}\n");
    let mut session = opened(&path);
    match session.format() {
        Format::Invalid {
            line, col, offset, ..
        } => {
            assert_eq!((line, col), (3, 8), "offset {offset}");
        }
        other => panic!("not invalid: {other:?}"),
    }
}
