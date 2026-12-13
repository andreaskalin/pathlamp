//! The detection within bounds (nav 4, `detection-budget`): a document
//! is verified once per revision, closing it forgets and cancels, and
//! at most 10 000 candidates of a document are verified, in document
//! order.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use pathlamp_core::Session;

const COMMAND: &str = "doc.implicit_links";

/// `LINKS_AT_MOST` of `links.rs`, as the story gives it.
const AT_MOST: usize = 10_000;

const WAIT: std::time::Duration = std::time::Duration::from_secs(20);

fn project(test: &str, notes: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-budget-{test}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("docs")).unwrap();
    fs::write(base.join("docs/architecture.md"), "# Architecture\n").unwrap();
    fs::write(base.join("notes.md"), notes).unwrap();
    let path: PathBuf = base.join("notes.md");
    (temp, path.to_string_lossy().into_owned())
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn implicit(result: &Value) -> Vec<&Value> {
    result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "implicit-path")
        .collect()
}

fn jobs_of_the_command(session: &mut Session) -> Vec<Value> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == COMMAND)
        .cloned()
        .collect()
}

struct Gate {
    open: Option<Sender<()>>,
    entered: Arc<AtomicUsize>,
}

impl Gate {
    fn open(&mut self) {
        self.open.take();
    }
}

fn hold(session: &mut Session) -> Gate {
    let (open, opened) = mpsc::channel::<()>();
    let opened = Mutex::new(opened);
    let entered = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&entered);
    session.hold_implicit_links(move || {
        count.fetch_add(1, Ordering::SeqCst);
        let _ = opened.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    Gate {
        open: Some(open),
        entered,
    }
}

fn woken(session: &mut Session) -> Receiver<()> {
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    woken
}

#[test]
fn asked_twice_while_it_runs_and_twice_after_it_is_one_job() {
    let (_dir, path) = project("once", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let woken = woken(&mut session);
    let mut gate = hold(&mut session);
    call(&mut session, "doc.open", json!({ "path": path }));

    call(&mut session, "doc.links", json!({}));
    let while_running = call(&mut session, "doc.links", json!({}));
    assert_eq!(while_running["complete"], false);
    assert_eq!(jobs_of_the_command(&mut session).len(), 1);

    gate.open();
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    assert_eq!(gate.entered.load(Ordering::SeqCst), 1);

    let first = call(&mut session, "doc.links", json!({}));
    let second = call(&mut session, "doc.links", json!({}));
    assert_eq!(first["complete"], true);
    assert_eq!(second["complete"], true);
    assert_eq!(implicit(&first).len(), 1);
    assert_eq!(first["links"], second["links"]);
    assert_eq!(jobs_of_the_command(&mut session).len(), 1);
}

#[test]
fn closing_and_opening_the_file_again_runs_a_new_job() {
    let (_dir, path) = project("reopen", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let woken = woken(&mut session);
    call(&mut session, "doc.open", json!({ "path": path }));
    call(&mut session, "doc.links", json!({}));
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    assert_eq!(jobs_of_the_command(&mut session).len(), 1);

    call(&mut session, "doc.close", json!({}));
    call(&mut session, "doc.open", json!({ "path": path }));
    let asked = call(&mut session, "doc.links", json!({}));
    assert_eq!(asked["complete"], false, "nothing is kept for a closed one");
    assert_eq!(jobs_of_the_command(&mut session).len(), 2);
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    let done = call(&mut session, "doc.links", json!({}));
    assert_eq!(done["complete"], true);
    assert_eq!(implicit(&done).len(), 1);
}

#[test]
fn closing_the_document_while_the_job_runs_leaves_it_cancelled() {
    let (_dir, path) = project("cancel", "See docs/architecture.md here.\n");
    let mut session = Session::new();
    let _woken = woken(&mut session);
    let _gate = hold(&mut session);
    call(&mut session, "doc.open", json!({ "path": path }));
    call(&mut session, "doc.links", json!({}));
    call(&mut session, "doc.close", json!({}));
    let jobs = jobs_of_the_command(&mut session);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0]["state"], "cancelled");
}

/// A document of `count` lines, each a mention of an existing file.
fn many(count: usize) -> String {
    (0..count).map(|_| "See docs/architecture.md\n").collect()
}

#[test]
fn no_more_candidates_than_the_bound_are_verified_the_first_in_document_order() {
    let notes = many(AT_MOST + 50);
    let (_dir, path) = project("bound", &notes);
    let result = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    assert_eq!(result["complete"], true);
    let links = implicit(&result);
    assert_eq!(links.len(), AT_MOST);
    let line = "See docs/architecture.md\n".len();
    let offsets: Vec<u64> = links
        .iter()
        .map(|l| l["source"]["start"]["offset"].as_u64().unwrap())
        .collect();
    let expected: Vec<u64> = (0..AT_MOST).map(|n| (n * line + 4) as u64).collect();
    assert_eq!(offsets, expected, "the first of the document, in order");
}

#[test]
fn the_bound_holds_in_the_job_too() {
    let (_dir, path) = project("bound-job", &many(AT_MOST + 50));
    let mut session = Session::new();
    let woken = woken(&mut session);
    call(&mut session, "doc.open", json!({ "path": path }));
    call(&mut session, "doc.links", json!({}));
    woken.recv_timeout(WAIT).unwrap();
    session.collect_jobs();
    let done = call(&mut session, "doc.links", json!({}));
    assert_eq!(done["complete"], true);
    assert_eq!(implicit(&done).len(), AT_MOST);
}
