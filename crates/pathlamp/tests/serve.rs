//! `pathlamp serve --headless`, as a black box: the real binary with
//! its socket in a private runtime directory, spoken to by a raw client.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::{Listener, Stream};
use pathlamp_platform::signals::{self, Signal};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::yield_now();
    }
}

/// A private runtime directory, removed on drop.
struct RuntimeDir(tempfile::TempDir);

impl RuntimeDir {
    fn new() -> RuntimeDir {
        let dir = common::scratch("cl-srv-", "/pathlamp/t1.sock");
        RuntimeDir(dir)
    }

    fn socket(&self, session: &str) -> PathBuf {
        self.0
            .path()
            .join("pathlamp")
            .join(format!("{session}.sock"))
    }
}

/// A running `serve --headless`, killed on drop if still running.
struct Server {
    child: Child,
    socket: PathBuf,
}

impl Server {
    fn start(runtime: &RuntimeDir, session: &str, size: &str) -> Server {
        let stderr = runtime.0.path().join(format!("{session}.stderr"));
        let child = command(
            runtime,
            &["--headless", "--session", session, "--size", size],
        )
        .stdin(Stdio::null())
        .stderr(common::stderr_to(&stderr))
        .spawn()
        .unwrap();
        let socket = runtime.socket(session);
        let mut server = Server { child, socket };
        let path = server.socket.clone();
        until("the socket to accept connections", || {
            common::assert_running(&mut server.child, &path, &stderr);
            Stream::connect(&path).ok()
        });
        server
    }

    fn connect(&self) -> Client {
        let stream = Stream::connect(&self.socket).unwrap();
        Client {
            reader: BufReader::new(stream.try_clone().unwrap()),
            writer: stream,
            next: 1,
        }
    }

    fn wait(&mut self) -> ExitStatus {
        until("the server to exit", || self.child.try_wait().unwrap())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if self.child.try_wait().unwrap().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn command(runtime: &RuntimeDir, args: &[&str]) -> Command {
    let mut command = common::pathlamp();
    command
        .arg("serve")
        .args(args)
        .env("XDG_RUNTIME_DIR", runtime.0.path())
        .current_dir(repo_root())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
}

/// A raw JSON-RPC client: one request line out, one response line in.
struct Client {
    reader: BufReader<Stream>,
    writer: Stream,
    next: u64,
}

impl Client {
    fn send(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next;
        self.next += 1;
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.writer, "{request}").unwrap();
        self.writer.flush().unwrap();
        id
    }

    fn receive(&mut self) -> Value {
        self.receive_or_end()
            .expect("a response line, not end of file")
    }

    /// The next line, or `None` at end of file.
    fn receive_or_end(&mut self) -> Option<Value> {
        let mut line = String::new();
        if self.reader.read_line(&mut line).unwrap() == 0 {
            return None;
        }
        Some(serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line:?}")))
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params);
        let response = self.receive();
        assert_eq!(response["id"], id, "{response}");
        response
    }

    /// The result of a call that must succeed.
    fn result(&mut self, method: &str, params: Value) -> Value {
        let response = self.call(method, params);
        assert!(response.get("error").is_none(), "{method}: {response}");
        response["result"].clone()
    }
}

#[test]
fn a_headless_server_answers_rpc_ping_on_its_socket() {
    let runtime = RuntimeDir::new();
    let server = Server::start(&runtime, "t1", "100x30");
    let response = server.connect().call("rpc.ping", json!({}));
    assert!(response["result"].is_object(), "{response}");
    assert!(response.get("error").is_none(), "{response}");
}

/// Its status line is that of a screen nobody sees.
#[test]
fn a_settings_file_that_is_left_out_is_named_on_standard_error() {
    let runtime = RuntimeDir::new();
    let project = common::scratch("pl-srv-left-out-", "");
    let settings = project.path().join(".editorconfig");
    fs::write(&settings, vec![b'#'; (1 << 20) + 1]).unwrap();
    let file = project.path().join("a.md");
    fs::write(&file, "text\n").unwrap();
    let server = Server::start(&runtime, "t1", "100x30");
    let mut client = server.connect();
    for _ in 0..2 {
        client.result("doc.open", json!({ "path": file }));
    }
    let said = fs::read_to_string(runtime.0.path().join("t1.stderr")).unwrap();
    let named = said.matches(settings.to_str().unwrap()).count();
    assert_eq!(named, 1, "{said:?}");
}

/// Nobody sees its screen, so no formula is drawn for it, on whatever
/// terminal it was started: only the diagram is, which is text.
#[test]
fn a_headless_server_shows_the_source_of_a_formula_and_draws_none() {
    let runtime = RuntimeDir::new();
    let text =
        "$$\\frac{a}{b}$$\n\n```math\n\\sqrt{x}\n```\n\n```mermaid\nflowchart LR\n  A --> B\n```\n";
    let project = common::scratch("pl-srv-formula-", "");
    let file = project.path().join("a.md");
    fs::write(&file, text).unwrap();
    let server = Server::start(&runtime, "t1", "100x30");
    let mut client = server.connect();
    client.result("doc.open", json!({ "path": file }));
    let screen = until("the diagram to be drawn", || {
        let screen = client.result("view.render", json!({})).to_string();
        (!screen.contains("flowchart")).then_some(screen)
    });
    for source in ["frac{a}{b}", "sqrt{x}"] {
        assert!(screen.contains(source), "{screen}");
    }
    let jobs = client.result("job.list", json!({}));
    assert_eq!(jobs.to_string().matches("doc.draw").count(), 1, "{jobs}");
}

#[test]
fn sigterm_ends_the_server_with_status_0_and_removes_the_socket() {
    let runtime = RuntimeDir::new();
    let mut server = Server::start(&runtime, "t1", "100x30");
    signals::send(server.child.id(), Signal::Term).unwrap();
    let status = server.wait();
    assert_eq!(status.code(), Some(0));
    assert!(!server.socket.exists());
}

#[test]
fn sigterm_ends_the_server_whose_socket_file_was_replaced_and_leaves_the_replacement() {
    let runtime = RuntimeDir::new();
    let mut server = Server::start(&runtime, "t1", "100x30");
    // The socket accepts before the server has finished binding, which
    // ends by looking at the file; an answer means that it is over.
    server.connect().result("rpc.ping", json!({}));
    fs::rename(&server.socket, server.socket.with_extension("moved")).unwrap();
    let other = Listener::bind(&server.socket).unwrap();
    signals::send(server.child.id(), Signal::Term).unwrap();
    let status = server.wait();
    assert_eq!(status.code(), Some(0));
    assert!(server.socket.exists(), "the file that replaced it stays");
    let _client = Stream::connect(&server.socket).unwrap();
    other.accept().unwrap();
}

#[test]
fn session_close_is_answered_then_the_server_exits_0_and_removes_the_socket() {
    let runtime = RuntimeDir::new();
    let mut server = Server::start(&runtime, "t1", "100x30");
    let response = server.connect().call("session.close", json!({}));
    assert!(response.get("error").is_none(), "{response}");
    assert_eq!(server.wait().code(), Some(0));
    assert!(!server.socket.exists());
}

/// Requests in flight on other connections when `session.close` runs
/// race it: a connection thread may not have read its line, or handed
/// it to the loop, before the loop ends. Those were never accepted and
/// end in end of file. One the loop did accept is answered before the
/// server exits (shown deterministically by
/// `shutdown_writes_the_response_owed_before_it_returns` in
/// pathlamp-rpc, and here by `session.close`'s own response). What a
/// client sees is therefore its own response or a clean end of file,
/// never another response, an error or a torn line.
#[test]
fn requests_in_flight_at_session_close_get_their_response_or_end_of_file() {
    let runtime = RuntimeDir::new();
    let mut server = Server::start(&runtime, "t1", "100x30");
    // Several connections, each with a request in flight at once.
    let mut clients: Vec<_> = (0..8).map(|_| server.connect()).collect();
    let ids: Vec<_> = clients
        .iter_mut()
        .map(|client| client.send("rpc.ping", json!({})))
        .collect();
    let mut closer = server.connect();
    let closed = closer.call("session.close", json!({}));
    assert!(closed.get("error").is_none(), "{closed}");
    for (client, id) in clients.iter_mut().zip(ids) {
        if let Some(response) = client.receive_or_end() {
            assert_eq!(response["id"], id, "{response}");
            assert!(response["result"].is_object(), "{response}");
            assert_eq!(client.receive_or_end(), None);
        }
    }
    assert_eq!(server.wait().code(), Some(0));
}

#[test]
fn serving_without_a_size_is_a_usage_error() {
    let runtime = RuntimeDir::new();
    let output = command(&runtime, &["--headless", "--session", "t1"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--size"), "{stderr}");
    assert!(!runtime.socket("t1").exists());
}

#[test]
fn serving_without_headless_or_with_a_bad_size_is_a_usage_error() {
    let runtime = RuntimeDir::new();
    for args in [
        &["--session", "t1", "--size", "80x24"][..],
        &["--headless", "--size", "80"],
        &["--headless", "--size", "0x24"],
    ] {
        let output = command(&runtime, args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn a_second_server_on_the_same_session_is_refused() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1", "100x30");
    let output = command(
        &runtime,
        &["--headless", "--session", "t1", "--size", "80x24"],
    )
    .output()
    .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("already running"), "{stderr}");
}

#[test]
fn after_sigkill_the_next_start_replaces_the_stale_socket() {
    let runtime = RuntimeDir::new();
    let mut first = Server::start(&runtime, "t1", "100x30");
    first.child.kill().unwrap();
    first.child.wait().unwrap();
    assert!(first.socket.exists());
    let second = Server::start(&runtime, "t1", "100x30");
    let response = second.connect().call("rpc.ping", json!({}));
    assert!(response["result"].is_object(), "{response}");
}

#[test]
fn the_virtual_client_has_the_size_given_and_view_resize_changes_it() {
    let runtime = RuntimeDir::new();
    let server = Server::start(&runtime, "t1", "100x30");
    let mut client = server.connect();
    let info = client.result("view.info", json!({}));
    assert_eq!(info["size"], json!({"cols": 100, "rows": 30}));
    client.result("view.resize", json!({"width": 80, "height": 24}));
    let info = client.result("view.info", json!({}));
    assert_eq!(info["size"], json!({"cols": 80, "rows": 24}));
    let render = client.result("view.render", json!({}));
    assert_eq!(render["lines"].as_array().unwrap().len(), 24);
}

#[test]
fn view_render_shows_the_document_after_doc_open() {
    let runtime = RuntimeDir::new();
    let server = Server::start(&runtime, "t1", "100x30");
    let mut client = server.connect();
    client.result("doc.open", json!({"path": "fixtures/markdown/blocks.md"}));
    let render = client.result("view.render", json!({}));
    assert_eq!(render["lines"][1], "# ATX heading", "{render}");
}

#[test]
fn view_resize_under_pathlamp_run_is_1006() {
    let output = common::pathlamp()
        .args(["run", "view.resize", "width=80", "height=24"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1006);
    assert_eq!(error["data"]["kind"], "view.no_client");
}

#[test]
fn a_subscriber_gets_doc_opened_when_another_connection_opens_a_document() {
    let runtime = RuntimeDir::new();
    let server = Server::start(&runtime, "t1", "100x30");
    let mut subscriber = server.connect();
    subscriber.result("events.subscribe", json!({"patterns": ["doc.*"]}));
    let mut other = server.connect();
    other.result("doc.open", json!({"path": "fixtures/markdown/blocks.md"}));
    let event = subscriber.receive();
    assert_eq!(event["method"], "event", "{event}");
    assert_eq!(event["params"]["name"], "doc.opened", "{event}");
}

#[test]
fn an_over_long_line_on_the_socket_gets_request_too_large_and_the_connection_lives() {
    let runtime = RuntimeDir::new();
    let server = Server::start(&runtime, "t1", "100x30");
    let mut client = server.connect();
    let limit = pathlamp_command::MAX_REQUEST_LINE;
    client.writer.write_all(&vec![b'x'; limit + 1]).unwrap();
    client.writer.write_all(b"\n").unwrap();
    let error = client.receive();
    assert_eq!(error["id"], Value::Null, "{error}");
    assert_eq!(error["error"]["code"], -32600);
    assert_eq!(error["error"]["data"]["kind"], "rpc.request_too_large");
    let response = client.call("rpc.ping", json!({}));
    assert!(response["result"].is_object(), "{response}");
}

/// A client subscribed to `*` that never reads, while far more events
/// are published than any queue on the path can hold. The server stays
/// responsive, and the stalled client, once it reads, gets only what
/// the bounded queues and the socket buffer held, then a gap in `seq`.
#[test]
fn a_stalled_subscriber_does_not_make_the_server_queue_events_past_the_bound() {
    const FLOOD: u64 = 6_000;
    let runtime = RuntimeDir::new();
    let server = Server::start(&runtime, "t1", "100x30");
    let mut stalled = server.connect();
    stalled.result("events.subscribe", json!({"patterns": ["*"]}));
    let mut worker = server.connect();
    let path = repo_root().join("README.md");
    let path = path.to_str().unwrap();
    for _ in 0..FLOOD {
        worker.send("doc.open", json!({"path": path}));
        let response = worker.receive();
        assert!(response.get("error").is_none(), "{response}");
    }
    // Publishing never waited for the stalled reader.
    let response = server.connect().call("rpc.ping", json!({}));
    assert!(response["result"].is_object(), "{response}");

    // Now read what was kept, until the stream is quiet.
    let (lines, received) = std::sync::mpsc::channel();
    let mut reader = stalled.reader;
    std::thread::spawn(move || {
        let mut line = String::new();
        while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
            let event: Value = serde_json::from_str(&line).unwrap();
            line.clear();
            if lines
                .send(event["params"]["seq"].as_u64().unwrap())
                .is_err()
            {
                return;
            }
        }
    });
    let mut seqs = Vec::new();
    while let Ok(seq) = received.recv_timeout(Duration::from_millis(500)) {
        seqs.push(seq);
    }
    assert_eq!(
        seqs.first(),
        Some(&1),
        "the oldest events are the ones kept"
    );
    // Bus queue, the event in the forwarder's hand and the kernel
    // buffers hold far less than the flood.
    assert!(
        (seqs.len() as u64) < FLOOD / 2,
        "{} of {FLOOD} events kept",
        seqs.len()
    );
    // Reading made room: the next event arrives after a gap in `seq`.
    let last = *seqs.last().unwrap();
    let response = worker.call("doc.open", json!({"path": path}));
    assert!(response.get("error").is_none(), "{response}");
    let next = received
        .recv_timeout(TIMEOUT)
        .expect("an event after the gap");
    assert!(next > last + 1, "seq {next} follows {last} without a gap");
}

/// `pathlamp ctl ARGS` against this runtime directory.
fn ctl(runtime: &RuntimeDir, args: &[&str]) -> Value {
    let output = common::pathlamp()
        .arg("ctl")
        .args(args)
        .env("XDG_RUNTIME_DIR", runtime.0.path())
        .env_remove("PATHLAMP_SOCKET")
        .current_dir(repo_root())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Across processes the window between probe and bind is too small to
/// be hit reliably; the deterministic proof is the forced interleaving
/// in pathlamp-platform's `tests/ipc.rs`. This shows the whole path:
/// the one refused says so and exits, the other is the one reached.
#[test]
fn two_servers_started_at_once_from_a_stale_socket_end_with_one_serving_and_the_other_refused() {
    let runtime = RuntimeDir::new();
    let mut first = Server::start(&runtime, "t1", "100x30");
    first.child.kill().unwrap();
    first.child.wait().unwrap();
    assert!(first.socket.exists());

    // Killed on drop, should neither exit.
    let start = || Server {
        child: command(
            &runtime,
            &["--headless", "--session", "t1", "--size", "100x30"],
        )
        .stdin(Stdio::null())
        .spawn()
        .unwrap(),
        socket: runtime.socket("t1"),
    };
    let mut starters = vec![start(), start()];
    let index = until("one of the two servers to exit", || {
        starters
            .iter_mut()
            .position(|server| server.child.try_wait().unwrap().is_some())
    });
    let mut refused = starters.remove(index);
    let status = refused.wait();
    let mut serving = starters.remove(0);
    let mut stderr = String::new();
    refused
        .child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert_eq!(status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("already running"), "{stderr}");

    let info = ctl(&runtime, &["--session", "t1", "session.info"]);
    assert!(info.is_object(), "{info}");
    // The one reached is the one still running: closing it ends it.
    ctl(&runtime, &["--session", "t1", "session.close"]);
    assert_eq!(serving.wait().code(), Some(0));
}

#[test]
fn the_lock_file_beside_the_sockets_is_not_listed_as_a_session() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime, "t1", "100x30");
    let lock = runtime.0.path().join("pathlamp").join(".lock");
    assert!(lock.is_file(), "{} is there", lock.display());
    let result = ctl(&runtime, &["--session", "t1", "session.list"]);
    let names: Vec<&str> = result["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["t1"], "{result}");
}

/// The first match is found at once, and to look for the others on the
/// screen takes hours: at each character `name.*zzz` reads to the end of the
/// line. A server that waited for them would not answer again.
#[test]
fn a_search_that_takes_hours_does_not_hold_the_server() {
    let runtime = RuntimeDir::new();
    let file = runtime.0.path().join("line.txt");
    fs::write(&file, format!("q{}", "name v ".repeat(150_000))).unwrap();
    let mut server = Server::start(&runtime, "t1", "80x24");
    let mut client = server.connect();
    let (answered, answers) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for (method, params) in [
            ("doc.open", json!({ "path": file })),
            (
                "search.start",
                json!({ "pattern": "^q|name.*zzz|", "mode": "regex" }),
            ),
            ("session.info", json!({})),
            ("session.close", json!({})),
        ] {
            answered.send((method, client.call(method, params))).ok();
        }
    });
    for wanted in ["doc.open", "search.start", "session.info", "session.close"] {
        let (method, response) = answers
            .recv_timeout(TIMEOUT)
            .unwrap_or_else(|_| panic!("{wanted} was not answered"));
        assert_eq!(method, wanted);
        assert!(response["error"].is_null(), "{method}: {response}");
    }
    // Nor does the worker that looks still.
    assert!(server.wait().success());
}
