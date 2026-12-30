//! `user.changes`, the change feed, through the dispatcher, with the
//! tree watcher replaced by a fake through
//! `Session::set_tree_watcher_factory`: the fake keeps the sink the
//! feed hands it, and the test calls that sink as the watcher's thread
//! would, then collects as the main loop does after the wake. No inotify,
//! no clock: which of a change and a reload comes first is the order in
//! which the test makes the calls. The real watcher is in
//! `changes_watch.rs`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use pathlamp_command::Event;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::jobs::handle_job;
use pathlamp_core::{Change, ChangeKind, ChangeSink, FileWatcher, Session, TreeWatch};
use serde_json::{Value, json};

/// What the fake tree watcher was given and what it says.
#[derive(Default)]
struct Tree {
    sink: Mutex<Option<ChangeSink>>,
    roots: Mutex<Vec<PathBuf>>,
    /// Set: starting fails with this reason.
    refuse: Mutex<Option<String>>,
    scanning: AtomicBool,
    unwatched: Mutex<Option<String>>,
    dropped: AtomicUsize,
}

impl Tree {
    /// Calls the sink, as the watcher's thread does at the end of a
    /// window.
    fn push(&self, changes: Vec<Change>) {
        let sink = self.sink.lock().unwrap();
        let sink = sink.as_ref().expect("the feed started a tree watcher");
        sink(changes);
    }

    fn starts(&self) -> usize {
        self.roots.lock().unwrap().len()
    }
}

struct FakeTree(Arc<Tree>);

impl TreeWatch for FakeTree {
    fn is_scanning(&self) -> bool {
        self.0.scanning.load(Ordering::SeqCst)
    }

    fn unwatched(&self) -> Option<String> {
        self.0.unwatched.lock().unwrap().clone()
    }
}

impl Drop for FakeTree {
    fn drop(&mut self) {
        self.0.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

/// A file watcher that watches every file it is asked to, or fails
/// every watch.
struct FakeFiles {
    fails: bool,
}

impl FileWatcher for FakeFiles {
    fn watch(&mut self, _: &Path) -> io::Result<()> {
        if self.fails {
            Err(io::Error::other("inotify watch limit reached"))
        } else {
            Ok(())
        }
    }

    fn unwatch(&mut self, _: &Path) {}
}

/// How the session's file watcher treats the open files.
#[derive(Clone, Copy)]
enum Files {
    /// A change poster is set and every open file is watched.
    Watched,
    /// A change poster is set and every watch fails (`doc.info` says
    /// `unwatched`).
    Failing,
    /// No change poster: nothing is watched.
    NoPoster,
}

/// A throwaway project (a `.git` directory makes it the project root),
/// removed on drop.
struct Project {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Project {
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-changes-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project {
            root: fs::canonicalize(dir).unwrap(),
            _temp: temp,
        };
        project.write("a.md", "# A\n\nold third\n\nfifth\n");
        project.write("b.txt", "b\n");
        project.write("c.txt", "c\n");
        project
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn path(&self, file: &str) -> String {
        self.root.join(file).to_string_lossy().into_owned()
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Gives `session` the fake tree watcher and the file watcher `files`
/// asks for.
fn equip(session: &mut Session, tree: &Arc<Tree>, files: Files) {
    let fake = Arc::clone(tree);
    session.set_tree_watcher_factory(Box::new(move |root: &Path, sink: ChangeSink| {
        fake.roots.lock().unwrap().push(root.to_owned());
        if let Some(reason) = fake.refuse.lock().unwrap().clone() {
            return Err(io::Error::other(reason));
        }
        *fake.sink.lock().unwrap() = Some(sink);
        Ok(Box::new(FakeTree(Arc::clone(&fake))) as Box<dyn TreeWatch>)
    }));
    match files {
        Files::Watched | Files::Failing => {
            let fails = matches!(files, Files::Failing);
            session.set_watcher_factory(Box::new(move |_poster| {
                Ok(Box::new(FakeFiles { fails }) as Box<dyn FileWatcher>)
            }));
            session.set_change_poster(|_| {});
        }
        Files::NoPoster => {}
    }
}

/// A session over `project` with `a.md` open (so the project is the
/// root), the fake tree watcher and the file watcher `files` asks for;
/// and the fake.
fn session(project: &Project, files: Files) -> (Session, Arc<Tree>) {
    let tree = Arc::new(Tree::default());
    let mut session = Session::new();
    equip(&mut session, &tree, files);
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("a.md")}),
    );
    (session, tree)
}

fn start(session: &mut Session) -> Value {
    call(session, "user.changes", json!({"state": "start"}))
}

fn list(session: &mut Session) -> Value {
    call(session, "user.changes", json!({}))
}

fn change(path: &str, kind: ChangeKind) -> Change {
    Change {
        path: PathBuf::from(path),
        kind,
    }
}

/// Pushes `changes` as one window and collects, as the main loop does
/// when the wake arrives.
fn deliver(session: &mut Session, tree: &Tree, changes: Vec<Change>) {
    tree.push(changes);
    session.collect_jobs();
}

/// The events queued on `rx` so far.
fn events(rx: &Receiver<Event>) -> Vec<Event> {
    rx.try_iter().collect()
}

fn named<'a>(events: &'a [Event], name: &str) -> Vec<&'a Event> {
    events.iter().filter(|e| e.name == name).collect()
}

/// The `(path, kind, line)` of each entry of a `user.changes` result.
fn entries(result: &Value) -> Vec<(String, String, Option<u64>)> {
    result["entries"]
        .as_array()
        .unwrap_or_else(|| panic!("no entries: {result}"))
        .iter()
        .map(|e| {
            (
                e["path"].as_str().unwrap().to_owned(),
                e["kind"].as_str().unwrap().to_owned(),
                e["line"].as_u64(),
            )
        })
        .collect()
}

fn text(session: &mut Session) -> String {
    call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The non-empty lines of the current document.
fn lines(session: &mut Session) -> Vec<String> {
    text(session)
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

fn blocks(session: &mut Session) -> Vec<Value> {
    call(session, "doc.blocks", json!({}))["blocks"]
        .as_array()
        .unwrap()
        .clone()
}

/// The link targets of the current document's blocks, in order.
fn targets(session: &mut Session) -> Vec<String> {
    blocks(session)
        .iter()
        .filter_map(|b| b["spans"][0]["link"]["target"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn enter_on_a_change_opens_the_file_whatever_it_is_called() {
    let project = Project::new();
    let names = ["c#/a.txt", "a%20b.txt", "a%23b", "app:8080", "#L3"];
    // Beside them, what the names could be cut to.
    for decoy in ["c", "a b.txt", "a", "a#b", "app"] {
        project.write(decoy, "decoy\n");
    }
    let (mut session, tree) = session(&project, Files::Watched);
    start(&mut session);
    for name in names {
        project.write(name, "x\n");
        let path = project.path(name);
        deliver(
            &mut session,
            &tree,
            vec![change(&path, ChangeKind::Modified)],
        );
    }
    for name in names {
        list(&mut session);
        let shown = lines(&mut session);
        let line = shown
            .iter()
            .position(|line| line.ends_with(&format!("{name}:1")))
            .unwrap_or_else(|| panic!("{name}: {shown:?}"));
        let followed = call(
            &mut session,
            "nav.follow",
            json!({"link": format!("l{}", line + 1)}),
        );
        assert_eq!(followed["location"]["path"], project.path(name));
    }
}

// Starting, stopping, listing.

#[test]
fn before_start_nothing_is_watched_and_the_list_is_empty_and_not_watching() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    call(&mut session, "doc.info", json!({}));
    assert_eq!(tree.starts(), 0, "the feed starts on demand only");
    let listed = list(&mut session);
    assert_eq!(listed["watching"], false, "{listed}");
    assert_eq!(listed["entries"], json!([]), "{listed}");
    assert_eq!(tree.starts(), 0, "listing starts nothing");
}

#[test]
fn start_watches_the_project_root_of_the_current_document_and_says_watching() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let started = start(&mut session);
    assert_eq!(
        *tree.roots.lock().unwrap(),
        std::slice::from_ref(&project.root)
    );
    assert_eq!(started["watching"], true, "{started}");
    assert_eq!(started["entries"], json!([]), "{started}");
}

#[test]
fn scanning_is_what_the_watcher_says_until_its_walk_has_ended() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    tree.scanning.store(true, Ordering::SeqCst);
    let started = start(&mut session);
    assert_eq!(started["scanning"], true, "{started}");
    tree.scanning.store(false, Ordering::SeqCst);
    let listed = list(&mut session);
    assert_eq!(listed["watching"], true, "{listed}");
    assert_eq!(listed["scanning"], false, "{listed}");
}

#[test]
fn a_root_that_cannot_be_watched_is_1004_changes_unwatchable() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    *tree.refuse.lock().unwrap() = Some("kqueue cannot watch a tree".into());
    let error = session
        .dispatch("user.changes", json!({"state": "start"}))
        .unwrap_err();
    assert_eq!(error.code(), 1004, "{error:?}");
    assert_eq!(error.kind(), "changes.unwatchable", "{error:?}");
    let listed = list(&mut session);
    assert_eq!(listed["watching"], false, "{listed}");
}

#[test]
fn part_of_the_tree_not_watched_is_watching_with_unwatched_and_its_reason() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let started = start(&mut session);
    assert!(started.get("unwatched").is_none(), "{started}");
    *tree.unwatched.lock().unwrap() = Some("inotify watch limit reached".into());
    let listed = list(&mut session);
    assert_eq!(listed["watching"], true, "{listed}");
    assert_eq!(
        listed["unwatched"], "inotify watch limit reached",
        "{listed}"
    );
}

#[test]
fn stop_drops_the_watcher_keeps_the_entries_and_a_late_window_makes_no_event() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let rx = session.registry().bus().subscribe("user.*");
    start(&mut session);
    let b = project.path("b.txt");
    deliver(&mut session, &tree, vec![change(&b, ChangeKind::Modified)]);
    assert_eq!(named(&events(&rx), "user.changed").len(), 1);

    let stopped = call(&mut session, "user.changes", json!({"state": "stop"}));
    assert_eq!(stopped["watching"], false, "{stopped}");
    assert_eq!(tree.dropped.load(Ordering::SeqCst), 1, "the watch ended");
    // A window the watcher's thread had in hand when it was stopped.
    deliver(
        &mut session,
        &tree,
        vec![change(&project.path("c.txt"), ChangeKind::Modified)],
    );
    assert!(named(&events(&rx), "user.changed").is_empty());
    let listed = list(&mut session);
    assert_eq!(listed["watching"], false, "{listed}");
    assert_eq!(
        entries(&listed),
        [(b, "modified".to_owned(), Some(1))],
        "the entries kept so far"
    );
}

#[test]
fn a_change_wakes_the_loop_and_its_event_is_published_when_the_loop_collects() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let wakes = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&wakes);
    session.set_job_waker(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    let rx = session.registry().bus().subscribe("user.*");
    start(&mut session);
    tree.push(vec![change(&project.path("b.txt"), ChangeKind::Modified)]);
    assert!(
        wakes.load(Ordering::SeqCst) >= 1,
        "the watcher's call woke the loop"
    );
    assert!(
        events(&rx).is_empty(),
        "the event is published on the main thread, not the watcher's"
    );
    session.collect_jobs();
    assert_eq!(named(&events(&rx), "user.changed").len(), 1);
}

// The events.

#[test]
fn a_file_not_open_is_modified_with_line_1_and_a_deleted_one_removed_with_no_line() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let rx = session.registry().bus().subscribe("user.changed");
    start(&mut session);
    let b = project.path("b.txt");
    deliver(&mut session, &tree, vec![change(&b, ChangeKind::Modified)]);
    let seen = events(&rx);
    assert_eq!(
        seen.len(),
        1,
        "{:?}",
        seen.iter().map(|e| &e.data).collect::<Vec<_>>()
    );
    assert_eq!(
        seen[0].data,
        json!({"path": b, "kind": "modified", "line": 1})
    );

    let c = project.path("c.txt");
    fs::remove_file(&c).unwrap();
    deliver(&mut session, &tree, vec![change(&c, ChangeKind::Removed)]);
    let seen = events(&rx);
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].data, json!({"path": c, "kind": "removed"}));
}

#[test]
fn a_created_file_not_open_is_created_with_line_1() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let rx = session.registry().bus().subscribe("user.changed");
    start(&mut session);
    project.write("new.txt", "new\n");
    let new = project.path("new.txt");
    deliver(&mut session, &tree, vec![change(&new, ChangeKind::Created)]);
    let seen = events(&rx);
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].data,
        json!({"path": new, "kind": "created", "line": 1})
    );
}

/// The `user.changed` event for `a.md`, checked to come after the
/// `doc.reloaded` of it, the only one of each.
fn changed_after_reload(seen: &[Event], path: &str) -> Value {
    let reloaded: Vec<&Event> = named(seen, "doc.reloaded")
        .into_iter()
        .filter(|e| e.data["path"] == path)
        .collect();
    let changed = named(seen, "user.changed");
    assert_eq!(reloaded.len(), 1, "one doc.reloaded: {seen:?}");
    assert_eq!(changed.len(), 1, "one user.changed: {seen:?}");
    assert!(
        reloaded[0].seq < changed[0].seq,
        "user.changed comes after doc.reloaded: {seen:?}"
    );
    changed[0].data.clone()
}

/// Order A: the tree watcher's change reaches the session before the
/// file watcher's reload. The change is held until the reload.
fn change_then_reload() -> Value {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let a = project.path("a.md");
    let rx = session.registry().bus().subscribe("*");
    start(&mut session);
    project.write("a.md", "# A\n\nnew third\n\nfifth\n");
    deliver(&mut session, &tree, vec![change(&a, ChangeKind::Modified)]);
    let held = events(&rx);
    assert!(
        named(&held, "user.changed").is_empty(),
        "a change of a watched open document waits for its reload: {held:?}"
    );
    assert!(
        named(&held, "doc.reloaded").is_empty(),
        "the feed does not reload a watched document itself: {held:?}"
    );
    // What the main loop does with the file watcher's post.
    call(&mut session, "doc.reload", json!({"path": a}));
    let data = changed_after_reload(&events(&rx), &a);
    let listed = list(&mut session);
    assert_eq!(
        entries(&listed),
        [(a.clone(), "modified".to_owned(), Some(3))]
    );
    data
}

/// Order B: the file watcher's reload reaches the session before the
/// tree watcher's change. The reload's line is kept for the change.
fn reload_then_change() -> Value {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let a = project.path("a.md");
    let rx = session.registry().bus().subscribe("*");
    start(&mut session);
    project.write("a.md", "# A\n\nnew third\n\nfifth\n");
    call(&mut session, "doc.reload", json!({"path": a}));
    deliver(&mut session, &tree, vec![change(&a, ChangeKind::Modified)]);
    let data = changed_after_reload(&events(&rx), &a);
    let listed = list(&mut session);
    assert_eq!(
        entries(&listed),
        [(a.clone(), "modified".to_owned(), Some(3))]
    );
    data
}

#[test]
fn an_open_document_changed_first_then_reloaded_has_the_changed_line_after_the_reload() {
    let data = change_then_reload();
    assert_eq!(data["kind"], "modified");
    assert_eq!(data["line"], 3);
}

#[test]
fn an_open_document_reloaded_first_then_changed_has_the_changed_line_after_the_reload() {
    let data = reload_then_change();
    assert_eq!(data["kind"], "modified");
    assert_eq!(data["line"], 3);
}

#[test]
fn both_orders_of_change_and_reload_give_the_same_event_but_its_path() {
    let mut first = change_then_reload();
    let mut second = reload_then_change();
    // The two run in two projects.
    first.as_object_mut().unwrap().remove("path");
    second.as_object_mut().unwrap().remove("path");
    assert_eq!(first, second);
    assert_eq!(first, json!({"kind": "modified", "line": 3}));
}

#[test]
fn a_reload_with_no_differing_line_gives_line_1() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let a = project.path("a.md");
    let rx = session.registry().bus().subscribe("*");
    start(&mut session);
    // Touched, not changed: the reload finds no differing line.
    call(&mut session, "doc.reload", json!({"path": a}));
    deliver(&mut session, &tree, vec![change(&a, ChangeKind::Modified)]);
    let data = changed_after_reload(&events(&rx), &a);
    assert_eq!(data, json!({"path": a, "kind": "modified", "line": 1}));
}

/// An open document the file watcher does not watch is reloaded by the
/// feed itself, and its event has the line that reload found.
fn reloaded_by_the_feed(files: Files) {
    let project = Project::new();
    let (mut session, tree) = session(&project, files);
    let a = project.path("a.md");
    if matches!(files, Files::Failing) {
        let info = call(&mut session, "doc.info", json!({"path": a}));
        assert!(info.get("unwatched").is_some(), "{info}");
    }
    let before = call(&mut session, "doc.info", json!({"path": a}))["revision"]
        .as_u64()
        .unwrap();
    let rx = session.registry().bus().subscribe("*");
    start(&mut session);
    project.write("a.md", "# A\n\nnew third\n\nfifth\n");
    deliver(&mut session, &tree, vec![change(&a, ChangeKind::Modified)]);
    let seen = events(&rx);
    let data = changed_after_reload(&seen, &a);
    assert_eq!(data, json!({"path": a, "kind": "modified", "line": 3}));
    let reloaded = named(&seen, "doc.reloaded")[0];
    assert_eq!(reloaded.data["line"], 3, "{:?}", reloaded.data);
    let after = call(&mut session, "doc.info", json!({"path": a}))["revision"]
        .as_u64()
        .unwrap();
    assert_eq!(after, before + 1, "the document holds the new text");
}

#[test]
fn an_open_document_whose_watch_failed_is_reloaded_by_the_feed() {
    reloaded_by_the_feed(Files::Failing);
}

#[test]
fn an_open_document_in_a_session_with_no_change_poster_is_reloaded_by_the_feed() {
    reloaded_by_the_feed(Files::NoPoster);
}

// The list and its document.

#[test]
fn two_changes_are_listed_most_recent_first_and_open_the_results_document() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let started = start(&mut session);
    assert_eq!(started["watching"], true);
    let (b, c) = (project.path("b.txt"), project.path("c.txt"));
    deliver(&mut session, &tree, vec![change(&b, ChangeKind::Modified)]);
    deliver(&mut session, &tree, vec![change(&c, ChangeKind::Modified)]);
    let listed = list(&mut session);
    assert_eq!(listed["watching"], true, "{listed}");
    assert_eq!(listed["scanning"], false, "{listed}");
    assert_eq!(
        entries(&listed),
        [
            (c.clone(), "modified".to_owned(), Some(1)),
            (b.clone(), "modified".to_owned(), Some(1)),
        ]
    );
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["path"], "results:user.changes", "{info}");
    assert_eq!(info["kind"], "results", "{info}");
    let shown = lines(&mut session);
    assert_eq!(shown.len(), 2, "one line per entry: {shown:?}");
    assert!(shown[0].contains("c.txt"), "{shown:?}");
    assert!(shown[1].contains("b.txt"), "{shown:?}");
    assert_eq!(
        targets(&mut session),
        [format!("{c}:1:1"), format!("{b}:1:1")]
    );
}

#[test]
fn a_second_list_refreshes_the_document_in_place_without_a_history_entry() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    start(&mut session);
    let b = project.path("b.txt");
    deliver(&mut session, &tree, vec![change(&b, ChangeKind::Modified)]);
    list(&mut session);
    let history = call(&mut session, "nav.history", json!({}));
    let c = project.path("c.txt");
    deliver(&mut session, &tree, vec![change(&c, ChangeKind::Modified)]);
    list(&mut session);
    assert_eq!(
        call(&mut session, "nav.history", json!({}))["entries"],
        history["entries"],
        "the refresh is no jump"
    );
    assert_eq!(
        call(&mut session, "doc.info", json!({}))["path"],
        "results:user.changes"
    );
    assert_eq!(lines(&mut session).len(), 2);
    // Going back leaves the list for the file it was opened from.
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], project.path("a.md"), "{back}");
}

#[test]
fn start_and_stop_do_not_open_the_results_document() {
    let project = Project::new();
    let (mut session, _tree) = session(&project, Files::Watched);
    start(&mut session);
    call(&mut session, "user.changes", json!({"state": "stop"}));
    assert_eq!(
        call(&mut session, "doc.info", json!({}))["path"],
        project.path("a.md")
    );
}

#[test]
fn with_changes_limit_2_a_third_change_evicts_the_oldest() {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    call(
        &mut session,
        "config.set",
        json!({"name": "changes.limit", "value": 2}),
    );
    start(&mut session);
    project.write("d.txt", "d\n");
    let (b, c, d) = (
        project.path("b.txt"),
        project.path("c.txt"),
        project.path("d.txt"),
    );
    for path in [&b, &c, &d] {
        deliver(
            &mut session,
            &tree,
            vec![change(path, ChangeKind::Modified)],
        );
    }
    let listed = list(&mut session);
    assert_eq!(
        entries(&listed),
        [
            (d, "modified".to_owned(), Some(1)),
            (c, "modified".to_owned(), Some(1)),
        ]
    );
    assert_eq!(lines(&mut session).len(), 2);
}

#[test]
fn changes_limit_is_200_by_default() {
    let mut session = Session::new();
    assert_eq!(
        call(&mut session, "config.get", json!({"name": "changes.limit"})),
        json!(200)
    );
}

// File names from disk.

#[test]
fn a_name_with_an_escape_a_newline_and_a_bidi_control_is_one_line_shown_replaced_and_the_event_has_it_as_it_is()
 {
    let project = Project::new();
    let (mut session, tree) = session(&project, Files::Watched);
    let rx = session.registry().bus().subscribe("user.changed");
    start(&mut session);
    // Not created on disk: the name only has to reach the feed, and
    // such a name cannot be made on every system.
    let odd = project.path("odd\u{1b}[2J\nname\u{202e}.txt");
    deliver(&mut session, &tree, vec![change(&odd, ChangeKind::Created)]);
    let seen = events(&rx);
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].data["path"], odd,
        "the event carries the name as it is"
    );

    list(&mut session);
    let shown = text(&mut session);
    for bad in ['\u{1b}', '\u{202e}'] {
        assert!(!shown.contains(bad), "{bad:?} in {shown:?}");
    }
    let shown_lines = lines(&mut session);
    assert_eq!(shown_lines.len(), 1, "one line: {shown_lines:?}");
    assert!(
        shown_lines[0].contains("odd\u{fffd}[2J\u{fffd}name\u{fffd}.txt"),
        "each replaced: {shown_lines:?}"
    );
    let spans: String = blocks(&mut session)
        .iter()
        .flat_map(|b| b["spans"].as_array().unwrap().clone())
        .map(|s| s["text"].as_str().unwrap().to_owned())
        .collect();
    for bad in ['\u{1b}', '\n', '\u{202e}'] {
        assert!(!spans.contains(bad), "{bad:?} in {spans:?}");
    }
}

// A declaration of the same name.

/// A configuration directory with `config.toml`, removed on drop.
struct Config {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Config {
    fn new() -> Config {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-changes-config-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(&dir).unwrap();
        Config {
            root: dir,
            _temp: temp,
        }
    }

    fn file(&self) -> PathBuf {
        self.root.join("config.toml")
    }

    fn session(&self, text: &str) -> Session {
        fs::write(self.file(), text).unwrap();
        Session::with_config(
            &[],
            load(ConfigSpec {
                file: Some(self.file()),
                ..ConfigSpec::default()
            }),
        )
    }
}

fn discovered(session: &mut Session, name: &str) -> Vec<Value> {
    call(session, "rpc.discover", json!({}))["methods"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["name"] == name)
        .cloned()
        .collect()
}

fn param_names(entry: &Value) -> Vec<String> {
    entry["params"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_declaration_named_changes_replaces_user_changes_until_it_is_removed() {
    let config = Config::new();
    let mut session = config.session("[commands.changes]\nrun = \"true\"\n");
    let entries = discovered(&mut session, "user.changes");
    assert_eq!(entries.len(), 1, "{entries:?}");
    let description = entries[0]["description"].as_str().unwrap();
    assert!(description.contains("[commands.changes]"), "{description}");
    let ran = call(&mut session, "user.changes", json!({}));
    assert!(
        handle_job(&ran).is_some(),
        "the declared command ran: {ran}"
    );

    fs::write(config.file(), "").unwrap();
    call(&mut session, "config.reload", json!({}));
    let entries = discovered(&mut session, "user.changes");
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(
        param_names(&entries[0]),
        ["state"],
        "the shipped one is back"
    );
    let listed = list(&mut session);
    assert_eq!(listed["watching"], false, "{listed}");
}
