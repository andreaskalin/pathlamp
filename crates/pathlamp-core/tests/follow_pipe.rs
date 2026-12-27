//! Follow mode and a file that has become a named pipe since its change
//! was seen: nobody typed it, so it is skipped, as any file that cannot be
//! opened is (story process-substitution-opens). The tree watcher is a
//! fake whose sink the test calls.
#![cfg(unix)]

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use pathlamp_core::{Change, ChangeKind, ChangeSink, Session, TreeWatch};
use serde_json::{Value, json};

struct FakeTree;

impl TreeWatch for FakeTree {
    fn is_scanning(&self) -> bool {
        false
    }

    fn unwatched(&self) -> Option<String> {
        None
    }
}

#[track_caller]
fn ok(session: &mut Session, method: &str, params: Value) -> Value {
    let result = session.dispatch(method, params);
    result.unwrap_or_else(|error| panic!("{method}: {error:?}"))
}

/// The named pipe `path`, held open so that no open of it waits.
fn pipe(path: &Path) -> File {
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success());
    let mut both = OpenOptions::new();
    both.read(true).write(true).open(path).unwrap()
}

#[test]
fn a_file_that_has_become_a_pipe_is_not_followed_but_one_typed_is() {
    let temp = tempfile::Builder::new().prefix("pl-fp-").tempdir().unwrap();
    let root = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir(root.join(".git")).unwrap();
    for name in ["a.md", "b.md"] {
        fs::write(root.join(name), "# File\n").unwrap();
    }
    let sink: Arc<Mutex<Option<ChangeSink>>> = Arc::default();
    let keep = Arc::clone(&sink);
    let mut session = Session::new();
    session.set_change_poster(|_| {});
    session.set_tree_watcher_factory(Box::new(move |_: &Path, new: ChangeSink| {
        *keep.lock().unwrap() = Some(new);
        io::Result::Ok(Box::new(FakeTree) as Box<dyn TreeWatch>)
    }));
    let path = |name: &str| -> PathBuf { root.join(name) };
    ok(&mut session, "doc.open", json!({"path": path("a.md")}));
    ok(&mut session, "user.follow", json!({"state": "start"}));
    let mut changed = |session: &mut Session, name: &str| {
        let kind = ChangeKind::Modified;
        let path = path(name);
        (sink.lock().unwrap().as_ref().unwrap())(vec![Change { path, kind }]);
        session.collect_jobs();
        ok(session, "session.info", json!({}))["current"].clone()
    };
    let _held = pipe(&path("new.md"));
    assert_eq!(changed(&mut session, "new.md"), json!(path("a.md")));
    assert_eq!(changed(&mut session, "b.md"), json!(path("b.md")));
    ok(&mut session, "doc.open", json!({"path": path("new.md")}));
    ok(&mut session, "doc.open", json!({"path": path("a.md")}));
    assert_eq!(changed(&mut session, "new.md"), json!(path("new.md")));
}
