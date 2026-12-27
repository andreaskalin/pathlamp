//! What is refused as it was: a socket and a device that somebody types,
//! and a pipe, a socket and a device that nobody typed, in a session
//! that streams (`serve`) and in one that does not (story
//! process-substitution-opens; the second in full in `pipe_links.rs`).
#![cfg(unix)]

mod common;
mod typed_pipes_common;

use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;

use serde_json::{Value, json};
use typed_pipes_common::*;

/// A name that says the kind, one that says nothing known, and none.
const ENDINGS: [&str; 3] = [".md", ".unknownext", ""];

/// A socket or a device `name` that is there.
fn special(place: &Place, what: &str, name: &str) -> String {
    let path = place.path(name);
    match what {
        "socket" => drop(UnixListener::bind(&path).unwrap()),
        _ => symlink("/dev/zero", &path).unwrap(),
    }
    path
}

#[test]
fn guard_a_typed_socket_or_device_is_refused_in_a_session_that_streams() {
    let place = Place::new();
    let server = Server::start(&place);
    for what in ["socket", "device"] {
        for ending in ENDINGS {
            let path = special(&place, what, &format!("{what}{ending}"));
            for method in ["doc.open", "nav.goto"] {
                let error = server.error(method, json!({ "path": path }));
                assert_error(&error, 1003, "doc.unreadable");
                if what == "device" {
                    let message = error["message"].as_str().unwrap();
                    assert!(message.ends_with("is a device"), "{error}");
                }
            }
        }
    }
    let error = server.error("doc.open", json!({"path": "/dev/null"}));
    assert_says(&error, "/dev/null", "device");
    assert!(server.open_paths().is_empty());
}

#[test]
fn guard_a_typed_socket_or_device_is_refused_by_run() {
    let place = Place::new();
    for what in ["socket", "device"] {
        for ending in ENDINGS {
            let name = format!("{what}{ending}");
            special(&place, what, &name);
            for method in ["doc.open", "nav.goto", "doc.parse"] {
                let script = format!("exec \"$P\" run {method} path={name}");
                let (code, _, err) = place.bash(&script, "");
                assert_eq!(code, Some(1), "{script}: {err}");
                let error: Value = serde_json::from_str(&err).unwrap();
                assert_error(&error, 1003, "doc.unreadable");
            }
        }
    }
}

/// A link in a document, an entry of a directory list and the next file
/// of a directory: nobody typed the pipe.
#[test]
fn guard_a_pipe_that_nobody_typed_is_refused_in_a_session_that_streams() {
    for ending in ENDINGS {
        let place = Place::new();
        let name = format!("list/p{ending}");
        fs::create_dir(place.path("list")).unwrap();
        let pipe = place.pipe(&name);
        place.write("main.md", &format!("# Head\n\n[go]({name})\n"));
        let server = Server::start(&place);
        server.open("main.md");
        let links = json!({"path": "main.md", "check": true});
        let links = server.result("doc.links", links);
        assert_eq!(links["links"][0]["broken"], true, "{links}");
        let error = server.error("nav.follow", json!({"link": "l1"}));
        assert_says(&error, &pipe, "named pipe");
        server.open(&place.path("list"));
        server.result("nav.update", json!({"line": 1}));
        let error = server.error("dir.enter", json!({}));
        assert_says(&error, &pipe, "named pipe");
        assert!(nobody_reads(&pipe), "{name} was opened");
    }
}
