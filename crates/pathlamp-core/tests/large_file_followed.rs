//! The parsed document that takes the place of its text is no change of the
//! file: what follows changes is told the line of the change that comes
//! before the exchange, soon after it or later, as for a small file
//! (release 5, large-file-parsed-beside-the-loop, R1).

mod large_file_common;

use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use large_file_common::*;
use pathlamp_core::{Change, ChangeKind, ChangeSink, FileWatcher, TreeWatch};
use serde_json::json;

/// The line that each test changes.
const CHANGED: usize = 300;

struct Tree;

impl TreeWatch for Tree {
    fn is_scanning(&self) -> bool {
        false
    }

    fn unwatched(&self) -> Option<String> {
        None
    }
}

/// Watches every file and never sees a change: the test reloads.
struct Files;

impl FileWatcher for Files {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A session that follows the changes a test tells it of, with a file that
/// is parsed beside the loop when it is large.
struct Follower {
    reader: Reader,
    path: String,
    text: String,
    sink: Arc<Mutex<Option<ChangeSink>>>,
    _project: Project,
}

impl Follower {
    fn on(functions: usize) -> Follower {
        let project = Project::new();
        let text = "fn a() {}\n".repeat(functions);
        let path = project.file("followed.rs", &text);
        let mut reader = Reader::held();
        reader
            .session
            .set_watcher_factory(Box::new(|_| Ok(Box::new(Files))));
        let sink: Arc<Mutex<Option<ChangeSink>>> = Arc::default();
        let kept = Arc::clone(&sink);
        reader
            .session
            .set_tree_watcher_factory(Box::new(move |_, new| {
                *kept.lock().unwrap() = Some(new);
                Ok(Box::new(Tree) as Box<dyn TreeWatch>)
            }));
        reader.open(&path);
        reader.call("user.follow", json!({"state": "start"}));
        Follower {
            reader,
            path,
            text,
            sink,
            _project: project,
        }
    }

    fn large() -> Follower {
        let mut follower = Follower::on(40_000);
        let info = follower.reader.info(&follower.path);
        assert_reading(&info);
        follower
    }

    /// Changes the file; the tree watcher tells it at once.
    fn change(&mut self) {
        let mut lines: Vec<&str> = self.text.lines().collect();
        lines[CHANGED - 1] = "fn changed() {}";
        std::fs::write(&self.path, lines.join("\n") + "\n").unwrap();
        let change = Change {
            path: self.path.clone().into(),
            kind: ChangeKind::Modified,
        };
        (self.sink.lock().unwrap().as_ref().unwrap())(vec![change]);
        self.reader.session.collect_jobs();
    }

    /// The file watcher's reload, which comes after, and its job.
    fn reload(&mut self) {
        let path = self.path.clone();
        self.reader.call("doc.reload", json!({ "path": path }));
        self.reader.settle(READ);
        self.reader.session.collect_jobs();
    }

    #[track_caller]
    fn is_at_the_change(&mut self) {
        let told = self.reader.events("user.changed");
        let expected = json!({"path": self.path, "kind": "modified", "line": CHANGED});
        assert_eq!(told, std::slice::from_ref(&expected));
        let at = self.reader.call("session.info", json!({}))["location"].take();
        assert_eq!(at["path"], json!(self.path));
        assert_eq!(at["pos"]["line"], CHANGED);
        let listed = self.reader.call("user.changes", json!({}));
        assert_eq!(listed["entries"], json!([expected]));
    }
}

#[test]
fn a_change_soon_after_the_exchange_is_followed_to_its_line() {
    let mut follower = Follower::large();
    follower.reader.release();
    follower.change();
    follower.reload();
    follower.is_at_the_change();
}

#[test]
fn a_change_while_the_file_is_read_is_followed_to_its_line() {
    let mut follower = Follower::large();
    follower.change();
    follower.reader.release();
    follower.reload();
    follower.is_at_the_change();
}

#[test]
fn a_change_long_after_the_exchange_is_followed_to_its_line() {
    let mut follower = Follower::large();
    follower.reader.release();
    // Longer than a reload counts for a change after it.
    std::thread::sleep(Duration::from_millis(1100));
    follower.change();
    follower.reload();
    follower.is_at_the_change();
}

#[test]
fn a_change_of_a_small_file_is_followed_to_its_line() {
    let mut follower = Follower::on(400);
    follower.change();
    follower.reload();
    follower.is_at_the_change();
}

/// The exchange itself moves nobody and is told as no change.
#[test]
fn the_exchange_is_no_change() {
    let mut follower = Follower::large();
    follower.reader.release();
    follower.reader.turn_often();
    assert_eq!(
        follower.reader.events("user.changed"),
        [] as [serde_json::Value; 0]
    );
    let listed = follower.reader.call("user.changes", json!({}));
    assert_eq!(listed["entries"], json!([]));
}
