//! `user.follow`, follow mode, through the dispatcher, on the change
//! feed's seam: the tree watcher is a fake whose sink the test calls as
//! the watcher's thread would, then the test collects as the main loop
//! does after the wake. No inotify, no clock. The session has no change
//! poster, so the feed reloads an open document itself and the line of
//! its change is known at once.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use codeless_core::{Change, ChangeKind, ChangeSink, Session, TreeWatch};
use codeless_keymap::parse;
use serde_json::{Value, json};

/// The sink the feed handed the fake watcher.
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
            "cl-follow-mode-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project(fs::canonicalize(dir).unwrap());
        project.write("a.md", "# A\n\nthird\n\nfifth\n");
        project.write("b.txt", "one\ntwo\nthree\nfour\n");
        project.write("c.txt", "c1\nc2\nc3\n");
        project.write("d.txt", "d1\nd2\n");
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

/// A session over `project` with `a.md` open and a fake tree watcher.
fn session(project: &Project) -> (Session, Sink) {
    let sink: Sink = Arc::default();
    let mut session = Session::new();
    let keep = Arc::clone(&sink);
    session.set_tree_watcher_factory(Box::new(move |_: &Path, new: ChangeSink| {
        *keep.lock().unwrap() = Some(new);
        Ok(Box::new(FakeTree) as Box<dyn TreeWatch>)
    }));
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("a.md")}),
    );
    (session, sink)
}

fn change(project: &Project, file: &str, kind: ChangeKind) -> Change {
    Change {
        path: PathBuf::from(project.path(file)),
        kind,
    }
}

/// Pushes `changes` as one window and collects, as the main loop does.
fn deliver(session: &mut Session, sink: &Sink, changes: Vec<Change>) {
    let sink = sink.lock().unwrap();
    (sink.as_ref().expect("the feed started a tree watcher"))(changes);
    drop(sink);
    session.collect_jobs();
}

fn follow(session: &mut Session, state: &str) -> Value {
    call(session, "user.follow", json!({"state": state}))
}

/// The history, oldest first, as `(path, line)` with the line as
/// `nav.goto` takes it, and the index the session is at.
fn history(session: &mut Session) -> (Vec<(String, u64)>, u64) {
    let result = call(session, "nav.history", json!({}));
    let entries = result["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["location"]["path"].as_str().unwrap().to_owned(),
                e["location"]["pos"]["line"].as_u64().unwrap() + 1,
            )
        })
        .collect();
    (entries, result["index"].as_u64().unwrap())
}

/// Where the session is: the path and the line, from 1.
fn here(session: &mut Session) -> (String, u64) {
    let (entries, index) = history(session);
    entries[usize::try_from(index).unwrap()].clone()
}

#[test]
fn start_starts_the_feed_and_the_first_change_of_a_file_goes_to_line_1_then_the_changed_line() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    let started = follow(&mut session, "start");
    assert_eq!(started["following"], true, "{started}");
    assert_eq!(started["paused"], false, "{started}");
    assert_eq!(
        call(&mut session, "user.changes", json!({}))["watching"],
        true
    );
    assert_eq!(history(&mut session).0.len(), 1);

    project.write("b.txt", "one\ntwo\nthree!\nfour\n");
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "b.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session), (project.path("b.txt"), 1));
    assert_eq!(history(&mut session).0.len(), 2, "a new history entry");

    project.write("b.txt", "one\ntwo\nnew\nthree!\nfour\n");
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "b.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session), (project.path("b.txt"), 3));
}

#[test]
fn a_command_with_no_state_only_reports() {
    let project = Project::new();
    let (mut session, _sink) = session(&project);
    let said = call(&mut session, "user.follow", json!({}));
    assert_eq!(said["following"], false, "{said}");
    assert_eq!(said["paused"], false, "{said}");
    assert_eq!(
        call(&mut session, "user.changes", json!({}))["watching"],
        false,
        "reporting starts nothing"
    );
}

#[test]
fn a_batch_of_changes_gives_one_entry_at_the_last_that_is_not_removed() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    deliver(
        &mut session,
        &sink,
        vec![
            change(&project, "b.txt", ChangeKind::Modified),
            change(&project, "c.txt", ChangeKind::Created),
            change(&project, "d.txt", ChangeKind::Removed),
        ],
    );
    assert_eq!(here(&mut session), (project.path("c.txt"), 1));
    assert_eq!(history(&mut session).0.len(), 2, "one new entry");
}

#[test]
fn a_batch_of_only_removed_files_moves_nothing() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    deliver(
        &mut session,
        &sink,
        vec![
            change(&project, "b.txt", ChangeKind::Removed),
            change(&project, "c.txt", ChangeKind::Removed),
        ],
    );
    assert_eq!(here(&mut session), (project.path("a.md"), 1));
    assert_eq!(history(&mut session).0.len(), 1);
}

#[test]
fn pause_records_changes_without_moving_and_resume_follows_the_next_change() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    let paused = follow(&mut session, "pause");
    assert_eq!(paused["following"], true, "{paused}");
    assert_eq!(paused["paused"], true, "{paused}");
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "b.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session), (project.path("a.md"), 1));
    let listed = call(&mut session, "user.changes", json!({}));
    assert_eq!(
        listed["entries"][0]["path"],
        project.path("b.txt"),
        "{listed}"
    );
    // The listing opened a results document; go back to the file.
    call(&mut session, "nav.back", json!({}));

    let resumed = follow(&mut session, "resume");
    assert_eq!(resumed["paused"], false, "{resumed}");
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "c.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session), (project.path("c.txt"), 1));
}

#[test]
fn a_key_fed_with_keys_feed_pauses() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    call(&mut session, "keys.feed", json!({"keys": "j"}));
    let said = call(&mut session, "user.follow", json!({}));
    assert_eq!(said["following"], true, "{said}");
    assert_eq!(said["paused"], true, "{said}");
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "b.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session).0, project.path("a.md"));
}

#[test]
fn a_key_given_to_the_session_pauses() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    session.feed_key(parse("j").unwrap());
    assert_eq!(call(&mut session, "user.follow", json!({}))["paused"], true);
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "b.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session).0, project.path("a.md"));
}

#[test]
fn a_key_timeout_does_not_pause_and_a_command_over_ctl_does_not_pause() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    session.key_timeout();
    call(&mut session, "nav.history", json!({}));
    call(&mut session, "doc.info", json!({}));
    assert_eq!(
        call(&mut session, "user.follow", json!({}))["paused"],
        false
    );
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "b.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session).0, project.path("b.txt"));
}

#[test]
fn a_key_with_no_following_leaves_the_state_alone() {
    let project = Project::new();
    let (mut session, _sink) = session(&project);
    call(&mut session, "keys.feed", json!({"keys": "j"}));
    session.feed_key(parse("j").unwrap());
    let said = call(&mut session, "user.follow", json!({}));
    assert_eq!(said["following"], false, "{said}");
    assert_eq!(said["paused"], false, "{said}");
}

#[test]
fn back_after_two_followed_jumps_returns_before_follow_mode_then_forward_to_the_first() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "b.txt", ChangeKind::Modified)],
    );
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "c.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session).0, project.path("c.txt"));
    call(&mut session, "nav.back", json!({}));
    assert_eq!(here(&mut session).0, project.path("b.txt"));
    call(&mut session, "nav.back", json!({}));
    assert_eq!(here(&mut session).0, project.path("a.md"));
    call(&mut session, "nav.forward", json!({}));
    assert_eq!(here(&mut session).0, project.path("b.txt"));
}

#[test]
fn stop_leaves_the_location_the_feed_running_and_the_changes_listed() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    let stopped = follow(&mut session, "stop");
    assert_eq!(stopped["following"], false, "{stopped}");
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "b.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session).0, project.path("a.md"));
    let listed = call(&mut session, "user.changes", json!({}));
    assert_eq!(listed["watching"], true, "the feed keeps running: {listed}");
    assert_eq!(
        listed["entries"][0]["path"],
        project.path("b.txt"),
        "{listed}"
    );
}

#[test]
fn pause_and_resume_without_start_are_1002_follow_not_following() {
    let project = Project::new();
    let (mut session, _sink) = session(&project);
    for state in ["pause", "resume"] {
        let error = session
            .dispatch("user.follow", json!({"state": state}))
            .unwrap_err();
        assert_eq!(error.code(), 1002, "{state}: {error:?}");
        assert_eq!(error.kind(), "follow.not_following", "{state}: {error:?}");
    }
    follow(&mut session, "start");
    follow(&mut session, "stop");
    let error = session
        .dispatch("user.follow", json!({"state": "pause"}))
        .unwrap_err();
    assert_eq!(error.kind(), "follow.not_following", "{error:?}");
}

#[test]
fn a_root_that_cannot_be_watched_is_1004_and_nothing_follows() {
    let project = Project::new();
    let mut session = Session::new();
    session.set_tree_watcher_factory(Box::new(|_: &Path, _: ChangeSink| {
        Err(io::Error::other("kqueue cannot watch a tree"))
    }));
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("a.md")}),
    );
    let error = session
        .dispatch("user.follow", json!({"state": "start"}))
        .unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "changes.unwatchable", "{error:?}");
    assert_eq!(
        call(&mut session, "user.follow", json!({}))["following"],
        false
    );
}

#[test]
fn a_change_to_a_file_that_cannot_be_opened_is_skipped_and_the_next_is_followed() {
    let project = Project::new();
    let (mut session, sink) = session(&project);
    follow(&mut session, "start");
    // A binary file does not open as a document.
    fs::write(project.0.join("blob.bin"), [0u8, 159, 146, 150, 0, 0, 1]).unwrap();
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "blob.bin", ChangeKind::Created)],
    );
    assert_eq!(here(&mut session), (project.path("a.md"), 1));
    assert_eq!(history(&mut session).0.len(), 1);
    let said = call(&mut session, "user.follow", json!({}));
    assert_eq!(said["following"], true, "{said}");
    deliver(
        &mut session,
        &sink,
        vec![change(&project, "c.txt", ChangeKind::Modified)],
    );
    assert_eq!(here(&mut session), (project.path("c.txt"), 1));
}
