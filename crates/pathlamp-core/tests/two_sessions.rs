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

/// The bookmarks as listed: name to path.
fn bookmarks(session: &mut Session) -> BTreeMap<String, String> {
    let list = call(session, "bookmark.list", json!({}));
    let list = list["bookmarks"].as_array().unwrap();
    list.iter()
        .map(|bookmark| {
            let text = |key: &str| bookmark[key].as_str().unwrap().to_owned();
            (text("name"), text("path"))
        })
        .collect()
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
    let job = handle_job(&handle).expect("a handle").to_owned();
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

/// Runs the search at `index` again; the pattern it had.
fn recalled(session: &mut Session, index: usize) -> String {
    let handle = call(session, "search.recall", json!({ "index": index }));
    let job = handle_job(&handle).expect("a handle").to_owned();
    session
        .wait_job(&job, Some(std::time::Duration::from_secs(60)))
        .unwrap();
    searches(session).remove(0)
}

/// Two sessions: the first has searched for `first` and `second`, and was
/// given the list of them if `listed`; then the other searched for `third`.
fn another_searched(sandbox: &Sandbox, listed: bool) -> (Session, Session) {
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    search(&mut one, "first");
    search(&mut one, "second");
    if listed {
        assert_eq!(searches(&mut one), ["second", "first"]);
    }
    search(&mut two, "third");
    (one, two)
}

#[test]
fn a_recall_runs_the_search_that_was_listed_whatever_another_session_searched_since() {
    let sandbox = Sandbox::new();
    let (mut one, _two) = another_searched(&sandbox, true);
    assert_eq!(recalled(&mut one, 1), "first");
}

#[test]
fn a_recall_beyond_the_list_that_was_given_is_1001_though_there_are_more_now() {
    let sandbox = Sandbox::new();
    let (mut one, _two) = another_searched(&sandbox, true);
    let error = one
        .dispatch("search.recall", json!({"index": 2}))
        .unwrap_err();
    assert_eq!(error.kind(), "search.no_history_entry");
    assert_eq!(
        error.message(),
        "the history has 2 searches, none at index 2"
    );
}

/// It is in no list, so it moves no numbers.
#[test]
fn a_search_that_was_refused_leaves_the_list_that_was_given() {
    let sandbox = Sandbox::new();
    let (mut one, _two) = another_searched(&sandbox, true);
    one.dispatch("search.tree", json!({"pattern": "(", "mode": "regex"}))
        .unwrap_err();
    assert_eq!(recalled(&mut one, 1), "first");
}

#[test]
fn guard_a_recall_without_a_list_before_is_of_the_list_as_it_is() {
    let sandbox = Sandbox::new();
    let (mut one, _two) = another_searched(&sandbox, false);
    assert_eq!(recalled(&mut one, 1), "second");
}

#[test]
fn guard_a_search_of_the_session_itself_ends_the_list_that_was_given() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = another_searched(&sandbox, true);
    search(&mut one, "fourth");
    search(&mut two, "fifth");
    let handle = call(&mut one, "search.recall", json!({"index": 2}));
    let job = handle_job(&handle).expect("a handle").to_owned();
    one.wait_job(&job, Some(std::time::Duration::from_secs(60)))
        .unwrap();
    // The recall was a search too: `third`, now the newest.
    search(&mut two, "sixth");
    assert_eq!(recalled(&mut one, 1), "third");
}

/// Sets the bookmark `name` to `file` of the project.
#[cfg(unix)]
fn set_to(session: &mut Session, sandbox: &Sandbox, name: &str, file: &str) {
    let params = json!({"name": name, "path": sandbox.path(file)});
    call(session, "bookmark.set", params);
}

/// Names and the files they are bookmarks of.
#[cfg(unix)]
fn at(sandbox: &Sandbox, expected: &[(&str, &str)]) -> BTreeMap<String, String> {
    expected
        .iter()
        .map(|(name, file)| ((*name).to_owned(), sandbox.path(file)))
        .collect()
}

#[cfg(unix)]
#[test]
fn a_set_that_could_not_be_written_is_dropped_when_another_sets_the_name_later() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    set_to(&mut two, &sandbox, "x", "a.md");
    fail_writes(&sandbox);
    set_to(&mut one, &sandbox, "x", "b.md");
    assert_eq!(bookmarks(&mut one), at(&sandbox, &[("x", "b.md")]));
    let_writes_succeed(&sandbox);
    set_to(&mut two, &sandbox, "x", "c.md");
    assert_eq!(bookmarks(&mut one), at(&sandbox, &[("x", "c.md")]));
    set_to(&mut one, &sandbox, "y", "d.md");
    let all = at(&sandbox, &[("x", "c.md"), ("y", "d.md")]);
    assert_eq!(bookmarks(&mut sandbox.session()), all);
}

#[cfg(unix)]
#[test]
fn a_deletion_that_could_not_be_written_is_dropped_when_another_sets_the_name_later() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    set_to(&mut two, &sandbox, "x", "a.md");
    fail_writes(&sandbox);
    delete(&mut one, "x");
    assert_eq!(bookmarks(&mut one), at(&sandbox, &[]));
    let_writes_succeed(&sandbox);
    set_to(&mut two, &sandbox, "x", "c.md");
    set_to(&mut one, &sandbox, "y", "d.md");
    let all = at(&sandbox, &[("x", "c.md"), ("y", "d.md")]);
    assert_eq!(bookmarks(&mut one), all);
    assert_eq!(bookmarks(&mut sandbox.session()), all);
}

#[cfg(unix)]
#[test]
fn what_nobody_else_has_touched_is_still_written_later() {
    let sandbox = Sandbox::new();
    let (mut one, mut two) = (sandbox.session(), sandbox.session());
    set_to(&mut two, &sandbox, "x", "a.md");
    set_to(&mut two, &sandbox, "z", "a.md");
    fail_writes(&sandbox);
    set_to(&mut one, &sandbox, "x", "b.md");
    delete(&mut one, "z");
    let_writes_succeed(&sandbox);
    set_to(&mut two, &sandbox, "other", "c.md");
    set_to(&mut one, &sandbox, "y", "d.md");
    let all = at(&sandbox, &[("other", "c.md"), ("x", "b.md"), ("y", "d.md")]);
    assert_eq!(bookmarks(&mut one), all);
    assert_eq!(bookmarks(&mut sandbox.session()), all);
}

#[cfg(unix)]
#[test]
fn of_two_failed_changes_of_one_name_the_first_tells_what_the_file_held() {
    for another_sets_it in [false, true] {
        let sandbox = Sandbox::new();
        let (mut one, mut two) = (sandbox.session(), sandbox.session());
        set_to(&mut two, &sandbox, "x", "a.md");
        fail_writes(&sandbox);
        set_to(&mut one, &sandbox, "x", "b.md");
        set_to(&mut one, &sandbox, "x", "d.md");
        let_writes_succeed(&sandbox);
        if another_sets_it {
            set_to(&mut two, &sandbox, "x", "c.md");
        }
        let file = if another_sets_it { "c.md" } else { "d.md" };
        set_to(&mut one, &sandbox, "y", "a.md");
        let all = at(&sandbox, &[("x", file), ("y", "a.md")]);
        assert_eq!(bookmarks(&mut one), all, "{another_sets_it}");
        assert_eq!(bookmarks(&mut sandbox.session()), all, "{another_sets_it}");
    }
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
    /// From now on writes of bookmarks fail, or succeed again.
    FailWrites(bool),
}

/// The bookmark changes of one session that no write has put in the
/// file: to what, and what the file held then.
type Unwritten = BTreeMap<String, (Option<String>, Option<String>)>;

fn change(list: &mut BTreeMap<String, String>, name: &str, to: Option<&String>) {
    match to {
        Some(path) => list.insert(name.to_owned(), path.clone()),
        None => list.remove(name),
    };
}

/// One list for all the sessions.
#[derive(Default)]
struct Model {
    bookmarks: BTreeMap<String, String>,
    visited: Vec<String>,
    searches: Vec<String>,
}

impl Model {
    /// The bookmarks a session with `unwritten` sees: it gives up what
    /// another has changed since.
    fn seen_by(&self, unwritten: &mut Unwritten) -> BTreeMap<String, String> {
        unwritten.retain(|name, (_, was)| self.bookmarks.get(name) == was.as_ref());
        let mut list = self.bookmarks.clone();
        for (name, (to, _)) in unwritten {
            change(&mut list, name, to.as_ref());
        }
        list
    }

    /// Sets or deletes `name` for a session; whether it was there.
    fn bookmark(
        &mut self,
        unwritten: &mut Unwritten,
        fails: bool,
        name: String,
        to: Option<String>,
    ) -> bool {
        let mut list = self.seen_by(unwritten);
        let there = list.get(&name).cloned();
        let was_there = there.is_some();
        if to.is_none() && !was_there {
            return false;
        }
        if fails {
            unwritten.entry(name).or_insert((None, there)).0 = to;
        } else {
            change(&mut list, &name, to.as_ref());
            self.bookmarks = list;
            unwritten.clear();
        }
        was_there
    }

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
    // Weighted to the bookmarks, where a failed write and another
    // session's change must meet.
    prop_oneof![
        4 => (0..2usize, 0..FILES.len()).prop_map(|(name, file)| Command::Set(name, file)),
        2 => (0..2usize).prop_map(Command::Delete),
        1 => (0..FILES.len()).prop_map(Command::Visit),
        1 => (0..6usize).prop_map(Command::Search),
        4 => Just(Command::ListBookmarks),
        1 => Just(Command::ListVisited),
        1 => Just(Command::ListSearches),
        4 => any::<bool>().prop_map(Command::FailWrites),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 192,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn several_sessions_keep_what_one_list_would(
        sessions in 2..=3usize,
        commands in prop::collection::vec((0..3usize, command()), 1..60),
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
            open_sessions.push((session, 0, Unwritten::new()));
            model.visit(sandbox.path(FILES[0]));
        }
        let mut fails = false;
        for (who, command) in commands {
            let (session, current, unwritten) = &mut open_sessions[who % sessions];
            match command {
                Command::Set(name, file) => {
                    let (name, path) = (format!("n{name}"), sandbox.path(FILES[file]));
                    call(session, "bookmark.set", json!({"name": name, "path": path}));
                    model.bookmark(unwritten, fails, name, Some(path));
                }
                Command::Delete(name) => {
                    let name = format!("n{name}");
                    let deleted = session.dispatch("bookmark.delete", json!({ "name": name }));
                    let was_there = model.bookmark(unwritten, fails, name, None);
                    prop_assert_eq!(deleted.is_ok(), was_there);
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
                    prop_assert_eq!(bookmarks(session), model.seen_by(unwritten));
                }
                Command::ListVisited => prop_assert_eq!(&visited(session), &model.visited),
                Command::ListSearches => prop_assert_eq!(&searches(session), &model.searches),
                Command::FailWrites(wanted) => {
                    // Only Unix has the link that fails them.
                    #[cfg(unix)]
                    if wanted != fails {
                        if wanted {
                            fail_writes(&sandbox);
                        } else {
                            let_writes_succeed(&sandbox);
                        }
                        fails = wanted;
                    }
                    #[cfg(not(unix))]
                    {
                        // Stays false: no write fails here.
                        fails &= wanted;
                    }
                }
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

/// Has every write of a bookmarks file fail, while it is still read: a
/// link stands where its directory is, which is not written through.
#[cfg(unix)]
fn fail_writes(sandbox: &Sandbox) {
    let (dir, away) = (
        sandbox.state().join("bookmarks"),
        sandbox.state().join("away"),
    );
    fs::create_dir_all(&dir).unwrap();
    fs::rename(&dir, &away).unwrap();
    std::os::unix::fs::symlink(&away, &dir).unwrap();
}

#[cfg(unix)]
fn let_writes_succeed(sandbox: &Sandbox) {
    let dir = sandbox.state().join("bookmarks");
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

/// Three sessions on their own threads set, visit and search at once, and
/// all of it is kept. They wait for the lock however long a slow machine
/// has the holder keep it: past the limit that commands have, one writes
/// without the lock, and what another wrote meanwhile may be lost.
#[test]
fn sessions_that_write_at_once_lose_nothing() {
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
                session.set_state_patience(std::time::Duration::from_secs(600));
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
    assert_eq!(names(&mut session).len(), all, "bookmarks");
    assert_eq!(searches(&mut session).len(), all, "searches");
    assert_eq!(visited(&mut session).len(), all + 1, "visited files");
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
