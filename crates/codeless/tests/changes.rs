//! `user.changes` as a black box: `codeless serve --headless` in a
//! throwaway project, driven by `codeless ctl`, with a second connection
//! subscribed to `user.changed`. The system's tree watcher; nothing
//! sleeps past a fixed time: each step waits on a predicate (the feed's
//! `scanning`, an event for a path), the timeout only bounds a failure.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);
const SESSION: &str = "changes";

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A private directory with `run` (the runtime directory) and
/// `project` (a project root, with a `.git` directory and two files);
/// removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-changes-ctl-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("run")).unwrap();
        fs::create_dir_all(dir.join("project/.git")).unwrap();
        let scratch = Scratch(fs::canonicalize(dir).unwrap());
        scratch.write("b.txt", "b\n");
        scratch.write("c.txt", "c\n");
        scratch
    }

    fn runtime(&self) -> PathBuf {
        self.0.join("run")
    }

    fn project(&self) -> PathBuf {
        self.0.join("project")
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.project().join(file), text).unwrap();
    }

    fn path(&self, file: &str) -> String {
        self.project().join(file).to_string_lossy().into_owned()
    }

    /// `codeless ctl ARGS` against this runtime directory; the result.
    fn ctl(&self, args: &[&str]) -> Value {
        let output = common::codeless()
            .arg("ctl")
            .args(["--session", SESSION])
            .args(args)
            .env("XDG_RUNTIME_DIR", self.runtime())
            .env_remove("CODELESS_SOCKET")
            .current_dir(self.project())
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{args:?}: {e}: {:?}", output.stdout))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `serve --headless` in the project, killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch) -> Server {
        let child = common::codeless()
            .args([
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "100x30",
            ])
            .env("XDG_RUNTIME_DIR", scratch.runtime())
            .current_dir(scratch.project())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = socket(scratch);
        until("the socket to accept connections", || {
            assert!(
                server.0.try_wait().unwrap().is_none(),
                "the server exited early"
            );
            Stream::connect(&socket).ok()
        });
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn socket(scratch: &Scratch) -> PathBuf {
    scratch
        .runtime()
        .join("codeless")
        .join(format!("{SESSION}.sock"))
}

/// A connection subscribed to `user.changed`; its events' data arrive
/// on the receiver, read on a thread of their own.
fn subscribe(socket: &Path) -> Receiver<Value> {
    let mut writer = Stream::connect(socket).unwrap();
    let mut reader = BufReader::new(writer.try_clone().unwrap());
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "events.subscribe",
        "params": {"patterns": ["user.changed"]}
    });
    writeln!(writer, "{request}").unwrap();
    writer.flush().unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let response: Value = serde_json::from_str(&line).unwrap();
    assert!(response.get("error").is_none(), "{response}");
    let (events, received) = mpsc::channel();
    std::thread::spawn(move || {
        // Keeps the connection open while it reads.
        let _writer = writer;
        let mut line = String::new();
        while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
            let event: Value = serde_json::from_str(&line).unwrap();
            line.clear();
            if event["params"]["name"] == "user.changed"
                && events.send(event["params"]["data"].clone()).is_err()
            {
                return;
            }
        }
    });
    received
}

/// The next `user.changed` event's data.
fn next_event(events: &Receiver<Value>, what: &str) -> Value {
    events
        .recv_timeout(TIMEOUT)
        .unwrap_or_else(|_| panic!("timed out waiting for the event of {what}"))
}

/// Starts the feed with `ctl` and waits until its walk has ended.
fn start(scratch: &Scratch) {
    let started = scratch.ctl(&["user.changes", "state=start"]);
    assert_eq!(started["watching"], true, "{started}");
    until("the walk to end", || {
        let listed = scratch.ctl(&["user.changes"]);
        (listed["scanning"] == false).then_some(())
    });
}

#[test]
fn two_files_modified_are_listed_most_recent_first_in_the_current_results_document() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let events = subscribe(&socket(&scratch));
    start(&scratch);
    let (b, c) = (scratch.path("b.txt"), scratch.path("c.txt"));
    scratch.write("b.txt", "b changed\n");
    assert_eq!(next_event(&events, "b.txt")["path"], b);
    scratch.write("c.txt", "c changed\n");
    assert_eq!(next_event(&events, "c.txt")["path"], c);

    let listed = scratch.ctl(&["user.changes"]);
    assert_eq!(listed["watching"], true, "{listed}");
    assert_eq!(listed["scanning"], false, "{listed}");
    assert_eq!(
        listed["entries"],
        json!([
            {"path": c, "kind": "modified", "line": 1},
            {"path": b, "kind": "modified", "line": 1},
        ]),
        "{listed}"
    );
    let info = scratch.ctl(&["doc.info"]);
    assert_eq!(info["path"], "results:user.changes", "{info}");
    let shown = scratch.ctl(&["doc.text"])["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let shown: Vec<&str> = shown.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(shown.len(), 2, "one line per entry: {shown:?}");
    let targets: Vec<Value> = scratch.ctl(&["doc.blocks"])["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["spans"][0]["link"]["target"].clone())
        .collect();
    assert_eq!(targets, [json!(format!("{c}:1")), json!(format!("{b}:1"))]);

    let history = scratch.ctl(&["nav.history"]);
    let again = scratch.ctl(&["user.changes"]);
    assert_eq!(again["entries"], listed["entries"]);
    assert_eq!(
        scratch.ctl(&["nav.history"])["entries"],
        history["entries"],
        "the refresh is no history entry"
    );
    assert_eq!(scratch.ctl(&["doc.info"])["path"], "results:user.changes");
}

#[test]
fn a_write_is_one_modified_event_with_line_1_and_a_deletion_removed_with_no_line() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let events = subscribe(&socket(&scratch));
    start(&scratch);
    let b = scratch.path("b.txt");
    scratch.write("b.txt", "b changed\n");
    assert_eq!(
        next_event(&events, "the write"),
        json!({"path": b, "kind": "modified", "line": 1})
    );
    fs::remove_file(&b).unwrap();
    assert_eq!(
        next_event(&events, "the deletion"),
        json!({"path": b, "kind": "removed"})
    );
    // A sentinel written last: its event comes after any other of the
    // two changes, so there was exactly one each.
    let c = scratch.path("c.txt");
    scratch.write("c.txt", "sentinel\n");
    assert_eq!(next_event(&events, "the sentinel")["path"], c);
}

#[test]
fn before_start_a_write_makes_no_event_and_the_list_is_not_watching() {
    let scratch = Scratch::new();
    let _server = Server::start(&scratch);
    let events = subscribe(&socket(&scratch));
    scratch.write("b.txt", "b changed\n");
    let listed = scratch.ctl(&["user.changes"]);
    assert_eq!(listed["watching"], false, "{listed}");
    assert_eq!(listed["entries"], json!([]), "{listed}");
    // Started now: the sentinel's event is the first there is.
    start(&scratch);
    let c = scratch.path("c.txt");
    scratch.write("c.txt", "sentinel\n");
    assert_eq!(next_event(&events, "the sentinel")["path"], c);
}
