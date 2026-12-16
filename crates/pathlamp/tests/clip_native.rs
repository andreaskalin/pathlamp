//! `clip.copy` with the native mechanism, as a black box: a headless
//! server whose `PATH` is a scratch directory of fake clipboard
//! programs, and whose display variables each test sets. A fake writes
//! its arguments and its standard input to files; the copy starts it and
//! does not wait, so the tests wait for the files.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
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

/// The native program this platform looks for first.
fn program() -> &'static str {
    common::native_backend().program
}

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A private runtime directory and, inside it, the `PATH` directory.
struct Scratch {
    root: tempfile::TempDir,
    bin: PathBuf,
}

impl Scratch {
    fn new() -> Scratch {
        let root = common::scratch("cl-nat-", "/pathlamp/bad.sock");
        let bin = root.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        Scratch { root, bin }
    }

    fn ctl(&self, session: &str, args: &[&str]) -> Output {
        common::command(pathlamp())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", self.root.path())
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
    /// records `<name>.args` and `<name>.stdin` (each written whole),
    /// and then runs `after`.
    fn fake(&self, name: &str, after: &str) {
        let args = self.root.path().join(format!("{name}.args"));
        let stdin = self.root.path().join(format!("{name}.stdin"));
        self.raw(
            name,
            0o755,
            &format!(
                "#!/bin/sh\nprintf '%s|' \"$@\" > '{a}.tmp'; /bin/mv '{a}.tmp' '{a}'\n\
                 /bin/cat > '{s}.tmp'; /bin/mv '{s}.tmp' '{s}'\n{after}\n",
                a = args.display(),
                s = stdin.display()
            ),
        );
    }

    fn raw(&self, name: &str, mode: u32, body: &str) {
        let path = self.bin.join(name);
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn recorded(&self, name: &str, what: &str) -> PathBuf {
        self.root.path().join(format!("{name}.{what}"))
    }

    fn ran(&self, name: &str) -> bool {
        self.recorded(name, "args").exists()
    }
}

/// A headless server with exactly the `env` given among the signals and
/// `PATH` the scratch directory alone.
struct Headless(Child);

impl Headless {
    fn start(scratch: &Scratch, session: &str, env: &[(&str, &str)], set: &[&str]) -> Headless {
        let mut command = common::command(pathlamp());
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
        let child = command
            .envs(env.iter().copied())
            .env("PATH", &scratch.bin)
            .env("XDG_RUNTIME_DIR", scratch.root.path())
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

const NATIVE: &[&str] = &["clipboard=native"];

#[test]
fn the_program_looked_for_first_is_pbcopy_on_macos_and_xclip_on_an_x_display() {
    let expected = if cfg!(target_os = "macos") {
        "pbcopy"
    } else {
        "xclip"
    };
    assert_eq!(program(), expected);
}

// Acceptance criteria.

#[cfg(target_os = "linux")]
#[test]
fn native_runs_xclip_for_the_clipboard_selection_with_the_text_on_stdin() {
    let scratch = Scratch::new();
    scratch.fake("xclip", "");
    let _server = Headless::start(&scratch, "x1", &[("DISPLAY", ":0")], NATIVE);
    let text = "it's \"quoted\" $(touch pwned) `x`; line\nsecond\u{e9}";
    assert_eq!(
        scratch.ok("x1", &["clip.copy", &format!("text={text}")]),
        json!({ "bytes": text.len(), "truncated": false })
    );
    wait_for_file(&scratch.recorded("xclip", "stdin"), text);
    wait_for_file(&scratch.recorded("xclip", "args"), "-selection|clipboard|");
}

#[cfg(target_os = "linux")]
#[test]
fn native_falls_back_to_xsel_with_its_clipboard_arguments() {
    let scratch = Scratch::new();
    scratch.fake("xsel", "");
    let _server = Headless::start(&scratch, "x2", &[("DISPLAY", ":0")], NATIVE);
    scratch.ok("x2", &["clip.copy", "text=hello"]);
    wait_for_file(&scratch.recorded("xsel", "stdin"), "hello");
    wait_for_file(&scratch.recorded("xsel", "args"), "--clipboard|--input|");
}

#[cfg(target_os = "linux")]
#[test]
fn wl_copy_is_preferred_under_wayland_even_with_xclip_and_xsel_present() {
    let scratch = Scratch::new();
    for name in ["wl-copy", "xclip", "xsel"] {
        scratch.fake(name, "");
    }
    let env = [("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "wayland-0")];
    let _server = Headless::start(&scratch, "w1", &env, NATIVE);
    scratch.ok("w1", &["clip.copy", "text=hello"]);
    wait_for_file(&scratch.recorded("wl-copy", "stdin"), "hello");
    // printf with no arguments prints its format once, with an empty field.
    wait_for_file(&scratch.recorded("wl-copy", "args"), "|");
    settle();
    assert!(!scratch.ran("xclip") && !scratch.ran("xsel"));
}

#[cfg(target_os = "linux")]
#[test]
fn xwayland_without_wl_copy_uses_xclip() {
    let scratch = Scratch::new();
    scratch.fake("xclip", "");
    let env = [("DISPLAY", ":0"), ("WAYLAND_DISPLAY", "wayland-0")];
    let _server = Headless::start(&scratch, "w2", &env, NATIVE);
    scratch.ok("w2", &["clip.copy", "text=hello"]);
    wait_for_file(&scratch.recorded("xclip", "stdin"), "hello");
}

#[cfg(target_os = "linux")]
#[test]
fn wl_copy_is_not_used_without_a_wayland_display() {
    let scratch = Scratch::new();
    scratch.fake("wl-copy", "");
    let _server = Headless::start(&scratch, "w3", &[("DISPLAY", ":0")], NATIVE);
    let error = scratch.err("w3", &["clip.copy", "text=hello"]);
    assert_eq!(error["data"]["kind"], "clip.native_missing", "{error}");
    settle();
    assert!(!scratch.ran("wl-copy"));
}

#[test]
fn no_backend_found_is_1004_and_the_message_says_what_was_looked_for() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "n1", &[("DISPLAY", ":0")], NATIVE);
    let error = scratch.err("n1", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.native_missing");
    let message = error["message"].as_str().unwrap();
    for name in common::native_programs() {
        assert!(message.contains(name), "{message}");
    }
    assert!(!message.contains("wl-copy"), "{message}");
}

#[test]
fn a_program_in_a_relative_path_entry_is_never_run() {
    let scratch = Scratch::new();
    scratch.fake(program(), "");
    let mut server = common::command(pathlamp());
    server
        .args([
            "serve",
            "--headless",
            "--session",
            "rel",
            "--size",
            "100x30",
        ])
        .args(["--set", "clipboard=native"])
        .env_remove("WAYLAND_DISPLAY")
        .env("DISPLAY", ":0")
        // The fake sits in `bin`, reachable only as a relative entry.
        .env(
            "PATH",
            format!(":.:bin:{}", scratch.root.path().join("none").display()),
        )
        .env("XDG_RUNTIME_DIR", scratch.root.path())
        .current_dir(scratch.root.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    let _server = Headless(server.spawn().unwrap());
    let give_up = Instant::now() + TIMEOUT;
    while scratch.ctl("rel", &["rpc.ping"]).status.code() != Some(0) {
        assert!(Instant::now() < give_up, "the server did not come up");
        std::thread::sleep(Duration::from_millis(20));
    }
    let error = scratch.err("rel", &["clip.copy", "text=hello"]);
    assert_eq!(error["data"]["kind"], "clip.native_missing", "{error}");
    settle();
    assert!(!scratch.ran(program()));
}

#[test]
fn a_backend_that_cannot_be_started_is_1004_like_the_command_mechanism() {
    let scratch = Scratch::new();
    scratch.raw(program(), 0o755, "#!/no/such/interpreter\n");
    let _server = Headless::start(&scratch, "s1", &[("DISPLAY", ":0")], NATIVE);
    let error = scratch.err("s1", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.native_spawn");
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .starts_with("cannot run the clipboard command `"),
        "{error}"
    );
}

#[test]
fn the_copy_returns_at_once_and_does_not_wait_for_the_backend() {
    let scratch = Scratch::new();
    scratch.fake(program(), "/bin/sleep 20");
    let _server = Headless::start(&scratch, "l1", &[("DISPLAY", ":0")], NATIVE);
    let start = Instant::now();
    scratch.ok("l1", &["clip.copy", "text=hello"]);
    assert!(start.elapsed() < Duration::from_secs(5));
    wait_for_file(&scratch.recorded(program(), "stdin"), "hello");
}

// The cap, as under osc52.

#[test]
fn the_cap_applies_under_native() {
    let scratch = Scratch::new();
    scratch.fake(program(), "");
    let _server = Headless::start(&scratch, "c1", &[("DISPLAY", ":0")], NATIVE);
    let over = "a".repeat(CAP + 5);
    let error = scratch.err("c1", &["clip.copy", &format!("text={over}")]);
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "clip.too_large");
    settle();
    assert!(
        !scratch.ran(program()),
        "a refused copy started the backend"
    );
    assert_eq!(
        scratch.ok(
            "c1",
            &["clip.copy", &format!("text={over}"), "truncate=true"]
        ),
        json!({ "bytes": CAP, "truncated": true })
    );
    wait_for_file(&scratch.recorded(program(), "stdin"), &over[..CAP]);
}

#[test]
fn text_exactly_at_the_cap_is_accepted_under_native() {
    let scratch = Scratch::new();
    scratch.fake(program(), "");
    let _server = Headless::start(&scratch, "c2", &[("DISPLAY", ":0")], NATIVE);
    let at = "b".repeat(CAP);
    assert_eq!(
        scratch.ok("c2", &["clip.copy", &format!("text={at}")]),
        json!({ "bytes": CAP, "truncated": false })
    );
    wait_for_file(&scratch.recorded(program(), "stdin"), &at);
}

// auto

#[test]
fn auto_on_a_local_session_reports_native_and_copies_through_the_backend() {
    let scratch = Scratch::new();
    scratch.fake(program(), "");
    let _server = Headless::start(&scratch, "a1", &[("DISPLAY", ":0")], &[]);
    assert_eq!(
        scratch.ok("a1", &["clip.policy"]),
        json!({ "policy": "auto", "mechanism": "native" })
    );
    scratch.ok("a1", &["clip.copy", "text=hello"]);
    wait_for_file(&scratch.recorded(program(), "stdin"), "hello");
}

#[test]
fn auto_with_no_backend_does_not_fall_back_to_osc_52_and_says_so() {
    let scratch = Scratch::new();
    let _server = Headless::start(&scratch, "a2", &[("DISPLAY", ":0")], &[]);
    let error = scratch.err("a2", &["clip.copy", "text=hello"]);
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.native_missing");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("osc52"), "{message}");
    assert!(message.contains("not"), "{message}");
}

#[test]
fn run_reaches_the_native_backend_too() {
    let scratch = Scratch::new();
    scratch.fake(program(), "");
    let output = common::command(pathlamp())
        .args([
            "run",
            "--set",
            "clipboard=native",
            "clip.copy",
            "text=hello",
        ])
        .env_remove("PATHLAMP")
        .env_remove("WAYLAND_DISPLAY")
        .env("DISPLAY", ":0")
        .env("PATH", &scratch.bin)
        .env("XDG_RUNTIME_DIR", scratch.root.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    wait_for_file(&scratch.recorded(program(), "stdin"), "hello");
}
