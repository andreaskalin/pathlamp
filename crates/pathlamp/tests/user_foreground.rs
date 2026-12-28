//! `foreground` user commands on the real binary: in the viewer, in a
//! PTY, the program takes the terminal over and gives it back (modes,
//! keys, redraw, timeout, Ctrl-C); without a terminal (`pathlamp run`,
//! `serve --headless`) it runs on pathlamp's own standard streams.

#![cfg(unix)]

mod common;

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use pathlamp_ptytest::{Harness, Modes, Options, Screen, Signal, Size};
use serde_json::{Value, json};

/// Generous, so a loaded machine does not fail a test; every wait ends
/// as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const SESSION: &str = "fg1";

/// The modes pathlamp holds the terminal in.
const ENTERED: Modes = Modes {
    raw: true,
    alternate_screen: true,
    cursor_visible: false,
    bracketed_paste: true,
};

/// The modes a program run in the foreground finds.
const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// What the fixture program prints before it reads.
const PROMPT: &str = "QUOKKA>";

/// The key bound to `user.fg`: unbound in every shipped profile.
const KEY: &str = "z";

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A private directory with the configuration, a runtime directory, the
/// document and the fixture program; removed on drop. Nothing in it is
/// named like a word the tests look for on the screen.
struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = common::scratch("cl-fgv-", "/run/pathlamp/fg1.sock");
        fs::create_dir_all(dir.path().join("run")).unwrap();
        let scratch = Scratch {
            root: fs::canonicalize(dir.path()).unwrap(),
            _dir: dir,
        };
        let mut document = String::new();
        for n in 1..=200 {
            writeln!(document, "row {n:03} of the document").unwrap();
        }
        fs::write(scratch.document(), document).unwrap();
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn document(&self) -> PathBuf {
        self.path("doc.txt")
    }

    fn config(&self) -> PathBuf {
        self.path("config.toml")
    }

    /// Declares `user.fg` as a `#!/bin/sh` program running `body`, in
    /// foreground mode with `fields` added, bound to [`KEY`].
    fn declare(&self, body: &str, fields: &str) {
        let program = self.path("prog");
        fs::write(
            &program,
            format!("#!/bin/sh\n: > '{}'\n{body}\n", self.started().display()),
        )
        .unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            self.config(),
            format!(
                "[commands.fg]\nrun = \"{}\"\nmode = \"foreground\"\n{fields}\n\n\
                 [keys.document]\n\"{KEY}\" = \"user.fg\"\n",
                program.display()
            ),
        )
        .unwrap();
    }

    /// The program that prints [`PROMPT`], reads a line from its stdin,
    /// writes it to `got` and prints it back.
    fn declare_echo(&self) {
        self.declare(
            &format!(
                "printf '{PROMPT} '\nread line\nprintf '%s' \"$line\" > '{}'\nprintf 'ECHOED %s\\n' \"$line\"",
                self.got().display()
            ),
            "",
        );
    }

    fn got(&self) -> PathBuf {
        self.path("got")
    }

    /// Made by the program as the first thing it does.
    fn started(&self) -> PathBuf {
        self.path("started")
    }

    /// Waits for the program's prompt; a failure says whether the
    /// program started at all.
    fn wait_prompting(&self, harness: &Harness) {
        if let Err(error) = harness.wait_for(prompting, TIMEOUT) {
            panic!(
                "no prompt; the program started: {}; {error}",
                self.started().exists()
            );
        }
    }

    /// `pathlamp ARGS` with this configuration and runtime directory.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = common::command(pathlamp());
        command
            .arg("--config")
            .arg(self.config())
            .args(args)
            .env("XDG_RUNTIME_DIR", self.path("run"))
            .env("HOME", &self.root)
            .env("PATH", "/usr/bin:/bin")
            .env_remove("PATHLAMP_SOCKET")
            .env_remove("PATHLAMP_SESSION")
            .env_remove("PATHLAMP_CONFIG")
            .current_dir(&self.root);
        command
    }

    /// The viewer on the document in a PTY, on its socket `fg1`, once
    /// the document is drawn and the socket accepts.
    fn viewer(&self) -> Harness {
        let line = format!(
            "ulimit -c 0; exec env XDG_RUNTIME_DIR='{}' '{}' --no-query --config '{}' --session {SESSION} '{}'",
            self.path("run").display(),
            pathlamp().display(),
            self.config().display(),
            self.document().display()
        );
        let options = Options {
            no_query: false,
            ..Options::default()
        };
        let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
        harness.wait_for(at_the_top, TIMEOUT).unwrap();
        let socket = self
            .path("run")
            .join("pathlamp")
            .join(format!("{SESSION}.sock"));
        until("the socket to accept", || Stream::connect(&socket).ok());
        assert_eq!(harness.modes().unwrap(), ENTERED);
        harness
    }

    /// `pathlamp ctl --session fg1 --wait ARGS`, started.
    fn ctl_wait(&self, args: &[&str]) -> Child {
        let mut command = self.command(&["ctl", "--session", SESSION, "--wait"]);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }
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

/// The first row of the document on the screen (below the
/// breadcrumbs).
fn first_document_row(screen: &Screen) -> Option<&String> {
    screen
        .rows()
        .iter()
        .find(|row| row.contains("of the document"))
}

/// The viewer's screen with the document at its top, and nothing of the
/// program's left on it.
fn at_the_top(screen: &Screen) -> bool {
    first_document_row(screen).is_some_and(|row| row.starts_with("row 001"))
        && !screen.contains(PROMPT)
        && !screen.contains("ECHOED")
}

/// The program's prompt is on the screen.
fn prompting(screen: &Screen) -> bool {
    screen.contains(PROMPT)
}

/// Line numbers are shown, and the document is at its top: its first
/// row has the number before its text.
fn numbered_at_the_top(screen: &Screen) -> bool {
    first_document_row(screen)
        .is_some_and(|row| row.contains("row 001") && !row.starts_with("row 001"))
        && !screen.contains(PROMPT)
}

#[test]
fn the_program_reads_what_is_typed_and_pathlamp_takes_the_terminal_back_and_redraws() {
    let scratch = Scratch::new();
    scratch.declare_echo();
    let harness = scratch.viewer();
    harness.send_keys(KEY).unwrap();
    scratch.wait_prompting(&harness);
    harness.send_keys("hello there\r").unwrap();
    harness.wait_for(at_the_top, TIMEOUT).unwrap();
    assert_eq!(fs::read_to_string(scratch.got()).unwrap(), "hello there");
    assert_eq!(harness.modes().unwrap(), ENTERED);
}

#[test]
fn while_the_program_runs_the_terminal_is_in_the_modes_a_program_expects() {
    let scratch = Scratch::new();
    scratch.declare_echo();
    let harness = scratch.viewer();
    harness.send_keys(KEY).unwrap();
    scratch.wait_prompting(&harness);
    assert_eq!(harness.modes().unwrap(), RESTORED);
    harness.send_keys("done\r").unwrap();
    harness.wait_for(at_the_top, TIMEOUT).unwrap();
    assert_eq!(harness.modes().unwrap(), ENTERED);
}

#[test]
fn keys_typed_while_the_program_runs_reach_it_and_never_pathlamp() {
    let scratch = Scratch::new();
    scratch.declare_echo();
    let harness = scratch.viewer();
    harness.send_keys(KEY).unwrap();
    scratch.wait_prompting(&harness);
    // `G` goes to the end and `#` shows line numbers, were pathlamp to
    // read them.
    harness.send_keys("G#\r").unwrap();
    harness.wait_for(at_the_top, TIMEOUT).unwrap();
    assert_eq!(fs::read_to_string(scratch.got()).unwrap(), "G#");
    // A `#` now reaches pathlamp, after anything queued before it: had
    // the `#` above reached it too, this one would hide the numbers
    // again, and had the `G`, the top row would not be the first.
    harness.send_keys("#").unwrap();
    harness.wait_for(numbered_at_the_top, TIMEOUT).unwrap();
}

#[test]
fn a_program_over_its_timeout_is_killed_with_1005_and_the_terminal_is_taken_back() {
    let scratch = Scratch::new();
    scratch.declare(
        &format!("printf '{PROMPT} '\nexec sleep 30"),
        "timeout = \"1s\"",
    );
    let harness = scratch.viewer();
    let ctl = scratch.ctl_wait(&["user.fg"]);
    scratch.wait_prompting(&harness);
    let output = ctl.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1005, "{error}");
    assert_eq!(error["data"]["kind"], "user.timeout", "{error}");
    harness.wait_for(at_the_top, TIMEOUT).unwrap();
    assert_eq!(harness.modes().unwrap(), ENTERED);
}

#[test]
fn ctrl_c_typed_to_the_program_ends_it_and_pathlamp_runs_on() {
    let scratch = Scratch::new();
    scratch.declare_echo();
    let harness = scratch.viewer();
    harness.send_keys(KEY).unwrap();
    scratch.wait_prompting(&harness);
    harness.send_raw(&[0x03]).unwrap();
    harness.wait_for(at_the_top, TIMEOUT).unwrap();
    assert_eq!(harness.modes().unwrap(), ENTERED);
    assert!(!scratch.got().exists(), "the program read a line");
    // Still running and reading keys.
    harness.send_keys("#").unwrap();
    harness.wait_for(numbered_at_the_top, TIMEOUT).unwrap();
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

/// Sent to pathlamp alone, not typed.
#[test]
fn guard_sigint_and_sigquit_to_pathlamp_do_nothing_while_the_program_runs() {
    let scratch = Scratch::new();
    scratch.declare_echo();
    let harness = scratch.viewer();
    harness.send_keys(KEY).unwrap();
    scratch.wait_prompting(&harness);
    harness.signal(Signal::Int).unwrap();
    harness.signal(Signal::Quit).unwrap();
    // Time for what would end it to do so.
    std::thread::sleep(Duration::from_millis(500));
    harness.send_keys("still here\r").unwrap();
    harness.wait_for(at_the_top, TIMEOUT).unwrap();
    assert_eq!(fs::read_to_string(scratch.got()).unwrap(), "still here");
    assert_eq!(harness.modes().unwrap(), ENTERED);
    harness.send_keys("q").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!((status.signal(), status.exit_code()), (None, 0));
}

/// Once the program is over, they are the viewer's again.
#[test]
fn sigint_after_the_program_gives_the_terminal_back_and_ends_with_130() {
    let scratch = Scratch::new();
    scratch.declare_echo();
    let harness = scratch.viewer();
    harness.send_keys(KEY).unwrap();
    scratch.wait_prompting(&harness);
    harness.send_keys("done\r").unwrap();
    harness.wait_for(at_the_top, TIMEOUT).unwrap();
    // It has read a key: the program is over for it.
    harness.send_keys("#").unwrap();
    harness.wait_for(numbered_at_the_top, TIMEOUT).unwrap();
    harness.signal(Signal::Int).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!((status.signal(), status.exit_code()), (None, 130));
    assert_eq!(harness.modes().unwrap(), RESTORED);
}

/// Waits for `child` and returns its output; it must exit 0.
fn succeeded(child: Child) -> Output {
    let output = child.wait_with_output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

/// The last line of `output`'s stdout, as JSON.
fn last_json(output: &Output) -> Value {
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(text.lines().last().unwrap()).unwrap()
}

#[test]
fn under_pathlamp_run_the_program_has_pathlamp_s_streams_and_the_result_its_exit_status() {
    let scratch = Scratch::new();
    scratch.declare("echo out-of-the-program\nexit 7", "");
    let child = scratch
        .command(&["run", "user.fg", "--wait"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let output = succeeded(child);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.starts_with("out-of-the-program\n"), "{text}");
    assert_eq!(
        last_json(&output),
        json!({"exit": 7, "stdout": "", "stderr": "", "truncated": false})
    );
}

/// `serve --headless` on the session `fg1`, its stdout into `out`;
/// killed on drop.
struct Server(Child);

impl Server {
    fn start(scratch: &Scratch, out: &Path) -> Server {
        let stderr = scratch.path("server.stderr");
        let child = scratch
            .command(&[
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "80x24",
            ])
            .stdin(Stdio::null())
            .stdout(fs::File::create(out).unwrap())
            .stderr(common::stderr_to(&stderr))
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = scratch
            .path("run")
            .join("pathlamp")
            .join(format!("{SESSION}.sock"));
        until("the socket to accept", || {
            common::assert_running(&mut server.0, &socket, &stderr);
            Stream::connect(&socket).ok()
        });
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn in_a_headless_session_the_program_has_the_server_s_streams_and_no_terminal_is_needed() {
    let scratch = Scratch::new();
    scratch.declare("echo out-of-the-program\nexit 7", "");
    let out = scratch.path("server-out");
    let _server = Server::start(&scratch, &out);
    let output = succeeded(scratch.ctl_wait(&["user.fg"]));
    assert_eq!(
        last_json(&output),
        json!({"exit": 7, "stdout": "", "stderr": "", "truncated": false})
    );
    assert_eq!(
        fs::read_to_string(out).unwrap(),
        "out-of-the-program\n",
        "the program wrote on the server's stdout"
    );
}

#[test]
fn a_foreground_program_declared_commands_runs_nothing_it_wrote_and_has_only_its_exit() {
    let scratch = Scratch::new();
    scratch.declare(
        "echo 'config.set name=view.wrap value=false'\nexit 0",
        "stdout = \"commands\"",
    );
    let out = scratch.path("server-out");
    let _server = Server::start(&scratch, &out);
    let before = last_json(&succeeded(
        scratch.ctl_wait(&["config.get", "name=view.wrap"]),
    ));
    let output = succeeded(scratch.ctl_wait(&["user.fg"]));
    assert_eq!(
        last_json(&output),
        json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false})
    );
    let after = last_json(&succeeded(
        scratch.ctl_wait(&["config.get", "name=view.wrap"]),
    ));
    assert_eq!(after, before);
}
