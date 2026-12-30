//! The change feed and following while a large file is read again (release 5,
//! large-file-read-again): a change waits as long as a job reads its file,
//! and `user.changed` comes once, after the `doc.reloaded` of the new text
//! and with its line. Following goes there then, and not before.

mod large_again_common;

use std::io;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

/// Never sees a change: the test reloads. Watches every file, or none.
struct Files {
    watches: bool,
}

impl FileWatcher for Files {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        if self.watches {
            Ok(())
        } else {
            Err(io::Error::other("no more watches"))
        }
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A session that follows the changes a test tells it of, at line 1 of
/// `followed.rs`.
struct Follower {
    reader: Reader,
    project: Project,
    path: String,
    lines: Vec<String>,
    sink: Arc<Mutex<Option<ChangeSink>>>,
}

fn text_of(lines: &[String]) -> String {
    lines.join("\n") + "\n"
}

impl Follower {
    fn on(watches: bool, open: impl FnOnce(&str) -> Reader) -> Follower {
        let project = Project::new();
        let lines: Vec<String> = (0..40_000).map(|_| "fn a() {}".to_owned()).collect();
        let path = project.file("followed.rs", &text_of(&lines));
        let mut reader = open(&path);
        let files = move |_| Ok(Box::new(Files { watches }) as Box<dyn FileWatcher>);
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
            project,
            path,
            lines,
            sink,
        }
    }

    /// On the parsed file.
    fn parsed() -> Follower {
        Follower::on(true, parsed)
    }

    /// Writes another `line` to the file, which nothing tells of yet.
    fn write(&mut self, line: usize) {
        self.lines[line - 1] = format!("fn changed_{line}() {{}}");
        std::fs::write(&self.path, text_of(&self.lines)).unwrap();
    }

    /// The tree watcher tells of a change to the file at `path`.
    fn tell_of(&mut self, path: &str) {
        let change = Change {
            path: path.into(),
            kind: ChangeKind::Modified,
        };
        (self.sink.lock().unwrap().as_ref().unwrap())(vec![change]);
        self.reader.session.collect_jobs();
    }

    fn tell(&mut self) {
        self.tell_of(&self.path.clone());
    }

    /// The file watcher's reload, whose job is held.
    #[track_caller]
    fn reload(&mut self) {
        let reload = json!({ "path": self.path });
        let answer = self.reader.call("doc.reload", reload);
        assert!(answer["job"].is_string(), "at once: {answer}");
        self.reader.session.collect_jobs();
    }

    fn event(&self, line: usize) -> Value {
        json!({"path": self.path, "kind": "modified", "line": line})
    }

    /// `doc.reloaded` and `user.changed` since the last call: the name, the
    /// path and the line.
    fn told(&mut self) -> Vec<(String, Value, Value)> {
        let events = self.reader.every_event().into_iter();
        events
            .filter(|event| ["doc.reloaded", "user.changed"].contains(&&*event.name))
            .map(|event| {
                let [path, line] = ["path", "line"].map(|key| event.data[key].clone());
                (event.name, path, line)
            })
            .collect()
    }

    /// The path and the line that the reader is at.
    fn at(&mut self) -> (Value, Value) {
        let mut info = self.reader.call("session.info", json!({}));
        let at = info["location"].take();
        (at["path"].clone(), at["pos"]["line"].clone())
    }

    /// The change waits: nothing is told, and the reader is at line 1.
    #[track_caller]
    fn waits(&mut self) {
        self.reader.turn_often();
        assert_eq!(self.told(), []);
        assert_eq!(self.at(), (json!(self.path), json!(1)));
        let listed = self.reader.call("user.changes", json!({}))["entries"].take();
        assert_eq!(listed, json!([]));
        // Back from the list, which is a document.
        self.reader.call("nav.back", json!({}));
        self.reader.events("");
    }

    /// The new text is there, and after it the change to `line` was told,
    /// once; the reader is at it.
    #[track_caller]
    fn is_at_the_change(&mut self, line: usize) {
        self.reader.turn_often();
        let (path, line_told) = (json!(self.path), json!(line));
        assert_eq!(
            self.told(),
            [
                ("doc.reloaded".into(), path.clone(), line_told.clone()),
                ("user.changed".into(), path.clone(), line_told.clone()),
            ]
        );
        assert_eq!(self.at(), (path, line_told));
        let listed = self.reader.call("user.changes", json!({}))["entries"].take();
        assert_eq!(listed, json!([self.event(line)]));
    }
}

#[test]
fn a_change_told_after_its_reload_waits_for_the_new_text() {
    let mut follower = Follower::parsed();
    follower.write(300);
    follower.reload();
    follower.tell();
    follower.waits();
    follower.reader.release();
    follower.is_at_the_change(300);
}

#[test]
fn a_change_told_before_its_reload_waits_for_the_new_text() {
    let mut follower = Follower::parsed();
    follower.write(300);
    follower.tell();
    follower.reload();
    follower.waits();
    follower.reader.release();
    follower.is_at_the_change(300);
}

/// Longer than a change waits for a reload that does not come, one second in
/// `changes.rs`: the only test here that sleeps, for a time that needs only
/// to be exceeded. No second job is asked for meanwhile.
#[test]
fn a_change_waits_longer_than_a_second_for_the_job() {
    let mut follower = Follower::parsed();
    follower.write(300);
    follower.tell();
    follower.reload();
    std::thread::sleep(Duration::from_millis(1200));
    follower.waits();
    follower.reader.release();
    follower.is_at_the_change(300);
    assert_eq!(follower.reader.states(READ), ["done"], "read twice");
}

/// Nobody watches the file, so the feed reloads it: once, by a job too.
#[test]
fn a_change_of_a_file_that_is_not_watched_is_read_by_one_job() {
    let mut follower = Follower::on(false, parsed);
    follower.write(300);
    follower.tell();
    assert_eq!(follower.reader.states(READ), ["running"]);
    follower.waits();
    assert_eq!(follower.reader.states(READ), ["running"]);
    follower.reader.release();
    follower.is_at_the_change(300);
    assert_eq!(follower.reader.states(READ), ["done"], "read twice");
}

/// The exchange of the opening is no change, so nothing is told at it: the
/// change is in the text that is read after.
#[test]
fn a_change_during_the_opening_waits_for_the_text_that_has_it() {
    let mut follower = Follower::on(true, |path| {
        let mut reader = Reader::held();
        assert_reading(&reader.open(path));
        reader
    });
    follower.write(300);
    follower.reload();
    follower.tell();
    follower.waits();
    release_one(&mut follower.reader);
    let exchanged = ("doc.reloaded".to_owned(), json!(follower.path), Value::Null);
    assert_eq!(follower.told(), [exchanged]);
    follower.waits();
    follower.reader.release();
    follower.is_at_the_change(300);
}

/// Each change is told once, none while a job reads the file, and the reader
/// ends at the last one.
#[test]
fn two_changes_while_jobs_run_are_told_once_each_with_a_line_of_their_own() {
    let mut follower = Follower::parsed();
    follower.write(300);
    follower.reload();
    follower.tell();
    follower.write(700);
    follower.reload();
    follower.tell();
    follower.waits();
    follower.reader.release();
    let mut changed = Vec::new();
    let path = json!(follower.path);
    until(&mut follower.reader, "two changes are told", |reader| {
        changed.extend(reader.events("user.changed"));
        changed.len() >= 2
    });
    follower.reader.turn_often();
    changed.extend(follower.reader.events("user.changed"));
    assert_eq!(changed.len(), 2, "{changed:?}");
    for event in &changed {
        // The first may be told with the line of the text it is told after.
        let line = &event["line"];
        assert!([json!(300), json!(700)].contains(line), "{changed:?}");
        assert_eq!(event["path"], path);
    }
    assert_eq!(changed[1]["line"], 700, "{changed:?}");
    assert_eq!(follower.at(), (path, json!(700)));
}

/// Only the file that is read waits.
#[test]
fn a_change_of_another_file_is_told_at_once() {
    let mut follower = Follower::parsed();
    follower.write(300);
    follower.reload();
    follower.tell();
    let other = follower.project.path("small.txt");
    follower.tell_of(&other);
    let told = ("user.changed".to_owned(), json!(other), json!(1));
    assert_eq!(follower.told(), [told]);
}

/// As after a reload that fails today: the change is told, without a line of
/// its own, and does not wait for a reload any more.
#[track_caller]
fn is_told_without_a_line(end: impl FnOnce(&mut Reader)) {
    let mut follower = Follower::parsed();
    follower.write(300);
    follower.reload();
    follower.tell();
    follower.waits();
    end(&mut follower.reader);
    let told = ("user.changed".to_owned(), json!(follower.path), json!(1));
    assert_eq!(follower.told(), [told]);
    follower.reader.turn_often();
    assert_eq!(follower.told(), []);
    assert_eq!(follower.reader.states(READ).len(), 1, "tried again");

    // The next one is read and followed.
    follower.write(700);
    follower.reload();
    follower.tell();
    follower.reader.release();
    follower.reader.turn_often();
    let told = follower.told();
    // The text that is open is the first one: it differs from line 300 on.
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[1].2, 300, "{told:?}");
    assert_eq!(follower.at().1, 300);
}

#[test]
fn a_change_whose_job_fails_is_told_at_once() {
    is_told_without_a_line(|reader| {
        reader.gate.wait_arrived(1);
        reader.broken.store(true, Ordering::SeqCst);
        release_one(reader);
        reader.broken.store(false, Ordering::SeqCst);
    });
}

#[test]
fn a_change_whose_job_is_cancelled_is_told_at_once() {
    is_told_without_a_line(|reader| {
        let (job, _) = reader.jobs(READ).remove(0);
        reader.call("job.cancel", json!({ "job": job }));
        reader.gate.release(1);
    });
}
