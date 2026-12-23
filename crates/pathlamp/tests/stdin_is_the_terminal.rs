//! Opening `-` when standard input is the terminal the viewer reads its
//! keys from: an error at once, and no reader that takes keys. The real
//! binary in a PTY, asked at the `:` prompt and through `pathlamp ctl`,
//! every wait bounded.
#![cfg(unix)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use pathlamp_ptytest::{Harness, Options, Screen, Size};
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(20);
const SIZE: Size = Size {
    cols: 100,
    rows: 24,
};
const SESSION: &str = "t1";
/// How far `j` is typed: more than a second reader could miss by chance.
const DOWN: usize = 20;
const MESSAGE: &str = "standard input is a terminal";

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A private directory, the runtime directory of its session too, with
/// `long.txt` of 200 lines; removed on drop.
struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("cl-tt-", "/pathlamp/t1.sock");
        let text: String = (1..=200).map(|n| format!("line {n}\n")).collect();
        fs::write(dir.path().join("long.txt"), text).unwrap();
        Scratch(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// The viewer on `long.txt`, once it has drawn it. `before` is shell
    /// run first and `redirect` follows the command; with both empty,
    /// standard input is the terminal.
    fn view(&self, before: &str, redirect: &str) -> Harness {
        let line = format!(
            "{before}XDG_RUNTIME_DIR='{}' exec '{}' --no-query --session {SESSION} '{}' {redirect}",
            self.0.path().display(),
            pathlamp().display(),
            self.path("long.txt").display(),
        );
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
        harness
            .wait_for(|s| s.contains("line 1") && !status(s).is_empty(), TIMEOUT)
            .unwrap();
        harness
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = common::command(pathlamp());
        command
            .args(["ctl", "--session", SESSION])
            .args(args)
            .env("XDG_RUNTIME_DIR", self.0.path())
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// A `ctl` call, which must end within the bound.
    fn ctl(&self, args: &[&str]) -> Output {
        let mut child = self.command(args).spawn().unwrap();
        wait(&mut child, &format!("ctl {args:?}"));
        child.wait_with_output().unwrap()
    }

    /// The result of a `ctl` call that succeeds.
    fn result(&self, args: &[&str]) -> Value {
        let output = self.ctl(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// The error of a `ctl` call that the command refuses.
    fn error(&self, args: &[&str]) -> Value {
        let output = self.ctl(args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }

    /// Waits until the session's socket accepts connections.
    fn listening(&self) {
        let socket = self.path("pathlamp").join(format!("{SESSION}.sock"));
        until("the socket", || Stream::connect(&socket).is_ok());
    }

    /// Waits for the cursor of the current document to be on `line`.
    fn wait_for_cursor(&self, line: usize) {
        let mut cursor = Value::Null;
        let give_up = Instant::now() + TIMEOUT;
        while cursor != line {
            assert!(
                Instant::now() < give_up,
                "the cursor never reached {line}, it is on {cursor}"
            );
            cursor = self.result(&["view.info"])["cursor"].clone();
        }
    }
}

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let give_up = Instant::now() + TIMEOUT;
    while !condition() {
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::yield_now();
    }
}

/// Waits for `child` to exit, killing it after the bound.
fn wait(child: &mut Child, what: &str) {
    let give_up = Instant::now() + TIMEOUT;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= give_up {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{what} did not end within {TIMEOUT:?}");
        }
        std::thread::yield_now();
    }
}

fn status(screen: &Screen) -> String {
    screen.rows().last().unwrap().clone()
}

/// Types `j` one byte at a time, so that each is a read of its own, and
/// checks that all of them moved the cursor of `long.txt`, then that one
/// `q` quits.
fn every_key_reaches_the_viewer(scratch: &Scratch, harness: &Harness) {
    let info = scratch.result(&["session.info"]);
    assert!(
        info.to_string().contains("long.txt"),
        "the file is not current: {info}"
    );
    let from = scratch.result(&["view.info"])["cursor"].as_u64().unwrap();
    harness.send_bytewise(&[b'j'; DOWN]).unwrap();
    scratch.wait_for_cursor(usize::try_from(from).unwrap() + DOWN);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

fn assert_refused(error: &Value) {
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "doc.unreadable", "{error}");
    assert_eq!(error["data"]["path"], "-", "{error}");
    let message = error["message"].as_str().unwrap_or_default();
    assert!(message.contains(MESSAGE), "{error}");
}

/// `command` given at the `:` prompt: the message above the prompt, with
/// the file still shown. The prompt stays open after an error, as it does
/// after any; Escape closes it.
fn refused_at_the_prompt(harness: &Harness, command: &str) {
    harness.send_keys(&format!(":{command}\r")).unwrap();
    let screen = harness.wait_for(|s| s.contains(MESSAGE), TIMEOUT).unwrap();
    assert!(screen.contains("line 1"), "{screen}");
    harness.send_keys("\x1b").unwrap();
    harness
        .wait_for(|s| !s.contains(&format!(":{command}")), TIMEOUT)
        .unwrap();
}

fn prompt_case(command: &str) {
    let scratch = Scratch::new();
    let harness = scratch.view("", "");
    scratch.listening();
    refused_at_the_prompt(&harness, command);
    every_key_reaches_the_viewer(&scratch, &harness);
}

fn ctl_case(method: &str) {
    let scratch = Scratch::new();
    let harness = scratch.view("", "");
    scratch.listening();
    assert_refused(&scratch.error(&[method, "path=-"]));
    assert!(harness.screen().contains("line 1"), "{}", harness.screen());
    every_key_reaches_the_viewer(&scratch, &harness);
}

#[test]
fn doc_open_dash_at_the_prompt_is_an_error_and_takes_no_key() {
    prompt_case("doc.open path=-");
}

#[test]
fn nav_goto_dash_at_the_prompt_is_an_error_and_takes_no_key() {
    prompt_case("nav.goto path=-");
}

#[test]
fn doc_open_dash_through_ctl_is_an_error_and_takes_no_key() {
    ctl_case("doc.open");
}

#[test]
fn nav_goto_dash_through_ctl_is_an_error_and_takes_no_key() {
    ctl_case("nav.goto");
}

#[test]
fn a_second_try_is_about_the_terminal_again_and_no_stream_was_started() {
    let scratch = Scratch::new();
    let harness = scratch.view("", "");
    scratch.listening();
    let first = scratch.error(&["doc.open", "path=-"]);
    assert_refused(&first);
    assert_eq!(scratch.error(&["doc.open", "path=-"]), first);
    assert_eq!(scratch.error(&["nav.goto", "path=-"]), first);
    // With no stream, there is nothing to reload, and `-` is not open.
    let reload = scratch.error(&["doc.reload", "path=-"]);
    assert_eq!(reload["data"]["kind"], "doc.not_a_file", "{reload}");
    let text = scratch.error(&["doc.text", "path=-"]);
    assert_eq!(text["data"]["kind"], "doc.not_open", "{text}");
    every_key_reaches_the_viewer(&scratch, &harness);
}
