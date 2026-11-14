//! `clip.copy` with the OSC 52 mechanism, as a black box: the real
//! binary, with the policy `osc52` set whatever the environment says. In
//! a viewer on a PTY the harness sees the OSC 52 bytes; in a headless
//! session and under `codeless run` there is no terminal, and the copy
//! is 1006 `term.no_terminal`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };
const HELLO: &str = "\x1b]52;c;aGVsbG8=\x1b\\";
/// The cap on text in one copy.
const CAP: usize = 74_994;

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

fn fixture() -> PathBuf {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/markdown/blocks.md"
    ))
    .canonicalize()
    .unwrap()
}

/// A private runtime directory, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-clip-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn ctl(&self, session: &str, args: &[&str]) -> Output {
        common::command(codeless())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.0)
            .output()
            .unwrap()
    }

    fn ctl_result(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn ctl_error(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A headless server, killed on drop.
struct Headless(Child);

impl Headless {
    fn start(scratch: &Scratch, session: &str) -> Headless {
        let child = common::command(codeless())
            .args([
                "serve",
                "--headless",
                "--session",
                session,
                "--size",
                "100x30",
                "--set",
                "clipboard=osc52",
            ])
            .env("XDG_RUNTIME_DIR", &scratch.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let server = Headless(child);
        let give_up = Instant::now() + TIMEOUT;
        while scratch.ctl(session, &["rpc.ping"]).status.code() != Some(0) {
            assert!(Instant::now() < give_up, "the server did not come up");
            std::thread::sleep(Duration::from_millis(20));
        }
        server
    }
}

impl Drop for Headless {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The viewer on the fixture, once its first frame is up.
fn view(scratch: &Scratch, session: &str) -> Harness {
    let line = format!(
        "XDG_RUNTIME_DIR='{}' exec '{}' --no-query --set clipboard=osc52 --session {session} '{}'",
        scratch.0.display(),
        codeless().display(),
        fixture().display()
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(
            |s| !s.rows().last().unwrap().is_empty() && s.rows().iter().any(|r| !r.is_empty()),
            TIMEOUT,
        )
        .unwrap();
    harness
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

/// Waits until a whole OSC 52 sequence has arrived, and returns
/// everything written so far.
fn wait_for_sequence(harness: &Harness) -> String {
    harness
        .wait_for_output(
            |bytes| {
                let text = String::from_utf8_lossy(bytes);
                text.find("\x1b]52;")
                    .is_some_and(|at| text[at..].contains("\x1b\\"))
            },
            TIMEOUT,
        )
        .unwrap();
    written(harness)
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn ctl_clip_copy_writes_osc_52_with_selection_c_to_the_viewers_terminal() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "c1");
    assert_eq!(
        scratch.ctl_result("c1", &["clip.copy", "text=hello"]),
        json!({ "bytes": 5, "truncated": false })
    );
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(HELLO),
            TIMEOUT,
        )
        .unwrap();
    assert_eq!(written(&harness).matches("\x1b]52;").count(), 1);
    quit(&harness);
}

#[test]
fn ctl_clip_copy_of_70_kilobytes_is_one_sequence() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "c2");
    let text = "0123456789".repeat(7_000);
    let result = scratch.ctl_result("c2", &["clip.copy", &format!("text={text}")]);
    assert_eq!(result, json!({ "bytes": 70_000, "truncated": false }));
    let bytes = wait_for_sequence(&harness);
    assert_eq!(bytes.matches("\x1b]52;c;").count(), 1);
    assert_eq!(bytes.matches("\x1b]52;").count(), 1);
    quit(&harness);
}

#[test]
fn ctl_clip_copy_above_the_cap_is_1003_and_writes_nothing() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "c3");
    let text = "a".repeat(CAP + 1);
    let error = scratch.ctl_error("c3", &["clip.copy", &format!("text={text}")]);
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "clip.too_large");
    assert!(!written(&harness).contains("\x1b]52;"));
    quit(&harness);
}

#[test]
fn ctl_clip_copy_truncating_reports_the_bytes_actually_sent() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "c4");
    let text = "a".repeat(CAP + 500);
    let result = scratch.ctl_result(
        "c4",
        &["clip.copy", &format!("text={text}"), "truncate=true"],
    );
    assert_eq!(result, json!({ "bytes": CAP, "truncated": true }));
    assert_eq!(wait_for_sequence(&harness).matches("\x1b]52;c;").count(), 1);
    quit(&harness);
}

#[test]
fn ctl_clip_copy_against_a_headless_session_is_1006_and_the_cap_is_still_1003() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "h1");
    let error = scratch.ctl_error("h1", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1006, "{error}");
    assert_eq!(error["data"]["kind"], "term.no_terminal");
    let text = "a".repeat(CAP + 1);
    let error = scratch.ctl_error("h1", &["clip.copy", &format!("text={text}")]);
    assert_eq!(error["code"], 1003, "{error}");
}

#[test]
fn run_clip_copy_with_no_terminal_is_1006_and_writes_no_escape() {
    let output = common::command(codeless())
        .args(["run", "--set", "clipboard=osc52", "clip.copy", "text=hello"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1006, "{error}");
    assert_eq!(error["data"]["kind"], "term.no_terminal");
    assert!(!output.stdout.contains(&0x1b));
}
