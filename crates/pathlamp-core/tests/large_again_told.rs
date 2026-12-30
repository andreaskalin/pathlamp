//! Which text a change of a large file is told with, when jobs read the file
//! one after another (release 5, large-file-read-again): that of a job whose
//! text has the change, and no earlier one; and at once when the job of an
//! opening ends without a document.

mod large_again_common;

use std::io;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use large_again_common::*;
use pathlamp_core::{Change, ChangeKind, ChangeSink, FileWatcher, TreeWatch};
use serde_json::{Value, json};

struct Tree;

impl TreeWatch for Tree {
    fn is_scanning(&self) -> bool {
        false
    }

    fn unwatched(&self) -> Option<String> {
        None
    }
}

/// Never sees a change: the test reloads.
struct Files;

impl FileWatcher for Files {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A session that follows the changes a test tells it of, at line 1 of
/// `followed.rs`.
struct Follower {
    reader: Reader,
    path: String,
    lines: Vec<String>,
    sink: Arc<Mutex<Option<ChangeSink>>>,
    _project: Project,
}

fn text_of(lines: &[String]) -> String {
    lines.join("\n") + "\n"
}

impl Follower {
    fn on(open: impl FnOnce(&str) -> Reader) -> Follower {
        let project = Project::new();
        let lines: Vec<String> = (0..40_000).map(|_| "fn a() {}".to_owned()).collect();
        let path = project.file("followed.rs", &text_of(&lines));
        let mut reader = open(&path);
        let files = |_| Ok(Box::new(Files) as Box<dyn FileWatcher>);
        reader.session.set_watcher_factory(Box::new(files));
        let sink: Arc<Mutex<Option<ChangeSink>>> = Arc::default();
        let kept = Arc::clone(&sink);
        let tree = move |_: &Path, new| {
            *kept.lock().unwrap() = Some(new);
            Ok(Box::new(Tree) as Box<dyn TreeWatch>)
        };
        reader.session.set_tree_watcher_factory(Box::new(tree));
        reader.call("user.follow", json!({"state": "start"}));
        reader.events("");
        Follower {
            reader,
            path,
            lines,
            sink,
            _project: project,
        }
    }

    fn write(&mut self, line: usize) {
        self.lines[line - 1] = format!("fn changed_{line}() {{}}");
        std::fs::write(&self.path, text_of(&self.lines)).unwrap();
    }

    /// The tree watcher tells of a change to the file.
    fn tell(&mut self) {
        let change = Change {
            path: (&*self.path).into(),
            kind: ChangeKind::Modified,
        };
        (self.sink.lock().unwrap().as_ref().unwrap())(vec![change]);
        self.reader.session.collect_jobs();
    }

    /// The file watcher's reload, by a job that is held.
    #[track_caller]
    fn reload(&mut self) {
        let reload = json!({ "path": self.path });
        let answer = self.reader.call("doc.reload", reload);
        assert!(answer["job"].is_string(), "at once: {answer}");
        self.reader.session.collect_jobs();
    }

    /// The names and the lines of `doc.reloaded` and `user.changed` since the
    /// last call.
    fn told(&mut self) -> Vec<(String, Value)> {
        self.reader.turn_often();
        let events = self.reader.every_event().into_iter();
        events
            .filter(|event| ["doc.reloaded", "user.changed"].contains(&&*event.name))
            .map(|event| (event.name, event.data["line"].clone()))
            .collect()
    }

    /// The line that the reader is at.
    fn at(&mut self) -> Value {
        let mut info = self.reader.call("session.info", json!({}));
        info["location"]["pos"]["line"].take()
    }

    /// The last text is taken in, and the change to `line` told with it.
    #[track_caller]
    fn comes_to(&mut self, line: usize) {
        self.reader.release();
        assert_eq!(self.told(), [reloaded(json!(line)), changed(line)]);
        assert_eq!(self.at(), json!(line));
    }
}

fn reloaded(line: Value) -> (String, Value) {
    ("doc.reloaded".to_owned(), line)
}

fn changed(line: usize) -> (String, Value) {
    ("user.changed".to_owned(), json!(line))
}

/// The first job's text is the old one: nothing is told of it.
#[test]
fn a_change_after_a_reload_without_one_is_told_with_its_own_line() {
    let mut follower = Follower::on(parsed);
    follower.reload();
    follower.write(300);
    follower.tell();
    follower.reload();
    release_one(&mut follower.reader);
    assert_eq!(follower.told(), [reloaded(Value::Null)]);
    assert_eq!(follower.at(), 1);
    follower.comes_to(300);
}

/// Both writes came as one change after the first was read: the text that has
/// both is the second job's.
#[test]
fn one_change_for_two_writes_is_told_with_the_text_that_has_both() {
    let mut follower = Follower::on(parsed);
    follower.write(300);
    follower.reload();
    follower.write(700);
    follower.tell();
    follower.reload();
    release_one(&mut follower.reader);
    assert_eq!(follower.told(), [reloaded(json!(300))]);
    assert_eq!(follower.at(), 1);
    follower.comes_to(700);
}

/// On a file that is parsed for the first time, by a job that is held.
fn opening() -> Follower {
    Follower::on(|path| {
        let mut reader = Reader::held();
        assert_reading(&reader.open(path));
        reader
    })
}

fn cancel(reader: &mut Reader) {
    let (job, _) = reader.jobs(READ).remove(0);
    reader.call("job.cancel", json!({ "job": job }));
    reader.gate.release(1);
}

fn fail(reader: &mut Reader) {
    reader.gate.wait_arrived(1);
    reader.broken.store(true, Ordering::SeqCst);
    release_one(reader);
    reader.broken.store(false, Ordering::SeqCst);
}

/// The change that waited for the job of the opening is told, and no job
/// starts by itself; the next change is read.
#[test]
fn a_change_is_told_when_the_opening_ends_without_a_document() {
    for end in [cancel, fail] {
        let mut follower = opening();
        follower.write(300);
        follower.tell();
        assert_eq!(follower.told(), []);
        end(&mut follower.reader);
        assert_eq!(follower.told(), [changed(1)]);
        assert_eq!(follower.reader.states(READ).len(), 1, "read again");
        follower.write(700);
        follower.tell();
        assert_eq!(follower.reader.events("user.changed"), none(), "unread");
        follower.reload();
        // The text that is open is the first one: it differs from line 300 on.
        follower.comes_to(300);
    }
}

/// Guard. No change waited, so the first one is read as well.
#[test]
fn the_first_change_after_an_opening_without_a_document_is_read() {
    for end in [cancel, fail] {
        let mut follower = opening();
        end(&mut follower.reader);
        follower.write(300);
        follower.tell();
        assert_eq!(follower.reader.events("user.changed"), none(), "unread");
        follower.reload();
        follower.comes_to(300);
    }
}
