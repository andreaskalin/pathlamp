//! A session with a loop on a source file whose highlighting jobs wait at
//! a gate, used as a script uses one. The gate is that of the links tests.
#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::command::Event;
use serde_json::{Value, json};

#[path = "../links_reload_common/mod.rs"]
mod links_reload_common;
pub use links_reload_common::Gate;

const COMMAND: &str = "doc.highlight";

const WAIT: Duration = Duration::from_secs(20);

pub const OLD: &str = "fn old_one() {}\n";
pub const NEW: &str = "fn new_one() {}\n\nfn new_two() {}\n";
pub const LAST: &str = "// Last.\nfn last_one() {}\n";

pub struct Script {
    pub session: Session,
    pub gate: Gate,
    woken: Receiver<()>,
    upgraded: Receiver<Event>,
    path: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Drop for Script {
    fn drop(&mut self) {
        self.gate.open();
    }
}

impl Script {
    /// `code.rs` with [`OLD`], opened; nothing has asked for its outline.
    pub fn open() -> Script {
        let tmp = tempfile::Builder::new()
            .prefix("pathlamp-outline-reload-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        fs::create_dir(dir.join(".git")).unwrap();
        let path = dir.join("code.rs");
        fs::write(&path, OLD).unwrap();
        let mut session = Session::new();
        session.set_cache_dir(None);
        let (wake, woken) = mpsc::channel();
        session.set_job_waker(move || {
            let _ = wake.send(());
        });
        let gate = Gate::default();
        session.hold_highlighting(gate.hook());
        let upgraded = session.registry().bus().subscribe("sym.upgraded");
        let mut script = Script {
            session,
            gate,
            woken,
            upgraded,
            path,
            _tmp: tmp,
        };
        let path = script.path.to_str().unwrap().to_owned();
        script.call("doc.open", json!({ "path": path }));
        script
    }

    /// The outline asked for and its job, `j1`, held.
    pub fn looking() -> Script {
        let mut script = Script::open();
        assert_eq!(script.call("doc.outline", json!({}))["complete"], false);
        script.gate.wait_arrived(1);
        script
    }

    pub fn call(&mut self, method: &str, params: Value) -> Value {
        self.session
            .dispatch(method, params.clone())
            .unwrap_or_else(|e| panic!("{method} {params}: {e:?}"))
    }

    pub fn reload(&mut self, text: &str) {
        fs::write(&self.path, text).unwrap();
        self.call("doc.reload", json!({}));
    }

    /// The highlighting jobs `job.list` has, as `(job, state)`.
    pub fn jobs(&mut self) -> Vec<(String, String)> {
        self.call("job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == COMMAND)
            .map(|job| {
                let text = |key: &str| job[key].as_str().unwrap().to_owned();
                (text("job"), text("state"))
            })
            .collect()
    }

    /// The numbers of the jobs that run.
    pub fn running(&mut self) -> Vec<String> {
        let jobs = self.jobs().into_iter();
        jobs.filter(|(_, state)| state == "running")
            .map(|(job, _)| job)
            .collect()
    }

    /// One turn of the loop: a job ends, and is collected.
    pub fn turn(&mut self) {
        self.woken.recv_timeout(WAIT).expect("no job ended");
        self.session.collect_jobs();
    }

    /// Lets the jobs go and turns the loop until none runs.
    pub fn open_and_run_to_the_end(&mut self) {
        self.gate.open();
        while !self.running().is_empty() {
            self.turn();
        }
    }

    /// The names in each `sym.upgraded` since the last call.
    pub fn upgraded(&mut self) -> Vec<Vec<String>> {
        self.upgraded
            .try_iter()
            .map(|event| names(&event.data["result"]["symbols"], "name"))
            .collect()
    }

    /// `doc.outline` is complete and lists `expected`.
    pub fn assert_outline(&mut self, expected: &[&str]) {
        let outline = self.call("doc.outline", json!({}));
        assert_eq!(outline["complete"], true, "{outline}");
        assert_eq!(names(&outline["headings"], "text"), expected);
    }
}

fn names(list: &Value, key: &str) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|entry| entry[key].as_str().unwrap().to_owned())
        .collect()
}
