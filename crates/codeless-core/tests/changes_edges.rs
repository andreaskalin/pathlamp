//! The change feed's edges, through the dispatcher: the reason a part of
//! the tree is not watched, how long a noted reload is kept, the timer
//! that wakes the loop for held changes, the order of changes on one
//! path, the revision of the list, and when the file watch is synced
//! after a drain. The tree watcher is a fake whose sink the test calls
//! as the watcher's thread would, except where the real one is wanted.
//! The timing tests sleep for a time that only needs to be exceeded, and
//! wait on a wake with a generous timeout that only bounds a failure.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use codeless_command::Event;
use codeless_core::{Change, ChangeKind, ChangeSink, FileWatcher, Session, TreeWatch};
use serde_json::{Value, json};

type Sink = Arc<Mutex<Option<ChangeSink>>>;

struct FakeTree;

impl TreeWatch for FakeTree {
    fn is_scanning(&self) -> bool {
        false
    }

    fn unwatched(&self) -> Option<String> {
        None
    }
}

/// A throwaway project (a `.git` directory makes it the project root),
/// removed on drop.
struct Project(PathBuf);

impl Project {
    fn new() -> Project {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-changes-edges-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project(fs::canonicalize(dir).unwrap());
        project.write("a.md", "# A\n\nold third\n\nfifth\n");
        project.write("b.txt", "b\n");
        project.write("c.txt", "c\n");
        project
    }

    fn write(&self, file: &str, content: &str) {
        fs::write(self.0.join(file), content).unwrap();
    }

    fn path(&self, file: &str) -> String {
        self.0.join(file).to_string_lossy().into_owned()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn change(path: &str, kind: ChangeKind) -> Change {
    Change {
        path: PathBuf::from(path),
        kind,
    }
}

/// A file watcher that fails every watch and counts the attempts at
/// each path.
struct Counting(Arc<Mutex<HashMap<String, usize>>>);

impl FileWatcher for Counting {
    fn watch(&mut self, path: &Path) -> io::Result<()> {
        *self
            .0
            .lock()
            .unwrap()
            .entry(path.to_string_lossy().into_owned())
            .or_default() += 1;
        Err(io::Error::other("inotify watch limit reached"))
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A file watcher that watches every file.
struct Watching;

impl FileWatcher for Watching {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// A session over `project` with `a.md` open, a fake tree watcher, and
/// the file watcher `files` (`None`: every watch works).
fn session(project: &Project, files: Option<Counting>) -> (Session, Sink) {
    let sink: Sink = Arc::default();
    let mut session = Session::new();
    let keep = Arc::clone(&sink);
    session.set_tree_watcher_factory(Box::new(move |_: &Path, new: ChangeSink| {
        *keep.lock().unwrap() = Some(new);
        Ok(Box::new(FakeTree) as Box<dyn TreeWatch>)
    }));
    let files = Arc::new(Mutex::new(files));
    session.set_watcher_factory(Box::new(move |_poster| {
        Ok(match files.lock().unwrap().take() {
            Some(counting) => Box::new(counting) as Box<dyn FileWatcher>,
            None => Box::new(Watching) as Box<dyn FileWatcher>,
        })
    }));
    session.set_change_poster(|_| {});
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("a.md")}),
    );
    (session, sink)
}

fn push(sink: &Sink, changes: Vec<Change>) {
    let sink = sink.lock().unwrap();
    (sink.as_ref().expect("the feed started a tree watcher"))(changes);
}

fn deliver(session: &mut Session, sink: &Sink, changes: Vec<Change>) {
    push(sink, changes);
    session.collect_jobs();
}

fn changed(rx: &Receiver<Event>) -> Vec<Value> {
    rx.try_iter()
        .filter(|event| event.name == "user.changed")
        .map(|event| event.data)
        .collect()
}

const WAIT: Duration = Duration::from_secs(10);

#[cfg(unix)]
#[test]
fn the_system_watcher_says_which_directory_it_could_not_watch_and_a_whole_tree_says_nothing() {
    use std::os::unix::fs::PermissionsExt;

    let project = Project::new();
    let locked = project.0.join("locked");
    fs::create_dir_all(&locked).unwrap();
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("a.md")}),
    );
    let walked = |session: &mut Session| {
        let give_up = Instant::now() + WAIT;
        loop {
            let listed = call(session, "user.changes", json!({"state": "start"}));
            if listed["scanning"] == false {
                return listed;
            }
            assert!(Instant::now() < give_up, "the walk did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let healthy = walked(&mut session);
    assert_eq!(healthy["watching"], true, "{healthy}");
    assert!(healthy.get("unwatched").is_none(), "{healthy}");
    call(&mut session, "user.changes", json!({"state": "stop"}));

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&locked).is_ok() {
        // Permissions do not bind this process (root).
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let partial = walked(&mut session);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    let reason = partial["unwatched"].as_str().expect("a reason");
    assert!(reason.contains("locked"), "{partial}");
}

#[test]
fn a_reload_noted_half_a_second_ago_still_gives_its_line_to_a_change_that_arrives_now() {
    let project = Project::new();
    let (mut session, sink) = session(&project, None);
    let rx = session.registry().bus().subscribe("user.changed");
    let (a, b) = (project.path("a.md"), project.path("b.txt"));
    call(&mut session, "doc.open", json!({"path": b}));
    call(&mut session, "user.changes", json!({"state": "start"}));
    project.write("a.md", "# A\n\nnew third\n\nfifth\n");
    call(&mut session, "doc.reload", json!({"path": a}));
    // Past a quarter of what a note is kept (twice the hold), as a
    // note of its own makes the feed forget the old ones.
    std::thread::sleep(Duration::from_millis(550));
    project.write("b.txt", "b!\n");
    call(&mut session, "doc.reload", json!({"path": b}));
    deliver(&mut session, &sink, vec![change(&a, ChangeKind::Modified)]);
    assert_eq!(
        changed(&rx),
        [json!({"path": a, "kind": "modified", "line": 3})]
    );
}

#[test]
fn held_changes_wake_the_loop_when_the_hold_is_over_and_nothing_held_wakes_nothing() {
    let project = Project::new();
    let (mut session, sink) = session(&project, None);
    let (woken, wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    let rx = session.registry().bus().subscribe("user.changed");
    let (a, b) = (project.path("a.md"), project.path("b.txt"));
    call(&mut session, "user.changes", json!({"state": "start"}));
    wakes.try_iter().for_each(drop);

    // Not open: published at once, and nothing waits.
    deliver(&mut session, &sink, vec![change(&b, ChangeKind::Modified)]);
    assert_eq!(changed(&rx).len(), 1);
    wakes.try_iter().for_each(drop);
    assert!(
        wakes.recv_timeout(Duration::from_millis(1500)).is_err(),
        "a wake for no held change"
    );

    // Open and watched, and no reload: held, and the loop is woken
    // when the hold is over.
    project.write("a.md", "# A\n\nnew third\n\nfifth\n");
    deliver(&mut session, &sink, vec![change(&a, ChangeKind::Modified)]);
    assert!(changed(&rx).is_empty());
    wakes.try_iter().for_each(drop);
    session.collect_jobs();
    assert!(changed(&rx).is_empty(), "still held");
    wakes
        .recv_timeout(WAIT)
        .expect("a wake when the hold is over");
    session.collect_jobs();
    assert_eq!(
        changed(&rx),
        [json!({"path": a, "kind": "modified", "line": 3})]
    );
}

#[test]
fn a_later_change_to_a_path_with_a_change_waiting_waits_too_and_they_publish_in_order() {
    let project = Project::new();
    let (mut session, sink) = session(&project, None);
    let rx = session.registry().bus().subscribe("user.changed");
    let a = project.path("a.md");
    call(&mut session, "user.changes", json!({"state": "start"}));
    project.write("a.md", "# A\n\nnew third\n\nfifth\n");
    deliver(
        &mut session,
        &sink,
        vec![
            change(&a, ChangeKind::Modified),
            change(&a, ChangeKind::Removed),
        ],
    );
    assert!(
        changed(&rx).is_empty(),
        "the removal does not pass the change"
    );
    call(&mut session, "doc.reload", json!({"path": a}));
    assert_eq!(
        changed(&rx),
        [
            json!({"path": a, "kind": "modified", "line": 3}),
            json!({"path": a, "kind": "removed"}),
        ]
    );
}

#[test]
fn each_list_of_the_entries_is_a_new_revision_of_the_results_document() {
    let project = Project::new();
    let (mut session, sink) = session(&project, None);
    call(&mut session, "user.changes", json!({"state": "start"}));
    deliver(
        &mut session,
        &sink,
        vec![change(&project.path("b.txt"), ChangeKind::Modified)],
    );
    call(&mut session, "user.changes", json!({}));
    let first = call(&mut session, "doc.info", json!({}))["revision"]
        .as_u64()
        .unwrap();
    deliver(
        &mut session,
        &sink,
        vec![change(&project.path("c.txt"), ChangeKind::Modified)],
    );
    call(&mut session, "user.changes", json!({}));
    let second = call(&mut session, "doc.info", json!({}))["revision"]
        .as_u64()
        .unwrap();
    assert_eq!(second, first + 1);
}

/// A session whose file watches all fail, counted, with follow mode on.
fn counted(project: &Project) -> (Session, Sink, Arc<Mutex<HashMap<String, usize>>>) {
    let attempts = Arc::default();
    let (mut session, sink) = session(project, Some(Counting(Arc::clone(&attempts))));
    call(&mut session, "user.follow", json!({"state": "start"}));
    (session, sink, attempts)
}

fn tried(attempts: &Mutex<HashMap<String, usize>>, path: &str) -> usize {
    attempts.lock().unwrap().get(path).copied().unwrap_or(0)
}

#[test]
fn a_drain_that_published_and_opened_a_document_syncs_the_file_watch_at_once() {
    let project = Project::new();
    let (mut session, sink, attempts) = counted(&project);
    let b = project.path("b.txt");
    assert_eq!(tried(&attempts, &b), 0);
    deliver(&mut session, &sink, vec![change(&b, ChangeKind::Modified)]);
    let settled = tried(&attempts, &b);
    assert_eq!(
        call(&mut session, "doc.info", json!({}))["path"],
        b,
        "following opened it"
    );
    assert_eq!(settled, 1, "watched when the turn settled");
}

#[test]
fn a_drain_that_published_nothing_does_not_sync_the_file_watch() {
    let project = Project::new();
    let (mut session, _sink, attempts) = counted(&project);
    let a = project.path("a.md");
    let before = tried(&attempts, &a);
    assert!(before >= 1, "tried when opened");
    session.collect_jobs();
    assert_eq!(tried(&attempts, &a), before);
}
