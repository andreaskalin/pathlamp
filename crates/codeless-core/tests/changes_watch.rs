//! `user.changes` with the system's tree watcher: the ignore rules and
//! a burst of writes. One watcher per test, temporary files. Nothing
//! sleeps past a fixed time: a test waits on a predicate (the feed's
//! `scanning`, a sentinel file's event), with a generous timeout that
//! only bounds a failure. Absence is shown by a sentinel file written
//! last: the watcher reports windows in order, so an event for an
//! earlier write comes before the sentinel's or not at all.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use codeless_command::Event;
use codeless_core::Session;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A throwaway project, removed on drop.
struct Project(PathBuf);

impl Project {
    fn new() -> Project {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-changes-watch-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project(fs::canonicalize(dir).unwrap());
        project.write(".gitignore", "ignored.txt\ntarget/\n");
        project.write("README.md", "# Project\n");
        project.write("a.txt", "a\n");
        project
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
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

/// A session with the feed started on `project` (its `README.md` open,
/// so the project is the root) and its walk ended; the wakes of the
/// watcher, and a subscription to `user.changed`.
fn watching(project: &Project) -> (Session, Receiver<()>, Receiver<Event>) {
    let mut session = Session::new();
    let (woken, wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("README.md")}),
    );
    let rx = session.registry().bus().subscribe("user.changed");
    let started = call(&mut session, "user.changes", json!({"state": "start"}));
    assert_eq!(started["watching"], true, "{started}");
    let give_up = Instant::now() + TIMEOUT;
    while call(&mut session, "user.changes", json!({}))["scanning"] != false {
        assert!(Instant::now() < give_up, "timed out waiting for the walk");
        // A wake, or a short wait for the walk's end, which wakes
        // nothing.
        let _ = wakes.recv_timeout(Duration::from_millis(20));
        session.collect_jobs();
    }
    (session, wakes, rx)
}

/// The `user.changed` events up to and including the first for
/// `sentinel`, collecting on every wake of the loop.
fn until_sentinel(
    session: &mut Session,
    wakes: &Receiver<()>,
    rx: &Receiver<Event>,
    sentinel: &str,
) -> Vec<Value> {
    let give_up = Instant::now() + TIMEOUT;
    let mut seen = Vec::new();
    loop {
        session.collect_jobs();
        for event in rx.try_iter() {
            let done = event.data["path"] == sentinel;
            seen.push(event.data);
            if done {
                return seen;
            }
        }
        assert!(
            Instant::now() < give_up,
            "timed out waiting for the sentinel's event; seen {seen:?}"
        );
        let _ = wakes.recv_timeout(Duration::from_millis(100));
    }
}

#[test]
fn a_file_the_ignore_rules_match_makes_no_event_and_no_entry() {
    let project = Project::new();
    let (mut session, wakes, rx) = watching(&project);
    project.write("ignored.txt", "ignored\n");
    project.write("target/out.txt", "built\n");
    project.write("sentinel.txt", "last\n");
    let sentinel = project.path("sentinel.txt");
    let seen = until_sentinel(&mut session, &wakes, &rx, &sentinel);
    assert_eq!(
        seen,
        [json!({"path": sentinel, "kind": "created", "line": 1})],
        "only the sentinel"
    );
    let listed = call(&mut session, "user.changes", json!({}));
    let paths: Vec<&Value> = listed["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["path"])
        .collect();
    assert_eq!(paths, [&json!(sentinel)], "{listed}");
}

/// Which windows the ten writes fall in is the scheduler's; that one
/// window makes one report is tested by construction in `codeless-fs`.
/// What holds whatever the windows: one or more `modified`, none of
/// another kind.
#[test]
fn ten_writes_to_one_path_are_one_or_more_modified_events_and_none_of_another_kind() {
    let project = Project::new();
    let (mut session, wakes, rx) = watching(&project);
    let a = project.path("a.txt");
    for n in 0..10 {
        fs::write(&a, format!("a {n}\n")).unwrap();
    }
    project.write("sentinel.txt", "last\n");
    let sentinel = project.path("sentinel.txt");
    let seen = until_sentinel(&mut session, &wakes, &rx, &sentinel);
    let for_a: Vec<&Value> = seen.iter().filter(|e| e["path"] == a).collect();
    assert!(!for_a.is_empty(), "no event for the writes: {seen:?}");
    for event in &for_a {
        assert_eq!(
            **event,
            json!({"path": a, "kind": "modified", "line": 1}),
            "{seen:?}"
        );
    }
}
