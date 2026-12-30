//! A panic outside the viewer is written as the viewer writes one: every
//! line sanitised. Story panic-text-is-plain.
//!
//! The panics are forced by a hook of debug builds,
//! `PATHLAMP_DEBUG_PANIC=PLACE:TEXT`.

#![cfg(all(unix, debug_assertions))]

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_text::sanitise_line;

const TIMEOUT: Duration = Duration::from_secs(20);

/// Readable words around ESC, BEL, DEL, U+009B, U+202E and a newline.
const HOSTILE: &str = "before\u{1b}]0;pwned\u{7}\u{7f}\u{9b}31m\u{202e}\nafter";

/// The exit status of a panic on the main thread.
const PANICKED: i32 = 101;

/// Where the panic is said to be, up to the line number.
const PLACE: &str = "panicked at crates/pathlamp/src/main.rs:";

/// Each mode with the place where it is made to panic.
const MODES: [(&str, &[&str]); 5] = [
    (
        "serve",
        &["serve", "--headless", "--size", "80x24", "--session", "t"],
    ),
    ("mode", &["run", "doc.info"]),
    ("mode", &["render", "README.md"]),
    ("mode", &["ctl", "doc.info"]),
    ("mode", &["caps"]),
];

/// A private directory with a home, the XDG folders, a temp directory, a
/// runtime directory (`r`) and a `README.md`.
struct Rig {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Rig {
    fn new() -> Rig {
        let dir = common::scratch("pt-", "/r/pathlamp/t.sock");
        let root = fs::canonicalize(dir.path()).unwrap();
        for sub in ["home", "config", "state", "cache", "tmp", "r"] {
            fs::create_dir(root.join(sub)).unwrap();
        }
        fs::write(root.join("README.md"), "# Read me\n").unwrap();
        Rig { root, _dir: dir }
    }

    /// `program` in the rig's environment, told to panic at `place`.
    fn isolated(&self, mut command: Command, place: &str) -> Command {
        command
            .env("HOME", self.root.join("home"))
            .env("XDG_CONFIG_HOME", self.root.join("config"))
            .env("XDG_STATE_HOME", self.root.join("state"))
            .env("XDG_CACHE_HOME", self.root.join("cache"))
            .env("XDG_RUNTIME_DIR", self.root.join("r"))
            .env("TMPDIR", self.root.join("tmp"))
            .env("PATHLAMP_DEBUG_PANIC", format!("{place}:{HOSTILE}"))
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .env_remove("RUST_BACKTRACE")
            .env_remove("RUST_LIB_BACKTRACE")
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        command
    }

    fn command(&self, place: &str, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        command.args(args);
        self.isolated(command, place)
    }

    /// Runs `command` to its end: its exit status and standard error.
    fn finish(&self, mut command: Command) -> (i32, String) {
        let file = self.root.join("stderr");
        let child = command.stderr(common::stderr_to(&file)).spawn().unwrap();
        let mut child = Running(child);
        let give_up = Instant::now() + TIMEOUT;
        let status = loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < give_up, "timed out: {command:?}");
            std::thread::sleep(Duration::from_millis(10));
        };
        let code = status.code().expect("ended by a signal");
        (code, fs::read_to_string(&file).unwrap())
    }
}

/// A child, killed on drop if still running.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        if self.0.try_wait().unwrap().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// Fails when `stderr` holds a character that a terminal acts on.
#[track_caller]
fn assert_nothing_raw(stderr: &str) {
    let raw: Vec<char> = stderr
        .chars()
        .filter(|&c| (c.is_control() && c != '\n') || matches!(c, '\u{202a}'..='\u{202e}'))
        .collect();
    assert!(raw.is_empty(), "raw {raw:?} in {stderr:?}");
}

/// The viewer's form: the thread and the place on one line, the whole
/// text, sanitised, on the next, and no more.
#[track_caller]
fn assert_the_viewers_lines(stderr: &str, thread: &str) {
    assert_nothing_raw(stderr);
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(lines.len(), 2, "{stderr:?}");
    let head = format!("thread '{thread}' {PLACE}");
    assert!(lines[0].starts_with(&head), "{stderr:?}");
    assert_eq!(lines[1], sanitise_line(HOSTILE), "{stderr:?}");
}

/// Every mode, panicking: the status, then `check` of its standard error.
#[track_caller]
fn in_every_mode(check: impl Fn(&str)) {
    for (place, args) in MODES {
        let rig = Rig::new();
        let (code, stderr) = rig.finish(rig.command(place, args));
        assert_eq!(code, PANICKED, "{args:?}: {stderr:?}");
        check(&stderr);
    }
}

#[test]
fn a_panic_in_every_mode_is_written_sanitised() {
    in_every_mode(|stderr| assert_the_viewers_lines(stderr, "main"));
}

#[test]
fn a_panic_before_the_arguments_are_read_is_written_sanitised() {
    let rig = Rig::new();
    let (code, stderr) = rig.finish(rig.command("start", &["--no-such-option"]));
    assert_eq!(code, PANICKED, "{stderr:?}");
    assert_the_viewers_lines(&stderr, "main");
}

#[test]
fn a_panic_on_another_thread_is_written_sanitised_and_the_mode_goes_on() {
    let rig = Rig::new();
    let (code, stderr) = rig.finish(rig.command("thread", &["render", "README.md"]));
    assert_eq!(code, 0, "{stderr:?}");
    assert_the_viewers_lines(&stderr, "<unnamed>");
}

#[test]
fn a_backtrace_asked_for_follows_the_sanitised_text() {
    let rig = Rig::new();
    let mut command = rig.command("mode", &["run", "doc.info"]);
    command.env("RUST_BACKTRACE", "1");
    let (code, stderr) = rig.finish(command);
    assert_eq!(code, PANICKED, "{stderr:?}");
    assert_nothing_raw(&stderr);
    let said = format!("\n{}\nstack backtrace:\n", sanitise_line(HOSTILE));
    assert!(stderr.contains(&said), "{stderr:?}");
}
