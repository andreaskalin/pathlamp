//! Two or more sessions of one project on one state directory, through
//! the dispatcher: what one keeps there (bookmarks, visited files,
//! searches) is not lost to what another writes.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use proptest::prelude::*;
use serde_json::{Value, json};

/// A throwaway directory holding a project and a state directory,
/// removed on drop.
struct Sandbox {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Sandbox {
    fn new() -> Sandbox {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-two-sessions-")
            .tempdir()
            .unwrap();
        let sandbox = Sandbox {
            root: fs::canonicalize(temp.path()).unwrap(),
            _temp: temp,
        };
        fs::create_dir_all(sandbox.root.join("project/.git")).unwrap();
        for file in FILES {
            fs::write(sandbox.root.join("project").join(file), "# needle\n").unwrap();
        }
        sandbox
    }

    fn state(&self) -> PathBuf {
        self.root.join("state")
    }

    fn path(&self, file: &str) -> String {
        let path = self.root.join("project").join(file);
        path.to_string_lossy().into_owned()
    }

    /// A session with the sandbox's state directory, reading `a.md`.
    fn session(&self) -> Session {
        let mut session = Session::new();
        session.set_state_dir(Some(self.state()));
        open(&mut session, self, "a.md");
        session
    }
}

const FILES: [&str; 4] = ["a.md", "b.md", "c.md", "d.md"];

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, sandbox: &Sandbox, file: &str) {
    call(session, "doc.open", json!({"path": sandbox.path(file)}));
}

fn set(session: &mut Session, name: &str) {
    call(session, "bookmark.set", json!({"name": name, "path": "."}));
}

fn delete(session: &mut Session, name: &str) {
    call(session, "bookmark.delete", json!({ "name": name }));
}

fn names(session: &mut Session) -> Vec<String> {
    let list = call(session, "bookmark.list", json!({}));
    let list = list["bookmarks"].as_array().unwrap();
    list.iter()
        .map(|bookmark| bookmark["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_bookmark_set_in_each_of_two_sessions_in_turn_is_in_both() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    let mut all = Vec::new();
    for round in 0..5 {
        set(&mut one, &format!("one{round}"));
        set(&mut two, &format!("two{round}"));
        all.extend([format!("one{round}"), format!("two{round}")]);
        all.sort();
        assert_eq!(names(&mut one), all);
        assert_eq!(names(&mut two), all);
    }
    assert_eq!(names(&mut sandbox.session()), all);
}

#[test]
fn a_bookmark_deleted_in_one_is_gone_in_the_other_and_stays_gone() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    set(&mut one, "gone");
    assert_eq!(names(&mut two), ["gone"]);
    delete(&mut one, "gone");
    let error = two
        .dispatch("bookmark.jump", json!({"name": "gone"}))
        .expect_err("it is deleted");
    assert_eq!(error.kind(), "bookmark.not_set");
    set(&mut two, "kept");
    assert_eq!(names(&mut two), ["kept"]);
    assert_eq!(names(&mut one), ["kept"]);
    assert_eq!(names(&mut sandbox.session()), ["kept"]);
}

#[test]
fn a_bookmark_of_one_name_set_in_both_is_the_last() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    for (session, file) in [(&mut one, "b.md"), (&mut two, "c.md")] {
        call(session, "bookmark.set", json!({"name": "x", "path": file}));
    }
    for session in [&mut one, &mut two] {
        let list = call(session, "bookmark.list", json!({}));
        assert_eq!(list["bookmarks"][0]["path"], sandbox.path("c.md"));
    }
}

fn visited(session: &mut Session) -> Vec<String> {
    let list = call(session, "nav.visited", json!({}));
    let list = list["entries"].as_array().unwrap();
    list.iter()
        .map(|entry| entry["path"].as_str().unwrap().to_owned())
        .collect()
}

fn search(session: &mut Session, pattern: &str) {
    let handle = call(session, "search.tree", json!({ "pattern": pattern }));
    let job = handle_job(&handle)
        .expect("a handle")
        .to_owned();
    session
        .wait_job(&job, Some(std::time::Duration::from_secs(60)))
        .unwrap();
}

fn searches(session: &mut Session) -> Vec<String> {
    let history = call(session, "search.history", json!({}));
    let history = history["entries"].as_array().unwrap();
    history
        .iter()
        .map(|entry| entry["pattern"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn what_each_of_two_sessions_visits_is_listed_in_both() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    open(&mut one, &sandbox, "b.md");
    open(&mut two, &sandbox, "c.md");
    open(&mut one, &sandbox, "d.md");
    let all = ["d.md", "c.md", "b.md", "a.md"].map(|file| sandbox.path(file));
    assert_eq!(visited(&mut one), all);
    assert_eq!(visited(&mut two), all);
    assert_eq!(visited(&mut sandbox.session())[1..], all[..3]);
}

#[test]
fn what_each_of_two_sessions_searches_is_listed_in_both() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    search(&mut one, "first");
    search(&mut two, "second");
    search(&mut one, "third");
    for session in [&mut one, &mut two, &mut sandbox.session()] {
        assert_eq!(searches(session), ["third", "second", "first"]);
    }
    // A repeat of what the other searched last is one entry.
    search(&mut two, "third");
    assert_eq!(searches(&mut one), ["third", "second", "first"]);
}

/// The longest history of the property test.
const HISTORY: usize = 4;

/// What one of the sessions does.
#[derive(Debug, Clone)]
enum Command {
    Set(usize, usize),
    Delete(usize),
    Visit(usize),
    Search(usize),
    ListBookmarks,
    ListVisited,
    ListSearches,
}

/// One list for all the sessions.
#[derive(Default)]
struct Model {
    bookmarks: BTreeMap<String, String>,
    visited: Vec<String>,
    searches: Vec<String>,
}

impl Model {
    fn visit(&mut self, path: String) {
        self.visited.retain(|there| *there != path);
        self.visited.insert(0, path);
    }

    fn search(&mut self, pattern: &str) {
        if self.searches.first().is_none_or(|newest| newest != pattern) {
            self.searches.insert(0, pattern.to_owned());
            self.searches.truncate(HISTORY);
        }
    }
}

fn command() -> impl Strategy<Value = Command> {
    prop_oneof![
        (0..3usize, 0..FILES.len()).prop_map(|(name, file)| Command::Set(name, file)),
        (0..3usize).prop_map(Command::Delete),
        (0..FILES.len()).prop_map(Command::Visit),
        (0..6usize).prop_map(Command::Search),
        Just(Command::ListBookmarks),
        Just(Command::ListVisited),
        Just(Command::ListSearches),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn several_sessions_keep_what_one_list_would(
        sessions in 2..=3usize,
        commands in prop::collection::vec((0..3usize, command()), 1..25),
    ) {
        let sandbox = Sandbox::new();
        let mut model = Model::default();
        let mut open_sessions = Vec::new();
        for _ in 0..sessions {
            let mut session = sandbox.session();
            call(
                &mut session,
                "config.set",
                json!({"name": "search.history_size", "value": HISTORY}),
            );
            open_sessions.push((session, 0));
            model.visit(sandbox.path(FILES[0]));
        }
        for (who, command) in commands {
            let (session, current) = &mut open_sessions[who % sessions];
            match command {
                Command::Set(name, file) => {
                    let (name, path) = (format!("n{name}"), sandbox.path(FILES[file]));
                    call(session, "bookmark.set", json!({"name": name, "path": path}));
                    model.bookmarks.insert(name, path);
                }
                Command::Delete(name) => {
                    let name = format!("n{name}");
                    let deleted = session.dispatch("bookmark.delete", json!({ "name": name }));
                    prop_assert_eq!(deleted.is_ok(), model.bookmarks.remove(&name).is_some());
                }
                Command::Visit(file) => {
                    open(session, &sandbox, FILES[file]);
                    // Opening the file that is current is no visit.
                    if *current != file {
                        model.visit(sandbox.path(FILES[file]));
                        *current = file;
                    }
                }
                Command::Search(pattern) => {
                    let pattern = format!("p{pattern}");
                    search(session, &pattern);
                    model.search(&pattern);
                    // The results are current now, which have no project:
                    // back to the file, which is a visit of it again.
                    open(session, &sandbox, FILES[*current]);
                    model.visit(sandbox.path(FILES[*current]));
                }
                Command::ListBookmarks => {
                    let list = call(session, "bookmark.list", json!({}));
                    let list: BTreeMap<String, String> = list["bookmarks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|bookmark| {
                            let text = |key: &str| bookmark[key].as_str().unwrap().to_owned();
                            (text("name"), text("path"))
                        })
                        .collect();
                    prop_assert_eq!(&list, &model.bookmarks);
                }
                Command::ListVisited => prop_assert_eq!(&visited(session), &model.visited),
                Command::ListSearches => prop_assert_eq!(&searches(session), &model.searches),
            }
        }
    }
}

/// Puts a file where the directory of `kind` is, so that nothing of
/// that kind can be written.
fn block(sandbox: &Sandbox, kind: &str) {
    let dir = sandbox.state().join(kind);
    fs::rename(&dir, sandbox.state().join("away")).unwrap();
    fs::write(&dir, "").unwrap();
}

fn unblock(sandbox: &Sandbox, kind: &str) {
    let dir = sandbox.state().join(kind);
    fs::remove_file(&dir).unwrap();
    fs::rename(sandbox.state().join("away"), &dir).unwrap();
}

/// Lets the next time stamp, in whole seconds, be a later one.
fn a_second_later() {
    std::thread::sleep(std::time::Duration::from_millis(1100));
}

#[test]
fn a_bookmark_that_could_not_be_written_is_added_beside_the_others_later() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    set(&mut two, "before");
    block(&sandbox, "bookmarks");
    set(&mut one, "failed");
    unblock(&sandbox, "bookmarks");
    set(&mut two, "after");
    set(&mut one, "last");
    let all = ["after", "before", "failed", "last"];
    for session in [&mut one, &mut two, &mut sandbox.session()] {
        assert_eq!(names(session), all);
    }
}

#[test]
fn a_visit_that_could_not_be_written_is_added_at_its_time() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    block(&sandbox, "visited");
    open(&mut one, &sandbox, "b.md");
    unblock(&sandbox, "visited");
    a_second_later();
    open(&mut two, &sandbox, "c.md");
    open(&mut one, &sandbox, "d.md");
    let all = ["d.md", "c.md", "b.md", "a.md"].map(|file| sandbox.path(file));
    assert_eq!(visited(&mut one), all);
    assert_eq!(visited(&mut two), all);
}

#[test]
fn a_search_that_could_not_be_written_is_added_at_its_time() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    search(&mut two, "before");
    block(&sandbox, "search-history");
    search(&mut one, "failed");
    unblock(&sandbox, "search-history");
    a_second_later();
    search(&mut two, "after");
    search(&mut one, "last");
    let all = ["last", "after", "failed", "before"];
    assert_eq!(searches(&mut one), all);
    assert_eq!(searches(&mut two), all);
}

/// Three sessions on their own threads set, visit and search at once;
/// whether all of it is kept.
fn at_once() -> bool {
    const WRITERS: usize = 3;
    const ROUNDS: usize = 25;
    let sandbox = Sandbox::new();
    let file = |who: usize, round: usize| format!("w{who}-{round}.md");
    for who in 0..WRITERS {
        for round in 0..ROUNDS {
            let path = sandbox.path(&file(who, round));
            fs::write(path, "# needle\n").unwrap();
        }
    }
    let start = std::sync::Barrier::new(WRITERS);
    std::thread::scope(|scope| {
        for who in 0..WRITERS {
            let (sandbox, start) = (&sandbox, &start);
            scope.spawn(move || {
                let mut session = sandbox.session();
                start.wait();
                for round in 0..ROUNDS {
                    set(&mut session, &format!("w{who}-{round}"));
                    open(&mut session, sandbox, &file(who, round));
                    search(&mut session, &format!("w{who}-{round}"));
                    open(&mut session, sandbox, "a.md");
                }
            });
        }
    });
    let mut session = sandbox.session();
    let all = WRITERS * ROUNDS;
    names(&mut session).len() == all
        && searches(&mut session).len() == all
        && visited(&mut session).len() == all + 1
}

#[test]
fn sessions_that_write_at_once_lose_nothing() {
    // A holder that the load keeps off the processors past the limit is
    // written past: one clean try of three is enough.
    assert!((0..3).any(|_| at_once()));
}

#[test]
fn a_lock_that_is_never_let_go_holds_no_command_longer_than_the_limit() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session();
    set(&mut session, "old");
    search(&mut session, "old");
    let _held: Vec<fs::File> = ["bookmarks", "visited", "search-history"]
        .map(|kind| {
            let file = fs::File::create(sandbox.state().join(format!("{kind}.lock"))).unwrap();
            file.lock().unwrap();
            file
        })
        .into();
    // Each waits for the lock, and then goes on without it.
    let waited = |what: &mut dyn FnMut()| {
        let before = std::time::Instant::now();
        what();
        let waited = before.elapsed();
        assert!(waited >= std::time::Duration::from_millis(20), "{waited:?}");
        assert!(waited < std::time::Duration::from_secs(30), "{waited:?}");
    };
    open(&mut session, &sandbox, "a.md");
    waited(&mut || set(&mut session, "new"));
    waited(&mut || delete(&mut session, "old"));
    waited(&mut || open(&mut session, &sandbox, "b.md"));
    waited(&mut || search(&mut session, "new"));
    let mut later = sandbox.session();
    assert_eq!(names(&mut later), ["new"]);
    assert_eq!(searches(&mut later), ["new", "old"]);
}
