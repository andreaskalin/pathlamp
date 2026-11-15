//! Reload on change, as a black box: the real binary serving headless,
//! a file opened and rewritten on disk, `ctl --stream events.subscribe`
//! watching for `doc.reloaded`. Timeouts are generous; the settle
//! window only bounds what must not happen.

mod common;

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);
const WAIT: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_millis(800);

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

/// A private runtime directory and a working directory for files,
/// removed on drop.
struct RuntimeDir {
    runtime: PathBuf,
    files: PathBuf,
}

impl RuntimeDir {
    fn new() -> RuntimeDir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let base = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "cl-reload-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        let runtime = base.join("run");
        let files = base.join("files");
        fs::create_dir_all(&runtime).unwrap();
        fs::create_dir_all(&files).unwrap();
        RuntimeDir { runtime, files }
    }

    fn socket(&self, session: &str) -> PathBuf {
        self.runtime
            .join("codeless")
            .join(format!("{session}.sock"))
    }

    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = common::codeless();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env_remove("CODELESS_SOCKET")
            .current_dir(repo_root());
        command
    }

    fn ctl(&self, args: &[&str]) -> Output {
        let mut command = self.codeless(&["ctl", "--session", "t1"]);
        command.args(args);
        command.output().unwrap()
    }

    /// The result of a `ctl` call that must succeed.
    fn result(&self, args: &[&str]) -> Value {
        let output = self.ctl(args);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// The error of a `ctl` call that must fail.
    fn error(&self, args: &[&str]) -> Value {
        let output = self.ctl(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }

    fn file(&self, name: &str, text: &str) -> String {
        let path = self.files.join(name);
        fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_owned()
    }
}

impl Drop for RuntimeDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.runtime.parent().unwrap());
    }
}

/// A running `serve --headless`, killed on drop.
struct Server(Child);

impl Server {
    fn start(runtime: &RuntimeDir) -> Server {
        let child = runtime
            .codeless(&["serve", "--headless", "--session", "t1", "--size", "100x30"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let path = runtime.socket("t1");
        until("the socket to accept connections", || {
            assert!(server.0.try_wait().unwrap().is_none(), "exited early");
            Stream::connect(&path).ok()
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

/// `ctl --stream events.subscribe patterns='["doc.reloaded"]'`: the
/// events as they arrive, read on a thread of its own.
struct Events {
    child: Child,
    lines: Receiver<Value>,
}

impl Events {
    fn subscribe(runtime: &RuntimeDir) -> Events {
        let mut child = runtime
            .codeless(&[
                "ctl",
                "--session",
                "t1",
                "--stream",
                "events.subscribe",
                r#"patterns=["doc.reloaded"]"#,
            ])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&line).unwrap(), json!({}));
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                let _ = tx.send(serde_json::from_str(&line).unwrap());
                line.clear();
            }
        });
        Events { child, lines }
    }

    /// The `params` of the next `doc.reloaded` event.
    fn next(&self, what: &str) -> Value {
        let event = self
            .lines
            .recv_timeout(WAIT)
            .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
        assert_eq!(event["method"], "event", "{event}");
        assert_eq!(event["params"]["name"], "doc.reloaded", "{event}");
        event["params"]["data"].clone()
    }

    fn quiet(&self, what: &str) {
        if let Ok(event) = self.lines.recv_timeout(SETTLE) {
            panic!("{what}: unexpected event {event}");
        }
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn revision(runtime: &RuntimeDir, path: &str) -> u64 {
    runtime.result(&["doc.info", &format!("path={path}")])["revision"]
        .as_u64()
        .unwrap()
}

fn served(text: &str) -> (RuntimeDir, Server, String) {
    let runtime = RuntimeDir::new();
    let server = Server::start(&runtime);
    let path = runtime.file("a.md", text);
    runtime.result(&["doc.open", &format!("path={path}")]);
    (runtime, server, path)
}

#[test]
fn rewriting_an_open_file_fires_doc_reloaded_with_the_path_and_the_next_revision() {
    let (runtime, _server, path) = served("# A\n\nfirst\n");
    let before = revision(&runtime, &path);
    let events = Events::subscribe(&runtime);
    fs::write(&path, "# A\n\nsecond\n\nthird\n").unwrap();
    let data = events.next("the rewrite");
    assert_eq!(data["path"], path.as_str());
    assert_eq!(data["revision"].as_u64().unwrap(), before + 1);
    events.quiet("one rewrite");
    let info = runtime.result(&["doc.info", &format!("path={path}")]);
    assert_eq!(info["revision"].as_u64().unwrap(), before + 1);
    assert_eq!(info["blocks"], 3);
}

#[test]
fn rewrites_fire_events_with_growing_revisions_that_end_on_the_last_text() {
    // How many events three quick rewrites make depends on how far apart
    // the writes land (one if all are inside the 100 ms window, up to
    // three on a loaded machine), so the test asserts what holds either
    // way: revisions grow by one per event, there are one to three, and
    // the last one is the document as the last write left it.
    let (runtime, _server, path) = served("# A\n");
    let before = revision(&runtime, &path);
    let events = Events::subscribe(&runtime);
    for n in 1..=3 {
        let paragraphs = "\nparagraph\n".repeat(n);
        fs::write(&path, format!("# A\n{paragraphs}")).unwrap();
    }
    let mut revisions = vec![
        events.next("the first reload")["revision"]
            .as_u64()
            .unwrap(),
    ];
    until("the document to show the last write", || {
        let info = runtime.result(&["doc.info", &format!("path={path}")]);
        (info["blocks"] == 4).then_some(())
    });
    // The events of the writes still to come are already on their way.
    while let Ok(event) = events.lines.recv_timeout(SETTLE) {
        revisions.push(event["params"]["data"]["revision"].as_u64().unwrap());
    }
    assert!((1..=3).contains(&revisions.len()), "{revisions:?}");
    let expected: Vec<u64> = (before + 1..=before + revisions.len() as u64).collect();
    assert_eq!(revisions, expected);
    assert_eq!(revision(&runtime, &path), *revisions.last().unwrap());
    let last = *revisions.last().unwrap();
    fs::write(&path, "# A\n\nlater\n").unwrap();
    let data = events.next("the rewrite after the window");
    assert_eq!(data["revision"].as_u64().unwrap(), last + 1);
    events.quiet("the later rewrite made more than one event");
}

#[test]
fn ctl_doc_reload_returns_the_info_with_the_next_revision_and_fires_the_same_event() {
    let (runtime, _server, path) = served("# A\n\nfirst\n");
    let before = revision(&runtime, &path);
    let events = Events::subscribe(&runtime);
    fs::write(&path, "# A\n\nsecond\n").unwrap();
    // Whichever of the watcher and this call comes first, each reload is
    // one revision; the call always answers with a revision above the
    // one seen before.
    let info = runtime.result(&["doc.reload", &format!("path={path}")]);
    assert_eq!(info["path"], path.as_str());
    assert_eq!(info["kind"], "markdown");
    assert!(info["revision"].as_u64().unwrap() > before, "{info}");
    let data = events.next("the event of the reload");
    assert_eq!(data["path"], path.as_str());
    assert!(data["revision"].as_u64().unwrap() > before, "{data}");
}

#[test]
fn ctl_doc_reload_without_a_path_reloads_the_current_document() {
    let (runtime, _server, path) = served("# A\n");
    let before = revision(&runtime, &path);
    let info = runtime.result(&["doc.reload"]);
    assert_eq!(info["path"], path.as_str());
    assert!(info["revision"].as_u64().unwrap() > before, "{info}");
}

#[test]
fn ctl_doc_reload_of_a_path_that_is_not_open_is_1001_not_open() {
    let (runtime, _server, _path) = served("# A\n");
    let other = runtime.file("b.md", "# B\n");
    let error = runtime.error(&["doc.reload", &format!("path={other}")]);
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(error["data"]["kind"], "doc.not_open", "{error}");
}

#[test]
fn ctl_doc_reload_of_standard_input_is_1003_not_a_file() {
    let (runtime, _server, _path) = served("# A\n");
    let error = runtime.error(&["doc.reload", "path=-"]);
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "doc.not_a_file", "{error}");
}

#[test]
fn a_deleted_file_is_1001_not_found_and_stays_open_until_it_is_created_again() {
    let (runtime, _server, path) = served("# A\n\nkept\n");
    let before = revision(&runtime, &path);
    let events = Events::subscribe(&runtime);
    fs::remove_file(&path).unwrap();
    // The watcher's attempt goes nowhere; the server lives on.
    events.quiet("a deleted file reloaded");
    let error = runtime.error(&["doc.reload", &format!("path={path}")]);
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(error["data"]["kind"], "doc.not_found", "{error}");
    assert_eq!(revision(&runtime, &path), before);
    fs::write(&path, "# A\n\nback\n").unwrap();
    let data = events.next("the re-creation");
    assert_eq!(data["path"], path.as_str());
    assert_eq!(data["revision"].as_u64().unwrap(), before + 1);
}

#[test]
fn a_place_at_the_top_stays_on_its_line_when_paragraphs_are_inserted_above() {
    let numbered = |prefix: &str| -> String {
        (1..=40)
            .map(|n| format!("{prefix} {n}\n\n"))
            .collect::<String>()
    };
    let old = format!("{}tail\n", numbered("inserted"));
    let (runtime, _server, path) = served(&old);
    runtime.result(&["nav.update", "line=1", "top_line=1"]);
    let new = format!("{}{old}", numbered("inserted line"));
    fs::write(&path, &new).unwrap();
    let wanted = new.lines().position(|l| l == "inserted 1").unwrap() as u64 + 1;
    until("the place to follow the rewrite", || {
        runtime.result(&["doc.reload", &format!("path={path}")]);
        let info = runtime.result(&["session.info"]);
        let location = &info["location"];
        (location["pos"]["line"].as_u64() == Some(wanted)).then(|| {
            assert_eq!(
                location["view"]["top_line"].as_u64(),
                Some(wanted),
                "{info}"
            );
        })
    });
}
