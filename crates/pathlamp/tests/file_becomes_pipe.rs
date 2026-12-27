//! A file that is open, or that the history, a mark or a bookmark leads
//! to, and that is a named pipe, a socket or a device by now: nobody
//! typed that, so it is not opened and the message says what it is; an
//! open document stays as it was (story process-substitution-opens).
//!
//! The pipes have no writer, so an open of one waits for ever and is
//! seen by `nobody_reads`; every wait has a limit.
#![cfg(unix)]

mod common;
mod typed_pipes_common;

use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;

use serde_json::{Value, json};
use typed_pipes_common::*;

const TEXT: &str = "# Head\n\nas it was\n";

/// What takes the place of a file.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Now {
    Pipe,
    Socket,
    /// A symbolic link to one: only root can make a device.
    Device,
}

const ALL: [Now; 3] = [Now::Pipe, Now::Socket, Now::Device];

impl Now {
    fn named(self) -> &'static str {
        match self {
            Now::Pipe => "named pipe",
            Now::Socket => "socket",
            Now::Device => "device",
        }
    }

    /// Takes the place of the file `path` in one step, as a rename does.
    fn replaces(self, place: &Place, path: &str) {
        let new = place.path("new");
        match self {
            Now::Pipe => mkfifo(&new),
            // The file of a socket stays when nobody listens any more.
            // Bound by a short name: the path of a socket has a limit.
            Now::Socket => drop(UnixListener::bind(&new).unwrap()),
            Now::Device => symlink("/dev/zero", &new).unwrap(),
        }
        fs::rename(&new, path).unwrap();
    }

    #[track_caller]
    fn was_not_opened(self, path: &str) {
        if self == Now::Pipe {
            assert!(nobody_reads(path), "the pipe was opened");
        }
    }
}

/// `file` open, and `other.md` before it in the history.
fn opened(name: &str) -> (Place, String, Server) {
    let place = Place::new();
    place.write(name, TEXT);
    let path = place.path(name);
    let server = Server::start(&place);
    server.open(&place.path("other.md"));
    server.open(&path);
    (place, path, server)
}

/// The refusal names the path the document has.
#[track_caller]
fn refused(now: Now, server: &Server, method: &str, params: Value, path: &str) {
    let error = server.error(method, params);
    assert_says(&error, path, now.named());
    now.was_not_opened(path);
}

#[test]
fn doc_reload_says_what_the_file_is_now_and_leaves_the_document() {
    for now in ALL {
        for name in ["a.md", "a.unknownext", "a"] {
            let (place, path, server) = opened(name);
            let before = server.info(&path);
            now.replaces(&place, &path);
            refused(now, &server, "doc.reload", json!({}), &path);
            refused(now, &server, "doc.reload", json!({ "path": path }), &path);
            let after = server.result("doc.info", json!({}));
            for field in ["path", "kind", "revision", "blocks"] {
                assert_eq!(after[field], before[field], "{now:?} {name}: {after}");
            }
            // The current document's: no path to look at.
            let text = server.result("doc.text", json!({}));
            assert_eq!(text["text"], TEXT, "{now:?} {name}");
        }
    }
}

/// The path of the document that is open is that document, also typed.
#[test]
fn the_open_document_of_such_a_file_is_still_found_by_its_path() {
    for now in ALL {
        let (place, path, server) = opened("a.md");
        now.replaces(&place, &path);
        assert_eq!(server.text(&path), TEXT, "{now:?}");
        assert_eq!(server.info(&path)["path"], *path, "{now:?}");
        assert!(server.info(&path).get("complete").is_none(), "{now:?}");
        assert_eq!(server.open(&path)["path"], *path, "{now:?}");
        assert_eq!(server.text(&path), TEXT, "{now:?}");
        server.result("nav.back", json!({}));
        assert_eq!(server.result("nav.forward", json!({}))["path"], *path);
        now.was_not_opened(&path);
        server.result("doc.close", json!({ "path": path }));
        assert_eq!(server.open_paths(), [place.path("other.md")], "{now:?}");
    }
}

/// The document is closed and gone back to by `method`: refused, and the
/// session stays where it is.
#[track_caller]
fn history_refuses(method: &str, params: &Value) {
    for now in ALL {
        for name in ["a.md", "a.unknownext", "a"] {
            // The history: a, other.
            let place = Place::new();
            place.write(name, TEXT);
            let (path, other) = (place.path(name), place.path("other.md"));
            let server = Server::start(&place);
            server.open(&path);
            server.open(&other);
            if method == "nav.forward" {
                server.result("nav.goto", json!({ "path": path }));
                server.result("nav.back", json!({}));
            }
            server.result("mark.set", json!({"name": "A", "path": path, "line": 3}));
            server.result("bookmark.set", json!({"name": "b", "path": path}));
            server.result("doc.close", json!({ "path": path }));
            let history = server.history();
            now.replaces(&place, &path);
            refused(now, &server, method, params.clone(), &path);
            assert_eq!(server.current(), *other, "{now:?} {name}");
            assert_eq!(server.history(), history, "{now:?} {name}");
        }
    }
}

#[test]
fn nav_back_to_such_a_file_says_what_it_is() {
    history_refuses("nav.back", &json!({}));
}

#[test]
fn nav_forward_to_such_a_file_says_what_it_is() {
    history_refuses("nav.forward", &json!({}));
}

#[test]
fn nav_jump_to_such_a_file_says_what_it_is() {
    history_refuses("nav.jump", &json!({"index": 0}));
}

#[test]
fn mark_jump_to_such_a_file_says_what_it_is() {
    history_refuses("mark.jump", &json!({"name": "A"}));
}

#[test]
fn bookmark_jump_to_such_a_file_says_what_it_is() {
    history_refuses("bookmark.jump", &json!({"name": "b"}));
}

/// The watcher asks for the reload by itself. The viewer says why there
/// is none, goes on answering keys, and takes the file when it is one
/// again.
#[test]
fn the_viewer_says_what_an_open_file_has_become_and_goes_on() {
    for now in ALL {
        let place = Place::new();
        place.write("a.md", TEXT);
        let path = place.path("a.md");
        let harness = place.view("exec $V --session t1 a.md");
        let shows = |text: &str| {
            harness
                .wait_for(|screen| screen.contains(text), LIMIT)
                .unwrap_or_else(|error| panic!("{now:?}: {text:?} was never shown: {error}"));
        };
        shows("as it was");
        let ask = |method, params| ask(&place.socket(), method, params).unwrap().unwrap();
        let before = ask("doc.info", json!({}));
        now.replaces(&place, &path);
        shows(&format!("is a {}", now.named()));
        shows("as it was");
        let after = ask("doc.info", json!({}));
        assert_eq!(after["revision"], before["revision"], "{now:?}: {after}");
        now.was_not_opened(&path);
        harness.send_keys(":").unwrap();
        harness.send_keys("typed").unwrap();
        shows(":typed");
        harness.send_keys("\x1b").unwrap();
        // The key that follows would else be read with the escape, as Alt-q.
        harness
            .wait_for(|screen| !screen.contains(":typed"), LIMIT)
            .unwrap_or_else(|error| panic!("{now:?}: the prompt stayed: {error}"));
        place.write("again", "# Head\n\na file again\n");
        fs::rename(place.path("again"), &path).unwrap();
        shows("a file again");
        harness.send_keys("q").unwrap();
        assert_eq!(harness.wait_exit(LIMIT).unwrap().exit_code(), 0);
    }
}
