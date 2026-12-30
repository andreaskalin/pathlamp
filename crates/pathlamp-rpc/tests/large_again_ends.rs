//! What a script gets on a socket when the job of its `doc.reload` ends
//! without a document, and what does not wait for such a job (release 5,
//! large-file-read-again).

mod large_file_socket;

use std::sync::atomic::Ordering;

use large_file_socket::*;
use serde_json::{Value, json};

/// A viewer on a table that is parsed, at revision 2; its next jobs are held.
fn parsed() -> (Viewer, String, Client) {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    script.send(1, "doc.open", json!({ "path": path }));
    viewer.gate.wait_arrived(1);
    viewer.gate.release(1);
    assert_whole(&script.result(1), "table", 2);
    viewer.forget_asked();
    (viewer, path, script)
}

/// The kind of the error that answers the request 2.
#[track_caller]
fn refused(script: &mut Client) -> (Value, Value) {
    let answer = script.answer(2);
    assert_eq!(answer.get("result"), None, "{answer}");
    let error = &answer["error"];
    (error["code"].clone(), error["data"]["kind"].clone())
}

/// The old document's info would look like a reload that worked.
#[test]
fn a_job_that_fails_or_is_cancelled_is_the_error_of_the_reload() {
    let (viewer, path, mut script) = parsed();
    script.send(2, "doc.reload", json!({ "path": path }));
    viewer.gate.wait_arrived(2);
    viewer.broken.store(true, Ordering::SeqCst);
    viewer.gate.release(1);
    assert_eq!(refused(&mut script).1, "job.panicked");
    viewer.broken.store(false, Ordering::SeqCst);

    viewer.forget_asked();
    script.send(2, "doc.reload", json!({ "path": path }));
    viewer.until_it_waits(&mut script);
    let mut other = viewer.client();
    let info = other.call(3, "doc.info", json!({ "path": path }));
    other.call(4, "job.cancel", json!({"job": info["job"]}));
    assert_eq!(refused(&mut script), (json!(1005), json!("job.cancelled")));
}

/// A change came while the job ran, which is read when that has failed.
#[test]
fn after_a_job_that_fails_the_remembered_reload_is_the_answer() {
    let (viewer, path, mut script) = parsed();
    script.send(2, "doc.reload", json!({ "path": path }));
    viewer.gate.wait_arrived(2);
    viewer.project.file("big.csv", &format!("{}1,2\n", csv()));
    viewer.reader_runs("doc.reload", &path);
    viewer.broken.store(true, Ordering::SeqCst);
    viewer.gate.release(1);
    // The job of the remembered one has come.
    viewer.gate.wait_arrived(3);
    viewer.broken.store(false, Ordering::SeqCst);
    viewer.gate.open();
    assert_whole(&script.result(2), "table", 3);
}

/// The watcher's reload was first, and its text is older than the request:
/// the script's own is the one that fails.
#[test]
fn a_remembered_reload_that_fails_is_an_error_though_the_job_before_it_did_not() {
    let (viewer, path, mut script) = parsed();
    viewer.reader_runs("doc.reload", &path);
    script.send(2, "doc.reload", json!({ "path": path }));
    viewer.until_it_waits(&mut script);
    viewer.gate.release(1);
    viewer.gate.wait_arrived(3);
    viewer.broken.store(true, Ordering::SeqCst);
    viewer.gate.release(1);
    assert_eq!(refused(&mut script).1, "job.panicked");
    let info = script.call(3, "doc.info", json!({ "path": path }));
    assert_whole(&as_opened(info), "table", 3);
}

/// The script's reload is remembered behind the watcher's, and `replace`
/// takes the file away before it is made: the answer is what `doc.reload`
/// says of the file when no job reads it.
#[track_caller]
fn is_told_why(replace: impl FnOnce(&str)) {
    let (viewer, path, mut script) = parsed();
    viewer.reader_runs("doc.reload", &path);
    script.send(2, "doc.reload", json!({ "path": path }));
    viewer.until_it_waits(&mut script);
    replace(&path);
    viewer.gate.release(1);
    let answer = script.answer(2);
    let info = script.call(3, "doc.info", json!({ "path": path }));
    assert_whole(&as_opened(info), "table", 3);
    script.send(4, "doc.reload", json!({ "path": path }));
    let error = script.answer(4)["error"].take();
    assert!(error["code"].is_i64(), "{error}");
    assert_eq!(answer.get("result"), None, "{answer}");
    assert_eq!(answer["error"], error);
}

#[test]
fn a_file_that_is_gone_when_it_is_to_be_read_is_an_error() {
    is_told_why(|path| std::fs::remove_file(path).unwrap());
}

#[test]
fn a_directory_in_the_place_of_the_file_is_an_error() {
    is_told_why(|path| {
        std::fs::remove_file(path).unwrap();
        std::fs::create_dir(path).unwrap();
    });
}

/// The text of the second job was read after the request, so a file that
/// never stops changing keeps no script waiting.
#[test]
fn a_file_that_changes_during_every_job_is_answered_after_the_second() {
    let (viewer, path, mut script) = parsed();
    let change = |row: &str| {
        let text = format!("{}{row}\n", csv());
        viewer.project.file("big.csv", &text);
        viewer.reader_runs("doc.reload", &path);
        text.lines().count()
    };
    script.send(2, "doc.reload", json!({ "path": path }));
    viewer.until_it_waits(&mut script);
    let line = change("1,first");
    viewer.gate.release(1);
    viewer.gate.wait_arrived(3);
    assert!(
        !script.has_answer(),
        "its text may be older than the request"
    );
    change("2,second");
    viewer.gate.release(1);
    // The third job is held.
    viewer.gate.wait_arrived(4);
    let reloaded = script.result(2);
    assert_whole(&reloaded, "table", 4);
    assert_eq!(reloaded["line"], line, "{reloaded}");
    let info = script.call(3, "doc.info", json!({ "path": path }));
    assert_eq!(info["revision"], 4, "{info}");
    assert!(info["job"].is_string(), "{info}");
}

/// Its own text was read, whatever became of the file since.
#[test]
fn a_file_that_is_gone_after_the_second_job_is_no_error() {
    let (viewer, path, mut script) = parsed();
    script.send(2, "doc.reload", json!({ "path": path }));
    viewer.until_it_waits(&mut script);
    viewer.reader_runs("doc.reload", &path);
    viewer.gate.release(1);
    viewer.gate.wait_arrived(3);
    viewer.reader_runs("doc.reload", &path);
    std::fs::remove_file(&path).unwrap();
    viewer.gate.release(1);
    let reloaded = script.result(2);
    assert_whole(&reloaded, "table", 4);
    assert_eq!(reloaded.get("unread"), None, "{reloaded}");
}

/// The document that is open is whole.
#[test]
fn opening_and_going_to_a_file_that_is_read_again_is_answered_at_once() {
    let (viewer, path, mut script) = parsed();
    let info = viewer.reader_runs("doc.reload", &path);
    assert!(info["job"].is_string(), "{info}");
    assert_eq!(script.call(2, "doc.open", json!({ "path": path })), info);
    let there = script.call(3, "nav.goto", json!({"path": path, "line": 7}));
    assert_eq!(there["pos"]["line"], 7, "{there}");
}
