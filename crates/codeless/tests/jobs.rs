//! `codeless ctl --wait`, as a black box: the real binary against a
//! session served in this test process, because the job it waits for is
//! test-only, registered through `Session::with_extensions` and never
//! shipped (P19). Also that the shipped binary has no such job.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_core::Session;
use codeless_core::jobs;
use codeless_core::runtime::{Event, FrontEnd, Runtime};
use codeless_rpc::Server;
use codeless_rpc::client::Client;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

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
    /// The gate the worker waits for.
    gate: String,
}

/// `test.gated gate=NAME`: finishes once the gate is open, or stops
/// when cancelled.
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
                while !gates.get_or_insert_default().contains_key(&p.gate) {
                    if worker.is_cancelled() {
                        return Err(Error::cancelled("test.stopped", "stopped"));
                    }
                    gates = OPENED
                        .wait_timeout(gates, Duration::from_millis(5))
                        .unwrap()
                        .0;
                }
                Ok(json!({"gate": p.gate}))
            })
        },
    )
}

struct Blind;

impl FrontEnd for Blind {
    type Size = ();

    fn resize(&mut self, _: &mut Session, _: ()) {}

    fn dispatched(&mut self, _: &mut Session) -> bool {
        false
    }

    fn present(&mut self, _: &mut Session, _: bool) -> std::io::Result<()> {
        Ok(())
    }
}

/// Session `t1`, with the test job, served in this process from a
/// private runtime directory.
struct Served {
    runtime_dir: PathBuf,
    server: Server,
}

impl Served {
    fn start() -> Served {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let runtime_dir = std::env::temp_dir().join(format!(
            "cl-jobs-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(runtime_dir.join("codeless")).unwrap();
        let session = Session::with_extensions(&[gated]);
        let bus = session.registry().bus().clone();
        let (senders, sender) = mpsc::channel();
        thread::spawn(move || {
            let runtime = Runtime::new(session, Blind, ());
            senders.send(runtime.sender()).unwrap();
            runtime.run().unwrap();
        });
        let sender: Sender<Event<()>> = sender.recv().unwrap();
        let sink = move |line, reply| sender.send(Event::Line { line, reply }).is_ok();
        let path = runtime_dir.join("codeless").join("t1.sock");
        let server = Server::bind_with_events(&path, sink, bus).unwrap();
        Served {
            runtime_dir,
            server,
        }
    }

    fn ctl(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
        command
            .arg("ctl")
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.runtime_dir)
            .env_remove("CODELESS_SOCKET")
            .stdin(Stdio::null());
        command
    }

    fn call(&self, method: &str, params: Value) -> Value {
        let mut client = Client::connect(self.server.path()).unwrap();
        client.call(method, params).unwrap().unwrap()
    }

    /// Waits until job `job` is known and running.
    fn until_running(&self, job: &str) {
        let give_up = Instant::now() + Duration::from_secs(20);
        loop {
            let jobs = self.call("job.list", json!({}));
            if jobs["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|j| j["job"] == job && j["state"] == "running")
            {
                return;
            }
            assert!(Instant::now() < give_up, "{job} never ran");
            thread::yield_now();
        }
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.runtime_dir);
    }
}

fn json_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn ctl_without_wait_prints_the_handle() {
    let served = Served::start();
    open_gate("handle");
    let output = served
        .ctl(&["--session", "t1", "test.gated", "gate=handle"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        json_of(&output.stdout),
        json!({"job": "j1", "state": "running"})
    );
}

#[test]
fn ctl_wait_prints_the_final_result_not_the_handle() {
    let served = Served::start();
    let child = served
        .ctl(&["--session", "t1", "test.gated", "gate=ctl-wait", "--wait"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    served.until_running("j1");
    // Another command completes while ctl waits.
    assert_eq!(served.call("rpc.ping", json!({})), json!({}));
    open_gate("ctl-wait");
    let output: Output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(json_of(&output.stdout), json!({"gate": "ctl-wait"}));
}

#[test]
fn ctl_wait_on_a_cancelled_job_is_exit_1_with_1005() {
    let served = Served::start();
    let child = served
        .ctl(&["--session", "t1", "test.gated", "gate=never-ctl", "--wait"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    served.until_running("j1");
    served.call("job.cancel", json!({"job": "j1"}));
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error = json_of(&output.stderr);
    assert_eq!(error["code"], 1005);
    assert_eq!(error["data"]["kind"], "job.cancelled");
}

#[test]
fn ctl_wait_leaves_a_result_that_is_no_handle_alone() {
    let served = Served::start();
    let output = served
        .ctl(&["--session", "t1", "rpc.ping", "--wait"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(json_of(&output.stdout), json!({}));
}

#[test]
fn the_shipped_binary_has_the_job_commands_and_no_test_job() {
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(["run", "rpc.discover"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let names: Vec<String> = json_of(&output.stdout)["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_owned())
        .collect();
    for name in ["job.cancel", "job.list", "job.status", "job.wait"] {
        assert!(names.iter().any(|n| n == name), "{name}");
    }
    assert!(!names.iter().any(|n| n.starts_with("test.")), "{names:?}");
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(["run", "test.gated", "gate=x", "--wait"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(json_of(&output.stderr)["code"], -32601);
}

#[test]
fn run_job_list_is_empty_and_wait_conflicts_with_batch() {
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(["run", "job.list", "--wait"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(json_of(&output.stdout), json!({"jobs": []}));
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(["run", "--batch", "--wait"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}
