//! A request of `pathlamp run --batch` that would read `path=-`: standard
//! input holds the requests, so it is answered with an error at once and
//! the requests after it are answered. Every wait is bounded and every
//! child is killed and reaped on drop.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

/// A request that is not answered by now is taken never to be.
const ANSWER: Duration = Duration::from_secs(10);

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Killed {
    fn spawn(command: &mut Command) -> Killed {
        Killed(command.spawn().unwrap())
    }

    /// The exit status, which must come within the bound.
    fn exit(&mut self) -> Option<i32> {
        let give_up = Instant::now() + ANSWER;
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status.code();
            }
            assert!(Instant::now() < give_up, "the program did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// `run --batch` in a directory with `a.md`, its input held open.
struct Batch {
    child: Killed,
    input: Option<ChildStdin>,
    answers: Receiver<String>,
    _dir: tempfile::TempDir,
}

impl Batch {
    fn start() -> Batch {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.md"), "# Head\n\nwords\n").unwrap();
        let mut command = common::pathlamp();
        command
            .args(["run", "--batch"])
            .current_dir(dir.path())
            .env_remove("PATHLAMP")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = Killed::spawn(&mut command);
        let input = child.0.stdin.take();
        let output = child.0.stdout.take().unwrap();
        let (sender, answers) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Batch {
            child,
            input,
            answers,
            _dir: dir,
        }
    }

    fn send(&mut self, id: u64, method: &str, params: &Value) {
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let input = self.input.as_mut().expect("the input is open");
        writeln!(input, "{request}").unwrap();
        input.flush().unwrap();
    }

    fn answer(&mut self, what: &str) -> Value {
        let line = self
            .answers
            .recv_timeout(ANSWER)
            .unwrap_or_else(|e| panic!("no answer to {what}: {e}"));
        serde_json::from_str(&line).unwrap()
    }

    fn ask(&mut self, id: u64, method: &str, params: &Value) -> Value {
        self.send(id, method, params);
        let answer = self.answer(method);
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// Ends the input; the exit status.
    fn end(mut self) -> Option<i32> {
        self.input = None;
        let status = self.child.exit();
        assert_eq!(self.answers.recv_timeout(ANSWER).ok(), None);
        status
    }
}

fn assert_holds_the_requests(answer: &Value) {
    let error = &answer["error"];
    assert_eq!(error["code"], 1003, "{answer}");
    assert_eq!(error["data"]["kind"], "doc.unreadable", "{answer}");
    assert_eq!(error["data"]["path"], "-", "{answer}");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("standard input") && message.contains("requests"),
        "{message}"
    );
}

/// `method` with `params` is refused while the input is still open, the
/// requests after it are answered, and the end of input ends it with 0.
fn check_refused(method: &str, params: Value) {
    let mut batch = Batch::start();
    let answer = batch.ask(7, method, &params);
    assert_holds_the_requests(&answer);
    let answer = batch.ask(8, "rpc.ping", &json!({}));
    assert_eq!(answer["result"], json!({}), "{answer}");
    let answer = batch.ask(9, method, &params);
    assert_holds_the_requests(&answer);
    let answer = batch.ask(10, "doc.text", &json!({"path": "a.md"}));
    assert_eq!(answer["result"]["text"], "# Head\n\nwords\n", "{answer}");
    assert_eq!(batch.end(), Some(0));
}

macro_rules! refused {
    ($($name:ident: $method:literal, $params:tt;)*) => {
        $(
            #[test]
            fn $name() {
                check_refused($method, json!($params));
            }
        )*
    };
}

refused! {
    doc_open: "doc.open", {"path": "-"};
    nav_goto: "nav.goto", {"path": "-", "line": 2};
    doc_text: "doc.text", {"path": "-"};
    doc_parse: "doc.parse", {"path": "-"};
    doc_blocks: "doc.blocks", {"path": "-"};
    doc_links: "doc.links", {"path": "-"};
    doc_outline: "doc.outline", {"path": "-"};
    text_search: "text.search", {"path": "-", "pattern": "x"};
    search_filter_lines: "search.filter_lines", {"path": "-", "pattern": "x"};
    mark_set: "mark.set", {"name": "a", "path": "-", "line": 1};
    sym_outline: "sym.outline", {"path": "-"};
    sym_definition_at_a_position: "sym.definition", {"path": "-", "line": 1, "col": 1};
    sym_references_at_a_position: "sym.references", {"path": "-", "line": 1, "col": 1};
    sym_callers_at_a_position: "sym.callers", {"path": "-", "line": 1, "col": 1};
    sym_callees_at_a_position: "sym.callees", {"path": "-", "line": 1, "col": 1};
}

/// A script that writes all its requests and closes the input before it
/// reads: none of them is taken as the document.
#[test]
fn requests_written_ahead_are_all_answered() {
    let mut batch = Batch::start();
    batch.send(1, "doc.text", &json!({"path": "-"}));
    batch.send(2, "rpc.ping", &json!({}));
    batch.send(3, "doc.open", &json!({"path": "-"}));
    batch.send(4, "doc.list", &json!({}));
    batch.input = None;
    let first = batch.answer("doc.text");
    assert_eq!(first["id"], 1);
    assert_holds_the_requests(&first);
    let second = batch.answer("rpc.ping");
    assert_eq!(second["id"], 2);
    assert_eq!(second["result"], json!({}));
    let third = batch.answer("doc.open");
    assert_eq!(third["id"], 3);
    assert_holds_the_requests(&third);
    let fourth = batch.answer("doc.list");
    assert_eq!(fourth["id"], 4);
    assert_eq!(fourth["result"]["documents"], json!([]), "{fourth}");
    assert_eq!(batch.end(), Some(0));
}

/// `run <command>` without `--batch`, with `text` as standard input.
fn run_on(args: &[&str], text: &str) -> Value {
    let mut command = common::pathlamp();
    command
        .arg("run")
        .args(args)
        .env_remove("PATHLAMP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = Killed::spawn(&mut command);
    let mut input = child.0.stdin.take().unwrap();
    input.write_all(text.as_bytes()).unwrap();
    drop(input);
    assert_eq!(child.exit(), Some(0), "{args:?}");
    let mut output = String::new();
    let mut stdout = child.0.stdout.take().unwrap();
    stdout.read_to_string(&mut output).unwrap();
    serde_json::from_str(&output).unwrap()
}

#[test]
fn run_without_batch_reads_standard_input() {
    let result = run_on(&["doc.text", "path=-"], "one\ntwo\n");
    assert_eq!(result["text"], "one\ntwo\n");
}

#[test]
fn run_without_batch_goes_to_a_line_of_standard_input() {
    let result = run_on(&["nav.goto", "path=-", "line=2"], "one\ntwo\n");
    assert_eq!(result["path"], "-");
    assert_eq!(result["pos"]["line"], 2);
}

/// `ctl --batch` asks a served session, where `-` is the open document.
#[test]
fn ctl_batch_still_asks_the_session() {
    let dir = common::scratch("cl-rbd-", "/pathlamp/t1.sock");
    let pathlamp = |args: &[&str]| {
        let mut command = common::pathlamp();
        command
            .args(args)
            .env("XDG_RUNTIME_DIR", dir.path())
            .env_remove("PATHLAMP")
            .env_remove("PATHLAMP_SOCKET")
            .stderr(Stdio::null());
        command
    };
    let _server = Killed::spawn(
        pathlamp(&["serve", "--headless", "--session", "t1", "--size", "80x24"])
            .stdin(Stdio::null())
            .stdout(Stdio::null()),
    );
    let socket = dir.path().join("pathlamp/t1.sock");
    let give_up = Instant::now() + ANSWER;
    while Stream::connect(&socket).is_err() {
        assert!(Instant::now() < give_up, "the socket never accepted");
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut client = Killed::spawn(
        pathlamp(&["ctl", "--session", "t1", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped()),
    );
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "doc.text", "params": {"path": "-"}});
    writeln!(client.0.stdin.take().unwrap(), "{request}").unwrap();
    assert_eq!(client.exit(), Some(0));
    let mut output = String::new();
    let mut stdout = client.0.stdout.take().unwrap();
    stdout.read_to_string(&mut output).unwrap();
    let answer: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(answer["error"]["data"]["kind"], "doc.not_open", "{answer}");
}
