//! What opening and reading a document does with what is no ordinary
//! file, or not there, and goes on doing: the same errors in the same
//! words, and a pipe that the reader typed is waited for however long its
//! writer takes (story leased-document-in-time). Leases are in
//! `leased_document.rs`; pipes that stream in `typed_pipes_session.rs`.
#![cfg(unix)]

mod common;
mod typed_pipes_common;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use pathlamp_core::Session;
use serde_json::{Value, json};
use typed_pipes_common::Place;

/// The commands that read the file that is typed, each by its own way.
const READERS: [&str; 5] = ["doc.open", "nav.goto", "doc.parse", "doc.text", "doc.links"];

/// `method` for `path` fails with this code and kind, and says exactly
/// that `path` cannot be read and why.
#[track_caller]
fn assert_fails(session: &mut Session, method: &str, path: &str, fails: (i32, &str, &str)) {
    let (code, kind, why) = fails;
    let error = session
        .dispatch(method, json!({ "path": path }))
        .expect_err(method);
    let said = (error.code(), error.kind(), error.message());
    let message = format!("cannot read `{path}`: {why}");
    assert_eq!(said, (code, kind, message.as_str()), "{method}");
    assert_eq!(error.data("path"), Some(&json!(path)), "{method}");
}

const MISSING: (i32, &str, &str) = (
    1001,
    "doc.not_found",
    "No such file or directory (os error 2)",
);
const DENIED: (i32, &str, &str) = (1003, "doc.unreadable", "Permission denied (os error 13)");
const DIRECTORY: (i32, &str, &str) = (1003, "doc.unreadable", "Is a directory (os error 21)");

/// Whether this process may read a file whose mode says that nobody may.
fn reads_everything(path: &str) -> bool {
    fs::read(path).is_ok()
}

#[test]
fn guard_a_missing_file_and_one_without_permission_say_so() {
    let place = Place::new();
    place.write("a.md", "# A\n");
    let (path, gone) = (place.path("a.md"), place.path("gone.md"));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    let mut session = Session::new();
    for method in READERS {
        assert_fails(&mut session, method, &gone, MISSING);
        if !reads_everything(&path) {
            assert_fails(&mut session, method, &path, DENIED);
        }
    }
}

#[test]
fn guard_a_directory_opens_as_one_and_is_no_text_to_read() {
    let place = Place::new();
    let dir = place.work().to_str().unwrap().to_owned();
    let mut session = Session::new();
    for method in ["doc.parse", "doc.text", "doc.links"] {
        assert_fails(&mut session, method, &dir, DIRECTORY);
    }
    let opened = session.dispatch("doc.open", json!({ "path": dir }));
    assert_eq!(opened.unwrap()["kind"], "directory");
}

/// The open document stays, and is read again when it can be.
#[test]
fn guard_a_reload_of_what_is_no_file_any_more_says_so() {
    let place = Place::new();
    place.write("a.md", "# A\n");
    let path = place.path("a.md");
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if !reads_everything(&path) {
        assert_fails(&mut session, "doc.reload", &path, DENIED);
    }
    fs::remove_file(&path).unwrap();
    assert_fails(&mut session, "doc.reload", &path, MISSING);
    fs::create_dir(&path).unwrap();
    assert_fails(&mut session, "doc.reload", &path, DIRECTORY);
    let text = session.dispatch("doc.text", json!({})).unwrap();
    assert_eq!(text["text"], "# A\n");
    fs::remove_dir(&path).unwrap();
    place.write("a.md", "# B\n");
    session.dispatch("doc.reload", json!({})).unwrap();
    let text = session.dispatch("doc.text", json!({})).unwrap();
    assert_eq!(text["text"], "# B\n");
}

/// Such files say that they have no bytes.
#[cfg(target_os = "linux")]
#[test]
fn guard_a_file_of_proc_is_read_and_one_without_an_end_is_refused() {
    let own = format!("/proc/{}", std::process::id());
    let mut session = Session::new();
    let endless = (1003, "doc.unreadable", "has no end that pathlamp can see");
    for method in READERS {
        assert_fails(&mut session, method, &format!("{own}/pagemap"), endless);
    }
    let status = json!({"path": format!("{own}/status")});
    session.dispatch("doc.open", status).unwrap();
    for method in ["doc.text", "doc.reload", "doc.text"] {
        let answer = session.dispatch(method, json!({})).unwrap();
        if method == "doc.text" {
            assert!(answer["text"].as_str().unwrap().starts_with("Name:"));
        }
    }
}

/// Longer than a file whose lease is kept is waited for. A session that
/// does not stream reads the pipe to its end.
#[test]
fn guard_a_pipe_that_the_reader_typed_is_waited_for_however_late_its_writer() {
    let place = Place::new();
    place.pipe("p.md");
    let late = "sleep 3; printf '# Late\\n'";
    let named = |command: &str| format!("({late} > p.md) & exec \"$P\" {command}");
    let substituted = |command: &str| format!("exec \"$P\" {command}<({late})");
    let cases = [
        named("run doc.text path=p.md"),
        named("render p.md"),
        substituted("run doc.text path="),
        substituted("render "),
    ];
    for script in &cases {
        let (code, out, err) = place.bash(script, "");
        assert_eq!((code, err.as_str()), (Some(0), ""), "{script}: {out}");
        let text = match serde_json::from_str::<Value>(&out) {
            Ok(answer) => answer["text"].as_str().unwrap().to_owned(),
            Err(_) => out,
        };
        assert!(text.contains("Late"), "{script}: {text}");
    }
}

#[test]
fn guard_standard_input_is_waited_for_too() {
    let place = Place::new();
    let script = "(sleep 3; printf '# Late\\n') | \"$P\" run doc.text path=-";
    let (code, out, err) = place.bash(script, "");
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    let answer: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(answer["text"], "# Late\n");
}
