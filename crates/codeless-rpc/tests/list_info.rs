//! `session.list` as the client answers it: each running session asked
//! for `session.info` at once, waiting at most half a second.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use codeless_rpc::client::session_list_result;
use codeless_rpc::{Server, socket_path_in};
use serde_json::{Value, json};

fn dir(name: &str) -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("cl-li-{name}-"))
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
    (handle, dir)
}

/// A session that answers `session.info` with `info`.
fn answering(dir: &Path, name: &str, info: Value) -> Server {
    let sink = move |line: String, reply: Sender<String>| {
        let request: Value = serde_json::from_str(&line).unwrap();
        let response = json!({"jsonrpc": "2.0", "id": request["id"], "result": info});
        let _ = reply.send(response.to_string());
        true
    };
    Server::bind(&socket_path_in(dir, name).unwrap(), sink).unwrap()
}

/// A session whose main loop is held: it takes every request and
/// answers none until `held` is emptied.
fn held(dir: &Path, name: &str, held: Arc<Mutex<Vec<Sender<String>>>>) -> Server {
    let sink = move |_: String, reply: Sender<String>| {
        held.lock().unwrap().push(reply);
        true
    };
    Server::bind(&socket_path_in(dir, name).unwrap(), sink).unwrap()
}

#[test]
fn each_session_is_listed_with_what_it_shows() {
    let (_tmp, dir) = dir("show");
    let _a = answering(
        &dir,
        "a",
        json!({"name": "a", "root": "/p/a", "current": "/p/a/README.md", "documents": []}),
    );
    let _b = answering(
        &dir,
        "b",
        json!({"name": "b", "root": "/p/b", "current": null, "documents": []}),
    );
    let result = session_list_result(&dir);
    assert_eq!(
        result,
        json!({"sessions": [
            {"name": "a", "socket": dir.join("a.sock").to_string_lossy(),
             "root": "/p/a", "current": "/p/a/README.md"},
            {"name": "b", "socket": dir.join("b.sock").to_string_lossy(),
             "root": "/p/b", "current": null},
        ]})
    );
}

#[test]
fn a_session_of_a_version_without_root_is_listed_with_name_and_socket() {
    let (_tmp, dir) = dir("old");
    let _old = answering(&dir, "old", json!({"name": "old", "current": "/x.md"}));
    let result = session_list_result(&dir);
    assert_eq!(
        result,
        json!({"sessions": [{"name": "old", "socket": dir.join("old.sock").to_string_lossy()}]})
    );
}

#[test]
fn a_session_that_does_not_answer_in_time_is_listed_with_name_and_socket_and_the_list_is_quick() {
    let (_tmp, dir) = dir("slow");
    let replies = Arc::new(Mutex::new(Vec::new()));
    let _slow = held(&dir, "slow", Arc::clone(&replies));
    let _slow2 = held(&dir, "slow2", Arc::clone(&replies));
    let _quick = answering(
        &dir,
        "quick",
        json!({"name": "quick", "root": "/q", "current": null}),
    );
    let started = Instant::now();
    let result = session_list_result(&dir);
    let took = started.elapsed();
    replies.lock().unwrap().clear();
    assert!(took < Duration::from_millis(1500), "took {took:?}");
    assert!(took >= Duration::from_millis(400), "waited only {took:?}");
    let sessions = result["sessions"].as_array().unwrap();
    assert_eq!(sessions.len(), 3);
    assert_eq!(
        sessions[0],
        json!({"name": "quick", "socket": dir.join("quick.sock").to_string_lossy(),
               "root": "/q", "current": null})
    );
    for (session, name) in sessions[1..].iter().zip(["slow", "slow2"]) {
        assert_eq!(
            *session,
            json!({"name": name, "socket": dir.join(format!("{name}.sock")).to_string_lossy()})
        );
    }
}
