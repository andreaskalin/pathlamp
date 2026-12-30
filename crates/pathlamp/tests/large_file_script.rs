//! A large file and a script, as black boxes: `pathlamp ctl` against a
//! headless `pathlamp serve` gets the parsed document, as `pathlamp run`
//! does, which parses at once (release 5, large-file-answers-a-script).

mod common;
#[path = "../../pathlamp-core/tests/large_file_common/mod.rs"]
mod large_file_common;

use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use large_file_common::{Project, assert_whole, csv, markdown};
use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(20);

/// A headless session named `t1`, killed on drop.
struct Session {
    server: Child,
    runtime: tempfile::TempDir,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

impl Session {
    fn start() -> Session {
        let runtime = common::scratch("cl-lfs-", "/pathlamp/t1.sock");
        let stderr = runtime.path().join("t1.stderr");
        let server = pathlamp(runtime.path())
            .args(["serve", "--headless", "--session", "t1", "--size", "80x24"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let mut session = Session { server, runtime };
        let socket = session.runtime.path().join("pathlamp").join("t1.sock");
        let give_up = Instant::now() + TIMEOUT;
        while Stream::connect(&socket).is_err() {
            common::assert_running(&mut session.server, &socket, &stderr);
            assert!(Instant::now() < give_up, "no socket");
            std::thread::yield_now();
        }
        session
    }

    fn ctl(&self, args: &[&str]) -> Value {
        let ctl = ["ctl", "--session", "t1"];
        only(answers(self.runtime.path(), &[&ctl, args].concat(), &[]))
    }
}

fn pathlamp(runtime: &Path) -> Command {
    let mut command = common::pathlamp();
    command
        .env("XDG_RUNTIME_DIR", runtime)
        .env_remove("PATHLAMP_SOCKET");
    command
}

/// What `pathlamp ARGS` prints, a value a line, with `requests` on its
/// standard input.
#[track_caller]
fn answers(runtime: &Path, args: &[&str], requests: &[Value]) -> Vec<Value> {
    let mut child = pathlamp(runtime)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for request in requests {
        writeln!(stdin, "{request}").unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {stderr}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines = stdout.lines();
    lines.map(|l| serde_json::from_str(l).unwrap()).collect()
}

#[track_caller]
fn only(mut answers: Vec<Value>) -> Value {
    assert_eq!(answers.len(), 1, "{answers:?}");
    answers.remove(0)
}

/// The requests of a script that opens `path` and asks about it.
fn script(path: &str) -> [Value; 3] {
    let request = |id: u64, method: &str, params: Value| json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    [
        request(1, "doc.open", json!({ "path": path })),
        request(2, "doc.outline", json!({})),
        request(3, "doc.blocks", json!({})),
    ]
}

/// Whether `answers` are those to [`script`], about `big.md` parsed.
#[track_caller]
fn are_about_the_parsed(answers: &[Value], revision: u64) {
    let ids: Vec<&Value> = answers.iter().map(|answer| &answer["id"]).collect();
    assert_eq!(ids, [1, 2, 3]);
    assert_whole(&answers[0]["result"], "markdown", revision);
    let outline = &answers[1]["result"];
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"][0]["text"], "Part 0");
    assert_eq!(answers[2]["result"]["blocks"][0]["kind"], "heading");
}

#[test]
fn ctl_doc_open_prints_the_parsed_document() {
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    let session = Session::start();
    let opened = session.ctl(&["doc.open", &format!("path={path}")]);
    assert_whole(&opened, "markdown", 2);
    let outline = session.ctl(&["doc.outline"]);
    assert_eq!(outline["headings"][0]["text"], "Part 0");
    let reloaded = session.ctl(&["doc.reload"]);
    assert_whole(&reloaded, "markdown", 3);
}

#[test]
fn ctl_nav_goto_leaves_the_parsed_document_to_the_next_ctl() {
    let project = Project::new();
    let path = project.file("big.csv", &csv());
    let session = Session::start();
    let location = session.ctl(&["nav.goto", &format!("path={path}"), "line=40"]);
    assert_eq!(location["pos"]["line"], 40, "{location}");
    let blocks = session.ctl(&["doc.blocks"]);
    assert_eq!(blocks["blocks"][0]["kind"], "table");
}

#[test]
fn the_lines_of_ctl_batch_after_doc_open_are_about_the_parsed_document() {
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    let session = Session::start();
    let batch = ["ctl", "--session", "t1", "--batch"];
    let answers = answers(session.runtime.path(), &batch, &script(&path));
    are_about_the_parsed(&answers, 2);
}

/// Whose document is parsed at once, at its first revision, as before.
#[test]
fn run_and_run_batch_parse_a_large_file_at_once() {
    let project = Project::new();
    let path = project.file("big.md", &markdown());
    let runtime = common::scratch("cl-lfs-", "/pathlamp/t1.sock");
    let open = ["run", "doc.open", &format!("path={path}")];
    let opened = only(answers(runtime.path(), &open, &[]));
    assert_whole(&opened, "markdown", 1);
    let batch = answers(runtime.path(), &["run", "--batch"], &script(&path));
    are_about_the_parsed(&batch, 1);
}

#[test]
fn ctl_doc_open_of_standard_input_waits_for_nothing() {
    let session = Session::start();
    let opened = session.ctl(&["doc.open", "path=-"]);
    assert_eq!(opened["path"], "-");
    assert_whole(&opened, "text", 1);
    let location = session.ctl(&["nav.goto", "path=-"]);
    assert_eq!(location["path"], "-");
}
