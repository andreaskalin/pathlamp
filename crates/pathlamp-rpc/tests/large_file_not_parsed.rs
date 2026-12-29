//! What a script that waits for a large file is answered when the file is
//! not parsed after all, or another document takes its place meanwhile
//! (release 5, large-file-answers-a-script).

mod large_file_socket;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use large_file_socket::*;
use pathlamp_core::command::{Bus, MAX_QUEUED_EVENTS};
use pathlamp_rpc::Server;
use serde_json::{Value, json};

/// A viewer in which a script has asked for `big.csv` with `method`, and
/// waits for it.
#[track_caller]
fn asked(method: &str) -> (Viewer, String, Client) {
    let viewer = Viewer::new();
    let path = viewer.project.file("big.csv", &csv());
    let mut script = viewer.client();
    script.send(1, method, json!({ "path": path }));
    viewer.until_it_waits(&mut script);
    (viewer, path, script)
}

/// The job that reads the file at `path`.
fn job(other: &mut Client, path: &str) -> Value {
    let info = other.call(90, "doc.info", json!({ "path": path }));
    assert_reading(&info);
    info["job"].clone()
}

#[test]
fn when_the_job_fails_the_answer_is_the_text_and_says_so() {
    let (viewer, path, mut script) = asked("doc.open");
    viewer.broken.store(true, Ordering::SeqCst);
    viewer.gate.open();
    let opened = script.result(1);
    assert_whole(&opened, "text", 1);
    assert_eq!(opened["parse_failed"], true, "{opened}");
    let info = script.call(2, "doc.info", json!({ "path": path }));
    assert_eq!(opened, as_opened(info));
    // It is not tried again: the next answer comes at once.
    assert_eq!(script.call(3, "doc.open", json!({ "path": path })), opened);
}

#[test]
fn when_the_job_is_cancelled_the_answer_is_the_text() {
    let (viewer, path, mut script) = asked("doc.open");
    let mut other = viewer.client();
    let job = job(&mut other, &path);
    other.call(2, "job.cancel", json!({ "job": job }));
    let opened = script.result(1);
    assert_whole(&opened, "text", 1);
    assert_eq!(opened.get("parse_failed"), None, "{opened}");
}

#[test]
fn when_the_file_is_reloaded_the_answer_is_the_new_document() {
    let (viewer, path, mut script) = asked("doc.open");
    viewer.project.file("big.csv", "a,b\n1,2\n");
    let mut other = viewer.client();
    let reloaded = other.call(2, "doc.reload", json!({ "path": path }));
    assert_whole(&reloaded, "table", 2);
    let opened = script.result(1);
    assert_whole(&opened, "table", 2);
    assert_eq!(opened["blocks"], reloaded["blocks"]);
}

#[track_caller]
fn cancelled_by_a_close(method: &str) {
    let (viewer, path, mut script) = asked(method);
    let mut other = viewer.client();
    let job = job(&mut other, &path);
    other.call(2, "doc.close", json!({ "path": path }));
    let answer = script.answer(1);
    assert_eq!(answer.get("result"), None, "{answer}");
    assert_eq!(answer["error"]["code"], 1005, "{answer}");
    assert_eq!(answer["error"]["data"]["kind"], "job.cancelled");
    assert_eq!(answer["error"]["data"]["job"], job);
    // The connection goes on.
    assert_eq!(script.call(3, "rpc.ping", json!({})), json!({}));
}

#[test]
fn when_the_file_is_closed_doc_open_is_error_1005() {
    cancelled_by_a_close("doc.open");
}

#[test]
fn when_the_file_is_closed_nav_goto_is_error_1005() {
    cancelled_by_a_close("nav.goto");
}

/// By a client that asks for both in one turn of the loop.
#[test]
fn when_the_file_is_closed_and_opened_again_the_answer_is_the_new_document() {
    let (viewer, path, mut script) = asked("doc.open");
    let mut other = viewer.client();
    let request = |id: u64, method: &str| json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"path": path}});
    other.write(&json!([request(2, "doc.close"), request(3, "doc.open")]));
    other.line();
    viewer.gate.open();
    assert_whole(&script.result(1), "table", 2);
}

#[test]
fn when_the_job_fails_or_is_cancelled_nav_goto_is_answered_with_its_place() {
    for fails in [true, false] {
        let (viewer, path, mut script) = asked("nav.goto");
        assert!(!script.has_answer(), "the job runs");
        if fails {
            viewer.broken.store(true, Ordering::SeqCst);
            viewer.gate.open();
        } else {
            let mut other = viewer.client();
            let job = job(&mut other, &path);
            other.call(2, "job.cancel", json!({ "job": job }));
        }
        let location = script.result(1);
        assert_eq!(location["path"], path, "{location}");
        assert_eq!(location["pos"]["line"], 1, "{location}");
    }
}

#[test]
fn a_server_that_stops_ends_the_wait_without_an_answer() {
    let (mut viewer, _path, mut script) = asked("doc.open");
    let began = Instant::now();
    viewer.server.shutdown();
    // Under the five seconds after which it gives a connection up.
    assert!(began.elapsed() < Duration::from_secs(4));
    let rest = script.rest();
    assert!(rest.is_empty(), "{rest:?}");
}

/// A server whose loop is the test's: `doc.open` starts the job `j1`, the
/// first status of which is answered `running` only after it has ended and
/// more events than a queue holds have been published. `info` is what
/// `doc.info` says then.
fn ended_in_a_burst(info: Value) -> (tempfile::TempDir, Server) {
    let dir = tempfile::Builder::new()
        .prefix("cl-large-")
        .tempdir()
        .unwrap();
    let bus = Bus::new();
    let (publisher, statuses) = (bus.clone(), AtomicUsize::new(0));
    let sink = move |line: String, reply: Sender<String>| {
        let request: Value = serde_json::from_str(&line).unwrap();
        let result = match request["method"].as_str().unwrap() {
            "doc.open" => json!({
                "path": "/big.csv", "kind": "text", "revision": 1, "blocks": 9,
                "complete": false, "job": "j1",
            }),
            "doc.info" => info.clone(),
            "job.status" if statuses.fetch_add(1, Ordering::SeqCst) > 0 => {
                json!({"job": "j1", "state": "done", "result": {}})
            }
            "job.status" => {
                for other in 0..MAX_QUEUED_EVENTS {
                    let ended = json!({"job": format!("other{other}"), "state": "done"});
                    publisher.publish("job.finished", ended);
                }
                publisher.publish("job.finished", json!({"job": "j1", "state": "done"}));
                json!({"job": "j1", "state": "running"})
            }
            method => panic!("{method}"),
        };
        let response = json!({"jsonrpc": "2.0", "id": request["id"], "result": result});
        reply.send(response.to_string()).is_ok()
    };
    let server = Server::bind_with_events(&dir.path().join("s.sock"), sink, bus).unwrap();
    (dir, server)
}

/// Neither does the wait hang, nor does the answer have what only
/// `doc.info` says.
#[test]
fn a_wait_whose_event_was_dropped_among_many_is_answered() {
    let (_dir, server) = ended_in_a_burst(json!({
        "path": "/big.csv", "kind": "table", "revision": 2, "blocks": 1,
        "unwatched": "inotify watch limit reached",
    }));
    let mut script = Client::connect(&server.path());
    let opened = script.call(1, "doc.open", json!({"path": "/big.csv"}));
    let parsed = json!({"path": "/big.csv", "kind": "table", "revision": 2, "blocks": 1});
    assert_eq!(opened, parsed);
}
