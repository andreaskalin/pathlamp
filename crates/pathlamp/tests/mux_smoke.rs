//! Smoke tests through real multiplexers: pathlamp runs in a tmux pane
//! and in a zellij pane, is driven from outside the way a person's keys
//! reach it, and the pane as the multiplexer holds it is compared with a
//! snapshot. They catch what the PTY harness alone cannot see: keys the
//! multiplexer re-encodes, sequences it strips, reflow on a resize, and
//! OSC 52 on its way out.
//!
//! The tests are ignored: `cargo xtask mux-smoke` runs them, after
//! checking that tmux and zellij are on `PATH` at their pinned versions.
//!
//! Every multiplexer here is private to its test. tmux runs its own
//! server on a socket in the test's scratch directory (`-S`), with its
//! own configuration file (`-f`); zellij runs with `ZELLIJ_SOCKET_DIR`
//! in the scratch directory and a scratch `HOME`. Every command they get
//! starts from a cleared environment, so a session the person running
//! the tests is sitting in (`TMUX`, `ZELLIJ`, `ZELLIJ_SESSION_NAME`) is
//! never seen, attached to or killed.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(50);
const SIZE: Size = Size { cols: 80, rows: 24 };
const SMALLER: Size = Size { cols: 60, rows: 20 };
/// The OSC 52 payload of `clip.copy text=hello`, without its terminator,
/// which a multiplexer may change.
const HELLO_52: &str = "\x1b]52;c;aGVsbG8=";
/// The session pathlamp's control socket is named after.
const SESSION: &str = "sm";

/// The fenced block that follows the line `marker` in the terminal
/// set-up guide, without its fences: the smoke tests run the lines the
/// guide tells a reader to use, so a guide that breaks the clipboard
/// fails them.
fn guide_block(marker: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/terminal-setup.md");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut lines = text.lines().skip_while(|l| l.trim() != marker).skip(1);
    let fence = lines
        .find(|l| !l.trim().is_empty())
        .unwrap_or_else(|| panic!("nothing after {marker} in the guide"));
    assert!(
        fence.starts_with("```"),
        "{marker} is not followed by a block"
    );
    let mut block: Vec<&str> = lines.take_while(|l| !l.starts_with("```")).collect();
    block.push("");
    block.join("\n")
}

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// `name` looked up on `PATH`, as an absolute path: the PTY harness sets
/// no `PATH`, so a program it starts is named in full.
fn program(name: &str) -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| {
            fs::metadata(candidate)
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
        .unwrap_or_else(|| panic!("{name} is not on PATH; `cargo xtask mux-smoke` checks this"))
}

/// The document every test shows: a heading and more lines than fit.
fn document() -> String {
    let mut text = String::from("# Smoke\n\nThrough a multiplexer.\n\n");
    for n in 1..=40 {
        text.push_str(&format!("Line {n} of the smoke document.\n\n"));
    }
    text
}

/// Calls `probe` until it answers, or panics with what it last saw.
fn poll<T>(what: &str, probe: impl FnMut() -> Result<T, String>) -> T {
    poll_with(what, String::new, probe)
}

/// Like [`poll`], with `context` appended to the panic message.
fn poll_with<T>(
    what: &str,
    context: impl Fn() -> String,
    mut probe: impl FnMut() -> Result<T, String>,
) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        match probe() {
            Ok(value) => return value,
            Err(last) if Instant::now() >= give_up => {
                panic!(
                    "timed out waiting for {what}; last seen:\n{last}{}",
                    context()
                )
            }
            Err(_) => std::thread::sleep(POLL),
        }
    }
}

/// Runs `command` to its end, its output captured, and kills it if it
/// takes longer than [`TIMEOUT`]: a multiplexer client that hangs fails
/// the test instead of the job.
fn bounded(command: &mut Command) -> Output {
    try_bounded(command, TIMEOUT)
        .unwrap_or_else(|| panic!("{command:?} did not end within {TIMEOUT:?}"))
}

/// Runs `command` to its end, its output captured; `None` if it was still
/// running after `limit` and had to be killed (and reaped).
fn try_bounded(command: &mut Command, limit: Duration) -> Option<Output> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("cannot start {command:?}: {e}"));
    let give_up = Instant::now() + limit;
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= give_up {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(POLL);
    }
    Some(child.wait_with_output().unwrap())
}

/// A private, short directory (a socket path has a length limit) with
/// the document, a runtime directory for pathlamp's control socket, and
/// a start script for the pane. Removed on drop.
struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new(kind: &str) -> Scratch {
        let dir = common::scratch(&format!("mx-{kind}-"), "/run/pathlamp/sm.sock");
        for sub in ["doc", "run", "home"] {
            fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        fs::write(dir.path().join("doc/smoke.md"), document()).unwrap();
        let scratch = Scratch(dir);
        let start = format!(
            "cd '{}' && XDG_RUNTIME_DIR='{}' exec '{}' --no-query --session {SESSION} < smoke.md",
            scratch.path("doc").display(),
            scratch.path("run").display(),
            pathlamp().display()
        );
        scratch.write_script("start.sh", &start);
        scratch
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn write_script(&self, name: &str, body: &str) {
        let path = self.path(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// `pathlamp ctl` against the viewer in the pane; its result on success.
    fn ctl(&self, args: &[&str]) -> String {
        let output = bounded(
            common::command(pathlamp())
                .args(["ctl", "--session", SESSION])
                .args(args)
                .env_clear()
                .env("XDG_RUNTIME_DIR", self.path("run"))
                .env("HOME", self.path("home")),
        );
        assert!(output.status.success(), "ctl {args:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Waits until the viewer's control socket answers.
    fn wait_for_socket(&self) {
        poll("the viewer's control socket", || {
            let output = bounded(
                common::command(pathlamp())
                    .args(["ctl", "--session", SESSION, "session.info"])
                    .env_clear()
                    .env("XDG_RUNTIME_DIR", self.path("run"))
                    .env("HOME", self.path("home")),
            );
            if output.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&output.stderr).into_owned())
            }
        });
    }
}

/// A pane's text with trailing blanks removed from every line and
/// trailing empty lines dropped, so the snapshot does not depend on how
/// a multiplexer pads.
fn trimmed(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let end = lines
        .iter()
        .rposition(|l| !l.is_empty())
        .map_or(0, |i| i + 1);
    lines[..end].join("\n")
}

/// Whether `pane` is a whole frame drawn at `size`: as many lines as
/// rows, none wider, and at the bottom the status line of the document
/// (standard input, named `-`) scrolled to `percent`.
fn shows(pane: &str, size: Size, percent: &str) -> bool {
    let lines: Vec<&str> = pane.lines().collect();
    lines.len() == usize::from(size.rows)
        && lines
            .iter()
            .all(|l| l.chars().count() <= usize::from(size.cols))
        && lines
            .last()
            .is_some_and(|l| l.starts_with(" - ") && l.ends_with(&format!(" {percent}")))
}

/// A private tmux server: its own socket and configuration file in the
/// scratch directory, a cleared environment. Dropping it kills that
/// server and nothing else.
struct Tmux {
    program: PathBuf,
    scratch: Scratch,
}

impl Tmux {
    fn start() -> Tmux {
        let scratch = Scratch::new("tm");
        // The guide's lines (`set-clipboard on` keeps an application's
        // OSC 52 in a paste buffer even with no outer terminal), then
        // the test's own: `default-terminal` fixes the `TERM` pathlamp
        // sees, `status off` leaves the pane the whole terminal, and
        // `remain-on-exit` keeps the pane, so its exit status can be
        // read after `q`.
        fs::write(
            scratch.path("tmux.conf"),
            guide_block("<!-- tmux.conf -->")
                + "set -g default-terminal tmux-256color\n\
                   set -g status off\n\
                   set -g remain-on-exit on\n",
        )
        .unwrap();
        let tmux = Tmux {
            program: program("tmux"),
            scratch,
        };
        let start = tmux.scratch.path("start.sh");
        let start = start.to_str().unwrap();
        tmux.ok(&["new-session", "-d", "-x", "80", "-y", "24", start]);
        tmux
    }

    fn run(&self, args: &[&str]) -> Output {
        bounded(
            Command::new(&self.program)
                .arg("-S")
                .arg(self.scratch.path("tmux.sock"))
                .arg("-f")
                .arg(self.scratch.path("tmux.conf"))
                .args(args)
                .env_clear()
                .env("HOME", self.scratch.path("home"))
                .env("LANG", "C.UTF-8")
                .env("TZ", "UTC")
                .env("TERM", "xterm-256color"),
        )
    }

    fn ok(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(output.status.success(), "tmux {args:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn capture(&self) -> String {
        trimmed(&self.ok(&["capture-pane", "-p"]))
    }

    /// Waits until the captured pane passes `check`, and returns it.
    fn wait_for(&self, what: &str, check: impl Fn(&str) -> bool) -> String {
        poll(&format!("the tmux pane: {what}"), || {
            let pane = self.capture();
            if check(&pane) { Ok(pane) } else { Err(pane) }
        })
    }
}

impl Drop for Tmux {
    fn drop(&mut self) {
        let _ = self.run(&["kill-server"]);
    }
}

#[test]
#[ignore = "needs tmux; run by `cargo xtask mux-smoke`"]
fn tmux_pane_shows_keys_resize_clipboard_and_quit() {
    let tmux = Tmux::start();
    let start = tmux.wait_for("the document", |p| shows(p, SIZE, "0%"));
    insta::assert_snapshot!("tmux_start", start);
    tmux.scratch.wait_for_socket();

    tmux.ok(&["send-keys", "G"]);
    let end = tmux.wait_for("its end", |p| shows(p, SIZE, "99%"));
    insta::assert_snapshot!("tmux_after_keys", end);

    tmux.scratch.ctl(&["clip.copy", "text=hello"]);
    let buffer = poll("tmux's paste buffer", || {
        let output = tmux.run(&["show-buffer"]);
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        if text == "hello" { Ok(text) } else { Err(text) }
    });
    assert_eq!(buffer, "hello");

    tmux.ok(&["resize-window", "-x", "60", "-y", "20"]);
    let resized = tmux.wait_for("60x20", |p| shows(p, SMALLER, "99%"));
    insta::assert_snapshot!("tmux_resized", resized);

    tmux.ok(&["send-keys", "q"]);
    let status = poll("the pane's command to exit", || {
        let dead = tmux.ok(&["display-message", "-p", "#{pane_dead} #{pane_dead_status}"]);
        match dead.trim() {
            status if status.starts_with("1 ") => Ok(status.to_string()),
            other => Err(other.to_string()),
        }
    });
    assert_eq!(status, "1 0", "pathlamp's exit status in the pane");
}

/// A private zellij session hosted by the PTY harness: its socket
/// directory and `HOME` are in the scratch directory, its configuration
/// and layout are files there. Dropping it kills that session by name,
/// in that socket directory, and nothing else.
struct Zellij {
    program: PathBuf,
    name: String,
    harness: Harness,
    scratch: Scratch,
}

impl Zellij {
    fn start() -> Zellij {
        let scratch = Scratch::new("zj");
        let panes = format!(
            "    pane command=\"{}\" {{\n        close_on_exit true\n    }}\n",
            scratch.path("start.sh").display()
        );
        Zellij::start_with(scratch, &panes)
    }

    /// A session in `scratch` whose layout holds `panes`, KDL `pane`
    /// nodes. It returns once the session answers: zellij 0.45.1's
    /// server sometimes panics while it starts (`Option::unwrap()` on a
    /// `None` at zellij-server `lib.rs:1462`, seen under load and in the
    /// CI container), which leaves "There is no active session!" or a
    /// client that never answers. A session that does not come up is
    /// killed and started again, [`ATTEMPTS`] times in all; when none
    /// does, the message has zellij's own log.
    fn start_with(scratch: Scratch, panes: &str) -> Zellij {
        fs::create_dir_all(scratch.path("zsock")).unwrap();
        fs::create_dir_all(scratch.path("tmp")).unwrap();
        // The configuration and the layout are in the configuration
        // directory of the private `HOME`, the layout named: given by
        // path, next to a `--config` file, zellij 0.45.1 started its
        // default layout instead. No frames, no bars, no tips: the pane
        // is the whole terminal.
        let config_dir = scratch.path("home/.config/zellij");
        fs::create_dir_all(config_dir.join("layouts")).unwrap();
        fs::write(
            config_dir.join("config.kdl"),
            guide_block("<!-- config.kdl -->")
                + "pane_frames false\n\
                   show_startup_tips false\n\
                   show_release_notes false\n\
                   session_serialization false\n\
                   mouse_mode false\n\
                   copy_on_select false\n",
        )
        .unwrap();
        fs::write(
            config_dir.join("layouts/smoke.kdl"),
            format!("layout {{\n{panes}}}\n"),
        )
        .unwrap();
        let program = program("zellij");
        let mut seen = String::new();
        for attempt in 1..=ATTEMPTS {
            let name = format!(
                "pathlamp-smoke-{}-{attempt}",
                scratch.0.path().file_name().unwrap().to_string_lossy()
            );
            let attempt_from = log_len(&scratch);
            let socket_dir = format!("ZELLIJ_SOCKET_DIR={}", scratch.path("zsock").display());
            let tmp = format!("TMPDIR={}", scratch.path("tmp").display());
            let home = format!("HOME={}", scratch.path("home").display());
            // The harness clears the environment; `env` adds the private
            // socket directory and home before zellij starts.
            let harness = Harness::spawn(
                "/usr/bin/env",
                &[
                    &socket_dir,
                    &tmp,
                    &home,
                    program.to_str().unwrap(),
                    "--session",
                    &name,
                    "--new-session-with-layout",
                    "smoke",
                ],
                SIZE,
                Options {
                    no_query: false,
                    ..Options::default()
                },
            )
            .unwrap();
            match wait_until_ready(&program, &scratch, &name, attempt_from) {
                Ok(()) => {
                    return Zellij {
                        program,
                        name,
                        harness,
                        scratch,
                    };
                }
                Err(last) => {
                    seen.push_str(&format!("attempt {attempt}: {last}\n"));
                    kill_session(&program, &scratch, &name);
                    drop(harness);
                }
            }
        }
        panic!(
            "no zellij session came up in {ATTEMPTS} attempts:\n{seen}{}",
            zellij_log(&scratch, 0)
        )
    }

    /// `zellij <args>` in this session's socket directory, from a
    /// cleared environment.
    fn run(&self, args: &[&str]) -> Output {
        bounded(&mut zellij_command(&self.program, &self.scratch, args))
    }

    /// `zellij --session <this> action <args>`.
    fn action(&self, args: &[&str]) -> Output {
        let mut all = vec!["--session", self.name.as_str(), "action"];
        all.extend_from_slice(args);
        self.run(&all)
    }

    /// The pane's text. A `dump-screen` that hangs (zellij 0.45.1 does,
    /// when its server has died) is killed after [`DUMP`] and counts as
    /// no answer, for [`wait_for`](Zellij::wait_for) to ask again.
    fn dump(&self) -> Result<String, String> {
        let command = &mut zellij_command(
            &self.program,
            &self.scratch,
            &["--session", &self.name, "action", "dump-screen"],
        );
        let Some(output) = try_bounded(command, DUMP) else {
            return Err(format!("dump-screen did not end within {DUMP:?}"));
        };
        let text = String::from_utf8_lossy(&output.stdout);
        if output.status.success() {
            Ok(trimmed(&text))
        } else {
            Err(format!("{text}{}", String::from_utf8_lossy(&output.stderr)))
        }
    }

    /// Waits until the dumped pane passes `check`, and returns it.
    fn wait_for(&self, what: &str, check: impl Fn(&str) -> bool) -> String {
        poll_with(
            &format!("the zellij pane: {what}"),
            || zellij_log(&self.scratch, 0),
            || {
                let pane = self.dump()?;
                if check(&pane) { Ok(pane) } else { Err(pane) }
            },
        )
    }

    fn write_chars(&self, chars: &str) {
        let output = self.action(&["write-chars", chars]);
        assert!(output.status.success(), "write-chars {chars:?}: {output:?}");
    }
}

impl Drop for Zellij {
    fn drop(&mut self) {
        kill_session(&self.program, &self.scratch, &self.name);
    }
}

/// How often a session is started before the test gives up.
const ATTEMPTS: u32 = 6;
/// How long a started session has to answer.
const READY: Duration = Duration::from_secs(10);
/// How long one `dump-screen` has to end.
const DUMP: Duration = Duration::from_secs(5);

/// `zellij <args>` in `scratch`'s socket directory and home, from a
/// cleared environment.
fn zellij_command(program: &Path, scratch: &Scratch, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .env_clear()
        .env("ZELLIJ_SOCKET_DIR", scratch.path("zsock"))
        .env("TMPDIR", scratch.path("tmp"))
        .env("HOME", scratch.path("home"))
        .env("LANG", "C.UTF-8")
        .env("TZ", "UTC");
    command
}

fn kill_session(program: &Path, scratch: &Scratch, name: &str) {
    let _ = try_bounded(
        &mut zellij_command(program, scratch, &["kill-session", name]),
        DUMP,
    );
}

/// Waits until `zellij list-sessions` shows the session and a
/// `dump-screen` of it answers; the last thing seen if it takes longer
/// than [`READY`], or as soon as zellij's log, from byte `log_from`,
/// shows that a server panicked and the session is not listed.
fn wait_until_ready(
    program: &Path,
    scratch: &Scratch,
    name: &str,
    log_from: u64,
) -> Result<(), String> {
    let give_up = Instant::now() + READY;
    loop {
        let listed = try_bounded(
            &mut zellij_command(program, scratch, &["list-sessions", "--no-formatting"]),
            DUMP,
        );
        let last = match listed {
            Some(out) if String::from_utf8_lossy(&out.stdout).contains(name) => {
                let dump = try_bounded(
                    &mut zellij_command(
                        program,
                        scratch,
                        &["--session", name, "action", "dump-screen"],
                    ),
                    DUMP,
                );
                match dump {
                    Some(out) if out.status.success() => return Ok(()),
                    Some(out) => String::from_utf8_lossy(&out.stderr).into_owned(),
                    None => format!("dump-screen did not end within {DUMP:?}"),
                }
            }
            Some(out) => format!(
                "list-sessions: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
            None => format!("list-sessions did not end within {DUMP:?}"),
        };
        if Instant::now() >= give_up {
            return Err(last);
        }
        if zellij_log(scratch, log_from).contains("Panic occurred") {
            return Err(format!("{last} (zellij's server panicked)"));
        }
        std::thread::sleep(POLL);
    }
}

/// zellij's log: it is in `zellij-<uid>/zellij-log/zellij.log` under the
/// `TMPDIR` the test gives it, so it is private to the test.
fn log_path(scratch: &Scratch) -> PathBuf {
    let dir = fs::read_dir(scratch.path("tmp"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.join("zellij-log").is_dir())
        .unwrap_or_else(|| scratch.path("tmp"));
    dir.join("zellij-log/zellij.log")
}

fn log_len(scratch: &Scratch) -> u64 {
    fs::metadata(log_path(scratch)).map_or(0, |m| m.len())
}

/// What zellij logged after byte `from`, as text for a failure message.
fn zellij_log(scratch: &Scratch, from: u64) -> String {
    let path = log_path(scratch);
    let text = fs::read(&path).map_or_else(
        |e| format!("cannot read: {e}"),
        |bytes| {
            let start = usize::try_from(from).unwrap_or(0).min(bytes.len());
            String::from_utf8_lossy(&bytes[start..]).into_owned()
        },
    );
    format!("\nzellij's log ({}) of this test:\n{text}", path.display())
}

#[test]
#[ignore = "needs zellij; run by `cargo xtask mux-smoke`"]
fn zellij_pane_shows_keys_resize_clipboard_and_quit() {
    let zellij = Zellij::start();
    let start = zellij.wait_for("the document", |p| shows(p, SIZE, "0%"));
    insta::assert_snapshot!("zellij_start", start);
    zellij.scratch.wait_for_socket();

    zellij.write_chars("G");
    let end = zellij.wait_for("its end", |p| shows(p, SIZE, "99%"));
    insta::assert_snapshot!("zellij_after_keys", end);

    zellij.scratch.ctl(&["clip.copy", "text=hello"]);
    zellij
        .harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains(HELLO_52),
            TIMEOUT,
        )
        .expect("OSC 52 on the terminal outside zellij");

    zellij.harness.resize(SMALLER).unwrap();
    let resized = zellij.wait_for("60x20", |p| shows(p, SMALLER, "99%"));
    insta::assert_snapshot!("zellij_resized", resized);

    zellij.write_chars("q");
    zellij
        .harness
        .wait_exit(TIMEOUT)
        .expect("zellij ends with its only pane");
}

// Sending to a pane (ext 3, send-adapters): pathlamp runs headless
// beside the multiplexer, its `PATH` starting with a wrapper named after
// the tool that reaches the private server, and `user.send_<tool>`
// pastes into a pane whose program records what it reads. One pane
// turns bracketed paste on, the other never does.

/// The text every send test sends.
const SENT: &str = "line one\nline two";

/// A `serve --headless` on [`SESSION`] in `scratch`, with
/// `scratch/config.toml` as its configuration and `scratch/bin` first on
/// its `PATH`, from a cleared environment. Killed on drop.
struct Headless(std::process::Child);

impl Headless {
    fn start(scratch: &Scratch, config: &str) -> Headless {
        Headless::start_with_env(scratch, config, &[])
    }

    /// Like [`start`](Headless::start), with `env` set for the viewer.
    fn start_with_env(scratch: &Scratch, config: &str, env: &[(&str, &str)]) -> Headless {
        fs::write(scratch.path("config.toml"), config).unwrap();
        let child = common::command(pathlamp())
            .args([
                "serve",
                "--headless",
                "--session",
                SESSION,
                "--size",
                "80x24",
            ])
            .env_clear()
            .env("XDG_RUNTIME_DIR", scratch.path("run"))
            .env("HOME", scratch.path("home"))
            .env("LANG", "C.UTF-8")
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", scratch.path("bin").display()),
            )
            .env("PATHLAMP_CONFIG", scratch.path("config.toml"))
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let headless = Headless(child);
        scratch.wait_for_socket();
        headless
    }

    /// Sets the pane `tool` sends to in this viewer, replacing the one
    /// before, and returns the result once it is set (for zellij and
    /// tmux, setting it is a job that lists the panes).
    fn set_pane(scratch: &Scratch, tool: &str, pane: &str) -> String {
        scratch.ctl(&[
            "user.send_pane",
            &format!("tool={tool}"),
            &format!("pane={pane}"),
            "--wait",
        ])
    }
}

impl Drop for Headless {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Scratch {
    /// A wrapper `bin/<name>` that runs `command` with its arguments.
    fn wrapper(&self, name: &str, command: &str) {
        fs::create_dir_all(self.path("bin")).unwrap();
        let path = self.path("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\nexec {command} \"$@\"\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A pane script `<name>.sh`: the terminal raw and without echo,
    /// bracketed paste turned on when `paste_mode`, then `<name>.ready`
    /// written with the pane's zellij id (empty under tmux), and `cat -v`
    /// recording what the pane reads in `<name>.out`.
    fn pane_script(&self, name: &str, paste_mode: bool) -> PathBuf {
        let mode = if paste_mode {
            "printf '\\033[?2004h'\n"
        } else {
            ""
        };
        self.write_script(
            &format!("{name}.sh"),
            &format!(
                "stty raw -echo\n{mode}printf '%s' \"$ZELLIJ_PANE_ID\" > '{ready}.tmp'\n\
                 mv '{ready}.tmp' '{ready}'\nexec cat -v > '{out}'",
                ready = self.path(&format!("{name}.ready")).display(),
                out = self.path(&format!("{name}.out")).display(),
            ),
        );
        self.path(&format!("{name}.sh"))
    }

    /// What `<name>.ready` says, once it is there.
    fn ready(&self, name: &str) -> String {
        poll(&format!("the pane {name} to be ready"), || {
            fs::read_to_string(self.path(&format!("{name}.ready"))).map_err(|e| e.to_string())
        })
    }

    /// What the pane `name` read, once `done` holds for it.
    fn received(&self, name: &str, done: impl Fn(&str) -> bool) -> String {
        poll(&format!("the pane {name} to read the send"), || {
            let out = fs::read_to_string(self.path(&format!("{name}.out"))).unwrap_or_default();
            if done(&out) { Ok(out) } else { Err(out) }
        })
    }
}

/// Checks that `out`, as `cat -v` wrote it, is [`SENT`] between the
/// markers of a bracketed paste, a line break arriving as a carriage
/// return (`^M`) or a line feed.
fn assert_bracketed(tool: &str, out: &str) {
    let inner = out
        .strip_prefix("^[[200~")
        .and_then(|rest| rest.strip_suffix("^[[201~"))
        .unwrap_or_else(|| panic!("{tool}: not one bracketed paste: {out:?}"));
    assert_eq!(inner.replace("^M", "\n"), SENT, "{tool}: {out:?}");
}

/// Checks that `result`, `ctl --wait`'s output, is a job's result with
/// exit 0.
fn assert_exit_0(result: &str) {
    let value: serde_json::Value =
        serde_json::from_str(result.trim()).unwrap_or_else(|e| panic!("{e}: {result}"));
    assert_eq!(value["exit"], 0, "{result}");
}

/// The body's text arrived in `out`, however its line break came.
fn has_body(out: &str) -> bool {
    out.contains("line one") && out.contains("line two")
}

#[test]
#[ignore = "needs tmux; run by `cargo xtask mux-smoke`"]
fn user_send_tmux_pastes_the_body_bracketed_into_a_pane_that_asked_for_it() {
    let scratch = Scratch::new("ts");
    fs::write(
        scratch.path("tmux.conf"),
        "set -g status off\nset -g remain-on-exit on\n",
    )
    .unwrap();
    let tmux = Tmux {
        program: program("tmux"),
        scratch,
    };
    let scratch = &tmux.scratch;
    let paste = scratch.pane_script("paste", true);
    let plain = scratch.pane_script("plain", false);
    let first = tmux.ok(&[
        "new-session",
        "-d",
        "-x",
        "80",
        "-y",
        "24",
        "-P",
        "-F",
        "#{pane_id}",
        paste.to_str().unwrap(),
    ]);
    let second = tmux.ok(&[
        "split-window",
        "-P",
        "-F",
        "#{pane_id}",
        plain.to_str().unwrap(),
    ]);
    let (first, second) = (first.trim().to_owned(), second.trim().to_owned());
    scratch.ready("paste");
    scratch.ready("plain");
    scratch.wrapper(
        "tmux",
        &format!(
            "'{}' -S '{}' -f '{}'",
            tmux.program.display(),
            scratch.path("tmux.sock").display(),
            scratch.path("tmux.conf").display()
        ),
    );
    let _pathlamp = Headless::start(scratch, "");
    Headless::set_pane(scratch, "tmux", &first);

    let result = scratch.ctl(&["user.send_tmux", &format!("text={SENT}"), "--wait"]);
    assert_exit_0(&result);
    let out = scratch.received("paste", |out| out.contains("[201~"));
    assert_bracketed("tmux", &out);
    let buffers = tmux.ok(&["list-buffers"]);
    assert!(
        !buffers.contains("pathlamp-"),
        "a buffer was left: {buffers}"
    );

    Headless::set_pane(scratch, "tmux", &second);
    scratch.ctl(&["user.send_tmux", &format!("text={SENT}"), "--wait"]);
    let out = scratch.received("plain", has_body);
    eprintln!("tmux, a pane without bracketed paste read: {out:?}");
    assert!(
        !out.contains("[200~"),
        "tmux marked a paste nobody asked for: {out:?}"
    );
}

#[test]
#[ignore = "needs zellij; run by `cargo xtask mux-smoke`"]
fn user_send_zellij_pastes_the_body_bracketed_into_a_pane_that_asked_for_it() {
    let scratch = Scratch::new("zs");
    let paste = scratch.pane_script("paste", true);
    let plain = scratch.pane_script("plain", false);
    let panes = format!(
        "    pane command=\"{}\"\n    pane command=\"{}\"\n",
        paste.display(),
        plain.display()
    );
    let zellij = Zellij::start_with(scratch, &panes);
    let scratch = &zellij.scratch;
    let first = scratch.ready("paste");
    let second = scratch.ready("plain");
    assert!(
        !first.is_empty() && !second.is_empty(),
        "ZELLIJ_PANE_ID not set: {first:?} {second:?}"
    );
    scratch.wrapper(
        "zellij",
        &format!(
            "env ZELLIJ_SOCKET_DIR='{}' HOME='{}' '{}' --session '{}'",
            scratch.path("zsock").display(),
            scratch.path("home").display(),
            zellij.program.display(),
            zellij.name
        ),
    );
    let _pathlamp = Headless::start(scratch, "");
    Headless::set_pane(scratch, "zellij", &format!("terminal_{first}"));

    let result = scratch.ctl(&["user.send_zellij", &format!("text={SENT}"), "--wait"]);
    assert_exit_0(&result);
    let out = scratch.received("paste", |out| out.contains("[201~"));
    assert_bracketed("zellij", &out);

    Headless::set_pane(scratch, "zellij", &format!("terminal_{second}"));
    scratch.ctl(&["user.send_zellij", &format!("text={SENT}"), "--wait"]);
    let out = scratch.received("plain", has_body);
    eprintln!("zellij, a pane without bracketed paste read: {out:?}");
}

// The panes of the session (ext 3, send-panes-zellij): the viewer runs
// headless beside a private zellij whose two panes are a stand-in for
// the viewer's own pane (its id given to the viewer as `ZELLIJ_PANE_ID`)
// and an agent's pane that turned bracketed paste on.

#[test]
#[ignore = "needs zellij; run by `cargo xtask mux-smoke`"]
fn user_send_panes_lists_the_other_pane_a_send_reaches_it_and_after_it_closes_it_is_gone() {
    let scratch = Scratch::new("zp");
    let viewer = scratch.pane_script("viewer", false);
    let agent = scratch.pane_script("agent", true);
    let panes = format!(
        "    pane command=\"{}\"\n    pane command=\"{}\"\n",
        viewer.display(),
        agent.display()
    );
    let zellij = Zellij::start_with(scratch, &panes);
    let scratch = &zellij.scratch;
    let own = scratch.ready("viewer");
    let other = scratch.ready("agent");
    assert!(
        !own.is_empty() && !other.is_empty(),
        "ZELLIJ_PANE_ID not set: {own:?} {other:?}"
    );
    scratch.wrapper(
        "zellij",
        &format!(
            "env ZELLIJ_SOCKET_DIR='{}' HOME='{}' '{}' --session '{}'",
            scratch.path("zsock").display(),
            scratch.path("home").display(),
            zellij.program.display(),
            zellij.name
        ),
    );
    let _pathlamp =
        Headless::start_with_env(scratch, "", &[("ZELLIJ", "0"), ("ZELLIJ_PANE_ID", &own)]);

    let listed: serde_json::Value =
        serde_json::from_str(scratch.ctl(&["user.send_panes", "--wait"]).trim()).unwrap();
    let ids: Vec<&str> = listed["panes"]
        .as_array()
        .unwrap_or_else(|| panic!("no panes: {listed}"))
        .iter()
        .map(|pane| pane["id"].as_str().unwrap())
        .collect();
    let (own_id, other_id) = (format!("terminal_{own}"), format!("terminal_{other}"));
    assert!(ids.contains(&other_id.as_str()), "{listed}");
    assert!(!ids.contains(&own_id.as_str()), "{listed}");

    Headless::set_pane(scratch, "zellij", &other_id);
    let result = scratch.ctl(&["user.send_zellij", &format!("text={SENT}"), "--wait"]);
    assert_exit_0(&result);
    let out = scratch.received("agent", |out| out.contains("[201~"));
    assert_bracketed("zellij", &out);

    let closed = zellij.action(&["close-pane", "--pane-id", &other_id]);
    assert!(closed.status.success(), "close-pane: {closed:?}");
    let refused = poll("the send to the closed pane to be refused", || {
        let output = bounded(
            common::command(pathlamp())
                .args([
                    "ctl",
                    "--session",
                    SESSION,
                    "user.send_zellij",
                    "text=late",
                    "--wait",
                ])
                .env_clear()
                .env("XDG_RUNTIME_DIR", scratch.path("run"))
                .env("HOME", scratch.path("home")),
        );
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.success() {
            Err(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Ok(stderr)
        }
    });
    let error: serde_json::Value = serde_json::from_str(refused.trim()).unwrap();
    assert_eq!(error["data"]["kind"], "send.pane_gone", "{error}");
}

// The panes of the session (ext 3, send-panes-tmux): the viewer runs
// headless beside a private tmux server whose panes are a stand-in for
// the viewer's own pane (its id given to the viewer as `TMUX_PANE`), an
// agent's pane that turned bracketed paste on, in a window named
// `agents`, a pane whose directory's name holds a tab, a line break and
// `%9`, and a dead pane. It confirms the fields `pane_dead` and
// `window_name`, and reports what `pane_current_command` is while a
// program runs a child.

impl Tmux {
    /// A private tmux server on a socket in a new scratch directory,
    /// with no session yet.
    fn empty(kind: &str) -> Tmux {
        let scratch = Scratch::new(kind);
        fs::write(
            scratch.path("tmux.conf"),
            "set -g status off\nset -g remain-on-exit on\n",
        )
        .unwrap();
        Tmux {
            program: program("tmux"),
            scratch,
        }
    }

    /// What tmux expands `format` to for the pane `pane`.
    fn field(&self, pane: &str, format: &str) -> String {
        self.ok(&["display-message", "-p", "-t", pane, format])
            .trim_end_matches('\n')
            .to_owned()
    }

    /// A wrapper `bin/tmux` that reaches this server.
    fn wrapper(&self) {
        self.scratch.wrapper(
            "tmux",
            &format!(
                "'{}' -S '{}' -f '{}'",
                self.program.display(),
                self.scratch.path("tmux.sock").display(),
                self.scratch.path("tmux.conf").display()
            ),
        );
    }

    /// What `pane_current_command` says for `pane` once it is no longer
    /// `before`, or after five seconds.
    fn command_after(&self, pane: &str, before: &str) -> String {
        let give_up = Instant::now() + Duration::from_secs(5);
        loop {
            let now = self.field(pane, "#{pane_current_command}");
            if now != before || Instant::now() >= give_up {
                return now;
            }
            std::thread::sleep(POLL);
        }
    }
}

/// The panes `user.send_panes` listed, as `(id, the whole pane)`.
fn listed_panes(listed: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    listed["panes"]
        .as_array()
        .unwrap_or_else(|| panic!("no panes: {listed}"))
        .iter()
        .map(|pane| (pane["id"].as_str().unwrap().to_owned(), pane.clone()))
        .collect()
}

#[test]
#[ignore = "needs tmux; run by `cargo xtask mux-smoke`"]
fn user_send_panes_lists_the_other_tmux_panes_and_a_send_after_the_program_changed_is_refused() {
    let tmux = Tmux::empty("tp");
    let scratch = &tmux.scratch;
    let viewer = scratch.pane_script("viewer", false);
    let agent = scratch.pane_script("agent", true);
    let odd = scratch.path("odd\tname\n%9");
    fs::create_dir_all(&odd).unwrap();
    let doc = fs::canonicalize(scratch.path("doc")).unwrap();
    // `-P -F` go before the shell command, after which every word is
    // the command's.
    let new = |args: &[&str]| -> String {
        let mut all = vec![args[0], "-P", "-F", "#{pane_id}"];
        all.extend(&args[1..]);
        let id = tmux.ok(&all).trim().to_owned();
        assert!(id.starts_with('%'), "{args:?} gave {id:?}");
        id
    };
    let own = new(&[
        "new-session",
        "-d",
        "-x",
        "80",
        "-y",
        "24",
        "-n",
        "main",
        viewer.to_str().unwrap(),
    ]);
    let other = new(&[
        "new-window",
        "-n",
        "agents",
        "-c",
        doc.to_str().unwrap(),
        agent.to_str().unwrap(),
    ]);
    let strange = new(&[
        "split-window",
        "-t",
        &other,
        "-c",
        odd.to_str().unwrap(),
        "exec sleep 600",
    ]);
    let dead = new(&["new-window", "-n", "done", "exit 0"]);
    let child = new(&["new-window", "-n", "child", "sleep 600; :"]);
    let interactive = new(&["new-window", "-n", "shell", "sh -i"]);
    scratch.ready("viewer");
    scratch.ready("agent");
    poll("the dead pane to be dead", || {
        let dead_now = tmux.field(&dead, "#{pane_dead}");
        if dead_now == "1" {
            Ok(())
        } else {
            Err(dead_now)
        }
    });

    // What tmux reports as the command while a program runs a child: one
    // started from a script (the child in the program's own process
    // group), and one from an interactive shell (its own group).
    let from_script = tmux.command_after(&child, "");
    poll("the interactive shell's prompt", || {
        let shown = trimmed(&tmux.ok(&["capture-pane", "-p", "-t", &interactive]));
        if shown.is_empty() { Err(shown) } else { Ok(()) }
    });
    tmux.ok(&["send-keys", "-t", &interactive, "sleep 600", "Enter"]);
    let from_shell = tmux.command_after(&interactive, "sh");
    eprintln!(
        "tmux pane_current_command while a child runs: from a script {from_script:?}, \
         from an interactive shell {from_shell:?}"
    );

    tmux.wrapper();
    let tmux_env = format!("{},0,0", scratch.path("tmux.sock").display());
    let _pathlamp = Headless::start_with_env(
        scratch,
        "",
        &[("TMUX", tmux_env.as_str()), ("TMUX_PANE", own.as_str())],
    );

    let listed: serde_json::Value =
        serde_json::from_str(scratch.ctl(&["user.send_panes", "--wait"]).trim()).unwrap();
    let panes = listed_panes(&listed);
    let ids: Vec<&str> = panes.iter().map(|(id, _)| id.as_str()).collect();
    assert!(!ids.contains(&own.as_str()), "the viewer's own: {listed}");
    assert!(!ids.contains(&dead.as_str()), "a dead pane: {listed}");
    assert_eq!(
        ids.iter().filter(|id| **id == strange).count(),
        1,
        "{listed}"
    );
    assert_eq!(panes.len(), 4, "{listed}");
    let (_, agent_pane) = panes
        .iter()
        .find(|(id, _)| *id == other)
        .unwrap_or_else(|| panic!("{other} not listed: {listed}"));
    let command = tmux.field(&other, "#{pane_current_command}");
    assert_eq!(agent_pane["command"], command.as_str(), "{listed}");
    assert_eq!(
        agent_pane["directory"],
        doc.display().to_string(),
        "{listed}"
    );
    assert_eq!(agent_pane["tab"], "agents", "{listed}");
    eprintln!("tmux lists the pane in a strange directory as: {listed}");

    Headless::set_pane(scratch, "tmux", &other);
    let result = scratch.ctl(&["user.send_tmux", &format!("text={SENT}"), "--wait"]);
    assert_exit_0(&result);
    let out = scratch.received("agent", |out| out.contains("[201~"));
    assert_bracketed("tmux", &out);

    tmux.ok(&["respawn-pane", "-k", "-t", &other, "exec sleep 600"]);
    let refused = poll("the send to the changed pane to be refused", || {
        let output = bounded(
            common::command(pathlamp())
                .args([
                    "ctl",
                    "--session",
                    SESSION,
                    "user.send_tmux",
                    "text=late",
                    "--wait",
                ])
                .env_clear()
                .env("XDG_RUNTIME_DIR", scratch.path("run"))
                .env("HOME", scratch.path("home")),
        );
        if output.status.success() {
            Err(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Ok(String::from_utf8_lossy(&output.stderr).into_owned())
        }
    });
    let error: serde_json::Value = serde_json::from_str(refused.trim()).unwrap();
    assert_eq!(error["data"]["kind"], "send.pane_changed", "{error}");
}

// The list that is picked from (send-picks-the-pane): the viewer runs
// headless beside a private multiplexer whose two panes are a stand-in
// for the viewer's own and an agent's that turned bracketed paste on.

/// Opens the document, selects its first words, picks `pane` of `tool`,
/// the one pane of the list, and checks that the agent's pane read, in
/// one bracketed paste, what `user.send` renders of the selection.
fn pick_from_the_list(scratch: &Scratch, tool: &str, pane: &str) {
    let document = fs::canonicalize(scratch.path("doc/smoke.md")).unwrap();
    scratch.ctl(&["doc.open", &format!("path={}", document.display())]);
    scratch.ctl(&[
        "sel.set",
        r#"range={"start":{"offset":0},"end":{"offset":5}}"#,
    ]);
    let dry: serde_json::Value = serde_json::from_str(
        scratch
            .ctl(&[
                "user.send",
                &format!("target={tool}"),
                &format!("pane={pane}"),
                "dry=true",
            ])
            .trim(),
    )
    .unwrap();
    let expected = dry["text"].as_str().unwrap();

    scratch.ctl(&["prompt.open", "kind=panes"]);
    poll("the list of panes to be read", || {
        let shown = scratch.ctl(&["view.render"]);
        if shown.contains("listing panes") {
            Err(shown)
        } else {
            Ok(())
        }
    });
    scratch.ctl(&["prompt.accept", "--wait"]);
    let out = scratch.received("agent", |out| out.contains("[201~"));
    let inner = out
        .strip_prefix("^[[200~")
        .and_then(|rest| rest.strip_suffix("^[[201~"))
        .unwrap_or_else(|| panic!("{tool}: not one bracketed paste: {out:?}"));
    assert_eq!(inner.replace("^M", "\n"), expected, "{tool}: {out:?}");
    let paired = scratch.ctl(&["user.send_pane", &format!("tool={tool}")]);
    assert!(paired.contains(&format!("\"{pane}\"")), "{paired}");
}

#[test]
#[ignore = "needs tmux; run by `cargo xtask mux-smoke`"]
fn the_list_of_panes_pairs_with_a_tmux_pane_and_pastes_the_selection_there() {
    let tmux = Tmux::empty("tl");
    let scratch = &tmux.scratch;
    let viewer = scratch.pane_script("viewer", false);
    let agent = scratch.pane_script("agent", true);
    let own = tmux.ok(&[
        "new-session",
        "-d",
        "-x",
        "80",
        "-y",
        "24",
        "-P",
        "-F",
        "#{pane_id}",
        viewer.to_str().unwrap(),
    ]);
    let other = tmux.ok(&[
        "split-window",
        "-P",
        "-F",
        "#{pane_id}",
        agent.to_str().unwrap(),
    ]);
    let (own, other) = (own.trim(), other.trim());
    scratch.ready("viewer");
    scratch.ready("agent");
    tmux.wrapper();
    let tmux_env = format!("{},0,0", scratch.path("tmux.sock").display());
    let _pathlamp = Headless::start_with_env(
        scratch,
        "",
        &[("TMUX", tmux_env.as_str()), ("TMUX_PANE", own)],
    );
    pick_from_the_list(scratch, "tmux", other);
}

#[test]
#[ignore = "needs zellij; run by `cargo xtask mux-smoke`"]
fn the_list_of_panes_pairs_with_a_zellij_pane_and_pastes_the_selection_there() {
    let scratch = Scratch::new("zl");
    let viewer = scratch.pane_script("viewer", false);
    let agent = scratch.pane_script("agent", true);
    let panes = format!(
        "    pane command=\"{}\"\n    pane command=\"{}\"\n",
        viewer.display(),
        agent.display()
    );
    let zellij = Zellij::start_with(scratch, &panes);
    let scratch = &zellij.scratch;
    let own = scratch.ready("viewer");
    let other = scratch.ready("agent");
    scratch.wrapper(
        "zellij",
        &format!(
            "env ZELLIJ_SOCKET_DIR='{}' HOME='{}' '{}' --session '{}'",
            scratch.path("zsock").display(),
            scratch.path("home").display(),
            zellij.program.display(),
            zellij.name
        ),
    );
    let _pathlamp =
        Headless::start_with_env(scratch, "", &[("ZELLIJ", "0"), ("ZELLIJ_PANE_ID", &own)]);
    pick_from_the_list(scratch, "zellij", &format!("terminal_{other}"));
}
