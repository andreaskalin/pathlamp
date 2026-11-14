//! `clip.copy` with the mechanism `osc52+native` (P51), as a black box:
//! the real binary, with the environment `auto` reads and the `PATH` set
//! by each test, never inherited (this suite runs inside zellij or tmux
//! on the machines it is written on). The native program is a fake that
//! records its standard input; the real clipboard is never written.
//!
//! In a viewer on a PTY the terminal is entered and the harness sees the
//! OSC 52 bytes; in a headless session and under `codeless run` it is
//! not, and the OSC 52 leg is the one that cannot go.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };
const HELLO: &str = "\x1b]52;c;aGVsbG8=\x1b\\";
/// The cap on text in one copy.
const CAP: usize = 74_994;
/// The variables `auto` reads; every test removes them all and sets its own.
const SIGNALS: [&str; 7] = [
    "SSH_CONNECTION",
    "SSH_TTY",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "ZELLIJ",
    "TMUX",
    "STY",
];

/// Held while a script is written and while a child is started, so that
/// no child inherits the write handle of a script another test is about
/// to run (`ExecutableFileBusy`).
static FORK: Mutex<()> = Mutex::new(());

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

/// A private runtime directory and, inside it, the `PATH` directory.
struct Scratch {
    root: PathBuf,
    bin: PathBuf,
}

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "cl-both-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        Scratch { root, bin }
    }

    fn ctl(&self, session: &str, args: &[&str]) -> Output {
        let _fork = FORK.lock().unwrap_or_else(|e| e.into_inner());
        common::command(codeless())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.root)
            .output()
            .unwrap()
    }

    fn ok(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn err(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }

    /// A fake clipboard program `name` on the `PATH` directory that
    /// records `<name>.args` and `<name>.stdin` (each written whole).
    fn fake(&self, name: &str) {
        let args = self.recorded(name, "args");
        let stdin = self.recorded(name, "stdin");
        let body = format!(
            "#!/bin/sh\nprintf '%s|' \"$@\" > '{a}.tmp'; /bin/mv '{a}.tmp' '{a}'\n\
             /bin/cat > '{s}.tmp'; /bin/mv '{s}.tmp' '{s}'\n",
            a = args.display(),
            s = stdin.display()
        );
        let _fork = FORK.lock().unwrap_or_else(|e| e.into_inner());
        let path = self.bin.join(name);
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn recorded(&self, name: &str, what: &str) -> PathBuf {
        self.root.join(format!("{name}.{what}"))
    }

    fn ran(&self, name: &str) -> bool {
        self.recorded(name, "args").exists()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// A headless server with exactly the `env` given among the signals and
/// `PATH` the scratch directory alone.
struct Headless(Child);

impl Headless {
    fn start(scratch: &Scratch, session: &str, env: &[(&str, &str)], set: &[&str]) -> Headless {
        let mut command = common::command(codeless());
        command.args([
            "serve",
            "--headless",
            "--session",
            session,
            "--size",
            "100x30",
        ]);
        for assignment in set {
            command.args(["--set", assignment]);
        }
        for name in SIGNALS {
            command.env_remove(name);
        }
        let child = {
            let _fork = FORK.lock().unwrap_or_else(|e| e.into_inner());
            command
                .envs(env.iter().copied())
                .env("PATH", &scratch.bin)
                .env("XDG_RUNTIME_DIR", &scratch.root)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
        };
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

/// The viewer on the fixture with exactly the `env` given among the
/// signals and `PATH` the scratch directory alone, once its first frame
/// is up.
fn view(scratch: &Scratch, session: &str, env: &[(&str, &str)], set: &[&str]) -> Harness {
    let unset: String = SIGNALS.iter().map(|name| format!(" -u {name}")).collect();
    let vars: String = env.iter().map(|(n, v)| format!(" {n}='{v}'")).collect();
    let sets: String = set.iter().map(|s| format!(" --set '{s}'")).collect();
    let line = format!(
        "XDG_RUNTIME_DIR='{}' exec env{unset}{vars} PATH='{}' '{}' --no-query{sets} \
         --session {session} '{}'",
        scratch.root.display(),
        scratch.bin.display(),
        codeless().display(),
        fixture().display()
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = {
        let _fork = FORK.lock().unwrap_or_else(|e| e.into_inner());
        Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap()
    };
    harness
        .wait_for(|s| s.rows().iter().any(|r| !r.is_empty()), TIMEOUT)
        .unwrap();
    harness
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

fn wait_for_hello(harness: &Harness) {
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(HELLO),
            TIMEOUT,
        )
        .unwrap();
}

fn wait_for_file(path: &Path, want: &str) {
    let give_up = Instant::now() + TIMEOUT;
    while fs::read_to_string(path).ok().as_deref() != Some(want) {
        assert!(
            Instant::now() < give_up,
            "{} never held {want:?}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Gives a program that must not have run the time it would need.
fn settle() {
    std::thread::sleep(Duration::from_millis(300));
}

const BOTH: &[&str] = &["clipboard=osc52+native"];

// With the terminal entered, on a PTY.

#[test]
fn auto_in_zellij_with_a_display_sends_one_osc_52_and_starts_the_program() {
    let scratch = Scratch::new();
    scratch.fake("xclip");
    let harness = view(&scratch, "v1", &[("ZELLIJ", "0"), ("DISPLAY", ":0")], &[]);
    assert_eq!(
        scratch.ok("v1", &["clip.copy", "text=hello"]),
        json!({ "bytes": 5, "truncated": false })
    );
    wait_for_hello(&harness);
    wait_for_file(&scratch.recorded("xclip", "stdin"), "hello");
    settle();
    assert_eq!(written(&harness).matches("\x1b]52;").count(), 1);
    quit(&harness);
}

#[test]
fn both_ways_with_no_program_on_the_path_succeeds_and_says_the_native_leg_did_not_go() {
    let scratch = Scratch::new();
    let harness = view(&scratch, "v2", &[("DISPLAY", ":0")], BOTH);
    let result = scratch.ok("v2", &["clip.copy", "text=hello"]);
    assert_eq!(result["bytes"], 5, "{result}");
    assert_eq!(result["truncated"], false, "{result}");
    assert_eq!(result["failed"]["mechanism"], "native", "{result}");
    assert_eq!(result["failed"]["kind"], "clip.native_missing", "{result}");
    assert!(result["failed"]["message"].as_str().is_some(), "{result}");
    wait_for_hello(&harness);
    quit(&harness);
}

// In a headless session, where no terminal is entered.

#[test]
fn headless_with_the_program_succeeds_through_it_and_says_osc_52_did_not_go() {
    let scratch = Scratch::new();
    scratch.fake("xclip");
    let _server = Headless::start(&scratch, "h1", &[("DISPLAY", ":0")], BOTH);
    let result = scratch.ok("h1", &["clip.copy", "text=hello"]);
    assert_eq!(result["bytes"], 5, "{result}");
    assert_eq!(result["truncated"], false, "{result}");
    assert_eq!(result["failed"]["mechanism"], "osc52", "{result}");
    assert_eq!(result["failed"]["kind"], "term.no_terminal", "{result}");
    assert!(result["failed"]["message"].as_str().is_some(), "{result}");
    wait_for_file(&scratch.recorded("xclip", "stdin"), "hello");
}

#[test]
fn headless_with_no_program_fails_as_osc_52_does_with_the_native_failure_in_data() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "h2", &[("DISPLAY", ":0")], BOTH);
    let error = scratch.err("h2", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1006, "{error}");
    assert_eq!(error["data"]["kind"], "term.no_terminal", "{error}");
    assert_eq!(
        error["data"]["native"]["kind"], "clip.native_missing",
        "{error}"
    );
    assert!(
        error["data"]["native"]["message"].as_str().is_some(),
        "{error}"
    );
}

#[test]
fn run_has_no_terminal_either_so_the_program_alone_carries_the_copy() {
    let scratch = Scratch::new();
    scratch.fake("xclip");
    let mut command = common::command(codeless());
    command
        .args([
            "run",
            "--set",
            "clipboard=osc52+native",
            "clip.copy",
            "text=hello",
        ])
        .env_remove("CODELESS")
        .env("DISPLAY", ":0")
        .env("PATH", &scratch.bin)
        .env("XDG_RUNTIME_DIR", &scratch.root);
    for name in SIGNALS.iter().filter(|name| **name != "DISPLAY") {
        command.env_remove(name);
    }
    let output = {
        let _fork = FORK.lock().unwrap_or_else(|e| e.into_inner());
        command.output().unwrap()
    };
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["failed"]["mechanism"], "osc52", "{result}");
    assert_eq!(result["failed"]["kind"], "term.no_terminal", "{result}");
    wait_for_file(&scratch.recorded("xclip", "stdin"), "hello");
}

// The cap applies once, before either leg.

#[test]
fn above_the_cap_neither_leg_sends() {
    let scratch = Scratch::new();
    scratch.fake("xclip");
    let harness = view(&scratch, "c1", &[("DISPLAY", ":0")], BOTH);
    let over = "a".repeat(CAP + 5);
    let error = scratch.err("c1", &["clip.copy", &format!("text={over}")]);
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "clip.too_large", "{error}");
    settle();
    assert!(!scratch.ran("xclip"), "a refused copy started the program");
    assert!(!written(&harness).contains("\x1b]52;"));
    quit(&harness);
}

#[test]
fn with_truncate_both_legs_get_the_same_cut_text() {
    let scratch = Scratch::new();
    scratch.fake("xclip");
    let harness = view(&scratch, "c2", &[("DISPLAY", ":0")], BOTH);
    let over = "a".repeat(CAP + 5);
    assert_eq!(
        scratch.ok(
            "c2",
            &["clip.copy", &format!("text={over}"), "truncate=true"]
        ),
        json!({ "bytes": CAP, "truncated": true })
    );
    wait_for_file(&scratch.recorded("xclip", "stdin"), &over[..CAP]);
    let sequence = format!("\x1b]52;c;{}\x1b\\", base64(&over.as_bytes()[..CAP]));
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(&sequence),
            TIMEOUT,
        )
        .unwrap();
    quit(&harness);
}

/// Standard base64 with padding, for the expected sequence only.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

// The policy.

#[test]
fn auto_in_a_multiplexer_reports_both_ways_whichever_multiplexer() {
    let scratch = Scratch::new();
    for (i, mux) in [
        ("ZELLIJ", "0"),
        ("TMUX", "/tmp/tmux-1000/default,1,0"),
        ("STY", "1.pts-0.host"),
    ]
    .into_iter()
    .enumerate()
    {
        let session = format!("m{i}");
        let _server = Headless::start(&scratch, &session, &[mux, ("DISPLAY", ":0")], &[]);
        assert_eq!(
            scratch.ok(&session, &["clip.policy"]),
            json!({ "policy": "auto", "mechanism": "osc52+native" }),
            "{mux:?}"
        );
    }
}

#[test]
fn auto_in_a_multiplexer_with_no_display_is_osc_52_alone() {
    if cfg!(target_os = "macos") {
        return; // there a clipboard needs no display
    }
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "m3", &[("ZELLIJ", "0")], &[]);
    assert_eq!(
        scratch.ok("m3", &["clip.policy"]),
        json!({ "policy": "auto", "mechanism": "osc52" })
    );
}

#[test]
fn auto_outside_a_multiplexer_is_as_it_was() {
    let scratch = Scratch::new();
    let _local = Headless::start(&scratch, "o1", &[("DISPLAY", ":0")], &[]);
    assert_eq!(
        scratch.ok("o1", &["clip.policy"]),
        json!({ "policy": "auto", "mechanism": "native" })
    );
    let _ssh = Headless::start(&scratch, "o2", &[("SSH_CONNECTION", "a 1 b 22")], &[]);
    assert_eq!(
        scratch.ok("o2", &["clip.policy"]),
        json!({ "policy": "auto", "mechanism": "osc52" })
    );
}

#[test]
fn the_policy_is_accepted_named_and_config_get_gives_it() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "n1", &[("DISPLAY", ":0")], &[]);
    assert_eq!(
        scratch.ok("n1", &["clip.policy", "policy=osc52+native"]),
        json!({ "policy": "osc52+native", "mechanism": "osc52+native" })
    );
    assert_eq!(
        scratch.ok("n1", &["config.get", "name=clipboard"]),
        json!("osc52+native")
    );
}

#[test]
fn the_policy_named_is_both_ways_whatever_the_environment() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "n2", &[("SSH_CONNECTION", "a 1 b 22")], BOTH);
    assert_eq!(
        scratch.ok("n2", &["clip.policy"]),
        json!({ "policy": "osc52+native", "mechanism": "osc52+native" })
    );
}

#[test]
fn policy_osc52_in_a_multiplexer_reports_osc52_and_copies_one_way() {
    let scratch = Scratch::new();
    scratch.fake("xclip");
    let harness = view(
        &scratch,
        "n3",
        &[("ZELLIJ", "0"), ("DISPLAY", ":0")],
        &["clipboard=osc52"],
    );
    assert_eq!(
        scratch.ok("n3", &["clip.policy"]),
        json!({ "policy": "osc52", "mechanism": "osc52" })
    );
    scratch.ok("n3", &["clip.copy", "text=hello"]);
    wait_for_hello(&harness);
    settle();
    assert!(!scratch.ran("xclip"), "osc52 started the native program");
    quit(&harness);
}
