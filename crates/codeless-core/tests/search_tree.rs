//! `search.tree` through the dispatcher: a job over a throwaway project
//! (a `.git`, and under `crates/` two files holding `fn main` and one
//! without). No test sleeps: a test that needs the job held running
//! holds its worker in the job waker, which the worker calls when it
//! reports progress.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use codeless_command::{Event, code};
use codeless_core::Session;
use codeless_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A throwaway project, removed on drop.
struct Project(PathBuf);

impl Project {
    fn new() -> Project {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-search-tree-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project(fs::canonicalize(dir).unwrap());
        project.write("crates/a/main.rs", "// a\nfn main() {}\n");
        project.write("crates/b/main.rs", "fn main() {\n    b();\n}\n");
        project.write("crates/c/lib.rs", "pub fn c() {}\npub fn d() {}\n");
        project.write("top.rs", "fn main() {}\n");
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

    fn crates(&self) -> String {
        self.path("crates")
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

/// Starts `search.tree` with `params` and returns its job's id.
fn start(session: &mut Session, params: Value) -> String {
    let handle = call(session, "search.tree", params);
    let job = handle_job(&handle)
        .unwrap_or_else(|| panic!("not a handle: {handle}"))
        .to_owned();
    assert_eq!(handle, json!({"job": job, "state": "running"}));
    job
}

#[test]
fn search_tree_returns_a_handle_at_once_and_waiting_gives_the_final_result() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(
        &mut session,
        json!({"pattern": "fn main", "path": project.crates()}),
    );
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(
        result,
        json!({
            "document": "results:search.tree",
            "files": [
                {"path": "crates/a/main.rs", "matches": 1},
                {"path": "crates/b/main.rs", "matches": 1},
            ],
            "matches": 2,
            "capped": false,
            "searched": 3,
            "skipped_large": 0,
        })
    );
}

#[test]
fn scope_subtree_is_accepted_and_is_the_default() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(
        &mut session,
        json!({"pattern": "fn main", "scope": "subtree", "path": project.crates()}),
    );
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["matches"], 2);
}

#[test]
fn a_search_options_are_those_of_the_other_search_commands() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(
        &mut session,
        json!({"pattern": r"^pub fn \w\(", "mode": "regex", "path": project.crates()}),
    );
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(
        result["files"],
        json!([{"path": "crates/c/lib.rs", "matches": 2}])
    );
    let job = start(
        &mut session,
        json!({"pattern": "FN MAIN", "case": "insensitive", "path": project.crates()}),
    );
    assert_eq!(session.wait_job(&job, Some(TIMEOUT)).unwrap()["matches"], 2);
    let job = start(
        &mut session,
        json!({"pattern": "mai", "word": true, "path": project.crates()}),
    );
    assert_eq!(session.wait_job(&job, Some(TIMEOUT)).unwrap()["matches"], 0);
}

#[test]
fn without_a_path_the_project_root_of_the_current_document_is_searched() {
    let project = Project::new();
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("crates/c/lib.rs")}),
    );
    let job = start(&mut session, json!({"pattern": "fn main"}));
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let paths: Vec<&str> = result["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["crates/a/main.rs", "crates/b/main.rs", "top.rs"]);
}

/// The names of the events on `events` until `search.finished`, which
/// is the last, with `collect_jobs` run on this thread whenever the
/// worker wakes it.
fn until_finished(
    session: &mut Session,
    wakes: &Receiver<()>,
    events: &Receiver<Event>,
) -> Vec<Event> {
    let mut seen = Vec::new();
    loop {
        wakes
            .recv_timeout(TIMEOUT)
            .expect("the worker wakes the loop");
        session.collect_jobs();
        for event in events.try_iter() {
            let last = event.name == "search.finished";
            seen.push(event);
            if last {
                return seen;
            }
        }
    }
}

#[test]
fn progress_arrives_on_the_main_thread_before_search_finished() {
    let project = Project::new();
    let mut session = Session::new();
    let events = session.registry().bus().subscribe("search.*");
    let (woken, wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    let job = start(
        &mut session,
        json!({"pattern": "fn main", "path": project.crates()}),
    );
    // Nothing is published from the worker's thread: progress waits
    // for this thread to collect it.
    let seen = until_finished(&mut session, &wakes, &events);
    let names: Vec<&str> = seen.iter().map(|event| event.name.as_str()).collect();
    let (finished, progressed) = names.split_last().unwrap();
    assert_eq!(*finished, "search.finished");
    assert!(!progressed.is_empty(), "{names:?}");
    assert!(
        progressed.iter().all(|name| *name == "search.progressed"),
        "{names:?}"
    );
    let mut batch = Vec::new();
    for event in &seen[..seen.len() - 1] {
        assert_eq!(event.data["job"], job.as_str());
        batch.extend(event.data["progress"]["batch"].as_array().unwrap().clone());
    }
    assert_eq!(
        batch,
        [
            json!({"path": "crates/a/main.rs", "line": 2, "col": 1, "text": "fn main() {}"}),
            json!({"path": "crates/b/main.rs", "line": 1, "col": 1, "text": "fn main() {"}),
        ]
    );
    let last = &seen[seen.len() - 2].data["progress"];
    assert_eq!(
        (last["files"].clone(), last["matches"].clone()),
        (json!(2), json!(2))
    );
    assert_eq!(seen.last().unwrap().data["state"], "done");
}

/// A waker that holds the worker on its first call, until the returned
/// sender releases it, and reports every call.
fn holding_waker(session: &mut Session) -> (Receiver<()>, Sender<()>) {
    let (woken, wakes) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let released = Arc::new(Mutex::new(Some(released)));
    session.set_job_waker(move || {
        let _ = woken.send(());
        if let Some(released) = released.lock().unwrap().take() {
            let _ = released.recv_timeout(TIMEOUT);
        }
    });
    (wakes, release)
}

#[test]
fn cancelling_a_running_search_is_cancelled_in_status_and_event_and_waiting_is_1005() {
    let project = Project::new();
    let mut session = Session::new();
    let finished = session.registry().bus().subscribe("search.finished");
    let (wakes, release) = holding_waker(&mut session);
    let job = start(
        &mut session,
        json!({"pattern": "fn main", "path": project.crates()}),
    );
    wakes
        .recv_timeout(TIMEOUT)
        .expect("the worker reports progress");
    // The worker is held in its waker: the job runs.
    let cancelled = call(&mut session, "job.cancel", json!({ "job": job }));
    assert_eq!(cancelled["state"], "cancelled");
    assert_eq!(
        call(&mut session, "job.status", json!({ "job": job }))["state"],
        "cancelled"
    );
    let event = finished.try_recv().expect("search.finished was published");
    assert_eq!(event.data["job"], job.as_str());
    assert_eq!(event.data["state"], "cancelled");
    let error = session.wait_job(&job, Some(TIMEOUT)).unwrap_err();
    assert_eq!(error.code(), code::CANCELLED);
    release.send(()).unwrap();
}

#[test]
fn a_new_search_cancels_the_running_one() {
    let project = Project::new();
    let mut session = Session::new();
    let (wakes, release) = holding_waker(&mut session);
    let first = start(
        &mut session,
        json!({"pattern": "fn main", "path": project.crates()}),
    );
    wakes
        .recv_timeout(TIMEOUT)
        .expect("the worker reports progress");
    let second = start(
        &mut session,
        json!({"pattern": "pub", "path": project.crates()}),
    );
    assert_eq!(
        call(&mut session, "job.status", json!({ "job": first }))["state"],
        "cancelled"
    );
    release.send(()).unwrap();
    let result = session.wait_job(&second, Some(TIMEOUT)).unwrap();
    assert_eq!(result["matches"], 2);
}

#[test]
fn a_pattern_with_no_match_ends_done_with_no_files() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(
        &mut session,
        json!({"pattern": "zebra", "path": project.crates()}),
    );
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(result["files"], json!([]));
    assert_eq!(result["matches"], 0);
    assert_eq!(result["searched"], 3);
    assert_eq!(
        call(&mut session, "job.status", json!({ "job": job }))["state"],
        "done"
    );
}

#[test]
fn the_results_document_is_current_at_once_and_back_returns_to_where_the_search_started() {
    let project = Project::new();
    let mut session = Session::new();
    let finished = session.registry().bus().subscribe("search.finished");
    let started_in = project.path("crates/c/lib.rs");
    call(
        &mut session,
        "nav.goto",
        json!({"path": started_in, "line": 2}),
    );
    let job = start(
        &mut session,
        json!({"pattern": "fn main", "path": project.crates()}),
    );
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["path"], "results:search.tree");
    assert_eq!(info["kind"], "results");
    assert!(finished.try_recv().is_err(), "the search has not finished");
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let back = call(&mut session, "nav.back", json!({}));
    assert_eq!(back["path"], started_in.as_str());
    assert_eq!(back["pos"]["line"], 2);
    assert_eq!(
        call(&mut session, "doc.info", json!({}))["path"],
        started_in.as_str()
    );
}

#[test]
fn with_no_document_open_the_results_document_is_current_and_there_is_no_way_back() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(
        &mut session,
        json!({"pattern": "fn main", "path": project.crates()}),
    );
    assert_eq!(
        call(&mut session, "doc.info", json!({}))["path"],
        "results:search.tree"
    );
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let error = session.dispatch("nav.back", json!({})).unwrap_err();
    assert_eq!(error.code(), code::NOTHING_TO_DO);
}

fn jobs_listed(session: &mut Session) -> usize {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn an_invalid_pattern_is_invalid_params_and_starts_no_job() {
    let project = Project::new();
    let mut session = Session::new();
    let error = session
        .dispatch(
            "search.tree",
            json!({"pattern": "(", "mode": "regex", "path": project.crates()}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "search.invalid_pattern");
    assert_eq!(jobs_listed(&mut session), 0);
}

#[test]
fn a_missing_path_is_1001_and_a_file_is_1003_and_neither_starts_a_job() {
    let project = Project::new();
    let mut session = Session::new();
    let error = session
        .dispatch(
            "search.tree",
            json!({"pattern": "x", "path": project.path("no-such-dir")}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_FOUND);
    assert_eq!(error.kind(), "search.root_not_found");
    let error = session
        .dispatch(
            "search.tree",
            json!({"pattern": "x", "path": project.path("top.rs")}),
        )
        .unwrap_err();
    assert_eq!(error.code(), code::NOT_PERMITTED);
    assert_eq!(error.kind(), "search.not_a_directory");
    assert_eq!(jobs_listed(&mut session), 0);
}

#[test]
fn the_path_of_a_result_is_relative_to_the_project_root_of_the_searched_directory() {
    let project = Project::new();
    let mut session = Session::new();
    let job = start(
        &mut session,
        json!({"pattern": "b()", "path": project.path("crates/b")}),
    );
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(
        result["files"],
        json!([{"path": "crates/b/main.rs", "matches": 1}])
    );
}

#[test]
fn without_a_path_outside_the_results_document_the_project_of_the_current_document_is_searched() {
    let project = Project::new();
    let other = Project::new();
    let mut session = Session::new();
    let job = start(
        &mut session,
        json!({"pattern": "fn main", "path": project.crates()}),
    );
    session.wait_job(&job, Some(TIMEOUT)).unwrap();
    call(
        &mut session,
        "doc.open",
        json!({"path": other.path("crates/c/lib.rs")}),
    );
    let job = start(&mut session, json!({"pattern": "pub fn c"}));
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    assert_eq!(
        result["files"],
        json!([{"path": "crates/c/lib.rs", "matches": 1}])
    );
    let info = call(&mut session, "doc.info", json!({}));
    assert_eq!(info["path"], "results:search.tree");
    let text = call(&mut session, "doc.blocks", json!({}))["blocks"].to_string();
    assert!(text.contains(&other.path("crates/c/lib.rs")), "{text}");
}
