//! A named pipe that is removed and made again by the same name, when the
//! file system gives the new one the inode of the old (story
//! new-pipe-known-under-musl).
#![cfg(unix)]

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use serde_json::{Value, json};

#[track_caller]
fn ok(session: &mut Session, method: &str, params: Value) -> Value {
    let asked = format!("{method} {params}");
    let result = session.dispatch(method, params);
    result.unwrap_or_else(|error| panic!("{asked}: {error:?}"))
}

fn mkfifo(path: &str) {
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success());
}

/// The pipe `path`, held open both ways so that no open of it waits, with
/// `text` in it.
fn written(path: &str, text: &str) -> File {
    let mut both = OpenOptions::new();
    let mut writer = both.read(true).write(true).open(path).unwrap();
    writer.write_all(text.as_bytes()).unwrap();
    writer
}

/// Waits until `done`, and fails with `what` after 20 s.
#[track_caller]
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let give_up = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < give_up, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Puts a new pipe in the place of `path` until one has the `inode` of
/// the old one; `false` when none of a hundred had. What got another is
/// kept beside it, so that the old one is reached.
fn made_anew(path: &str, inode: u64) -> bool {
    fs::remove_file(path).unwrap();
    (0..100).any(|spare| {
        mkfifo(path);
        let again = fs::metadata(path).unwrap().ino() == inode;
        if !again {
            fs::rename(path, format!("{path}.{spare}")).unwrap();
        }
        again
    })
}

#[test]
fn a_new_pipe_with_the_inode_of_an_ended_one_is_read_when_that_is_closed() {
    // Under the build's directory: on the file system of the sources, as
    // some others, tmpfs among them, never give an inode twice.
    let temp = tempfile::Builder::new()
        .prefix("pl-anew-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    let path = Path::join(&root, "p.md");
    let path = path.to_str().unwrap();
    mkfifo(path);
    let inode = fs::metadata(path).unwrap().ino();
    let writer = written(path, "the old one\n");
    let mut session = Session::new();
    session.set_change_poster(|_| {});
    ok(&mut session, "doc.open", json!({ "path": path }));
    until("the old pipe was not read", || {
        ok(&mut session, "doc.reload", json!({}));
        ok(&mut session, "doc.text", json!({}))["text"] == "the old one\n"
    });
    drop(writer);
    until("the old pipe never ended", || {
        ok(&mut session, "doc.info", json!({}))["complete"] == true
    });
    ok(&mut session, "mark.set", json!({"name": "A"}));
    if !made_anew(path, inode) {
        // Past the harness, which holds back what a test that passes
        // prints.
        writeln!(
            std::io::stderr(),
            "could not look: inode {inode} was never given again"
        )
        .unwrap();
        return;
    }
    let _new = written(path, "the new one\n");
    // Open, the name is that document.
    ok(&mut session, "doc.open", json!({ "path": path }));
    ok(&mut session, "doc.reload", json!({ "path": path }));
    let text = ok(&mut session, "doc.text", json!({}));
    assert_eq!(text["text"], "the old one\n");
    ok(&mut session, "doc.close", json!({ "path": path }));
    // Nobody types the new one here.
    let jumped = session.dispatch("mark.jump", json!({"name": "A"}));
    let error = jumped.expect_err("the new pipe is not the marked document");
    assert_eq!(error.kind(), "doc.unreadable");
    ok(&mut session, "doc.open", json!({ "path": path }));
    until("the new pipe was not read", || {
        ok(&mut session, "doc.reload", json!({}));
        ok(&mut session, "doc.text", json!({}))["text"] == "the new one\n"
    });
}
