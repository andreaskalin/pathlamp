//! `search.history` and `search.recall` through the dispatcher, over
//! throwaway projects (each a `.git` and some files) and a state
//! directory of the test's own: nothing here touches the user's.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use codeless_command::code;
use codeless_core::Session;
use codeless_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A throwaway directory holding a project and a state directory,
/// removed on drop.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Sandbox {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-search-history-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sandbox = Sandbox(fs::canonicalize(dir).unwrap());
        sandbox.project("one");
        sandbox
    }

    /// A project called `name`: a `.git`, and two source files.
    fn project(&self, name: &str) {
        let root = self.0.join(name);
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("crates")).unwrap();
        fs::write(root.join("crates/a.rs"), "fn main() {}\n").unwrap();
        fs::write(root.join("top.rs"), "fn Main() {}\n").unwrap();
    }

    fn state(&self) -> PathBuf {
        self.0.join("state")
    }

    fn path(&self, file: &str) -> String {
        self.0.join(file).to_string_lossy().into_owned()
    }

    /// A session with the sandbox's state directory, reading in
    /// `project`: a file of it is the current document.
    fn session(&self, project: &str) -> Session {
        let mut session = Session::new();
        session.set_state_dir(Some(self.state()));
        call(
            &mut session,
            "doc.open",
            json!({"path": self.path(&format!("{project}/top.rs"))}),
        );
        session
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Runs `search.tree` with `params` to its end and returns the result.
fn search(session: &mut Session, params: Value) -> Value {
    let handle = call(session, "search.tree", params);
    let job = handle_job(&handle).expect("a handle").to_owned();
    session.wait_job(&job, Some(TIMEOUT)).unwrap()
}

fn entries(session: &mut Session) -> Vec<Value> {
    let history = call(session, "search.history", json!({}));
    history["entries"].as_array().unwrap().clone()
}

fn patterns(entries: &[Value]) -> Vec<&str> {
    entries
        .iter()
        .map(|entry| entry["pattern"].as_str().unwrap())
        .collect()
}

#[test]
fn two_searches_are_listed_newest_first_with_their_parameters_and_a_relative_path() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    search(
        &mut session,
        json!({"pattern": "fn", "path": sandbox.path("one/crates")}),
    );
    search(
        &mut session,
        json!({"pattern": "main", "mode": "regex", "case": "sensitive", "word": true}),
    );
    let list = entries(&mut session);
    assert_eq!(patterns(&list), ["main", "fn"]);
    assert_eq!(list[0]["index"], 0);
    assert_eq!(list[1]["index"], 1);
    for (entry, (mode, case, word)) in list
        .iter()
        .zip([("regex", "sensitive", true), ("plain", "smart", false)])
    {
        assert_eq!(entry["mode"], mode);
        assert_eq!(entry["case"], case);
        assert_eq!(entry["word"], word);
        assert_eq!(entry["scope"], "subtree");
        assert!(entry["at"].as_u64().unwrap() > 0);
    }
    assert_eq!(list[1]["path"], "crates");
    assert!(list[0].get("path").is_none_or(Value::is_null));
}

#[test]
fn the_history_starts_no_job() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    assert_eq!(entries(&mut session), Vec::<Value>::new());
    let jobs = call(&mut session, "job.list", json!({}));
    assert_eq!(jobs["jobs"], json!([]));
}

#[test]
fn a_repeated_query_is_one_entry_and_another_case_is_a_second() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    search(&mut session, json!({"pattern": "fn"}));
    let first = entries(&mut session)[0]["at"].as_u64().unwrap();
    search(&mut session, json!({"pattern": "fn"}));
    let list = entries(&mut session);
    assert_eq!(list.len(), 1);
    assert!(list[0]["at"].as_u64().unwrap() >= first);
    search(&mut session, json!({"pattern": "fn", "case": "sensitive"}));
    assert_eq!(entries(&mut session).len(), 2);
}

#[test]
fn the_history_persists_for_the_same_project_and_not_for_another() {
    let sandbox = Sandbox::new();
    sandbox.project("two");
    let mut first = sandbox.session("one");
    search(&mut first, json!({"pattern": "fn"}));
    drop(first);
    let mut again = sandbox.session("one");
    assert_eq!(patterns(&entries(&mut again)), ["fn"]);
    let mut other = sandbox.session("two");
    assert_eq!(entries(&mut other), Vec::<Value>::new());
}

#[test]
fn without_a_state_directory_nothing_is_written_and_nothing_fails() {
    let sandbox = Sandbox::new();
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": sandbox.path("one/top.rs")}),
    );
    search(&mut session, json!({"pattern": "fn"}));
    assert_eq!(patterns(&entries(&mut session)), ["fn"]);
    assert!(!sandbox.state().exists());
}

#[test]
fn the_history_of_a_project_does_not_change_when_its_results_are_current() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    search(&mut session, json!({"pattern": "fn"}));
    search(&mut session, json!({"pattern": "main"}));
    assert_eq!(patterns(&entries(&mut session)), ["main", "fn"]);
}

#[test]
fn recall_repeats_the_newest_entry_exactly_and_makes_its_results_current() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    let first = search(
        &mut session,
        json!({"pattern": "main", "case": "insensitive", "path": sandbox.path("one/crates")}),
    );
    call(
        &mut session,
        "doc.open",
        json!({"path": sandbox.path("one/crates/a.rs")}),
    );
    let handle = call(&mut session, "search.recall", json!({"index": 0}));
    let job = handle_job(&handle).expect("a handle").to_owned();
    assert_eq!(handle, json!({"job": job, "state": "running"}));
    assert_eq!(session.wait_job(&job, Some(TIMEOUT)).unwrap(), first);
    let current = call(&mut session, "doc.info", json!({}));
    assert_eq!(current["path"], "results:search.tree");
    let list = entries(&mut session);
    assert_eq!(list.len(), 1, "a recall of the newest collapses into it");
}

#[test]
fn recall_of_an_older_entry_runs_it_and_becomes_the_newest() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    let wanted = search(&mut session, json!({"pattern": "fn main"}));
    search(&mut session, json!({"pattern": "zzz"}));
    let handle = call(&mut session, "search.recall", json!({"index": 1}));
    let job = handle_job(&handle).unwrap().to_owned();
    assert_eq!(session.wait_job(&job, Some(TIMEOUT)).unwrap(), wanted);
    assert_eq!(
        patterns(&entries(&mut session)),
        ["fn main", "zzz", "fn main"]
    );
}

#[test]
fn recall_beyond_the_list_is_1001_no_history_entry() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    search(&mut session, json!({"pattern": "fn"}));
    let error = session
        .dispatch("search.recall", json!({"index": 1}))
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(error.kind(), "search.no_history_entry");
}

#[test]
fn a_refused_search_records_nothing() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    let error = session
        .dispatch("search.tree", json!({"pattern": "(", "mode": "regex"}))
        .unwrap_err();
    assert_eq!(error.kind(), "search.invalid_pattern");
    let error = session
        .dispatch(
            "search.tree",
            json!({"pattern": "a", "path": sandbox.path("gone")}),
        )
        .unwrap_err();
    assert_eq!(error.kind(), "search.root_not_found");
    assert_eq!(entries(&mut session), Vec::<Value>::new());
}

#[test]
fn the_history_size_caps_the_list_and_is_at_least_one() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    let size = call(
        &mut session,
        "config.get",
        json!({"name": "search.history_size"}),
    );
    assert_eq!(size, 200);
    call(
        &mut session,
        "config.set",
        json!({"name": "search.history_size", "value": 3}),
    );
    for pattern in ["a", "b", "c", "d"] {
        search(&mut session, json!({"pattern": pattern}));
    }
    assert_eq!(patterns(&entries(&mut session)), ["d", "c", "b"]);
    let error = session
        .dispatch(
            "config.set",
            json!({"name": "search.history_size", "value": 0}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
}

#[test]
fn the_scope_the_types_and_ignore_are_recorded_and_recalled() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    let wanted = search(
        &mut session,
        json!({"pattern": "fn", "scope": "types", "types": ["rust"], "ignore": false}),
    );
    let list = entries(&mut session);
    assert_eq!(list[0]["scope"], "types");
    assert_eq!(list[0]["types"], json!(["rust"]));
    assert_eq!(list[0]["ignore"], false);
    let handle = call(&mut session, "search.recall", json!({"index": 0}));
    let job = handle_job(&handle).unwrap().to_owned();
    assert_eq!(session.wait_job(&job, Some(TIMEOUT)).unwrap(), wanted);
    let again = entries(&mut session);
    assert_eq!(again.len(), 1, "the recall collapses into the entry");
    assert_eq!(again[0]["types"], json!(["rust"]));
    assert_eq!(again[0]["ignore"], false);
}

#[test]
fn a_visited_search_is_recorded_without_a_path_and_recalled() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.session("one");
    let wanted = search(&mut session, json!({"pattern": "fn", "scope": "visited"}));
    let list = entries(&mut session);
    assert_eq!(list[0]["scope"], "visited");
    assert!(list[0].get("path").is_none_or(Value::is_null));
    let handle = call(&mut session, "search.recall", json!({"index": 0}));
    let job = handle_job(&handle).unwrap().to_owned();
    assert_eq!(
        session.wait_job(&job, Some(TIMEOUT)).unwrap()["matches"],
        wanted["matches"]
    );
    assert_eq!(entries(&mut session).len(), 1);
}
