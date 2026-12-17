//! Jobs through the dispatcher and the main loop, with a test-only job
//! command registered through `Session::with_extensions` (P19): its
//! worker blocks on a gate the test opens, so no test sleeps for timing.

use std::collections::HashMap;
use std::io;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::Duration;

use pathlamp_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability, code};
use pathlamp_core::Session;
use pathlamp_core::jobs::{self, KEPT_NEWER, handle_job};
use pathlamp_core::runtime::{Event, FrontEnd, Runtime};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

/// Open gates, by name, and a condition to wake the workers on.
static GATES: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
static OPENED: Condvar = Condvar::new();

fn open_gate(name: &str) {
    GATES
        .lock()
        .unwrap()
        .get_or_insert_default()
        .insert(name.to_owned(), true);
    OPENED.notify_all();
}

#[derive(Deserialize, JsonSchema)]
struct GatedParams {
    /// The gate the worker waits for; empty: none.
    gate: String,
    /// Fail instead of returning a result.
    #[serde(default)]
    fail: bool,
}

/// `test.gated gate=NAME`: a job whose worker finishes once the gate is
/// open, or stops when cancelled.
fn gated(registry: &mut Registry) -> Result<(), RegisterError> {
    jobs::register(
        registry,
        CommandSpec::new(
            "test.gated",
            Layer::Primitive,
            Stability::Internal,
            "Finishes once its gate is open.",
        ),
        |p: GatedParams| {
            Ok::<_, Error>(move |worker: &jobs::Worker| {
                let mut gates = GATES.lock().unwrap();
                while !p.gate.is_empty() && !gates.get_or_insert_default().contains_key(&p.gate) {
                    if worker.is_cancelled() {
                        return Err(Error::cancelled("test.stopped", "stopped"));
                    }
                    gates = OPENED
                        .wait_timeout(gates, Duration::from_millis(5))
                        .unwrap()
                        .0;
                }
                drop(gates);
                worker.progress(json!({"done": 1}));
                if p.fail {
                    Err(Error::not_found("test.failed", "failed on purpose"))
                } else {
                    Ok(json!({"gate": p.gate}))
                }
            })
        },
    )
}

fn session() -> Session {
    Session::with_extensions(&[gated])
}

fn start(session: &mut Session, gate: &str) -> String {
    let handle = session
        .dispatch("test.gated", json!({ "gate": gate }))
        .unwrap();
    assert_eq!(handle["state"], "running", "{handle}");
    handle_job(&handle).unwrap().to_owned()
}

fn state(session: &mut Session, job: &str) -> Value {
    session
        .dispatch("job.status", json!({ "job": job }))
        .unwrap()["state"]
        .clone()
}

/// Polls `job.status` until it is no longer `running`.
fn poll_until_finished(session: &mut Session, job: &str) -> Value {
    loop {
        let status = session
            .dispatch("job.status", json!({ "job": job }))
            .unwrap();
        if status["state"] != "running" {
            return status;
        }
        thread::yield_now();
    }
}

#[test]
fn a_job_returns_a_running_handle_before_its_work_completes() {
    let mut session = session();
    let handle = session
        .dispatch("test.gated", json!({"gate": "handle"}))
        .unwrap();
    assert_eq!(handle, json!({"job": "j1", "state": "running"}));
    assert_eq!(state(&mut session, "j1"), "running");
    open_gate("handle");
}

#[test]
fn job_status_goes_from_running_to_done_by_polling() {
    let mut session = session();
    let job = start(&mut session, "status");
    assert_eq!(state(&mut session, &job), "running");
    open_gate("status");
    let status = poll_until_finished(&mut session, &job);
    assert_eq!(
        status,
        json!({"job": job, "command": "test.gated", "state": "done", "result": {"gate": "status"}})
    );
}

#[test]
fn a_failing_job_is_state_error_with_its_error() {
    let mut session = session();
    let handle = session
        .dispatch("test.gated", json!({"gate": "", "fail": true}))
        .unwrap();
    let job = handle_job(&handle).unwrap().to_owned();
    let status = poll_until_finished(&mut session, &job);
    assert_eq!(status["state"], "error");
    assert_eq!(status["error"]["code"], 1001);
    assert_eq!(status["error"]["data"]["kind"], "test.failed");
    let error = session.wait_job(&job, None).unwrap_err();
    assert_eq!(error.kind(), "test.failed");
}

#[test]
fn cancel_reports_cancelled_at_once_and_wait_is_1005() {
    let mut session = session();
    let job = start(&mut session, "never-cancel");
    let status = session
        .dispatch("job.cancel", json!({ "job": job }))
        .unwrap();
    assert_eq!(status["state"], "cancelled");
    assert_eq!(state(&mut session, &job), "cancelled");
    let error = session
        .dispatch("job.wait", json!({ "job": job }))
        .unwrap_err();
    assert_eq!(error.code(), code::CANCELLED);
    assert_eq!(error.kind(), "job.cancelled");
    let error = session.wait_job(&job, None).unwrap_err();
    assert_eq!(error.code(), code::CANCELLED);
}

#[test]
fn cancelling_a_finished_job_leaves_it_done() {
    let mut session = session();
    let handle = session.dispatch("test.gated", json!({"gate": ""})).unwrap();
    let job = handle_job(&handle).unwrap().to_owned();
    poll_until_finished(&mut session, &job);
    let status = session
        .dispatch("job.cancel", json!({ "job": job }))
        .unwrap();
    assert_eq!(status["state"], "done");
}

#[test]
fn unknown_jobs_are_1001() {
    let mut session = session();
    for method in ["job.status", "job.cancel", "job.wait"] {
        let error = session.dispatch(method, json!({"job": "j99"})).unwrap_err();
        assert_eq!(error.code(), code::NOT_FOUND, "{method}");
        assert_eq!(error.kind(), "job.not_found", "{method}");
    }
    assert_eq!(
        session.wait_job("nope", None).unwrap_err().code(),
        code::NOT_FOUND
    );
}

#[test]
fn dispatched_job_wait_on_a_running_job_is_1004_and_does_not_block() {
    let mut session = session();
    let job = start(&mut session, "never-wait");
    let error = session
        .dispatch("job.wait", json!({"job": job, "timeout_ms": 60_000}))
        .unwrap_err();
    assert_eq!(error.code(), code::UNAVAILABLE);
    assert_eq!(error.kind(), "job.no_connection");
    session
        .dispatch("job.cancel", json!({ "job": job }))
        .unwrap();
}

#[test]
fn wait_job_in_process_returns_the_result() {
    let mut session = session();
    let job = start(&mut session, "in-process");
    let opener = thread::spawn(|| open_gate("in-process"));
    assert_eq!(
        session.wait_job(&job, None),
        Ok(json!({"gate": "in-process"}))
    );
    opener.join().unwrap();
}

#[test]
fn wait_job_timeout_is_1005_before_completion() {
    let mut session = session();
    let job = start(&mut session, "never-timeout");
    let error = session
        .wait_job(&job, Some(Duration::from_millis(20)))
        .unwrap_err();
    assert_eq!(error.code(), code::CANCELLED);
    assert_eq!(error.kind(), "job.timeout");
    assert_eq!(state(&mut session, &job), "running");
    session
        .dispatch("job.cancel", json!({ "job": job }))
        .unwrap();
}

fn listed(session: &mut Session) -> Vec<String> {
    session.dispatch("job.list", json!({})).unwrap()["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|j| j["job"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn job_list_keeps_a_job_until_the_hundred_and_first_newer_one_finishes() {
    let mut session = session();
    let job = start(&mut session, "list");
    let entry = &session.dispatch("job.list", json!({})).unwrap()["jobs"][0];
    assert_eq!(
        entry,
        &json!({"job": job, "command": "test.gated", "state": "running"})
    );
    open_gate("list");
    session.wait_job(&job, None).unwrap();
    assert!(listed(&mut session).contains(&job));
    for _ in 0..KEPT_NEWER {
        let newer = start(&mut session, "");
        session.wait_job(&newer, None).unwrap();
    }
    assert!(listed(&mut session).contains(&job));
    let last = start(&mut session, "");
    session.wait_job(&last, None).unwrap();
    let jobs = listed(&mut session);
    assert!(!jobs.contains(&job), "{jobs:?}");
    assert_eq!(jobs.len(), KEPT_NEWER + 1);
}

#[test]
fn completion_publishes_progress_then_job_and_namespace_finished() {
    let mut session = session();
    let events = session.registry().bus().subscribe("*");
    let job = start(&mut session, "");
    session.wait_job(&job, None).unwrap();
    let got: Vec<(String, Value)> = events.try_iter().map(|e| (e.name, e.data)).collect();
    let status =
        json!({"job": job, "command": "test.gated", "state": "done", "result": {"gate": ""}});
    assert_eq!(
        got,
        [
            (
                "test.progressed".to_owned(),
                json!({"job": job, "progress": {"done": 1}})
            ),
            ("job.finished".to_owned(), status.clone()),
            ("test.finished".to_owned(), status),
        ]
    );
}

#[test]
fn job_commands_are_listed_by_discovery_and_the_test_job_is_not_in_a_plain_session() {
    let names: Vec<String> = Session::new()
        .registry()
        .commands()
        .map(|c| c.name().to_owned())
        .collect();
    for name in ["job.cancel", "job.list", "job.status", "job.wait"] {
        assert!(names.iter().any(|n| n == name), "{name}");
    }
    assert!(!names.iter().any(|n| n == "test.gated"));
}

struct Blind;

impl FrontEnd for Blind {
    type Size = ();

    fn resize(&mut self, _: &mut Session, _: ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn present(&mut self, _: &mut Session, _: bool) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_loop_publishes_job_finished_when_a_worker_finishes() {
    let session = session();
    let finished: Receiver<_> = session.registry().bus().subscribe("job.finished");
    let (senders, sender) = mpsc::channel();
    let looping = thread::spawn(move || {
        let runtime = Runtime::new(session, Blind, ());
        senders.send(runtime.sender()).unwrap();
        runtime.run().unwrap();
    });
    let sender = sender.recv().unwrap();
    let call = |method: &str, params: Value| {
        let (reply, result) = mpsc::channel();
        sender
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        result.recv().unwrap()
    };
    let handle = call("test.gated", json!({"gate": "loop"})).unwrap();
    let job = handle_job(&handle).unwrap().to_owned();
    // The loop serves other commands while the job runs.
    assert_eq!(call("rpc.ping", json!({})), Ok(json!({})));
    open_gate("loop");
    // Nobody asks: the worker's wake-up alone makes the loop publish.
    let event = finished.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(event.data["job"], job.as_str());
    assert_eq!(event.data["state"], "done");
    assert_eq!(
        call("job.status", json!({ "job": job })).unwrap()["state"],
        "done"
    );
    call("session.close", json!({})).unwrap();
    looping.join().unwrap();
}

#[test]
fn the_known_jobs_are_listed_without_collecting_a_finished_one() {
    let mut session = session();
    let events = session
        .registry()
        .bus()
        .subscribe_in_process("job.finished");
    let job = start(&mut session, "known");
    open_gate("known");
    thread::sleep(Duration::from_millis(100));
    assert_eq!(
        session.jobs_as_known(),
        vec![(job, "test.gated".to_owned(), jobs::State::Running)]
    );
    assert!(events.try_recv().is_err(), "nothing was collected");
}
