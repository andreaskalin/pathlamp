//! Events over the socket: `events.subscribe` / `events.unsubscribe`
//! on a real main loop with a fake front end, and raw socket clients.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use codeless_command::Bus;
use codeless_core::Session;
use codeless_core::runtime::{Event, FrontEnd, Runtime};
use codeless_platform::ipc::Stream;
use codeless_rpc::Server;
use serde_json::{Value, json};

/// How long a "nothing arrives" check waits.
const QUIET: Duration = Duration::from_millis(300);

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

/// A session served on a socket: the bus the main loop publishes on,
/// the server, and the directory the socket lives in.
struct Fixture {
    bus: Bus,
    server: Server,
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        Fixture::build(name, true)
    }

    fn build(name: &str, events: bool) -> Fixture {
        let dir = PathBuf::from("/tmp").join(format!("cl-ev-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let session = Session::new();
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
            Server::bind_with_events(&path, sink, bus.clone())
        } else {
            Server::bind(&path, sink)
        }
        .unwrap();
        Fixture { bus, server, dir }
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

/// A client whose lines are read on a thread, so waits are bounded.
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

    fn send(&mut self, value: Value) {
        writeln!(self.writer, "{value}").unwrap();
    }

    fn next(&self) -> Value {
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(10))
            .expect("a line within 10 s");
        serde_json::from_str(&line).unwrap()
    }

    fn silent(&self) -> bool {
        self.lines.recv_timeout(QUIET).is_err()
    }

    fn call(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        self.next()
    }

    fn subscribe(&mut self, patterns: Value) {
        let reply = self.call(1, "events.subscribe", json!({"patterns": patterns}));
        assert_eq!(reply["result"], json!({}), "{reply}");
    }
}

fn fixture_path(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn open(client: &mut Client, id: u64) -> Value {
    client.call(
        id,
        "doc.open",
        json!({"path": fixture_path("markdown/prompt.md")}),
    )
}

#[test]
fn a_subscriber_gets_doc_opened_when_another_connection_opens() {
    let fx = Fixture::new("opened");
    let mut sub = fx.client();
    sub.subscribe(json!(["doc.*"]));
    let mut other = fx.client();
    open(&mut other, 7);
    let event = sub.next();
    assert_eq!(event["jsonrpc"], "2.0");
    assert_eq!(event["method"], "event");
    assert!(event.get("id").is_none());
    assert_eq!(event["params"]["name"], "doc.opened");
    assert_eq!(
        event["params"]["data"]["path"],
        fixture_path("markdown/prompt.md")
    );
    assert!(event["params"]["seq"].as_u64().is_some());
}

#[test]
fn a_nav_subscription_does_not_get_doc_events() {
    let fx = Fixture::new("nav");
    let mut sub = fx.client();
    sub.subscribe(json!(["nav.*"]));
    let mut other = fx.client();
    open(&mut other, 7);
    assert!(sub.silent());
    fx.bus.publish("nav.moved", json!({}));
    assert_eq!(sub.next()["params"]["name"], "nav.moved");
}

#[test]
fn unsubscribe_stops_the_notifications() {
    let fx = Fixture::new("unsub");
    let mut sub = fx.client();
    sub.subscribe(json!(["doc.*"]));
    let reply = sub.call(2, "events.unsubscribe", json!({}));
    assert_eq!(reply["result"], json!({}));
    let mut other = fx.client();
    open(&mut other, 7);
    assert!(sub.silent());
    assert_eq!(sub.call(3, "rpc.ping", json!({}))["result"], json!({}));
}

#[test]
fn unsubscribe_with_patterns_narrows_the_stream() {
    let fx = Fixture::new("narrow");
    let mut sub = fx.client();
    sub.subscribe(json!(["doc.*", "nav.*"]));
    sub.call(2, "events.unsubscribe", json!({"patterns": ["doc.*"]}));
    fx.bus.publish("doc.opened", json!({}));
    fx.bus.publish("nav.moved", json!({}));
    assert_eq!(sub.next()["params"]["name"], "nav.moved");
    assert!(sub.silent());
}

#[test]
fn a_pattern_unsubscribed_and_subscribed_again_forwards_the_next_event_once() {
    let fx = Fixture::new("again");
    let mut sub = fx.client();
    sub.subscribe(json!(["a.*"]));
    let reply = sub.call(2, "events.unsubscribe", json!({"patterns": ["a.*"]}));
    assert_eq!(reply["result"], json!({}), "{reply}");
    sub.subscribe(json!(["a.*"]));
    fx.bus.publish("a.b", json!({}));
    assert_eq!(sub.next()["params"]["name"], "a.b");
    assert!(sub.silent());
}

#[test]
fn closing_the_subscriber_does_not_trouble_the_server() {
    let fx = Fixture::new("closed");
    let mut sub = fx.client();
    sub.subscribe(json!(["*"]));
    drop(sub);
    let mut other = fx.client();
    open(&mut other, 7);
    fx.bus.publish("doc.reloaded", json!({}));
    let mut fresh = fx.client();
    assert_eq!(fresh.call(1, "rpc.ping", json!({}))["result"], json!({}));
}

#[test]
fn seq_values_are_the_buses_and_expose_gaps() {
    let fx = Fixture::new("seq");
    fx.bus.publish("doc.opened", json!({}));
    let mut sub = fx.client();
    sub.subscribe(json!(["doc.*"]));
    fx.bus.publish("doc.opened", json!({}));
    fx.bus.publish("doc.closed", json!({}));
    let first = sub.next()["params"]["seq"].as_u64().unwrap();
    let second = sub.next()["params"]["seq"].as_u64().unwrap();
    assert_eq!(second, first + 1);
    assert!(
        first > codeless_command::FIRST_SEQ,
        "the earlier event left a gap"
    );
}

#[test]
fn a_subscriber_that_never_reads_does_not_delay_another_connection() {
    let fx = Fixture::new("slow");
    let mut sub = fx.client();
    sub.subscribe(json!(["*"]));
    // Far more than a socket buffer holds; the subscriber reads nothing
    // from its channel until the end.
    let big = "x".repeat(64 * 1024);
    for _ in 0..256 {
        fx.bus.publish("doc.reloaded", json!({"pad": big}));
    }
    let mut other = fx.client();
    assert_eq!(other.call(1, "rpc.ping", json!({}))["result"], json!({}));
    open(&mut other, 2);
}

#[test]
fn subscribing_by_notification_streams_without_a_reply() {
    let fx = Fixture::new("notify");
    let mut sub = fx.client();
    sub.send(
        json!({"jsonrpc": "2.0", "method": "events.subscribe", "params": {"patterns": ["a.*"]}}),
    );
    // The ping reply proves the subscribe line was handled first.
    assert_eq!(sub.call(1, "rpc.ping", json!({}))["id"], 1);
    fx.bus.publish("a.b", json!({}));
    assert_eq!(sub.next()["params"]["name"], "a.b");
}

#[test]
fn bad_params_are_32602_and_the_connection_survives() {
    let fx = Fixture::new("bad");
    let mut c = fx.client();
    for params in [
        json!({}),
        json!({"patterns": "doc.*"}),
        json!({"patterns": [1]}),
    ] {
        let reply = c.call(1, "events.subscribe", params);
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
    }
    let reply = c.call(2, "events.unsubscribe", json!({"patterns": 5}));
    assert_eq!(reply["error"]["code"], -32602);
    assert_eq!(c.call(3, "rpc.ping", json!({}))["result"], json!({}));
}

#[test]
fn a_server_bound_without_events_answers_1004() {
    let fx = Fixture::build("nobus", false);
    let mut c = fx.client();
    let reply = c.call(1, "events.subscribe", json!({"patterns": ["doc.*"]}));
    assert_eq!(reply["error"]["code"], 1004, "{reply}");
}
