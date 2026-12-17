//! The woven document the session holds (`Session::current_woven`):
//! the detection job weaves the links it found into its copy of the
//! revision, and the session shares that copy, so that showing it
//! copies nothing on the main loop.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use serde_json::{Value, json};

use pathlamp_core::Session;

/// How long a test waits for a worker before it calls the job lost.
const WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// A project with `.git`, `docs/architecture.md` and `notes.md` with
/// `notes` as its text; the path of `notes.md`, symlinks resolved.
fn project(test: &str, notes: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-woven-{test}-"))
        .tempdir()
        .unwrap();
    let base: PathBuf = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("docs")).unwrap();
    fs::write(base.join("docs/architecture.md"), "# Architecture\n").unwrap();
    fs::write(base.join("notes.md"), notes).unwrap();
    let notes = base.join("notes.md").to_string_lossy().into_owned();
    (temp, notes)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A loop's waker: with one, `doc.links` finds the links in a job.
fn woken(session: &mut Session) -> Receiver<()> {
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    woken
}

/// A session with a loop that has `path` open and its detection job
/// collected.
fn collected(path: &str) -> Session {
    let mut session = Session::new();
    let woken = woken(&mut session);
    call(&mut session, "doc.open", json!({ "path": path }));
    call(&mut session, "doc.links", json!({}));
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    session
}

#[test]
fn once_the_job_is_collected_the_session_shares_the_woven_document() {
    let (_dir, path) = project("shared", "See docs/architecture.md here.\n");
    let session = collected(&path);
    let woven = session.current_woven().expect("the woven document");
    assert_eq!(*woven, *session.current_document().unwrap());
    assert_eq!(woven.links().count(), 1);
    let again = session.current_woven().unwrap();
    assert!(Arc::ptr_eq(&woven, &again), "a second ask copies nothing");
}

#[test]
fn before_the_job_is_collected_there_is_no_woven_document() {
    let (_dir, path) = project("before", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let _woken = woken(&mut session);
    let (release, held) = mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    session.hold_implicit_links(move || {
        let _ = held.lock().unwrap().recv();
    });
    call(&mut session, "doc.open", json!({ "path": path }));
    assert!(session.current_woven().is_none(), "nothing asked");
    call(&mut session, "doc.links", json!({}));
    session.collect_jobs();
    assert!(session.current_woven().is_none(), "the job runs");
    drop(release);
}

#[test]
fn links_found_in_the_calling_thread_are_woven_as_before() {
    let (_dir, path) = project("no-loop", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    call(&mut session, "doc.links", json!({}));
    assert!(session.current_woven().is_none());
    assert_eq!(session.current_document().unwrap().links().count(), 1);
}

#[test]
fn a_document_with_no_links_found_has_no_woven_document() {
    let (_dir, path) = project("none", "Nothing to link here.\n");
    let session = collected(&path);
    assert!(session.current_woven().is_none());
}

#[test]
fn with_the_option_turned_off_there_is_no_woven_document() {
    let (_dir, path) = project("off", "See docs/architecture.md here.\n");
    let mut session = collected(&path);
    assert!(session.current_woven().is_some());
    call(
        &mut session,
        "config.set",
        json!({"name": "nav.implicit_links", "value": false}),
    );
    assert!(session.current_woven().is_none());
    assert_eq!(session.current_document().unwrap().links().count(), 0);
}

#[test]
fn after_a_reload_the_woven_document_of_the_old_revision_is_not_shared() {
    let (_dir, path) = project("reload", "See docs/architecture.md here.\n");
    let mut session = collected(&path);
    assert!(session.current_woven().is_some());
    fs::write(&path, "See docs/architecture.md there.\n").unwrap();
    call(&mut session, "doc.reload", json!({}));
    assert!(session.current_woven().is_none());
}
