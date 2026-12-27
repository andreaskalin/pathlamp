//! A pipe is opened once, by a thread that is not the main loop,
//! whatever is asked of it after (story process-substitution-opens).
//!
//! What an open of a named pipe takes is gone, and one with no writer
//! waits, so both show: the first writer's text is in the document only
//! if nobody else took it, and once that writer has ended a pipe that is
//! opened again has a reader, which `nobody_reads` sees.
#![cfg(unix)]

mod common;
mod typed_pipes_common;

use pathlamp_ptytest::Harness;
use serde_json::json;
use typed_pipes_common::*;

const TEXT: &str = "# Head\n\nthe only writer's words\n";

const NAMES: [&str; 4] = ["p.md", "p.csv", "p.unknownext", "p"];

/// Waits until the reader has let go of a pipe that has ended.
#[track_caller]
fn let_go(path: &str) {
    until(&format!("the reader of {path} to end"), || {
        nobody_reads(path).then_some(())
    });
}

#[test]
fn a_pipe_is_opened_once_whatever_is_asked_of_it() {
    for name in NAMES {
        let place = Place::new();
        let path = place.pipe(name);
        let server = Server::start(&place);
        let _writer = waiting_writer(&place, &path, TEXT);
        server.open(&path);
        server.complete(&path);
        server.shows(&path, TEXT);
        let_go(&path);
        let file = place.path("other.md");
        for (method, params) in [
            ("doc.open", json!({ "path": path })),
            ("doc.reload", json!({ "path": path })),
            ("nav.goto", json!({"path": path, "line": 2})),
            ("doc.text", json!({ "path": path })),
            ("doc.parse", json!({ "path": path })),
            ("doc.outline", json!({ "path": path })),
            ("doc.links", json!({"path": path, "check": true})),
            ("mark.set", json!({"name": "A", "path": path, "line": 1})),
            ("doc.open", json!({ "path": file })),
            ("nav.back", json!({})),
            ("nav.jump", json!({"index": 0})),
            ("doc.close", json!({ "path": path })),
            ("doc.open", json!({ "path": path })),
            ("doc.close", json!({ "path": path })),
            ("nav.goto", json!({ "path": path })),
            ("doc.close", json!({ "path": path })),
            ("mark.jump", json!({"name": "A"})),
        ] {
            server.result(method, params.clone());
            assert!(nobody_reads(&path), "{name}: {method} {params} opened it");
        }
        assert_eq!(server.text(&path), TEXT, "{name}");
        assert_eq!(server.info(&path)["complete"], true, "{name}");
    }
}

/// While the open of a pipe that has no writer waits, the main loop
/// answers, and one writer is all the pipe needs, however often it was
/// opened by name.
#[test]
fn the_open_that_waits_is_not_the_main_loops_and_is_the_only_one() {
    for name in NAMES {
        let place = Place::new();
        let path = place.pipe(name);
        let server = Server::start(&place);
        for (method, params) in [
            ("doc.open", json!({ "path": path })),
            ("nav.goto", json!({ "path": path })),
            ("doc.reload", json!({ "path": path })),
            ("doc.close", json!({ "path": path })),
            ("doc.open", json!({ "path": path })),
            ("rpc.ping", json!({})),
        ] {
            server.result(method, params);
        }
        let _writer = waiting_writer(&place, &path, TEXT);
        server.complete(&path);
        server.shows(&path, TEXT);
        let_go(&path);
    }
}

/// On the command line: nothing reads the pipe to tell what it is, before
/// the viewer or for the list of several.
#[test]
fn the_viewer_opens_a_pipe_on_the_command_line_once() {
    let shown = |harness: &Harness, name: &str| {
        harness
            .wait_for(|screen| screen.contains("the only writer's words"), LIMIT)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
    };
    for name in NAMES {
        for line in ["exec $V --session t1 N", "exec $V --session t1 N other.md"] {
            let place = Place::new();
            let path = place.pipe(name);
            let _writer = waiting_writer(&place, &path, TEXT);
            let harness = place.view(&line.replace('N', name));
            shown(&harness, name);
            let_go(&path);
            harness.send_keys("R").unwrap();
            let info = ask(&place.socket(), "doc.info", json!({}))
                .unwrap()
                .unwrap();
            assert_eq!(info["complete"], true, "{name}: {info}");
            assert_eq!(info["path"], *path, "{name}: {info}");
            assert!(nobody_reads(&path), "{name}: {line}");
            harness.send_keys("q").unwrap();
            assert_eq!(harness.wait_exit(LIMIT).unwrap().exit_code(), 0);
        }
    }
}
