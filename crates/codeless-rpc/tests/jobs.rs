//! `job.wait` over the socket: the connection thread waits on the job's
//! `job.finished` event while the main loop, a real one with a fake
//! front end, serves everyone else. The job is test-only, registered
//! through `Session::with_extensions` (P19); its worker blocks on a
//! gate the test opens, so nothing here sleeps for timing.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use codeless_core::Session;
use codeless_core::jobs;
use codeless_core::runtime::{Event, FrontEnd, Runtime};
use codeless_platform::ipc::Stream;
use codeless_rpc::Server;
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

struct Fixture {
    server: Server,
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str, events: bool) -> Fixture {
        let dir = PathBuf::from("/tmp").join(format!("cl-job-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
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
        let path = dir.join("s.sock");
        let server = if events {
            Server::bind_with_events(&path, sink, bus)
        } else {
            Server::bind(&path, sink)
        }
        .unwrap();
        Fixture { server, dir }
    }

    fn client(&self) -> Client {
        Client::connect(self.server.path())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

struct Client {
    writer: Stream,
    lines: Receiver<String>,
}

impl Client {
    fn connect(path: &Path) -> Client {
        let writer = Stream::connect(path).unwrap();
        let mut reader = BufReader::new(writer.try_clone().unwrap());
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                if tx.send(std::mem::take(&mut line)).is_err() {
                    return;
                }
            }
        });
        Client { writer, lines }
    }

    fn send(&mut self, id: u64, method: &str, params: Value) {
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.writer, "{request}").unwrap();
    }

    fn next(&self) -> Value {
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(10))
            .expect("a line within 10 s");
        serde_json::from_str(&line).unwrap()
    }

    /// Whether nothing has arrived yet.
    fn pending(&self) -> bool {
        self.lines.try_recv().is_err()
    }

    fn call(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(id, method, params);
        self.next()
    }

    fn start(&mut self, gate: &str) -> String {
        let reply = self.call(1, "test.gated", json!({ "gate": gate }));
        assert_eq!(reply["result"]["state"], "running", "{reply}");
        reply["result"]["job"].as_str().unwrap().to_owned()
    }
}

#[test]
fn job_wait_returns_the_result_while_other_connections_are_served() {
    let fx = Fixture::new("result", true);
    let mut starter = fx.client();
    let job = starter.start("result");
    let mut waiter = fx.client();
    waiter.send(2, "job.wait", json!({ "job": job }));
    // Another connection is served while the job runs and the waiter
    // waits.
    let mut other = fx.client();
    assert_eq!(other.call(3, "rpc.ping", json!({}))["result"], json!({}));
    assert_eq!(
        other.call(4, "job.status", json!({ "job": job }))["result"]["state"],
        "running"
    );
    assert!(waiter.pending());
    open_gate("result");
    let reply = waiter.next();
    assert_eq!(reply["id"], 2);
    assert_eq!(reply["result"], json!({"gate": "result"}), "{reply}");
}

#[test]
fn job_wait_timeout_is_1005_before_completion() {
    let fx = Fixture::new("timeout", true);
    let mut client = fx.client();
    let job = client.start("never-timeout");
    let began = Instant::now();
    let reply = client.call(2, "job.wait", json!({"job": job, "timeout_ms": 50}));
    assert!(began.elapsed() < Duration::from_secs(5));
    assert_eq!(reply["error"]["code"], 1005, "{reply}");
    assert_eq!(reply["error"]["data"]["kind"], "job.timeout");
    let status = client.call(3, "job.status", json!({ "job": job }));
    assert_eq!(status["result"]["state"], "running");
    client.call(4, "job.cancel", json!({ "job": job }));
}

#[test]
fn cancelling_from_another_connection_ends_a_wait_with_1005() {
    let fx = Fixture::new("cancel", true);
    let mut starter = fx.client();
    let job = starter.start("never-cancel");
    let mut waiter = fx.client();
    waiter.send(2, "job.wait", json!({ "job": job }));
    // Whether the waiter sees the job running or already cancelled,
    // its answer is the same.
    let cancelled = starter.call(3, "job.cancel", json!({ "job": job }));
    assert_eq!(cancelled["result"]["state"], "cancelled");
    let reply = waiter.next();
    assert_eq!(reply["error"]["code"], 1005, "{reply}");
    assert_eq!(reply["error"]["data"]["kind"], "job.cancelled");
}

#[test]
fn job_wait_on_a_finished_or_unknown_job_answers_at_once() {
    let fx = Fixture::new("finished", true);
    let mut client = fx.client();
    open_gate("finished");
    let job = client.start("finished");
    let reply = client.call(2, "job.wait", json!({ "job": job }));
    assert_eq!(reply["result"], json!({"gate": "finished"}));
    let again = client.call(3, "job.wait", json!({ "job": job }));
    assert_eq!(again["result"], json!({"gate": "finished"}));
    let unknown = client.call(4, "job.wait", json!({"job": "j99"}));
    assert_eq!(unknown["error"]["code"], 1001);
    let bad = client.call(5, "job.wait", json!({"job": job, "nope": 1}));
    assert_eq!(bad["error"]["code"], -32602);
    assert_eq!(bad["error"]["data"]["kind"], "rpc.unknown_param");
    let missing = client.call(6, "job.wait", json!({}));
    assert_eq!(missing["error"]["code"], -32602);
}

#[test]
fn without_events_job_wait_reaches_the_dispatcher_which_never_waits() {
    let fx = Fixture::new("plain", false);
    let mut client = fx.client();
    let job = client.start("never-plain");
    let reply = client.call(2, "job.wait", json!({ "job": job }));
    assert_eq!(reply["error"]["code"], 1004, "{reply}");
    assert_eq!(reply["error"]["data"]["kind"], "job.no_connection");
    client.call(3, "job.cancel", json!({ "job": job }));
}

/// A server whose sink is the test's: `script(n, bus)` is called for
/// the n-th `job.status` (from 0) and returns the `result` to answer
/// with, after doing whatever to the bus it likes. The counter is the
/// number of calls so far.
fn scripted(
    name: &str,
    script: impl Fn(usize, &codeless_command::Bus) -> Value + Send + Sync + 'static,
) -> (Server, PathBuf, codeless_command::Bus, Arc<AtomicUsize>) {
    let dir = PathBuf::from("/tmp").join(format!("cl-job-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir(&dir).unwrap();
    let bus = codeless_command::Bus::new();
    let calls = Arc::new(AtomicUsize::new(0));
    let sink_bus = bus.clone();
    let sink_calls = Arc::clone(&calls);
    let sink = move |line: String, reply: Sender<String>| {
        let request: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(request["method"], "job.status", "{line}");
        let n = sink_calls.fetch_add(1, Ordering::SeqCst);
        let result = script(n, &sink_bus);
        let response = json!({"jsonrpc": "2.0", "id": request["id"], "result": result});
        reply.send(response.to_string()).is_ok()
    };
    let server = Server::bind_with_events(&dir.join("s.sock"), sink, bus.clone()).unwrap();
    (server, dir, bus, calls)
}

fn status(state: &str) -> Value {
    match state {
        "done" => json!({"job": "target", "state": "done", "result": 42}),
        _ => json!({"job": "target", "state": state}),
    }
}

/// The review's order: the first status is answered `running` only
/// after more events than a queue holds, and the target's, were
/// published.
fn burst_then_running(n: usize, bus: &codeless_command::Bus) -> Value {
    if n > 0 {
        return status("done");
    }
    for i in 0..codeless_command::MAX_QUEUED_EVENTS {
        bus.publish(
            "job.finished",
            json!({"job": format!("other{i}"), "state": "done"}),
        );
    }
    bus.publish("job.finished", status("done"));
    status("running")
}

#[test]
fn job_wait_asks_again_when_the_targets_event_was_dropped() {
    let (server, dir, _bus, calls) = scripted("dropped", burst_then_running);
    let mut client = Client::connect(server.path());
    let reply = client.call(1, "job.wait", json!({"job": "target", "timeout_ms": 2000}));
    assert_eq!(reply["result"], 42, "{reply}");
    assert!(calls.load(Ordering::SeqCst) >= 2);
    drop(server);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn job_wait_without_timeout_asks_again_when_the_targets_event_was_dropped() {
    let (server, dir, _bus, _calls) = scripted("dropped-forever", burst_then_running);
    let mut client = Client::connect(server.path());
    let reply = client.call(1, "job.wait", json!({"job": "target"}));
    assert_eq!(reply["result"], 42, "{reply}");
    drop(server);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_event_after_a_gap_makes_the_wait_ask_again() {
    let (server, dir, bus, _calls) = scripted("gap", burst_then_running);
    let mut client = Client::connect(server.path());
    client.send(1, "job.wait", json!({"job": "target"}));
    // One more unrelated event, after the gap; published until the
    // waiter has drained its queue and the event is kept.
    let give_up = Instant::now() + Duration::from_secs(10);
    let reply: Value = loop {
        match client.lines.try_recv() {
            Ok(line) => break serde_json::from_str(&line).unwrap(),
            Err(_) => {
                assert!(Instant::now() < give_up, "no answer within 10 s");
                bus.publish("job.finished", json!({"job": "unrelated", "state": "done"}));
                thread::yield_now();
            }
        }
    };
    assert_eq!(reply["result"], 42, "{reply}");
    drop(server);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_job_finishing_after_several_quiet_slices_is_answered() {
    let (server, dir, _bus, calls) = scripted("slices", |n, _| {
        status(if n < 4 { "running" } else { "done" })
    });
    let mut client = Client::connect(server.path());
    let reply = client.call(1, "job.wait", json!({"job": "target"}));
    assert_eq!(reply["result"], 42, "{reply}");
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    drop(server);
    let _ = fs::remove_dir_all(dir);
}
