//! `job.wait` in `pathlamp run --batch`: the process waits, since no main
//! loop serves anyone else (batch-waits-for-a-job).
//!
//! A job is a user command that runs until the test opens its gate, a file.

#![cfg(unix)]

mod common;
mod project_files_common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use pathlamp_platform::signals::{Signal, send};
use project_files_common::{Behind, Project};
use serde_json::{Value, json};

/// How long an answer that is to come may take.
const TIMEOUT: Duration = Duration::from_secs(20);

/// How long nothing is to be answered while a wait is on. No answer can
/// come while the gate is closed, however long this is.
const QUIET: Duration = Duration::from_millis(300);

/// Runs until its argument, the gate, is there. It ends by itself when the
/// scratch directory is gone, or after half a minute.
const GATE: &str = r#"n=0
while [ ! -e "$1" ]; do
    [ -d "${1%/*}" ] && [ "$n" -lt 3000 ] || exit 3
    n=$((n+1))
    sleep 0.01
done
echo opened
"#;

/// A session of `run --batch` with the user commands `user.a` and `user.b`,
/// each behind the gate of its name, `user.short`, which its `timeout`
/// ends, and `user.opens`, whose answer is a command to run.
struct Batch {
    dir: tempfile::TempDir,
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    asked: u64,
}

impl Batch {
    fn new() -> Batch {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::write(root.join("gate.sh"), GATE).unwrap();
        fs::write(root.join("opened.txt"), "one\n").unwrap();
        fs::write(
            root.join("open.sh"),
            format!(
                "/bin/sh {0}/gate.sh \"$1\" >/dev/null && echo 'doc.open path={0}/opened.txt'\n",
                root.display()
            ),
        )
        .unwrap();
        let command = |name: &str, script: &str, gate: &str, more: &str| {
            format!(
                "[commands.{name}]\nrun = \"/bin/sh {0}/{script} {0}/{gate}\"\nmode = \"async\"\n{more}\n",
                root.display()
            )
        };
        fs::write(
            root.join("config.toml"),
            [
                command("a", "gate.sh", "gate-a", ""),
                command("b", "gate.sh", "gate-b", ""),
                command("short", "gate.sh", "never", "timeout = \"100ms\""),
                command("opens", "open.sh", "gate-a", "stdout = \"commands\""),
            ]
            .concat(),
        )
        .unwrap();
        let mut child = common::pathlamp()
            .args(["run", "--batch"])
            .env("PATHLAMP_CONFIG", root.join("config.toml"))
            .env_remove("PATHLAMP_SOCKET")
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(common::stderr_to(&root.join("stderr")))
            .spawn()
            .unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines() {
                if sender.send(line.unwrap()).is_err() {
                    return;
                }
            }
        });
        Batch {
            stdin: child.stdin.take(),
            dir,
            child,
            lines,
            asked: 0,
        }
    }

    fn open(&self, gate: &str) {
        fs::write(self.dir.path().join(gate), "").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        json!({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params})
    }

    fn write(&mut self, line: &Value) {
        writeln!(self.stdin.as_mut().unwrap(), "{line}").unwrap();
    }

    fn send(&mut self, method: &str, params: Value) -> u64 {
        let request = self.request(method, params);
        self.write(&request);
        self.asked
    }

    /// The next line of answers.
    #[track_caller]
    fn line(&self) -> Value {
        let line = self
            .lines
            .recv_timeout(TIMEOUT)
            .unwrap_or_else(|e| panic!("no answer: {e}"));
        serde_json::from_str(&line).unwrap()
    }

    /// The answer to request `id`, which is the next one.
    #[track_caller]
    fn answer(&self, id: u64) -> Value {
        let answer = self.line();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    #[track_caller]
    fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params);
        self.answer(id)
    }

    /// Starts the job of `method` and gives its id.
    #[track_caller]
    fn start(&mut self, method: &str) -> String {
        self.start_with(method, json!({}))
    }

    #[track_caller]
    fn start_with(&mut self, method: &str, params: Value) -> String {
        let answer = self.call(method, params);
        assert_eq!(answer["result"]["state"], "running", "{answer}");
        answer["result"]["job"].as_str().unwrap().to_owned()
    }

    #[track_caller]
    fn assert_quiet(&self) {
        match self.lines.recv_timeout(QUIET) {
            Err(RecvTimeoutError::Timeout) => {}
            other => panic!("answered while it was to wait: {other:?}"),
        }
    }

    #[track_caller]
    fn exit(&mut self) -> ExitStatus {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < give_up, "the batch did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        fs::canonicalize(self.dir.path()).unwrap().join(name)
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[track_caller]
fn assert_opened(answer: &Value) {
    assert_eq!(answer["result"]["exit"], 0, "{answer}");
    assert_eq!(answer["result"]["stdout"], "opened\n", "{answer}");
}

#[test]
fn a_wait_answers_with_the_result_and_the_requests_after_it_wait_their_turn() {
    let mut batch = Batch::new();
    let job = batch.start("user.a");
    let wait = batch.send("job.wait", json!({"job": job}));
    let ping = batch.send("rpc.ping", json!({}));
    batch.assert_quiet();
    batch.open("gate-a");
    assert_opened(&batch.answer(wait));
    assert_eq!(batch.answer(ping)["result"], json!({}));
    // The input ends: so does the batch.
    batch.stdin = None;
    assert_eq!(batch.exit().code(), Some(0));
}

#[test]
fn a_timeout_is_error_1005_and_the_job_and_the_batch_go_on() {
    let mut batch = Batch::new();
    let job = batch.start("user.a");
    let waited = batch.call("job.wait", json!({"job": job, "timeout_ms": 100}));
    assert_eq!(waited["error"]["code"], 1005, "{waited}");
    assert_eq!(waited["error"]["data"]["kind"], "job.timeout", "{waited}");
    assert_eq!(waited["error"]["data"]["job"], job.as_str(), "{waited}");
    let status = batch.call("job.status", json!({"job": job}));
    assert_eq!(status["result"]["state"], "running", "{status}");
    // The longest a timeout can be is no other than a long one.
    let wait = batch.send("job.wait", json!({"job": job, "timeout_ms": u64::MAX}));
    batch.assert_quiet();
    batch.open("gate-a");
    assert_opened(&batch.answer(wait));
}

#[test]
fn two_jobs_are_waited_for_in_the_other_order() {
    let mut batch = Batch::new();
    let first = batch.start("user.a");
    let second = batch.start("user.b");
    let wait = batch.send("job.wait", json!({"job": second}));
    batch.open("gate-a");
    batch.assert_quiet();
    batch.open("gate-b");
    assert_opened(&batch.answer(wait));
    assert_opened(&batch.call("job.wait", json!({"job": first})));
}

#[test]
fn a_wait_runs_the_commands_that_the_job_answered_with() {
    let mut batch = Batch::new();
    let job = batch.start("user.opens");
    let wait = batch.send("job.wait", json!({"job": job}));
    batch.assert_quiet();
    batch.open("gate-a");
    let waited = batch.answer(wait);
    assert!(waited["result"].is_object(), "{waited}");
    let info = batch.call("doc.info", json!({}));
    let opened = batch.path("opened.txt");
    assert_eq!(info["result"]["path"], opened.to_str().unwrap(), "{info}");
}

#[test]
fn a_wait_for_a_job_that_fails_is_its_error() {
    let mut batch = Batch::new();
    let job = batch.start("user.short");
    let waited = batch.call("job.wait", json!({"job": job}));
    assert_eq!(waited["error"]["data"]["kind"], "user.timeout", "{waited}");
}

#[test]
fn a_wait_in_an_array_of_requests_waits_too() {
    let mut batch = Batch::new();
    let start = batch.request("user.a", json!({}));
    let wait = batch.request("job.wait", json!({"job": "j1"}));
    batch.write(&json!([start, wait]));
    batch.assert_quiet();
    batch.open("gate-a");
    let answers = batch.line();
    assert_eq!(answers[0]["result"]["job"], "j1", "{answers}");
    assert_opened(&answers[1]);
}

/// Ctrl-C in a terminal is SIGINT.
#[test]
fn a_signal_during_a_wait_ends_the_batch_by_it() {
    for signal in [Signal::Int, Signal::Term] {
        let mut batch = Batch::new();
        let job = batch.start("user.a");
        batch.send("job.wait", json!({"job": job}));
        batch.assert_quiet();
        send(batch.child.id(), signal).unwrap();
        let status = batch.exit();
        assert!(status.signal().is_some(), "{signal:?}: {status:?}");
    }
}

#[test]
fn guard_an_ended_a_cancelled_and_an_unknown_job_are_answered_at_once() {
    let mut batch = Batch::new();
    let done = batch.start("user.a");
    batch.open("gate-a");
    let give_up = Instant::now() + TIMEOUT;
    while batch.call("job.status", json!({"job": done}))["result"]["state"] == "running" {
        assert!(Instant::now() < give_up, "the job did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_opened(&batch.call("job.wait", json!({"job": done, "timeout_ms": 0})));
    let cancelled = batch.start("user.b");
    batch.call("job.cancel", json!({"job": cancelled}));
    let waited = batch.call("job.wait", json!({"job": cancelled}));
    assert_eq!(waited["error"]["data"]["kind"], "job.cancelled", "{waited}");
    let waited = batch.call("job.wait", json!({"job": "j99"}));
    assert_eq!(waited["error"]["code"], 1001, "{waited}");
    assert_eq!(waited["error"]["data"]["kind"], "job.not_found", "{waited}");
}

/// A batch written beforehand: the search and the wait for it.
#[test]
fn a_search_and_the_wait_for_it_give_the_result_and_what_was_left_out() {
    let mut project = Project::new();
    for n in 0..400 {
        project.write(&format!("project/d{n:03}/a.rs"), "fn main() {}\n");
    }
    let ignore = project.put("project/.gitignore", Behind::Huge);
    let (answers, ended) = project.batch(&[
        ("search.tree", json!({"pattern": "main"})),
        ("job.wait", json!({"job": "j1"})),
    ]);
    assert_eq!(answers[1]["result"]["matches"], 400, "{}", answers[1]);
    ended.assert_names_once(&ignore);
}

/// The input ends after the last answer and the end of the job, with no
/// request between them: what the job left out is said all the same. The
/// ignore file is at the bottom of a deep chain of directories, so the walk
/// comes to it after the answer that started it; that the job has ended
/// shows in its worker's thread, which is gone.
#[cfg(target_os = "linux")]
#[test]
fn what_a_job_left_out_after_the_last_answer_is_said_when_the_input_ends() {
    let mut batch = Batch::new();
    fs::create_dir(batch.path(".git")).unwrap();
    let deep = batch.path(&"d/".repeat(1000));
    fs::create_dir_all(&deep).unwrap();
    let ignore = deep.join(".gitignore");
    fs::File::create(&ignore)
        .unwrap()
        .set_len(project_files_common::HUGE)
        .unwrap();
    batch.call("rpc.ping", json!({}));
    let tasks = PathBuf::from(format!("/proc/{}/task", batch.child.id()));
    let threads = || fs::read_dir(&tasks).unwrap().count();
    let before = threads();
    batch.start_with("search.tree", json!({"pattern": "main"}));
    let give_up = Instant::now() + TIMEOUT;
    while threads() > before {
        assert!(Instant::now() < give_up, "the job did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    batch.stdin = None;
    assert_eq!(batch.exit().code(), Some(0));
    let said = fs::read_to_string(batch.path("stderr")).unwrap();
    let ignore = ignore.to_str().unwrap();
    assert_eq!(said.matches(ignore).count(), 1, "{said}");
}
