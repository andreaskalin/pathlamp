//! The socket server: one response line per request line, batches,
//! malformed input, one server per session name, stale sockets, path
//! limits, and parallel connections. Lines reach either a stub sink or a
//! real main loop with a fake front end.

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::runtime::{Event, FrontEnd, Runtime};
use pathlamp_platform::dirs;
use pathlamp_platform::ipc::{self, Listener, Stream};
use pathlamp_rpc::{Error, Server, socket_path_in};
use serde_json::{Value, json};

/// A fresh directory standing in for `$XDG_RUNTIME_DIR`, short enough
/// for socket paths.
fn runtime_dir(name: &str) -> (tempfile::TempDir, PathBuf) {
    let handle = tempfile::Builder::new()
        .prefix(&format!("cl-rpc-{name}-"))
        .tempdir()
        .unwrap();
    let dir = handle.path().to_owned();
    (handle, dir)
}

/// The environment with only `XDG_RUNTIME_DIR` set, to `dir`.
fn xdg(dir: &Path) -> impl Fn(&str) -> Option<OsString> + '_ {
    move |name| (name == "XDG_RUNTIME_DIR").then(|| dir.as_os_str().to_owned())
}

/// The length of a macOS runner's temporary directory, as `cargo xtask
/// ci` makes it: `/var/folders/xx/<29>/T` (47 bytes, `TMPDIR` is not
/// resolved) and `/xt-<8>` (12 bytes), rounded up. A socket path must
/// fit under it: macOS allows 103 bytes.
const MACOS_TEMP_LEN: usize = 60;

/// The socket path for `session` with `XDG_RUNTIME_DIR` set to `dir`,
/// which must be short enough for a socket path on a macOS runner.
fn socket(dir: &Path, session: &str) -> PathBuf {
    let path = socket_path_in(&dirs::runtime_dir_in(xdg(dir)).unwrap(), session).unwrap();
    let own = path.as_os_str().len() - dir.parent().unwrap().as_os_str().len();
    assert!(
        MACOS_TEMP_LEN + own <= 103,
        "{path:?} is too long for a socket on macOS: {} bytes",
        MACOS_TEMP_LEN + own
    );
    path
}

/// Answers every line with `echo:` and the line.
fn echo(line: String, reply: Sender<String>) -> bool {
    reply.send(format!("echo:{line}")).is_ok()
}

/// A client connection: writes lines, reads response lines.
struct Client {
    writer: Stream,
    reader: BufReader<Stream>,
}

impl Client {
    fn connect(path: &Path) -> Client {
        let writer = Stream::connect(path).unwrap();
        let reader = BufReader::new(writer.try_clone().unwrap());
        Client { writer, reader }
    }

    fn send(&mut self, line: &str) {
        self.writer.write_all(line.as_bytes()).unwrap();
        self.writer.write_all(b"\n").unwrap();
    }

    fn line(&mut self) -> String {
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        line
    }

    fn json(&mut self) -> Value {
        serde_json::from_str(&self.line()).unwrap()
    }

    /// Everything the server writes until it closes, after this client
    /// stops writing.
    fn rest(mut self) -> String {
        self.writer.shutdown_write().unwrap();
        let mut rest = String::new();
        self.reader.read_to_string(&mut rest).unwrap();
        rest
    }
}

/// A front end that shows nothing.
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

/// A main loop on its own thread, until `session.close`; returns the
/// sink that hands it lines.
fn main_loop() -> impl Fn(String, Sender<String>) -> bool + Send + Sync + 'static {
    let (senders, sender) = mpsc::channel();
    thread::spawn(move || {
        let runtime = Runtime::new(Session::new(), Blind, ());
        senders.send(runtime.sender()).unwrap();
        runtime.run().unwrap();
    });
    let sender: Sender<Event<()>> = sender.recv().unwrap();
    move |line, reply| sender.send(Event::Line { line, reply }).is_ok()
}

fn ping(id: u64) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "rpc.ping"}).to_string()
}

#[test]
fn one_request_line_gets_exactly_one_response_line() {
    let (_tmp, dir) = runtime_dir("one");
    let server = Server::bind(&socket(&dir, "one"), echo).unwrap();
    let mut client = Client::connect(&server.path());
    client.send(r#"{"jsonrpc":"2.0","id":1,"method":"rpc.ping"}"#);
    assert_eq!(
        client.line(),
        "echo:{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"rpc.ping\"}\n"
    );
    assert_eq!(client.rest(), "");
    drop(server);
}

#[test]
fn blank_lines_and_notifications_get_no_response_line() {
    let (_tmp, dir) = runtime_dir("quiet");
    let server = Server::bind(&socket(&dir, "quiet"), main_loop()).unwrap();
    let mut client = Client::connect(&server.path());
    client.send("");
    client.send("  \r");
    client.send(r#"{"jsonrpc":"2.0","method":"rpc.ping"}"#);
    client.send(&ping(7));
    assert_eq!(client.json()["id"], 7);
    assert_eq!(client.rest(), "");
}

#[test]
fn a_request_through_the_main_loop_gets_its_result() {
    let (_tmp, dir) = runtime_dir("loop");
    let server = Server::bind(&socket(&dir, "loop"), main_loop()).unwrap();
    let mut client = Client::connect(&server.path());
    client.send(&ping(1));
    let response = client.json();
    assert_eq!(response["id"], 1);
    assert!(response.get("result").is_some(), "{response}");
}

#[test]
fn a_batch_line_gets_one_batch_response_line_in_order() {
    let (_tmp, dir) = runtime_dir("batch");
    let server = Server::bind(&socket(&dir, "batch"), main_loop()).unwrap();
    let mut client = Client::connect(&server.path());
    client.send(&format!("[{},{},{}]", ping(3), ping(1), ping(2)));
    let ids: Vec<Value> = client
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].clone())
        .collect();
    assert_eq!(ids, [json!(3), json!(1), json!(2)]);
    assert_eq!(client.rest(), "");
}

#[test]
fn invalid_json_gets_a_parse_error_and_the_connection_keeps_serving() {
    let (_tmp, dir) = runtime_dir("parse");
    let server = Server::bind(&socket(&dir, "parse"), main_loop()).unwrap();
    let mut client = Client::connect(&server.path());
    client.send("{not json");
    let error = client.json();
    assert_eq!(error["error"]["code"], -32700, "{error}");
    assert_eq!(error["id"], Value::Null);
    client.writer.write_all(b"\xff\xfe\n").unwrap();
    assert_eq!(client.json()["error"]["code"], -32700);
    client.send(&ping(2));
    assert_eq!(client.json()["id"], 2);
}

#[test]
fn a_second_server_for_the_same_session_fails_and_the_first_keeps_serving() {
    let (_tmp, dir) = runtime_dir("twice");
    let path = socket(&dir, "twice");
    let first = Server::bind(&path, echo).unwrap();
    let error = Server::bind(&path, echo).err().unwrap();
    assert!(matches!(error, Error::AlreadyRunning { .. }), "{error:?}");
    assert!(
        error.to_string().contains("session already running"),
        "{error}"
    );
    assert!(
        error.to_string().contains(&*path.to_string_lossy()),
        "{error}"
    );
    let mut client = Client::connect(&path);
    client.send("x");
    assert_eq!(client.line(), "echo:x\n");
    drop(first);
}

#[test]
fn a_server_replaces_the_socket_of_one_killed_without_cleanup() {
    let (_tmp, dir) = runtime_dir("stale");
    let path = socket(&dir, "stale");
    // What a killed server leaves: a socket file nobody listens on. A
    // second link to a socket outlives the listener, which removes only
    // its own path.
    let killed = ipc::Listener::bind(&dir.join("killed.sock")).unwrap();
    fs::hard_link(killed.path(), &path).unwrap();
    drop(killed);
    assert!(path.exists());
    let server = Server::bind(&path, echo).unwrap();
    let mut client = Client::connect(&path);
    client.send("x");
    assert_eq!(client.line(), "echo:x\n");
    drop(server);
}

#[test]
fn stopping_the_server_removes_its_socket_file() {
    let (_tmp, dir) = runtime_dir("stop");
    let path = socket(&dir, "stop");
    let server = Server::bind(&path, echo).unwrap();
    assert!(path.exists());
    drop(server);
    assert!(!path.exists());
}

#[test]
fn a_session_name_that_makes_the_path_too_long_fails_naming_the_path() {
    let (_tmp, dir) = runtime_dir("long");
    let runtime = dirs::runtime_dir_in(xdg(&dir)).unwrap();
    let fixed = runtime.join(".sock").as_os_str().len();
    let name = "n".repeat(ipc::max_path_len() + 1 - fixed);
    let path = socket_path_in(&runtime, &name).unwrap();
    assert_eq!(path.as_os_str().len(), ipc::max_path_len() + 1);

    let error = Server::bind(&path, echo).err().unwrap();
    assert!(matches!(error, Error::PathTooLong { .. }), "{error:?}");
    let message = error.to_string();
    assert!(message.contains(&*path.to_string_lossy()), "{message}");
    assert!(!path.exists());

    let fits = socket_path_in(&runtime, &name[1..]).unwrap();
    drop(Server::bind(&fits, echo).unwrap());
}

#[test]
fn session_names_that_are_not_a_plain_file_name_are_refused() {
    let (_tmp, dir) = runtime_dir("names");
    for name in ["", ".", "..", "a/b", "../up", "nul\0"] {
        let error = socket_path_in(&dir, name).err().unwrap();
        assert!(matches!(error, Error::InvalidName { .. }), "{name:?}");
    }
    assert_eq!(socket_path_in(&dir, "demo").unwrap(), dir.join("demo.sock"));
}

#[test]
fn ten_parallel_connections_each_get_their_own_responses_in_order() {
    let (_tmp, dir) = runtime_dir("ten");
    let server = Server::bind(&socket(&dir, "ten"), main_loop()).unwrap();
    let path = server.path().to_owned();
    let clients: Vec<_> = (0..10u64)
        .map(|n| {
            let path = path.clone();
            thread::spawn(move || {
                let mut client = Client::connect(&path);
                let ids: Vec<u64> = (0..20).map(|i| n * 100 + i).collect();
                for &id in &ids {
                    client.send(&ping(id));
                }
                let got: Vec<u64> = ids
                    .iter()
                    .map(|_| client.json()["id"].as_u64().unwrap())
                    .collect();
                assert_eq!(client.rest(), "");
                (ids, got)
            })
        })
        .collect();
    for client in clients {
        let (sent, got) = client.join().unwrap();
        assert_eq!(got, sent);
    }
}

#[test]
fn shutdown_writes_the_response_owed_before_it_returns() {
    let (_tmp, dir) = runtime_dir("owed");
    let path = socket(&dir, "owed");
    let (held, delivered) = mpsc::channel::<Sender<String>>();
    let held = std::sync::Mutex::new(held);
    let mut server = Server::bind(&path, move |_: String, reply: Sender<String>| {
        held.lock().unwrap().send(reply).is_ok()
    })
    .unwrap();
    let mut client = Client::connect(&path);
    client.send("ping");
    let reply = delivered.recv().unwrap();
    // A connection with nothing in flight must not hold shutdown up.
    let _idle = Client::connect(&path);

    let shutting_down = thread::spawn(move || {
        server.shutdown();
        server
    });
    reply.send("owed".to_owned()).unwrap();
    let server = shutting_down.join().unwrap();
    assert!(!path.exists());
    assert_eq!(client.line(), "owed\n");
    drop(server);
}

#[test]
fn shutdown_ends_the_connections_so_clients_read_end_of_file() {
    let (_tmp, dir) = runtime_dir("eof");
    let path = socket(&dir, "eof");
    let mut server = Server::bind(&path, echo).unwrap();
    let mut client = Client::connect(&path);
    client.send("a");
    assert_eq!(client.line(), "echo:a\n");
    server.shutdown();
    let mut rest = String::new();
    client.reader.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "");
}

#[test]
fn a_normal_shutdown_returns_true_and_removes_the_socket_file() {
    let (_tmp, dir) = runtime_dir("clean");
    let path = socket(&dir, "clean");
    let mut server = Server::bind(&path, echo).unwrap();
    assert!(path.exists());
    assert!(server.shutdown(), "every thread ended");
    assert!(!path.exists());
}

#[test]
fn shutdown_returns_when_the_socket_file_was_replaced_and_leaves_the_replacement_alone() {
    // Named short: the longest socket path of these tests.
    let (_tmp, dir) = runtime_dir("rep");
    let path = socket(&dir, "rep");
    let mut server = Server::bind(&path, echo).unwrap();
    // The file is renamed away and another listener binds the path.
    fs::rename(&path, dir.join("moved.sock")).unwrap();
    let other = Listener::bind(&path).unwrap();

    let (returned, answer) = mpsc::channel();
    let shutting_down = thread::spawn(move || {
        // The server is moved in, so a hang fails the test at the
        // wait below instead of hanging its drop.
        let _ = returned.send(server.shutdown());
    });
    let result = answer.recv_timeout(Duration::from_secs(10));
    assert!(result.is_ok(), "shutdown did not return: {result:?}");
    shutting_down.join().unwrap();

    assert!(path.exists(), "the file that replaced the socket stays");
    let _client = Stream::connect(&path).unwrap();
    other.accept().unwrap();
    drop(other);
}

const LIMIT: usize = pathlamp_command::MAX_REQUEST_LINE;

#[test]
fn a_line_over_the_limit_gets_request_too_large_and_the_next_request_is_answered() {
    let (_tmp, dir) = runtime_dir("big");
    let server = Server::bind(&socket(&dir, "big"), echo).unwrap();
    let mut client = Client::connect(&server.path());
    client.send(&"x".repeat(LIMIT + 1));
    let error = client.json();
    assert_eq!(error["id"], Value::Null, "{error}");
    assert_eq!(error["error"]["code"], -32600, "{error}");
    assert_eq!(error["error"]["data"]["kind"], "rpc.request_too_large");
    client.send("after");
    assert_eq!(client.line(), "echo:after\n");
}

#[test]
fn a_line_of_exactly_the_limit_is_delivered() {
    let (_tmp, dir) = runtime_dir("edge");
    let server = Server::bind(
        &socket(&dir, "edge"),
        |line: String, reply: Sender<String>| reply.send(format!("len:{}", line.len())).is_ok(),
    )
    .unwrap();
    let mut client = Client::connect(&server.path());
    client.send(&"x".repeat(LIMIT));
    assert_eq!(client.line(), format!("len:{LIMIT}\n"));
}
