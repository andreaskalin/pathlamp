//! `pathlamp run` and `serve --headless` that have heard a signal end by
//! it, and not with a status of their own, also when they come to their
//! own end meanwhile (git-waits-on-a-pipe). The last work before the end
//! by the signal is made slow, so that they do every time.

#![cfg(all(unix, debug_assertions))]

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::signals::{Signal, send};

/// How long the last work takes, in milliseconds.
const SLOW: &str = "1000";

/// Time for a signal to be heard, less than [`SLOW`].
const HEARD: Duration = Duration::from_millis(200);

/// A program that is ended when the test is over.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(args: &[&str], runtime: &Path) -> Running {
    let mut command = common::pathlamp();
    command
        .args(args)
        .env("PATHLAMP_DEBUG_SLOW_END", SLOW)
        .env("XDG_RUNTIME_DIR", runtime)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Running(command.spawn().unwrap())
}

#[track_caller]
fn assert_ended_by(signal: Signal, status: ExitStatus) {
    let told = status.signal().map(|number| 128 + number);
    assert_eq!(told, Some(signal.exit_status()), "{status:?}");
}

const REQUEST: &str = r#"{"jsonrpc":"2.0","id":1,"method":"job.list","params":{}}"#;

/// A `run --batch` that has answered a request and then heard `signal`.
fn interrupted_batch(
    signal: Signal,
    runtime: &Path,
) -> (Running, ChildStdin, BufReader<ChildStdout>) {
    let mut run = start(&["run", "--batch"], runtime);
    let mut requests = run.0.stdin.take().unwrap();
    writeln!(requests, "{REQUEST}").unwrap();
    let mut answers = BufReader::new(run.0.stdout.take().unwrap());
    let mut answer = String::new();
    answers.read_line(&mut answer).unwrap();
    assert!(answer.contains("jobs"), "{answer}");
    send(run.0.id(), signal).unwrap();
    std::thread::sleep(HEARD);
    (run, requests, answers)
}

#[test]
fn a_batch_carries_out_no_request_after_a_signal() {
    let dir = tempfile::tempdir().unwrap();
    let (mut run, mut requests, mut answers) = interrupted_batch(Signal::Term, dir.path());
    writeln!(requests, "{REQUEST}").unwrap();
    let mut rest = String::new();
    answers.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, "");
    assert_ended_by(Signal::Term, run.0.wait().unwrap());
}

/// A reader at the limit of processes can still ask.
#[test]
fn run_answers_also_when_no_thread_can_be_started() {
    let pathlamp = common::pathlamp();
    let mut command = common::command("/bin/bash");
    command
        .args(["-c", "ulimit -u 1; exec \"$0\" run doc.list"])
        .arg(pathlamp.get_program());
    let output = command.output().unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{said}");
}

#[test]
fn a_batch_whose_input_ends_after_a_signal_ends_by_the_signal() {
    let dir = tempfile::tempdir().unwrap();
    for signal in [Signal::Int, Signal::Term, Signal::Hup] {
        let (mut run, requests, _answers) = interrupted_batch(signal, dir.path());
        drop(requests);
        assert_ended_by(signal, run.0.wait().unwrap());
    }
}

/// SIGTERM closes the session, and the server comes to its own end.
#[test]
fn a_server_that_is_closed_after_a_signal_ends_by_the_signal() {
    let dir = tempfile::Builder::new()
        .prefix("pg-sig-")
        .tempdir()
        .unwrap();
    common::assert_fits(dir.path(), "/pathlamp/t1.sock");
    let args = ["serve", "--headless", "--session", "t1", "--size", "80x24"];
    let mut server = start(&args, dir.path());
    let socket = dir.path().join("pathlamp/t1.sock");
    let give_up = Instant::now() + Duration::from_secs(20);
    while !socket.exists() {
        assert!(Instant::now() < give_up, "no session");
        std::thread::sleep(Duration::from_millis(5));
    }
    send(server.0.id(), Signal::Hup).unwrap();
    std::thread::sleep(HEARD);
    send(server.0.id(), Signal::Term).unwrap();
    assert_ended_by(Signal::Hup, server.0.wait().unwrap());
}
