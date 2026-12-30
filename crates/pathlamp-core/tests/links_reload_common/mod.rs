//! A session with a loop on a markdown file whose detection jobs wait at
//! a gate, used as a script uses one: the public commands, the events,
//! and a loop that collects the jobs as they end. Nothing waits on a
//! clock but the watchdogs, which only fail a test that hangs.
#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::command::Event;
use serde_json::{Value, json};

pub const COMMAND: &str = "doc.implicit_links";

const WAIT: Duration = Duration::from_secs(20);

pub const OLD: &str = "# Old\n\nSee docs/first.md here.\n";
pub const NEW: &str = "# New\n\nNow docs/second.md, then docs/first.md.\n";
pub const LAST: &str = "# Last\n\n\nRead docs/third.md.\n";

#[derive(Default)]
struct State {
    arrived: usize,
    released: usize,
}

/// Every job waits at it until [`Gate::release`] or [`Gate::open`]; they
/// are let through in the order they came.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<State>, Condvar)>);

impl Gate {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn hook(&self) -> impl Fn() + Send + Sync + 'static {
        let gate = self.clone();
        move || {
            let mut state = gate.state();
            let mine = state.arrived;
            state.arrived += 1;
            gate.0.1.notify_all();
            while state.released <= mine {
                state = gate.0.1.wait(state).unwrap_or_else(|e| e.into_inner());
            }
        }
    }

    /// How many workers have come to the gate.
    pub fn arrived(&self) -> usize {
        self.state().arrived
    }

    /// Waits until `count` jobs have come to the gate.
    pub fn wait_arrived(&self, count: usize) {
        let state = self.state();
        let (_state, waited) = self
            .0
            .1
            .wait_timeout_while(state, WAIT, |state| state.arrived < count)
            .unwrap_or_else(|e| e.into_inner());
        assert!(!waited.timed_out(), "no job came to the gate");
    }

    /// Lets `count` more jobs through.
    pub fn release(&self, count: usize) {
        let mut state = self.state();
        state.released = state.released.saturating_add(count);
        self.0.1.notify_all();
    }

    /// Lets every job through, from now on.
    pub fn open(&self) {
        self.release(usize::MAX);
    }
}

pub struct Script {
    pub session: Session,
    pub gate: Gate,
    woken: Receiver<()>,
    finished: Receiver<Event>,
    path: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Drop for Script {
    fn drop(&mut self) {
        self.gate.open();
    }
}

impl Script {
    /// The file `name` with `text`, opened, in a project that has the
    /// files the texts name.
    pub fn open(name: &str, text: &str) -> Script {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-links-reload-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        fs::create_dir(dir.join(".git")).unwrap();
        fs::create_dir(dir.join("docs")).unwrap();
        for linked in ["first.md", "second.md", "third.md"] {
            fs::write(dir.join("docs").join(linked), "# Linked\n").unwrap();
        }
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        let mut session = Session::new();
        session.set_cache_dir(None);
        let (wake, woken) = mpsc::channel();
        session.set_job_waker(move || {
            let _ = wake.send(());
        });
        let gate = Gate::default();
        session.hold_implicit_links(gate.hook());
        let finished = session.registry().bus().subscribe("doc.finished");
        let mut script = Script {
            session,
            gate,
            woken,
            finished,
            path,
            _tmp: tmp,
        };
        let path = script.path.to_str().unwrap().to_owned();
        script.call("doc.open", json!({ "path": path }));
        script
    }

    /// `notes.md` with [`OLD`], its links asked for and the job held.
    pub fn looking() -> Script {
        let mut script = Script::open("notes.md", OLD);
        assert_eq!(script.ask()["complete"], false);
        script.gate.wait_arrived(1);
        script
    }

    pub fn call(&mut self, method: &str, params: Value) -> Value {
        self.session
            .dispatch(method, params.clone())
            .unwrap_or_else(|e| panic!("{method} {params}: {e:?}"))
    }

    /// `doc.links` of the current document.
    pub fn ask(&mut self) -> Value {
        self.call("doc.links", json!({}))
    }

    /// Writes `text` to the file and reloads it; the new revision.
    pub fn reload(&mut self, text: &str) -> u64 {
        fs::write(&self.path, text).unwrap();
        self.call("doc.reload", json!({}))["revision"]
            .as_u64()
            .unwrap()
    }

    /// The detection jobs, as `job.list` has them.
    pub fn jobs(&mut self) -> Vec<Value> {
        self.call("job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == COMMAND)
            .cloned()
            .collect()
    }

    pub fn running(&mut self) -> Vec<Value> {
        let mut jobs = self.jobs();
        jobs.retain(|job| job["state"] == "running");
        jobs
    }

    /// One turn of the loop: a job ends, and is collected.
    pub fn turn(&mut self) {
        self.woken.recv_timeout(WAIT).expect("no job ended");
        self.session.collect_jobs();
    }

    /// Turns the loop until no detection runs.
    pub fn run_to_the_end(&mut self) {
        while !self.running().is_empty() {
            self.turn();
        }
    }

    /// `(revision, links)` of each detection that was done, by
    /// `doc.finished`, since the last call.
    pub fn done(&mut self) -> Vec<(u64, u64)> {
        self.finished
            .try_iter()
            .filter(|event| event.data["command"] == COMMAND && event.data["state"] == "done")
            .map(|event| {
                let result = &event.data["result"];
                (
                    result["revision"].as_u64().unwrap(),
                    result["links"].as_u64().unwrap(),
                )
            })
            .collect()
    }
}

/// The targets of the implicit links in a result of `doc.links`.
pub fn implicit(result: &Value) -> Vec<String> {
    result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|link| link["kind"] == "implicit-path")
        .map(|link| link["target"].as_str().unwrap().to_owned())
        .collect()
}

/// `result` is complete and has the links `targets`.
pub fn assert_complete_with(result: &Value, targets: &[&str]) {
    assert_eq!(result["complete"], true, "{result}");
    assert_eq!(implicit(result), targets, "{result}");
}
