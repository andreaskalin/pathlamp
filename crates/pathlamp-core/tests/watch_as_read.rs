//! A document's file is watched against the stamp of the content that
//! was read, not the one taken when the watch starts: a write between
//! the read (the command) and the watch (`Watch::sync`, after it) is
//! reported. The write is forced into that gap by the factory that
//! starts the watcher, which the session calls after the command's read
//! and before the first watch.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pathlamp_core::{FileWatcher, Session, Stamp};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(10);

fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-watch-as-read-{name}-"))
        .tempdir()
        .unwrap();
    let file = fs::canonicalize(temp.path()).unwrap().join("a.md");
    fs::write(&file, "# A\n\nfirst\n").unwrap();
    (temp, file)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The system's watcher, as the session starts it.
struct System(pathlamp_fs::Watcher);

impl FileWatcher for System {
    fn watch(&mut self, path: &Path) -> io::Result<()> {
        self.0.watch(path)
    }

    fn watch_as_read(&mut self, path: &Path, read: Option<Stamp>) -> io::Result<()> {
        match read {
            Some(read) => self.0.watch_as_read(path, read),
            None => self.0.watch(path),
        }
    }

    fn unwatch(&mut self, path: &Path) {
        self.0.unwatch(path);
    }
}

/// What `watch_as_read` was given, in order.
type Given = Arc<Mutex<Vec<(PathBuf, Option<Stamp>)>>>;

struct Recording(Given);

impl FileWatcher for Recording {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        panic!("the session must watch with the stamp of the read");
    }

    fn watch_as_read(&mut self, path: &Path, read: Option<Stamp>) -> io::Result<()> {
        self.0.lock().unwrap().push((path.to_path_buf(), read));
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

#[test]
fn a_write_between_the_read_and_the_watch_is_posted() {
    let (_dir, file) = scratch("posted");
    let path = file.to_str().unwrap().to_owned();
    let (tx, rx) = mpsc::channel();
    let mut session = Session::new();
    let written = file.clone();
    session.set_watcher_factory(Box::new(move |poster| {
        // The command has read the file; the watch has not begun.
        fs::write(&written, "# A\n\nsecond, and longer\n").unwrap();
        let watcher = pathlamp_fs::Watcher::new(move |changed| {
            for path in changed {
                poster(path.to_string_lossy().into_owned());
            }
        })?;
        Ok(Box::new(System(watcher)) as Box<dyn FileWatcher>)
    }));
    session.set_change_poster(move |changed| {
        let _ = tx.send(changed);
    });
    call(&mut session, "doc.open", json!({"path": path}));
    let posted = rx
        .recv_timeout(WAIT)
        .expect("the write between the read and the watch was not posted");
    assert_eq!(posted, path);
}

#[test]
fn the_watch_is_given_the_stamp_of_the_file_as_it_was_read() {
    let (_dir, file) = scratch("stamp");
    let path = file.to_str().unwrap().to_owned();
    let read = pathlamp_fs::stamp_of(&file).expect("the file has a stamp");
    let given = Given::default();
    let mut session = Session::new();
    let written = file.clone();
    let seen = Arc::clone(&given);
    session.set_watcher_factory(Box::new(move |_poster| {
        fs::write(&written, "# A\n\nsecond, and longer\n").unwrap();
        Ok(Box::new(Recording(Arc::clone(&seen))) as Box<dyn FileWatcher>)
    }));
    session.set_change_poster(|_| {});
    call(&mut session, "doc.open", json!({"path": path}));
    let given = given.lock().unwrap();
    assert_eq!(given.len(), 1);
    assert_eq!(given[0].0, file);
    assert_eq!(given[0].1, Some(read), "the stamp of what was read");
    assert_ne!(
        given[0].1,
        pathlamp_fs::stamp_of(&file),
        "not the stamp taken at watch time"
    );
}
