//! A file the watcher cannot watch is said so in `doc.info`
//! (`unwatched`, the reason), and the failure is tried again after every
//! command: a failed `watch` and a failed start of the watcher alike.
//! The system's watcher is replaced by one that fails when told to, so
//! nothing here uses up the system's inotify watches.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use pathlamp_core::{FileWatcher, Session};
use serde_json::{Value, json};

const LIMIT: &str = "inotify watch limit reached";

/// What a test switches, and counts.
#[derive(Default)]
struct Knobs {
    /// `watch` fails while set.
    watch_fails: AtomicBool,
    /// Starting the watcher fails while set.
    start_fails: AtomicBool,
    starts: AtomicUsize,
}

struct Fake(Arc<Knobs>);

impl FileWatcher for Fake {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        if self.0.watch_fails.load(Ordering::SeqCst) {
            Err(io::Error::other(LIMIT))
        } else {
            Ok(())
        }
    }

    fn unwatch(&mut self, _: &Path) {}
}

fn session(name: &str, knobs: &Arc<Knobs>) -> (tempfile::TempDir, Session, String) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-watch-failure-{name}-"))
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("a.md");
    fs::write(&file, "# A\n").unwrap();
    let mut session = Session::new();
    let knobs = Arc::clone(knobs);
    session.set_watcher_factory(Box::new(move |_poster| {
        knobs.starts.fetch_add(1, Ordering::SeqCst);
        if knobs.start_fails.load(Ordering::SeqCst) {
            Err(io::Error::other("too many open files"))
        } else {
            Ok(Box::new(Fake(Arc::clone(&knobs))))
        }
    }));
    session.set_change_poster(|_| {});
    (temp, session, file.to_str().unwrap().to_owned())
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, path: &str) -> Value {
    call(session, "doc.open", json!({"path": path}))
}

fn info(session: &mut Session, path: &str) -> Value {
    call(session, "doc.info", json!({"path": path}))
}

#[test]
fn a_watched_file_has_no_unwatched_in_its_info() {
    let knobs = Arc::new(Knobs::default());
    let (_dir, mut session, path) = session("ok", &knobs);
    open(&mut session, &path);
    assert!(info(&mut session, &path).get("unwatched").is_none());
}

#[test]
fn a_failed_watch_is_the_reason_in_doc_info_and_session_says_it() {
    let knobs = Arc::new(Knobs::default());
    knobs.watch_fails.store(true, Ordering::SeqCst);
    let (_dir, mut session, path) = session("watch", &knobs);
    open(&mut session, &path);
    assert_eq!(info(&mut session, &path)["unwatched"], LIMIT);
    assert_eq!(session.watch_failure(&path), Some(LIMIT));
}

#[test]
fn a_failed_watch_is_retried_and_the_reason_goes_when_it_succeeds() {
    let knobs = Arc::new(Knobs::default());
    knobs.watch_fails.store(true, Ordering::SeqCst);
    let (_dir, mut session, path) = session("retry", &knobs);
    open(&mut session, &path);
    assert_eq!(info(&mut session, &path)["unwatched"], LIMIT);
    knobs.watch_fails.store(false, Ordering::SeqCst);
    call(&mut session, "session.info", json!({}));
    assert!(info(&mut session, &path).get("unwatched").is_none());
    assert_eq!(session.watch_failure(&path), None);
}

#[test]
fn a_failed_start_of_the_watcher_is_retried_and_says_its_reason() {
    let knobs = Arc::new(Knobs::default());
    knobs.start_fails.store(true, Ordering::SeqCst);
    let (_dir, mut session, path) = session("start", &knobs);
    open(&mut session, &path);
    assert_eq!(
        info(&mut session, &path)["unwatched"],
        "too many open files"
    );
    let tried = knobs.starts.load(Ordering::SeqCst);
    assert!(tried >= 2, "tried again after a command: {tried}");
    knobs.start_fails.store(false, Ordering::SeqCst);
    call(&mut session, "session.info", json!({}));
    assert!(info(&mut session, &path).get("unwatched").is_none());
}

#[test]
fn closing_the_unwatched_file_drops_its_reason() {
    let knobs = Arc::new(Knobs::default());
    knobs.watch_fails.store(true, Ordering::SeqCst);
    let (_dir, mut session, path) = session("close", &knobs);
    open(&mut session, &path);
    call(&mut session, "doc.close", json!({"path": path}));
    assert_eq!(session.watch_failure(&path), None);
}
