//! The outline of an open source document in a session where nobody
//! has called `Session::highlight`: asking for it starts the
//! highlighting job, once, and `sym.upgraded` follows.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pathlamp_command::Event;
use pathlamp_core::Session;
use serde_json::{Value, json};

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

/// The highlighting jobs `job.list` has, as `(job, state)`.
fn jobs(session: &mut Session) -> Vec<(String, String)> {
    call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|j| j["command"] == "doc.highlight")
        .map(|j| {
            (
                j["job"].as_str().unwrap().to_owned(),
                j["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The job the outline started: the only highlighting job there is.
fn only_job(session: &mut Session) -> String {
    let listed = jobs(session);
    assert_eq!(listed.len(), 1, "one highlighting job: {listed:?}");
    listed[0].0.clone()
}

fn upgrades(events: &Receiver<Event>) -> Vec<Value> {
    events
        .try_iter()
        .filter(|e| e.name == "sym.upgraded")
        .map(|e| e.data)
        .collect()
}

/// Holds every highlighting job of a session at its start, until the
/// gate is opened or dropped.
struct Gate {
    open: Option<Sender<()>>,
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
    session.hold_highlighting(move || {
        entered.fetch_add(1, Ordering::SeqCst);
        let _ = opened.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    Gate { open: Some(open) }
}

/// Makes `session` report each finished worker on the channel returned.
fn woken(session: &mut Session) -> Receiver<()> {
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    woken
}

fn nothing_yet() -> Value {
    json!({"headings": [], "complete": false})
}

/// A session with the Rust fixture open, its jobs held, `sym.upgraded`
/// subscribed.
fn held() -> (Session, Gate, Receiver<Event>) {
    let mut session = Session::new();
    let gate = hold(&mut session);
    let events = session.registry().bus().subscribe("sym.upgraded");
    open(&mut session, &fixture("code/symbols.rs"));
    (session, gate, events)
}

#[test]
fn doc_outline_of_an_opened_rust_file_is_incomplete_and_starts_a_highlighting_job() {
    let (mut session, _gate, _events) = held();
    assert_eq!(jobs(&mut session), [], "doc.open starts none");
    assert_eq!(call(&mut session, "doc.outline", json!({})), nothing_yet());
    let started = jobs(&mut session);
    assert_eq!(started.len(), 1, "{started:?}");
    assert_eq!(started[0].1, "running");
}

#[test]
fn sym_outline_of_an_opened_rust_file_is_incomplete_and_starts_a_highlighting_job() {
    let (mut session, _gate, _events) = held();
    assert_eq!(jobs(&mut session), [], "doc.open starts none");
    let symbols = call(&mut session, "sym.outline", json!({}));
    assert_eq!(symbols["symbols"], json!([]));
    assert_eq!(symbols["complete"], false);
    let started = jobs(&mut session);
    assert_eq!(started.len(), 1, "{started:?}");
    assert_eq!(started[0].1, "running");
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn after_the_job_is_collected_doc_outline_is_complete_and_sym_upgraded_was_published_once() {
    let (mut session, mut gate, events) = held();
    call(&mut session, "doc.outline", json!({}));
    let job = only_job(&mut session);
    assert_eq!(upgrades(&events), Vec::<Value>::new());
    gate.open();
    session
        .wait_job(&job, Some(Duration::from_secs(30)))
        .unwrap();
    let outline = call(&mut session, "doc.outline", json!({}));
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"].as_array().unwrap().len(), 12);
    let upgraded = upgrades(&events);
    assert_eq!(upgraded.len(), 1, "{upgraded:?}");
    assert_eq!(upgraded[0]["command"], "sym.outline");
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn after_the_job_is_collected_sym_outline_is_complete_and_sym_upgraded_was_published_once() {
    let (mut session, mut gate, events) = held();
    call(&mut session, "sym.outline", json!({}));
    let job = only_job(&mut session);
    gate.open();
    session
        .wait_job(&job, Some(Duration::from_secs(30)))
        .unwrap();
    let symbols = call(&mut session, "sym.outline", json!({}));
    assert_eq!(symbols["complete"], true);
    assert_eq!(symbols["source"], "scopes");
    assert_eq!(symbols["symbols"].as_array().unwrap().len(), 12);
    assert_eq!(upgrades(&events).len(), 1);
}

#[test]
fn asking_twice_before_the_job_finishes_starts_one_job() {
    let (mut session, mut gate, events) = held();
    call(&mut session, "doc.outline", json!({}));
    call(&mut session, "sym.outline", json!({}));
    call(&mut session, "doc.outline", json!({}));
    let job = only_job(&mut session);
    gate.open();
    session
        .wait_job(&job, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(upgrades(&events).len(), 1);
}

#[test]
fn asking_after_the_job_has_finished_starts_none() {
    let (mut session, mut gate, _events) = held();
    call(&mut session, "doc.outline", json!({}));
    let job = only_job(&mut session);
    gate.open();
    session
        .wait_job(&job, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(
        call(&mut session, "doc.outline", json!({}))["complete"],
        true
    );
    call(&mut session, "sym.outline", json!({}));
    assert_eq!(
        jobs(&mut session),
        [(job, "done".to_owned())],
        "the same job, still the only"
    );
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn a_later_highlight_cancels_the_outlines_job_and_the_outline_still_completes_once() {
    let (mut session, mut gate, events) = held();
    let woken = woken(&mut session);
    call(&mut session, "doc.outline", json!({}));
    let first = only_job(&mut session);
    let second = session.highlight(None, Some(60..70)).unwrap();
    let listed = jobs(&mut session);
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert!(
        listed.contains(&(first, "cancelled".to_owned())),
        "{listed:?}"
    );
    assert_eq!(
        call(&mut session, "doc.outline", json!({})),
        nothing_yet(),
        "while the second runs"
    );
    gate.open();
    woken.recv_timeout(Duration::from_secs(30)).unwrap();
    woken.recv_timeout(Duration::from_secs(30)).unwrap();
    session.collect_jobs();
    session
        .wait_job(&second.job, Some(Duration::from_secs(30)))
        .unwrap();
    let outline = call(&mut session, "doc.outline", json!({}));
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"].as_array().unwrap().len(), 12);
    assert_eq!(upgrades(&events).len(), 1);
    assert_eq!(jobs(&mut session).len(), 2, "asking again starts no third");
}
