//! Following after two writes that come so close that the file watcher and
//! the tree watcher do not tell of them in step (release 5,
//! follow-moves-to-the-second-write): the line that is told is that of the
//! last text, for a small file and for one that a job reads. The test is both
//! watchers, so the order of everything is its own. The only sleeps are for a
//! time that needs only to be exceeded, the hold of `changes.rs`.

mod large_again_common;

use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use large_again_common::*;
use pathlamp_core::{Change, ChangeKind, ChangeSink, FileWatcher, TreeWatch};
use proptest::prelude::*;
use serde_json::{Value, json};

/// Longer than the hold.
const PAST_THE_HOLD: Duration = Duration::from_millis(1200);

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

/// A file that the test writes.
#[derive(Clone)]
struct Written {
    path: String,
    lines: Vec<String>,
    writes: usize,
}

impl Written {
    fn new(project: &Project, name: &str, lines: usize) -> Written {
        let lines = vec!["fn a() {}".to_owned(); lines];
        let path = project.file(name, &(lines.join("\n") + "\n"));
        Written {
            path,
            lines,
            writes: 0,
        }
    }

    fn save(&self) {
        std::fs::write(&self.path, self.lines.join("\n") + "\n").unwrap();
    }

    /// Makes `line` a text it never had, longer than any before.
    fn write(&mut self, line: usize) {
        self.writes += 1;
        let more = "x".repeat(self.writes);
        self.lines[line - 1] = format!("fn changed_{more}() {{}}");
        self.save();
    }

    /// Writes a text of the same length to `line`, and gives the file the
    /// modification time `time`, as a file system that counts whole seconds
    /// gives two writes within one.
    fn write_within_a_second(&self, lines: &mut [String], line: usize, time: SystemTime) {
        lines[line - 1] = "fn b() {}".to_owned();
        std::fs::write(&self.path, lines.join("\n") + "\n").unwrap();
        set_time(&self.path, time);
    }

    /// Writes `line` as it was at first.
    fn take_back(&mut self, line: usize) {
        self.lines[line - 1] = "fn a() {}".to_owned();
        self.save();
    }
}

fn set_time(path: &str, time: SystemTime) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

/// A time of whole seconds.
fn whole_second() -> SystemTime {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    UNIX_EPOCH + Duration::from_secs(since.as_secs())
}

/// Cannot watch any file.
struct NoFiles;

impl FileWatcher for NoFiles {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        Err(io::Error::other("cannot watch"))
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A session that follows, with the file `followed.rs` open.
struct Follower {
    reader: Reader,
    file: Written,
    sink: Arc<Mutex<Option<ChangeSink>>>,
    /// The events that have been taken: name, path and line.
    seen: Vec<(String, Value, Value)>,
    project: Project,
}

/// The number of lines of a file that is read at once.
const SMALL: usize = 1_000;
/// Of one that a job reads.
const LARGE: usize = 40_000;

impl Follower {
    fn on(lines: usize) -> Follower {
        let project = Project::new();
        let file = Written::new(&project, "followed.rs", lines);
        let mut reader = parsed(&file.path);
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
            file,
            sink,
            seen: Vec::new(),
            project,
        }
    }

    fn write(&mut self, line: usize) {
        self.file.write(line);
    }

    fn write_within_a_second(&mut self, line: usize, time: SystemTime) {
        let mut lines = std::mem::take(&mut self.file.lines);
        self.file.write_within_a_second(&mut lines, line, time);
        self.file.lines = lines;
    }

    /// The file watcher cannot watch any file from now on.
    fn unwatched(&mut self) {
        let files = |_| Ok(Box::new(NoFiles) as Box<dyn FileWatcher>);
        self.reader.session.set_watcher_factory(Box::new(files));
    }

    /// The tree watcher tells of one change to each of `paths`, in a batch.
    fn tell_of(&mut self, paths: &[&str]) {
        let changes = paths.iter().map(|path| Change {
            path: path.into(),
            kind: ChangeKind::Modified,
        });
        (self.sink.lock().unwrap().as_ref().unwrap())(changes.collect());
        self.reader.session.collect_jobs();
    }

    fn tell(&mut self) {
        let path = self.file.path.clone();
        self.tell_of(&[&path]);
    }

    /// The file watcher's reload of `path`, to its end.
    #[track_caller]
    fn reload_of(&mut self, path: &str) {
        let answer = self.reader.call("doc.reload", json!({ "path": path }));
        if answer.get("job").is_some() {
            release_one(&mut self.reader);
        }
        self.reader.session.collect_jobs();
    }

    #[track_caller]
    fn reload(&mut self) {
        let path = self.file.path.clone();
        self.reload_of(&path);
    }

    /// Takes the events there are.
    fn take(&mut self) {
        self.reader.turn_often();
        let events = self.reader.every_event().into_iter();
        let ours = events.filter(|event| ["doc.reloaded", "user.changed"].contains(&&*event.name));
        self.seen.extend(ours.map(|event| {
            let [path, line] = ["path", "line"].map(|key| event.data[key].clone());
            (event.name, path, line)
        }));
    }

    /// The lines of the events of `name` for `path` since the start.
    fn lines(&mut self, name: &str, path: &str) -> Vec<Value> {
        self.take();
        self.seen
            .iter()
            .filter(|(event, of, _)| event == name && of == path)
            .map(|(_, _, line)| line.clone())
            .collect()
    }

    fn told(&mut self) -> Vec<Value> {
        let path = self.file.path.clone();
        self.lines("user.changed", &path)
    }

    /// The line that the reader is at.
    fn at(&mut self) -> Value {
        let mut info = self.reader.call("session.info", json!({}));
        info["location"]["pos"]["line"].take()
    }

    /// The newest line that `user.changes` has for the file.
    fn listed(&mut self) -> Value {
        let mut entries = self.reader.call("user.changes", json!({}))["entries"].take();
        self.reader.call("nav.back", json!({}));
        let path = json!(self.file.path);
        let entries = entries.as_array_mut().unwrap();
        let entry = entries.iter_mut().find(|entry| entry["path"] == path);
        entry.map_or(Value::Null, |entry| entry["line"].take())
    }

    /// Following is at `line` of the last text, and `user.changes` has it.
    #[track_caller]
    fn ends_at(&mut self, line: usize) {
        assert_eq!(self.at(), json!(line), "following");
        assert_eq!(self.listed(), json!(line), "user.changes");
    }

    /// The wait for the hold is over, and whatever it starts has ended.
    fn past_the_hold(&mut self) {
        std::thread::sleep(PAST_THE_HOLD);
        self.reader.session.collect_jobs();
        if self
            .reader
            .states(READ)
            .iter()
            .any(|state| state == "running")
        {
            self.reader.release();
        }
    }
}

const SIZES: [usize; 2] = [SMALL, LARGE];

/// (a) Both reloads come before the word of either write.
#[test]
fn two_writes_told_one_after_the_other_after_both_reloads() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.write(300);
        follower.reload();
        follower.write(700);
        follower.reload();
        follower.tell();
        follower.tell();
        assert_eq!(follower.told(), [json!(700), json!(700)], "{size} lines");
        follower.ends_at(700);
    }
}

/// (b) One change for both, between the two reloads.
#[test]
fn two_writes_told_as_one_change_before_the_second_reload() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.write(300);
        follower.reload();
        follower.write(700);
        follower.tell();
        assert_eq!(follower.told(), [] as [Value; 0], "{size} lines");
        follower.reload();
        assert_eq!(follower.told(), [json!(700)], "{size} lines");
        follower.ends_at(700);
    }
}

/// (b) The same while a job reads the file for the first of the two: the
/// second write is not in its text, and the file watcher has not told of it
/// when the job ends.
#[test]
fn a_change_told_while_a_job_reads_the_text_before_it_waits() {
    let mut follower = Follower::on(LARGE);
    follower.write(300);
    follower
        .reader
        .call("doc.reload", json!({ "path": follower.file.path }));
    follower.write(700);
    follower.tell();
    release_one(&mut follower.reader);
    assert_eq!(follower.told(), [] as [Value; 0]);
    follower.reload();
    assert_eq!(follower.told(), [json!(700)]);
    follower.ends_at(700);
}

/// (c) The second word comes after the hold, and no reload is added for it.
#[test]
fn the_second_write_told_after_the_hold() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.write(300);
        follower.reload();
        follower.write(700);
        follower.reload();
        follower.tell();
        std::thread::sleep(PAST_THE_HOLD);
        follower.tell();
        follower.past_the_hold();
        assert_eq!(follower.told(), [json!(700), json!(700)], "{size} lines");
        follower.ends_at(700);
        let path = follower.file.path.clone();
        let reloads = follower.lines("doc.reloaded", &path);
        assert_eq!(reloads, [json!(300), json!(700)], "{size} lines");
    }
}

/// (d) The second write is above the first.
#[test]
fn a_second_write_above_the_first() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.write(700);
        follower.reload();
        follower.write(300);
        follower.tell();
        follower.reload();
        assert_eq!(follower.told(), [json!(300)], "{size} lines");
        follower.ends_at(300);
    }
}

/// (e) The second write takes back the first: the last text differs from the
/// one before at the line of the first.
#[test]
fn a_second_write_that_takes_back_the_first() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.write(300);
        follower.reload();
        follower.file.take_back(300);
        follower.reload();
        follower.tell();
        follower.tell();
        assert_eq!(follower.told(), [json!(300), json!(300)], "{size} lines");
        follower.ends_at(300);
    }
}

/// (f) Two files at once.
#[test]
fn two_writes_to_each_of_two_files() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        let mut other = Written::new(&follower.project, "other.rs", size);
        let opened = follower.reader.open(&other.path);
        if opened.get("job").is_some() {
            release_one(&mut follower.reader);
        }
        follower.write(300);
        follower.reload();
        other.write(200);
        follower.reload_of(&other.path);
        follower.write(700);
        other.write(500);
        let path = follower.file.path.clone();
        follower.tell_of(&[&path, &other.path]);
        follower.reload();
        follower.reload_of(&other.path);
        assert_eq!(follower.told(), [json!(700)], "{size} lines");
        let others = follower.lines("user.changed", &other.path);
        assert_eq!(others, [json!(500)], "{size} lines");
    }
}

/// A second reload of the same text, which nothing was written to since,
/// does not take the line from the change.
#[test]
fn a_reload_of_the_same_text_keeps_the_line_of_the_change() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.write(300);
        follower.reload();
        follower.reload();
        follower.tell();
        assert_eq!(follower.told(), [json!(300)], "{size} lines");
        follower.ends_at(300);
    }
}

/// Where the time of a file counts whole seconds, a second write of the same
/// length within one leaves the file looking as it did.
#[test]
fn a_second_write_that_the_look_of_the_file_does_not_show() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        let time = whole_second();
        follower.write_within_a_second(300, time);
        follower.reload();
        follower.tell();
        follower.write_within_a_second(700, time);
        follower.tell();
        assert_eq!(follower.told(), [json!(300)], "{size} lines");
        follower.reload();
        assert_eq!(follower.told(), [json!(300), json!(700)], "{size} lines");
        follower.ends_at(700);
    }
}

/// The same for a file that cannot be watched, which the feed reads itself.
#[test]
fn a_second_write_that_the_look_of_an_unwatched_file_does_not_show() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.unwatched();
        let time = whole_second();
        for line in [300, 700] {
            follower.write_within_a_second(line, time);
            follower.tell();
            if follower.reader.states(READ).iter().any(|s| s == "running") {
                release_one(&mut follower.reader);
            }
        }
        assert_eq!(follower.told(), [json!(300), json!(700)], "{size} lines");
        follower.ends_at(700);
    }
}

/// A reload of the same text keeps the line that was told too, when nothing
/// was written to the file between the two.
#[test]
fn a_reload_of_the_same_text_keeps_the_line_that_was_told() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.write(300);
        follower.reload();
        follower.tell();
        follower.reload();
        follower.tell();
        assert_eq!(follower.told(), [json!(300), json!(300)], "{size} lines");
    }
}

/// And the line that was not told, though the file looks otherwise by now: it
/// was touched.
#[test]
fn a_reload_of_a_touched_file_keeps_the_line_that_was_not_told() {
    for size in SIZES {
        let mut follower = Follower::on(size);
        follower.write(300);
        follower.reload();
        set_time(
            &follower.file.path,
            SystemTime::now() + Duration::from_secs(1),
        );
        follower.reload();
        follower.tell();
        assert_eq!(follower.told(), [json!(300)], "{size} lines");
        follower.ends_at(300);
    }
}

/// What happens to a followed file.
#[derive(Debug, Clone)]
enum Step {
    Write(usize),
    /// The file watcher's.
    Reload,
    /// The tree watcher's, of the writes it has not told of.
    Tell,
    Turn,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (1..=30usize).prop_map(Step::Write),
        Just(Step::Reload),
        Just(Step::Tell),
        Just(Step::Turn),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Writes, reloads and words of the tree watcher in any order: once both
    /// watchers have told of everything, each word of the tree watcher has
    /// been told once, and following and `user.changes` are at the line of
    /// the last reload that found one.
    #[test]
    fn following_ends_at_the_line_of_the_last_text(
        steps in proptest::collection::vec(step(), 1..24),
        last in 1..=30usize,
    ) {
        let mut follower = Follower::on(30);
        let (mut untold, mut tells) = (false, 0);
        let steps = steps.into_iter().chain([Step::Write(last), Step::Tell, Step::Reload]);
        for step in steps {
            match step {
                Step::Write(line) => {
                    follower.write(line);
                    untold = true;
                }
                Step::Reload => follower.reload(),
                Step::Tell if untold => {
                    follower.tell();
                    (untold, tells) = (false, tells + 1);
                }
                Step::Tell => {}
                Step::Turn => follower.take(),
            }
        }
        let path = follower.file.path.clone();
        let found = follower.lines("doc.reloaded", &path);
        let line = found.iter().rev().find(|line| !line.is_null());
        let line = line.expect("the last write is found").clone();
        let told = follower.told();
        prop_assert_eq!(told.len(), tells);
        prop_assert_eq!(told.last(), Some(&line));
        prop_assert_eq!(follower.at(), line.clone());
        prop_assert_eq!(follower.listed(), line);
    }
}
