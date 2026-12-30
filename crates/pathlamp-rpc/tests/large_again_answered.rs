//! `doc.reload` of a large file on a socket is answered when the new text is
//! parsed, with what it has always answered, and everything asked after it on
//! that connection is about the new document; the loop, the keys and the
//! other connections go on meanwhile, with the old one (release 5,
//! large-file-read-again).

mod large_file_socket;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use large_file_socket::*;
use serde_json::{Value, json};

/// The big table of `csv` with a row more under its header, at line 2.
fn changed() -> String {
    csv().replacen('\n', "\n-1,new,row,1,x\n", 1)
}

/// The markdown with a paragraph more at its start.
fn changed_markdown() -> String {
    format!("Changed.\n\n{}", markdown())
}

/// A viewer on `name`, which is parsed at revision 2; its next jobs are
/// held. A client that has asked for nothing yet.
#[track_caller]
fn parsed(name: &str, text: &str) -> (Viewer, String, Client) {
    let viewer = Viewer::new();
    let path = viewer.project.file(name, text);
    let mut script = viewer.client();
    script.send(1, "doc.open", json!({ "path": path }));
    viewer.gate.wait_arrived(1);
    viewer.gate.release(1);
    assert_eq!(script.result(1)["revision"], 2);
    viewer.forget_asked();
    let script = viewer.client();
    (viewer, path, script)
}

/// [`parsed`], whose file has changed, and a script that has asked for a
/// `doc.reload` and waits for it: it is not answered.
#[track_caller]
fn asked() -> (Viewer, String, Client) {
    let (viewer, path, mut script) = parsed("big.csv", &csv());
    viewer.project.file("big.csv", &changed());
    script.send(1, "doc.reload", json!({ "path": path }));
    waits(&viewer, &mut script);
    (viewer, path, script)
}

#[track_caller]
fn waits(viewer: &Viewer, script: &mut Client) {
    viewer.until_it_waits(script);
    if script.has_answer() {
        panic!("answered before the file is parsed: {}", script.line());
    }
}

/// The info of a document, without what only `doc.info` says and without
/// what only `doc.reload` does.
fn but_places(mut answer: Value) -> Value {
    for only in ["unwatched", "stage", "line"] {
        answer.as_object_mut().unwrap().remove(only);
    }
    answer
}

#[test]
fn doc_reload_is_answered_with_the_new_document() {
    let (viewer, path, mut script) = asked();
    viewer.gate.open();
    let reloaded = script.result(1);
    assert_whole(&reloaded, "table", 3);
    assert_eq!(reloaded["path"], path);
    assert_eq!(reloaded["stage"], "text", "{reloaded}");
    assert_eq!(reloaded["line"], 2, "{reloaded}");
    let info = script.call(2, "doc.info", json!({}));
    assert_eq!(but_places(reloaded), but_places(info));
}

/// Sent in one go, without waiting for the answer.
#[test]
fn what_is_sent_right_after_doc_reload_is_about_the_new_document() {
    let (viewer, path, mut script) = parsed("big.md", &markdown());
    viewer.project.file("big.md", &changed_markdown());
    script.send(1, "doc.reload", json!({ "path": path }));
    script.send(2, "doc.blocks", json!({}));
    script.send(3, "doc.outline", json!({}));
    waits(&viewer, &mut script);
    viewer.gate.open();
    let reloaded = script.result(1);
    assert_whole(&reloaded, "markdown", 3);
    assert_eq!(reloaded["line"], 1, "{reloaded}");
    let blocks = script.result(2);
    assert_eq!(blocks["blocks"][0]["kind"], "paragraph", "the old text");
    let outline = script.result(3);
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"][0]["text"], "Part 0");
}

/// The other connection has the old document, whole, until then.
#[test]
fn the_keys_and_other_connections_are_served_while_it_waits() {
    let (viewer, path, mut script) = asked();
    let mut other = viewer.client();
    assert_eq!(other.call(2, "rpc.ping", json!({})), json!({}));
    let info = as_opened(other.call(3, "doc.info", json!({ "path": path })));
    assert_eq!(info["kind"], "table", "{info}");
    assert_eq!(info["revision"], 2, "{info}");
    assert_eq!(info["complete"], false, "{info}");
    assert!(info["job"].is_string(), "{info}");
    assert_eq!(other.block_kinds(4), ["table"]);
    viewer.types("left");
    let ran = viewer.ran.recv_timeout(WATCHDOG).expect("the key's");
    assert!(ran.starts_with("nav.back"), "{ran}");
    assert!(!script.has_answer(), "the file is not parsed yet");
    viewer.gate.open();
    assert_whole(&script.result(1), "table", 3);
}

#[test]
fn a_file_that_did_not_change_is_answered_without_a_line() {
    let (viewer, path, mut script) = parsed("big.csv", &csv());
    script.send(1, "doc.reload", json!({ "path": path }));
    waits(&viewer, &mut script);
    viewer.gate.open();
    let reloaded = script.result(1);
    assert_whole(&reloaded, "table", 3);
    assert_eq!(reloaded["stage"], "exact", "{reloaded}");
    assert_eq!(reloaded.get("line"), None, "{reloaded}");
}

/// The change was told by the watcher first, whose reload runs: the script's
/// is the one after it, and its answer is of the last text.
#[test]
fn a_reload_while_the_file_is_read_again_is_answered_after_the_last_text() {
    let (viewer, path, mut script) = parsed("big.csv", &csv());
    viewer.project.file("big.csv", &changed());
    let watchers = viewer.reader_runs("doc.reload", &path);
    assert!(watchers["job"].is_string(), "{watchers}");
    let last = format!("{}last,row,x,1,y\n", changed());
    viewer.project.file("big.csv", &last);
    script.send(1, "doc.reload", json!({ "path": path }));
    waits(&viewer, &mut script);
    viewer.gate.release(1);
    // The job of the last text has come: that of the first is over.
    viewer.gate.wait_arrived(3);
    let mut other = viewer.client();
    let info = other.call(2, "doc.info", json!({ "path": path }));
    assert_eq!(info["revision"], 3, "{info}");
    assert!(!script.has_answer(), "a job still reads the file");
    viewer.gate.open();
    let reloaded = script.result(1);
    assert_whole(&reloaded, "table", 4);
    assert_eq!(reloaded["line"], json!(last.lines().count()));
}

#[test]
fn two_scripts_that_reload_the_same_file_are_both_answered() {
    let (viewer, path, mut first) = asked();
    let mut second = viewer.client();
    viewer.forget_asked();
    second.send(2, "doc.reload", json!({ "path": path }));
    waits(&viewer, &mut second);
    viewer.gate.open();
    for reloaded in [first.result(1), second.result(2)] {
        assert_whole(&reloaded, "table", 4);
    }
}

#[test]
fn after_a_notification_the_next_request_finds_the_new_document() {
    let (viewer, path, mut script) = parsed("big.csv", &csv());
    viewer.project.file("big.csv", &changed());
    script.notify("doc.reload", json!({ "path": path }));
    script.send(1, "doc.info", json!({}));
    waits(&viewer, &mut script);
    viewer.gate.open();
    // Its first line is that of the request: the notification has none.
    assert_whole(&as_opened(script.result(1)), "table", 3);
}

/// Carried out in one turn of the loop: with the old document and the job,
/// whose result is the answer that a single request has.
#[test]
fn an_array_of_requests_is_answered_at_once_with_the_job() {
    let (viewer, path, mut script) = parsed("big.csv", &csv());
    viewer.project.file("big.csv", &changed());
    let request = |id: u64, method: &str| json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"path": path}});
    script.write(&json!([request(1, "doc.reload"), request(2, "doc.info")]));
    let answers: Value = serde_json::from_str(&script.line()).unwrap();
    let reloaded = &answers[0]["result"];
    assert_eq!(reloaded["revision"], 2, "{answers}");
    assert_eq!(reloaded["complete"], false, "{answers}");
    assert!(reloaded["job"].is_string(), "{answers}");
    assert_eq!(*reloaded, as_opened(answers[1]["result"].clone()));
    script.send(3, "job.wait", json!({"job": reloaded["job"]}));
    viewer.gate.open();
    let waited = script.result(3);
    assert_whole(&waited, "table", 3);
    assert_eq!(waited["stage"], "text", "{waited}");
    assert_eq!(waited["line"], 2, "{waited}");
}

/// The answer comes, and does not claim that the file was reloaded: an
/// error, or the info of the document that stays.
#[track_caller]
fn is_told_that_nothing_came(script: &mut Client) {
    let answer = script.answer(1);
    if let Some(result) = answer.get("result") {
        assert_whole(result, "table", 2);
        assert_eq!(result.get("line"), None, "{result}");
    } else {
        assert!(answer["error"]["code"].is_i64(), "{answer}");
    }
}

#[test]
fn when_the_job_fails_the_script_is_answered_and_the_next_reload_works() {
    let (viewer, path, mut script) = asked();
    viewer.gate.wait_arrived(2);
    viewer.broken.store(true, Ordering::SeqCst);
    viewer.gate.open();
    is_told_that_nothing_came(&mut script);
    let info = as_opened(script.call(2, "doc.info", json!({ "path": path })));
    assert_whole(&info, "table", 2);
    viewer.broken.store(false, Ordering::SeqCst);
    let reloaded = script.call(3, "doc.reload", json!({ "path": path }));
    assert_whole(&reloaded, "table", 3);
    assert_eq!(reloaded["line"], 2, "{reloaded}");
}

#[test]
fn when_the_job_is_cancelled_the_script_is_answered() {
    let (viewer, path, mut script) = asked();
    let mut other = viewer.client();
    let info = other.call(2, "doc.info", json!({ "path": path }));
    other.call(3, "job.cancel", json!({"job": info["job"]}));
    is_told_that_nothing_came(&mut script);
}

#[test]
fn when_the_file_is_closed_the_answer_is_error_1005() {
    let (viewer, path, mut script) = asked();
    let mut other = viewer.client();
    let info = other.call(2, "doc.info", json!({ "path": path }));
    other.call(3, "doc.close", json!({ "path": path }));
    let answer = script.answer(1);
    assert_eq!(answer.get("result"), None, "{answer}");
    assert_eq!(answer["error"]["code"], 1005, "{answer}");
    assert_eq!(answer["error"]["data"]["kind"], "job.cancelled");
    assert_eq!(answer["error"]["data"]["job"], info["job"]);
    // The connection goes on.
    assert_eq!(script.call(4, "rpc.ping", json!({})), json!({}));
}

/// By a reload to a small text, which needs no job.
#[test]
fn when_the_file_is_small_meanwhile_the_answer_is_the_document_there_is() {
    let (viewer, path, mut script) = asked();
    viewer.project.file("big.csv", "a,b\n1,2\n");
    let mut other = viewer.client();
    let small = other.call(2, "doc.reload", json!({ "path": path }));
    assert_whole(&small, "table", 3);
    let reloaded = script.result(1);
    assert_whole(&reloaded, "table", 3);
    assert_eq!(reloaded["blocks"], small["blocks"]);
}

#[test]
fn a_server_that_stops_ends_the_wait_without_an_answer() {
    let (mut viewer, _path, mut script) = asked();
    let began = Instant::now();
    viewer.server.shutdown();
    // Under the five seconds after which it gives a connection up.
    assert!(began.elapsed() < Duration::from_secs(4));
    let rest = script.rest();
    assert!(rest.is_empty(), "{rest:?}");
}
