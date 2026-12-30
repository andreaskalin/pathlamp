//! Every line on the socket is safe to write to a terminal
//! (term/socket-answers-escaped): the lines that this crate writes itself,
//! read raw from a real socket with a real main loop behind it.

use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use pathlamp_command::{Bus, CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_core::Session;
use pathlamp_core::jobs;
use pathlamp_core::runtime::{Event, FrontEnd, Runtime};
use pathlamp_platform::ipc::Stream;
use pathlamp_rpc::Server;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

/// DEL, a C1 control (CSI), a bidi override and a tag character.
const UNSAFE: [char; 4] = ['\u{7f}', '\u{9b}', '\u{202e}', '\u{e0041}'];

/// A text that holds each of [`UNSAFE`].
fn nasty() -> String {
    format!("a{}z", String::from_iter(UNSAFE))
}

#[derive(Deserialize, JsonSchema)]
struct SaysParams {
    /// What the job says.
    text: String,
    /// Whether it says it as its error.
    fail: bool,
}

/// `test.says text=T fail=B`: a job whose result, or error, holds `T`.
fn says(registry: &mut Registry) -> Result<(), RegisterError> {
    jobs::register(
        registry,
        CommandSpec::new(
            "test.says",
            Layer::Primitive,
            Stability::Internal,
            "Ends with its text.",
        ),
        |p: SaysParams| {
            Ok::<_, Error>(move |_: &jobs::Worker| {
                if p.fail {
                    let error = Error::internal("test.said", p.text.clone());
                    return Err(error.with_data("said", p.text.clone().into()));
                }
                Ok(json!({"said": p.text}))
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
    bus: Bus,
    server: Server,
    /// Last field: removed after the server is gone.
    _dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::Builder::new()
            .prefix("cl-esc-")
            .tempdir()
            .unwrap();
        let session = Session::with_extensions(&[says]);
        let bus = session.registry().bus().clone();
        let (senders, sender) = mpsc::channel();
        thread::spawn(move || {
            let runtime = Runtime::new(session, Blind, ());
            senders.send(runtime.sender()).unwrap();
            runtime.run().unwrap();
        });
        let sender: Sender<Event<()>> = sender.recv().unwrap();
        let sink = move |line, reply| sender.send(Event::Line { line, reply }).is_ok();
        let path = dir.path().join("s.sock");
        let server = Server::bind_with_events(&path, sink, bus.clone()).unwrap();
        Fixture {
            bus,
            server,
            _dir: dir,
        }
    }

    fn client(&self) -> Client {
        let writer = Stream::connect(&self.server.path()).unwrap();
        let mut reader = BufReader::new(writer.try_clone().unwrap());
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut line = Vec::new();
            while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                if tx.send(std::mem::take(&mut line)).is_err() {
                    return;
                }
            }
        });
        Client { writer, lines }
    }
}

struct Client {
    writer: Stream,
    /// Each line as its bytes came.
    lines: Receiver<Vec<u8>>,
}

impl Client {
    fn send(&mut self, id: Value, method: &str, params: Value) {
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.writer, "{request}").unwrap();
    }

    /// The next line, without its newline.
    fn line(&self) -> String {
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(10))
            .expect("a line within 10 s");
        let line = String::from_utf8(line).expect("a line of UTF-8");
        line.strip_suffix('\n').expect("a whole line").to_owned()
    }

    /// The next line, which has none of [`UNSAFE`] raw, as JSON.
    #[track_caller]
    fn safe(&self) -> Value {
        let line = self.line();
        assert!(!line.contains(UNSAFE), "{line:?}");
        serde_json::from_str(&line).unwrap()
    }

    /// The answer of `job.wait` for a `test.says` job, checked as [`safe`].
    ///
    /// [`safe`]: Client::safe
    #[track_caller]
    fn waited(&mut self, fail: bool) -> Value {
        let params = json!({"text": nasty(), "fail": fail});
        self.send(json!(1), "test.says", params);
        let started: Value = serde_json::from_str(&self.line()).unwrap();
        let job = started["result"]["job"].clone();
        assert!(job.is_string(), "{started}");
        self.send(json!(2), "job.wait", json!({ "job": job }));
        self.safe()
    }
}

#[test]
fn the_result_that_job_wait_answers_is_escaped() {
    let fx = Fixture::new();
    let answer = fx.client().waited(false);
    assert_eq!(answer["id"], 2);
    assert_eq!(answer["result"], json!({"said": nasty()}), "{answer}");
}

#[test]
fn the_error_that_job_wait_answers_is_escaped() {
    let fx = Fixture::new();
    let answer = fx.client().waited(true);
    assert_eq!(answer["id"], 2);
    assert_eq!(answer["error"]["message"], nasty(), "{answer}");
    assert_eq!(answer["error"]["data"]["said"], nasty(), "{answer}");
}

#[test]
fn an_events_data_is_escaped() {
    let fx = Fixture::new();
    let mut client = fx.client();
    client.send(json!(1), "events.subscribe", json!({"patterns": ["a.*"]}));
    assert_eq!(client.safe()["result"], json!({}));
    let data = json!({"said": nasty(), nasty(): 1});
    fx.bus.publish("a.b", data.clone());
    let event = client.safe();
    assert_eq!(event["params"]["name"], "a.b");
    assert_eq!(event["params"]["data"], data);
}

#[test]
fn a_subscribe_answer_that_repeats_the_id_is_escaped() {
    let fx = Fixture::new();
    let mut client = fx.client();
    let params = json!({"patterns": ["a.*"]});
    client.send(json!(nasty()), "events.subscribe", params);
    let answer = client.safe();
    assert_eq!(answer["id"], nasty());
    assert_eq!(answer["result"], json!({}), "{answer}");
}

#[test]
fn an_unsubscribe_answer_that_repeats_the_id_is_escaped() {
    let fx = Fixture::new();
    let mut client = fx.client();
    client.send(json!(nasty()), "events.unsubscribe", json!({}));
    let answer = client.safe();
    assert_eq!(answer["id"], nasty());
    assert_eq!(answer["result"], json!({}), "{answer}");
}
