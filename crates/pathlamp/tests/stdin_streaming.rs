//! A pipe that is still being written, as a black box: the real binary
//! serving headless with a pipe on standard input that the test writes
//! to in steps and closes when it chooses. The producer is never a
//! sleeping command. Every wait is for an event or a state with a
//! generous timeout; the settle window only bounds what must not
//! happen. Everything that could block is bounded, and every child is
//! killed and reaped on drop.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);
const WAIT: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_millis(800);

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// Reads `pipe` to its end on a thread of its own.
fn drain(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes).unwrap();
        bytes
    })
}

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

/// A private runtime directory, removed on drop.
struct RuntimeDir {
    runtime: PathBuf,
    _dir: tempfile::TempDir,
}

impl RuntimeDir {
    fn new() -> RuntimeDir {
        let dir = common::scratch("cl-str-", "/run/pathlamp/t1.sock");
        let base = fs::canonicalize(dir.path()).unwrap();
        let runtime = base.join("run");
        fs::create_dir_all(&runtime).unwrap();
        RuntimeDir { runtime, _dir: dir }
    }

    fn socket(&self) -> PathBuf {
        self.runtime.join("pathlamp").join("t1.sock")
    }

    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env_remove("PATHLAMP_SOCKET")
            .current_dir(repo_root());
        command
    }

    /// A `ctl` call that must finish within `WAIT`: a server that reads
    /// the pipe to its end would never answer.
    fn ctl(&self, args: &[&str]) -> Output {
        let mut child = self
            .pathlamp(&["ctl", "--session", "t1"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // Read while it runs: an answer longer than the pipe holds
        // would otherwise keep it from exiting.
        let stdout = drain(child.stdout.take().unwrap());
        let stderr = drain(child.stderr.take().unwrap());
        let give_up = Instant::now() + WAIT;
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                return Output {
                    status,
                    stdout: stdout.join().unwrap(),
                    stderr: stderr.join().unwrap(),
                };
            }
            if Instant::now() >= give_up {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{args:?} did not answer within {WAIT:?}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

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

    fn error(&self, args: &[&str]) -> Value {
        let output = self.ctl(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }
}

/// A running `serve --headless` whose standard input is a pipe the
/// test holds, killed on drop.
struct Server {
    child: Child,
    producer: Option<ChildStdin>,
}

impl Server {
    fn start(runtime: &RuntimeDir) -> Server {
        let stderr = runtime.runtime.join("server.stderr");
        let mut child = runtime
            .pathlamp(&["serve", "--headless", "--session", "t1", "--size", "100x30"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let producer = child.stdin.take();
        let mut server = Server { child, producer };
        let path = runtime.socket();
        until("the socket to accept connections", || {
            common::assert_running(&mut server.child, &path, &stderr);
            Stream::connect(&path).ok()
        });
        server
    }

    /// Writes and flushes: the bytes are in the pipe when this returns.
    fn write(&mut self, bytes: &[u8]) {
        let producer = self.producer.as_mut().expect("the producer is closed");
        producer.write_all(bytes).unwrap();
        producer.flush().unwrap();
    }

    /// The producer ends: the reader finds end of file.
    fn close_producer(&mut self) {
        self.producer = None;
    }

    fn wait_exit(&mut self) -> ExitStatus {
        until("the server to exit", || self.child.try_wait().unwrap())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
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
            .pathlamp(&[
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

    /// The `data` of the next `doc.reloaded` event, which must be for
    /// standard input.
    fn next(&self, what: &str) -> Value {
        let event = self
            .lines
            .recv_timeout(WAIT)
            .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
        assert_eq!(event["method"], "event", "{event}");
        assert_eq!(event["params"]["name"], "doc.reloaded", "{event}");
        let data = event["params"]["data"].clone();
        assert_eq!(data["path"], "-", "{event}");
        data
    }

    fn revision(&self, what: &str) -> u64 {
        self.next(what)["revision"].as_u64().unwrap()
    }

    fn quiet(&self, what: &str) {
        if let Ok(event) = self.lines.recv_timeout(SETTLE) {
            panic!("{what}: unexpected event {event}");
        }
    }

    /// Everything that arrives until the events have been quiet for
    /// the settle window.
    fn drain(&self) -> Vec<Value> {
        let mut seen = Vec::new();
        while let Ok(event) = self.lines.recv_timeout(SETTLE) {
            seen.push(event["params"]["data"].clone());
        }
        seen
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A markdown paragraph, as the producer writes one.
fn paragraph(text: &str) -> String {
    format!("{text}\n\n")
}

/// A served session with `first` written to a producer that stays
/// open, and `doc.open path=-` done.
fn streaming(first: &str) -> (RuntimeDir, Server) {
    let runtime = RuntimeDir::new();
    let mut server = Server::start(&runtime);
    server.write(first.as_bytes());
    runtime.result(&["doc.open", "path=-"]);
    (runtime, server)
}

fn info(runtime: &RuntimeDir) -> Value {
    runtime.result(&["doc.info", "path=-"])
}

fn render(runtime: &RuntimeDir) -> String {
    runtime.result(&["view.render"])["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

fn blocks(runtime: &RuntimeDir) -> String {
    runtime.result(&["doc.blocks", "path=-"]).to_string()
}

#[test]
fn a_line_written_to_an_open_pipe_is_shown_before_the_producer_closes() {
    let runtime = RuntimeDir::new();
    let mut server = Server::start(&runtime);
    server.write(b"# Streamed\n\nfirst line\n");
    // The producer has not closed: this answers all the same.
    let opened = runtime.result(&["doc.open", "path=-"]);
    assert_eq!(opened["path"], "-", "{opened}");
    assert_eq!(opened["kind"], "markdown", "{opened}");
    let shown = render(&runtime);
    assert!(shown.contains("first line"), "{shown}");
    assert!(server.child.try_wait().unwrap().is_none());
}

#[test]
fn more_lines_fire_doc_reloaded_with_increasing_revisions_and_the_document_grows() {
    let (runtime, mut server) = streaming("# Streamed\n\nfirst\n\n");
    let opened = info(&runtime);
    let events = Events::subscribe(&runtime);
    server.write(paragraph("second").as_bytes());
    let one = events.revision("the second paragraph");
    assert!(one > opened["revision"].as_u64().unwrap(), "{opened} {one}");
    let after_one = info(&runtime);
    assert!(after_one["blocks"].as_u64().unwrap() > opened["blocks"].as_u64().unwrap());
    assert!(blocks(&runtime).contains("second"));
    server.write(paragraph("third").as_bytes());
    let two = events.revision("the third paragraph");
    assert!(two > one, "{one} {two}");
    assert!(info(&runtime)["blocks"].as_u64().unwrap() > after_one["blocks"].as_u64().unwrap());
    let all = blocks(&runtime);
    assert!(all.contains("second") && all.contains("third"), "{all}");
    let shown = render(&runtime);
    assert!(shown.contains("third"), "{shown}");
}

#[test]
fn three_writes_within_the_window_fire_one_event_and_a_later_one_another() {
    let (runtime, mut server) = streaming("# Streamed\n\nfirst\n\n");
    let before = info(&runtime)["revision"].as_u64().unwrap();
    let events = Events::subscribe(&runtime);
    for text in ["one", "two", "three"] {
        server.write(paragraph(text).as_bytes());
    }
    let revision = events.revision("the three writes");
    assert_eq!(revision, before + 1);
    events.quiet("three writes made more than one event");
    let all = blocks(&runtime);
    assert!(all.contains("one") && all.contains("three"), "{all}");
    server.write(paragraph("later").as_bytes());
    assert_eq!(events.revision("the write after the window"), before + 2);
    events.quiet("the later write made more than one event");
}

#[test]
fn a_character_cut_between_two_writes_never_shows_a_replacement() {
    // "café" with the cut between the two bytes of the é, in the
    // first chunk and then in a later one.
    let runtime = RuntimeDir::new();
    let mut server = Server::start(&runtime);
    server.write(b"# Streamed\n\ncaf\xC3");
    runtime.result(&["doc.open", "path=-"]);
    let shown = render(&runtime);
    assert!(!shown.contains('\u{FFFD}'), "{shown}");
    let events = Events::subscribe(&runtime);
    server.write(b"\xA9 au lait\n\nna\xE2\x82");
    events.revision("the rest of the character");
    let all = blocks(&runtime);
    assert!(all.contains("caf\u{e9} au lait"), "{all}");
    assert!(
        !all.contains('\u{FFFD}') && !all.contains("\\ufffd"),
        "{all}"
    );
    server.write(b"\xAC ve\n");
    events.revision("the rest of the second character");
    let all = blocks(&runtime);
    assert!(all.contains("na\u{20ac} ve"), "{all}");
    assert!(!all.contains('\u{FFFD}'), "{all}");
    let shown = render(&runtime);
    assert!(!shown.contains('\u{FFFD}'), "{shown}");
}

#[test]
fn a_reader_in_the_middle_stays_on_that_text_while_lines_arrive_after_it() {
    // A heading makes the stream markdown, so its blocks carry their text.
    let mut text = String::from("# Streamed\n\n");
    for n in 1..=100 {
        text.push_str(&paragraph(&format!("paragraph {n:03} of the stream")));
    }
    let (runtime, mut server) = streaming(&text);
    runtime.result(&["nav.goto", "path=-", "line=120"]);
    let history = runtime.result(&["nav.history"]);
    let before = render(&runtime);
    let anchor = before
        .lines()
        .find_map(|line| line.find("paragraph ").map(|at| line[at..].to_owned()))
        .expect("a paragraph is on the screen");
    let events = Events::subscribe(&runtime);
    server.write(paragraph("appended one").as_bytes());
    server.write(paragraph("appended two").as_bytes());
    events.revision("the appended paragraphs");
    let all = blocks(&runtime);
    assert!(all.contains("appended two"), "{all}");
    let after = render(&runtime);
    assert!(
        after.contains(&anchor),
        "{anchor:?} left the screen:\n{after}"
    );
    assert!(!after.contains("appended two"), "{after}");
    // The places in the history are unchanged; a reload fills in their
    // anchors, which is not a move.
    assert_eq!(places(&runtime.result(&["nav.history"])), places(&history));
}

/// Markdown from a pipe is shown as it is written (`view.format`), stays
/// so as more comes and when the stream has ended, and goes back.
#[test]
fn markdown_shown_as_it_is_written_stays_so_while_the_stream_goes_on() {
    let (runtime, mut server) = streaming("# Streamed\n\na [link](a.md) here\n\n");
    let written = json!({"kind": "markdown", "enabled": false, "formatted": false});
    assert_eq!(runtime.result(&["view.format"]), written);
    let shown = render(&runtime);
    assert!(shown.contains("a [link](a.md) here"), "{shown}");
    let events = Events::subscribe(&runtime);
    for (more, what) in [
        ("some **bold** words\n\n", "a paragraph"),
        ("```rust\nfn open() {\n", "a fence left open"),
        ("}\n```\n\n[ref]: a.md\n", "the end of the fence"),
    ] {
        server.write(more.as_bytes());
        events.revision(what);
        let shown = render(&runtime);
        for line in more.lines() {
            assert!(shown.contains(line), "{what}, {line:?}: {shown}");
        }
        assert!(shown.contains("a [link](a.md) here"), "{what}: {shown}");
        assert_eq!(runtime.result(&["view.info"])["format"], written, "{what}");
    }
    server.close_producer();
    until("the stream to end", || {
        (info(&runtime)["complete"] == true).then_some(())
    });
    assert_eq!(runtime.result(&["view.info"])["format"], written);
    let back = runtime.result(&["view.format"]);
    assert_eq!(back["formatted"], true, "{back}");
    let shown = render(&runtime);
    assert!(shown.contains("some bold words"), "{shown}");
}

/// The path and position of each history entry, without its anchor.
fn places(history: &serde_json::Value) -> Vec<serde_json::Value> {
    history["entries"]
        .as_array()
        .expect("history entries")
        .iter()
        .map(|e| serde_json::json!([e["location"]["path"], e["location"]["pos"]]))
        .collect()
}

#[test]
fn closing_the_producer_ends_the_stream_and_doc_info_reports_the_last_revision() {
    let (runtime, mut server) = streaming("# Streamed\n\nfirst\n\n");
    let events = Events::subscribe(&runtime);
    server.write(paragraph("last words").as_bytes());
    server.close_producer();
    let mut seen = vec![events.next("the last write")];
    seen.extend(events.drain());
    let last = seen.last().unwrap()["revision"].as_u64().unwrap();
    assert!(
        seen.windows(2)
            .all(|w| w[0]["revision"].as_u64() < w[1]["revision"].as_u64())
    );
    let report = info(&runtime);
    assert_eq!(report["revision"].as_u64().unwrap(), last, "{report}");
    assert!(blocks(&runtime).contains("last words"));
    // The stream is over: nothing more comes.
    events.quiet("after the end of the stream");
    assert_eq!(info(&runtime)["revision"].as_u64().unwrap(), last);
}

#[test]
fn session_close_returns_while_the_producer_is_still_open() {
    let (runtime, mut server) = streaming("# Streamed\n\nfirst\n\n");
    let closed = runtime.result(&["session.close"]);
    assert!(closed.is_object(), "{closed}");
    let status = server.wait_exit();
    assert_eq!(status.code(), Some(0));
    // The producer was open all along.
    assert!(server.producer.is_some());
}

#[test]
fn doc_reload_of_an_open_stream_takes_what_has_arrived_and_is_not_1003() {
    let (runtime, mut server) = streaming("# Streamed\n\nfirst\n\n");
    let events = Events::subscribe(&runtime);
    server.write(paragraph("arrived").as_bytes());
    events.revision("the write");
    let reloaded = runtime.result(&["doc.reload", "path=-"]);
    assert_eq!(reloaded["path"], "-", "{reloaded}");
    assert!(blocks(&runtime).contains("arrived"));
}

#[test]
fn doc_reload_of_standard_input_without_a_stream_is_still_1003() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime);
    let error = runtime.error(&["doc.reload", "path=-"]);
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "doc.not_a_file", "{error}");
}

#[test]
fn under_pathlamp_run_doc_parse_of_dash_still_reads_to_the_end_of_the_stream() {
    // Far more than the first chunk of a streaming reader (64 KiB).
    let paragraphs = 4000;
    let input: String = std::iter::once(paragraph("# A long piped document"))
        .chain((1..=paragraphs).map(|n| {
            paragraph(&format!(
                "paragraph {n} of a long piped document, padded out"
            ))
        }))
        .collect();
    assert!(input.len() > 200 * 1024);
    let mut child = common::pathlamp()
        .args(["run", "doc.parse", "path=-"])
        .current_dir(repo_root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    let blocks = result["document"]["blocks"].as_array().unwrap();
    let paragraphs_found = blocks.iter().filter(|b| b["kind"] == "paragraph").count();
    assert_eq!(paragraphs_found, paragraphs);
    let last = format!("paragraph {paragraphs} of");
    assert!(
        result.to_string().contains(&last),
        "the last paragraph is missing"
    );
}

#[test]
fn the_first_chunk_is_everything_the_first_read_finds_up_to_64_kib() {
    // About 60 KiB in one write, all in the pipe before the open: the
    // first read finds it all, so the document opened has all its
    // blocks with no event waited for.
    let mut text = String::from("# Streamed\n\n");
    for n in 1..=1500 {
        text.push_str(&paragraph(&format!("paragraph {n:04} of the first chunk")));
    }
    assert!(text.len() > 50 * 1024 && text.len() < 64 * 1024);
    let (runtime, _server) = streaming(&text);
    // The heading and the 1500 paragraphs.
    assert_eq!(info(&runtime)["blocks"].as_u64(), Some(1501));
}

#[test]
fn opening_standard_input_again_while_the_stream_is_open_shows_what_it_shows_now() {
    let (runtime, mut server) = streaming("# Streamed\n\nfirst\n\n");
    let events = Events::subscribe(&runtime);
    server.write(paragraph("second").as_bytes());
    events.revision("the second paragraph");
    runtime.result(&["doc.close", "path=-"]);
    // No new stream starts to read from the pipe, whose bytes are gone.
    let reopened = runtime.result(&["doc.open", "path=-"]);
    assert_eq!(reopened["kind"], "markdown", "{reopened}");
    let all = blocks(&runtime);
    assert!(all.contains("first") && all.contains("second"), "{all}");
    server.write(paragraph("third").as_bytes());
    events.revision("the third paragraph");
    assert!(blocks(&runtime).contains("third"));
}

#[test]
fn the_kind_found_on_the_first_text_is_not_looked_for_again() {
    // The first text is a blank line, so a text document; the heading
    // that comes later would make the whole buffer markdown, were the
    // kind looked for again.
    let (runtime, mut server) = streaming("\n");
    assert_eq!(info(&runtime)["kind"], "text");
    let events = Events::subscribe(&runtime);
    server.write(b"# Heading\n\nbody\n");
    events.revision("the heading");
    assert_eq!(info(&runtime)["kind"], "text");
    runtime.result(&["doc.close", "path=-"]);
    let reopened = runtime.result(&["doc.open", "path=-"]);
    assert_eq!(reopened["kind"], "text", "{reopened}");
}

#[test]
fn a_stream_found_to_be_source_stays_source_as_more_arrives() {
    let (runtime, mut server) = streaming("#!/usr/bin/env python3\nprint(1)\n");
    assert_eq!(info(&runtime)["kind"], "source");
    let events = Events::subscribe(&runtime);
    server.write(b"print(2)\n");
    events.revision("the second line");
    assert_eq!(info(&runtime)["kind"], "source");
}

#[test]
fn doc_info_of_a_stream_is_incomplete_while_the_producer_is_open_and_complete_after() {
    let (runtime, mut server) = streaming("# Streamed\n\nfirst\n\n");
    assert_eq!(info(&runtime)["complete"], false, "{}", info(&runtime));
    server.write(paragraph("more").as_bytes());
    assert_eq!(info(&runtime)["complete"], false);
    server.close_producer();
    until("the stream to be complete", || {
        (info(&runtime)["complete"] == true).then_some(())
    });
}

#[test]
fn doc_info_of_a_file_has_no_complete() {
    let runtime = RuntimeDir::new();
    let _server = Server::start(&runtime);
    let file = repo_root().join("README.md");
    runtime.result(&["doc.open", &format!("path={}", file.display())]);
    let report = runtime.result(&["doc.info"]);
    assert!(report.get("complete").is_none(), "{report}");
}

#[test]
fn a_stream_that_starts_coloured_keeps_its_colours_as_coloured_text_arrives() {
    let (runtime, mut server) = streaming("\x1b[33mfirst\x1b[m\n");
    let events = Events::subscribe(&runtime);
    server.write(b"\x1b[31msecond\x1b[m\n");
    events.revision("the second coloured line");
    runtime.result(&["doc.reload", "path=-"]);
    let shown = render(&runtime);
    assert!(
        shown.contains("first") && shown.contains("second"),
        "{shown}"
    );
    assert!(!shown.contains("^[") && !shown.contains('\x1b'), "{shown}");
}
