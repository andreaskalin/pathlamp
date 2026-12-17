//! Every way of opening a file gives the watcher what was read, not
//! only `doc.open` and `doc.reload`: following a link, jumping to a
//! mark, going to a symbol's definition and going to a file. And a
//! read nobody watches is not hashed.

mod sym_support;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use pathlamp_core::{FileWatcher, Read, Session};
use serde_json::{Value, json};
use sym_support::{Scratch, index_root, project};

type Given = Arc<Mutex<Vec<(PathBuf, Option<Read>)>>>;

struct Recording(Given);

impl FileWatcher for Recording {
    fn watch(&mut self, path: &Path) -> io::Result<()> {
        self.0.lock().unwrap().push((path.to_path_buf(), None));
        Ok(())
    }

    fn watch_as_read(&mut self, path: &Path, read: Option<Read>) -> io::Result<()> {
        self.0.lock().unwrap().push((path.to_path_buf(), read));
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Gives `session` a recording watcher and a poster.
fn watched(session: &mut Session) -> Given {
    let given = Given::default();
    let seen = Arc::clone(&given);
    session.set_watcher_factory(Box::new(move |_poster| {
        Ok(Box::new(Recording(Arc::clone(&seen))) as Box<dyn FileWatcher>)
    }));
    session.set_change_poster(|_| {});
    given
}

/// The read the watcher was given for `path`, and whether it was
/// given one.
fn read_given(given: &Given, path: &Path) -> Option<Read> {
    let given = given.lock().unwrap();
    let entries: Vec<_> = given.iter().filter(|(p, _)| p == path).collect();
    assert_eq!(entries.len(), 1, "{path:?} is watched once: {entries:?}");
    entries[0].1.clone()
}

fn assert_given_the_stamp_before(given: &Given, path: &Path, before: pathlamp_fs::Stamp) {
    let read = read_given(given, path).expect("the watch is given what was read");
    assert_eq!(read.stamp, before);
}

fn project_dir(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-read-gaps-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::write(base.join("main.md"), "# Intro\n\n[one](other.md)\n").unwrap();
    fs::write(base.join("other.md"), "# Other\n\ntext\n").unwrap();
    (temp, base)
}

fn open_main(session: &mut Session, base: &Path) {
    call(
        session,
        "doc.open",
        json!({"path": base.join("main.md").to_str().unwrap()}),
    );
}

#[test]
fn following_a_link_gives_the_watch_what_was_read() {
    let (_dir, base) = project_dir("link");
    let mut session = Session::new();
    let given = watched(&mut session);
    open_main(&mut session, &base);
    let before = pathlamp_fs::stamp_of(&base.join("other.md")).unwrap();
    call(&mut session, "nav.follow", json!({"link": "l1"}));
    assert_given_the_stamp_before(&given, &base.join("other.md"), before);
}

#[test]
fn going_to_a_file_gives_the_watch_what_was_read() {
    let (_dir, base) = project_dir("goto");
    let mut session = Session::new();
    let given = watched(&mut session);
    open_main(&mut session, &base);
    let before = pathlamp_fs::stamp_of(&base.join("other.md")).unwrap();
    call(&mut session, "nav.goto", json!({"path": "other.md"}));
    assert_given_the_stamp_before(&given, &base.join("other.md"), before);
}

#[test]
fn jumping_to_a_mark_gives_the_watch_what_was_read() {
    let (_dir, base) = project_dir("mark");
    let mut session = Session::new();
    let given = watched(&mut session);
    open_main(&mut session, &base);
    call(
        &mut session,
        "mark.set",
        json!({"name": "A", "path": base.join("other.md").to_str().unwrap(), "line": 1}),
    );
    let before = pathlamp_fs::stamp_of(&base.join("other.md")).unwrap();
    call(&mut session, "mark.jump", json!({"name": "A"}));
    assert_given_the_stamp_before(&given, &base.join("other.md"), before);
}

#[test]
fn going_to_a_definition_gives_the_watch_what_was_read() {
    let scratch = Scratch::new("read-gaps-def");
    let root = project(&scratch);
    sym_support::write(&root, "lib/unique.rs", "// one\n\nfn unique_fn() {}\n");
    let mut session = scratch.session();
    let given = watched(&mut session);
    index_root(&mut session, &root);
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("src/main.rs")}),
    );
    let target = PathBuf::from(scratch.path("lib/unique.rs"));
    let before = pathlamp_fs::stamp_of(&target).unwrap();
    let result = call(&mut session, "sym.definition", json!({"name": "unique_fn"}));
    assert_eq!(result["followed"], true, "{result}");
    assert_given_the_stamp_before(&given, &target, before);
}

/// A file written just now, so that its read is racy.
fn racy_file(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-read-gaps-{name}-"))
        .tempdir()
        .unwrap();
    let file = fs::canonicalize(temp.path()).unwrap().join("racy.md");
    fs::write(&file, "# Racy\n\njust written\n").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(SystemTime::now())
        .unwrap();
    (temp, file)
}

#[test]
fn a_racy_read_nobody_watches_is_not_hashed() {
    let (_dir, file) = racy_file("unwatched");
    let mut session = Session::new();
    let before = pathlamp_fs::hashes_made_on_this_thread();
    call(
        &mut session,
        "doc.open",
        json!({"path": file.to_str().unwrap()}),
    );
    assert_eq!(pathlamp_fs::hashes_made_on_this_thread(), before);
}

#[test]
fn a_racy_read_that_is_watched_is_hashed() {
    let (_dir, file) = racy_file("watched");
    let mut session = Session::new();
    let given = watched(&mut session);
    let before = pathlamp_fs::hashes_made_on_this_thread();
    call(
        &mut session,
        "doc.open",
        json!({"path": file.to_str().unwrap()}),
    );
    assert_eq!(pathlamp_fs::hashes_made_on_this_thread(), before + 1);
    let read = read_given(&given, &file).expect("a read");
    assert!(read.racy && read.hash.is_some());
}
