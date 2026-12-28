//! SIGINT and SIGQUIT from outside, sent to the real viewer in a PTY
//! (interrupt-gives-the-terminal-back): the terminal is as it was before the
//! start, and the viewer ends with 130 or by SIGQUIT. Typed, both are keys.
//! The commands that take no terminal are ended by the signal, as any
//! program.
//!
//! That neither leaves a git behind is in `git_waits_ended`, and what they do
//! while a program has the terminal in `user_foreground`.

#![cfg(unix)]

mod common;
mod signals_common;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_platform::signals::send;
use pathlamp_ptytest::{Harness, Options, Screen, Signal};
use signals_common::{RESTORED, SIZE, TIMEOUT, Viewer, assert_ended_for, start};
use tempfile::TempDir;

fn document() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let text: String = (1..=200).map(|n| format!("row {n:03}\n")).collect();
    std::fs::write(dir.path().join("doc.txt"), text).unwrap();
    dir
}

/// The viewer on the document of `dir`, once it shows it.
fn viewer(dir: &TempDir) -> Viewer {
    let file = dir.path().join("doc.txt").display().to_string();
    let viewer = start(&["--no-query", "--no-socket", &file], &[], SIZE);
    viewer.wait_for("row 001");
    viewer
}

#[track_caller]
fn assert_gives_the_terminal_back(signal: Signal) {
    let dir = document();
    let viewer = viewer(&dir);
    assert_ne!(viewer.harness.settings().unwrap(), viewer.before);
    viewer.harness.signal(signal).unwrap();
    let status = viewer.harness.wait_exit(TIMEOUT).unwrap();
    assert_ended_for(signal, &status);
    viewer.assert_given_back();
}

#[test]
fn sigint_gives_the_terminal_back_and_ends_with_130() {
    assert_gives_the_terminal_back(Signal::Int);
}

#[test]
fn sigquit_gives_the_terminal_back_and_ends_by_that_signal() {
    assert_gives_the_terminal_back(Signal::Quit);
}

#[test]
fn guard_sigterm_and_sighup_give_the_terminal_back_as_before() {
    assert_gives_the_terminal_back(Signal::Term);
    assert_gives_the_terminal_back(Signal::Hup);
}

/// One of them ends it, and the terminal is given back once.
#[test]
fn of_several_signals_at_once_one_ends_the_viewer() {
    let all = [Signal::Int, Signal::Quit, Signal::Term, Signal::Hup];
    for first in 0..all.len() {
        let dir = document();
        let viewer = viewer(&dir);
        for at in 0..all.len() {
            // It may have ended meanwhile.
            let _ = viewer.harness.signal(all[(first + at) % all.len()]);
        }
        let status = viewer.harness.wait_exit(TIMEOUT).unwrap();
        if status.signal().is_some() {
            assert_ended_for(Signal::Quit, &status);
        } else {
            let code = status.exit_code() as i32;
            assert!([130, 143, 129].contains(&code), "{status:?}");
        }
        viewer.assert_given_back();
    }
}

#[test]
fn guard_ctrl_c_and_ctrl_backslash_typed_are_keys() {
    let dir = document();
    let viewer = viewer(&dir);
    viewer.harness.send_raw(b"\x03\x1c").unwrap();
    viewer.harness.send_keys("G").unwrap();
    viewer.wait_for("row 200");
    viewer.harness.send_keys("q").unwrap();
    let status = viewer.harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!((status.signal(), status.exit_code()), (None, 0));
    viewer.assert_given_back();
}

/// As a shell's script starts a program in the background.
#[test]
fn both_signals_stay_ignored_when_they_are_from_the_start() {
    let dir = document();
    let script = "ulimit -c 0; trap '' INT QUIT; exec \"$0\" --no-query --no-socket \"$1\"";
    let file = dir.path().join("doc.txt").display().to_string();
    let arguments = ["-c", script, env!("CARGO_BIN_EXE_pathlamp"), &file];
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let viewer = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    viewer
        .wait_for(|screen| screen.contains("row 001"), TIMEOUT)
        .unwrap();
    viewer.signal(Signal::Int).unwrap();
    viewer.signal(Signal::Quit).unwrap();
    // Time for what would end it to do so.
    std::thread::sleep(Duration::from_millis(500));
    viewer.send_keys("G").unwrap();
    viewer
        .wait_for(|screen| screen.contains("row 200"), TIMEOUT)
        .unwrap();
    viewer.signal(Signal::Term).unwrap();
    let status = viewer.wait_exit(TIMEOUT).unwrap();
    assert_ended_for(Signal::Term, &status);
    assert_eq!(viewer.modes().unwrap(), RESTORED);
}

/// Whether the shell's prompt (`$`, or `#` for root) is the last line with
/// anything on it.
fn prompt_last(screen: &Screen) -> bool {
    let rows = screen.rows();
    let last = rows.iter().rev().find(|row| !row.is_empty());
    last.is_some_and(|row| row.ends_with(['$', '#']))
}

/// How the shell has a stopped job go on.
#[derive(Debug, Clone, Copy)]
enum Continue {
    /// In the foreground: the terminal is the job's again.
    Fg,
    /// Without giving it the terminal, as `kill -CONT` does.
    Kill,
}

/// The state of the process `pid`, as `ps` calls it (`T` is stopped); `None`
/// once it has ended, also while its exit status waits for its parent.
fn state_of(pid: u32) -> Option<String> {
    let state = if Path::new("/proc/self/stat").exists() {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // The name of the program may have spaces.
        stat.rsplit_once(") ")?.1.chars().take(1).collect()
    } else {
        let asked = ["-o", "stat=", "-p", &pid.to_string()].map(str::to_owned);
        let output = Command::new("ps").args(asked).output().unwrap();
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    (!state.is_empty() && !state.starts_with(['Z', 'X'])).then_some(state)
}

/// Suspends the viewer to an interactive shell, sends it `signal` and has it
/// continued: it ends, with the status it always has for that signal, and
/// has sent the terminal nothing since it stopped.
#[track_caller]
fn assert_ends_when_it_is_continued(signal: Signal, how: Continue) {
    let dir = document();
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    // Without line editing, so that it changes no mode of its own.
    let arguments = ["+o", "emacs", "+o", "vi", "-i"];
    let shell = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    shell.wait_for(prompt_last, TIMEOUT).unwrap();
    let at = dir.path().display();
    let script = format!(
        "ulimit -c 0\necho $$ > '{at}/pid'\n\
         exec '{}' --no-query --no-socket '{at}/doc.txt'\n",
        env!("CARGO_BIN_EXE_pathlamp")
    );
    std::fs::write(dir.path().join("view"), script).unwrap();
    shell.send_keys(&format!("/bin/sh '{at}/view'\r")).unwrap();
    shell
        .wait_for(|screen| screen.contains("row 001"), TIMEOUT)
        .unwrap();
    shell.send_raw(b"\x1a").unwrap();
    shell
        .wait_for(
            |screen| screen.contains("Stopped") && prompt_last(screen),
            TIMEOUT,
        )
        .unwrap();
    let pid = std::fs::read_to_string(dir.path().join("pid")).unwrap();
    let pid = pid.trim().parse().unwrap();
    let before = shell.output().len();

    send(pid, signal).unwrap();
    match how {
        Continue::Fg => {
            shell.send_keys("fg\r").unwrap();
            let over = |screen: &Screen| {
                prompt_last(screen) && screen.rows().iter().any(|row| row.ends_with("fg"))
            };
            shell.wait_for(over, TIMEOUT).unwrap();
            shell.send_keys("echo \"ended $?.\"\r").unwrap();
            let ended = format!("ended {}.", signal.exit_status());
            shell
                .wait_for(|screen| screen.rows().contains(&ended), TIMEOUT)
                .unwrap();
        }
        Continue::Kill => {
            send(pid, Signal::Cont).unwrap();
            let give_up = Instant::now() + TIMEOUT;
            while let Some(state) = state_of(pid) {
                assert!(
                    Instant::now() < give_up,
                    "{signal:?}: not ended, its state is {state}\n{}",
                    shell.screen()
                );
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    let output = shell.output();
    let after = output[before..].escape_ascii().to_string();
    assert!(!after.contains("\\x1b"), "{signal:?}, {how:?}: {after}");
    assert_eq!(shell.modes().unwrap(), RESTORED);
}

/// It has given the terminal back before it stopped: there is nothing more
/// to write.
#[test]
fn guard_a_suspended_viewer_ends_by_sigint_when_it_is_continued_and_writes_nothing() {
    assert_ends_when_it_is_continued(Signal::Int, Continue::Fg);
    assert_ends_when_it_is_continued(Signal::Int, Continue::Kill);
}

#[test]
fn guard_a_suspended_viewer_ends_by_sigquit_when_it_is_continued_and_writes_nothing() {
    assert_ends_when_it_is_continued(Signal::Quit, Continue::Fg);
    assert_ends_when_it_is_continued(Signal::Quit, Continue::Kill);
}

#[test]
fn guard_a_suspended_viewer_ends_by_sigterm_and_sighup_as_before() {
    for signal in [Signal::Term, Signal::Hup] {
        assert_ends_when_it_is_continued(signal, Continue::Fg);
        assert_ends_when_it_is_continued(signal, Continue::Kill);
    }
}

/// A program that is ended when the test is over.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn piped(command: &mut Command) -> Running {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Running(command.spawn().unwrap())
}

#[track_caller]
fn assert_ended_by(signal: Signal, mut running: Running) {
    send(running.0.id(), signal).unwrap();
    let give_up = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = running.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < give_up, "{signal:?}: it runs on");
        std::thread::sleep(Duration::from_millis(5));
    };
    let told = status.signal().map(|number| 128 + number);
    assert_eq!(told, Some(signal.exit_status()), "{status:?}");
}

#[test]
fn guard_render_is_ended_by_both_signals_themselves() {
    for signal in [Signal::Int, Signal::Quit] {
        let mut command = common::pathlamp();
        let mut render = piped(&mut common::without_core(command.args(["render", "-"])));
        // More than a pipe holds, so that it reads when this returns; and it
        // waits for more, since the pipe stays open.
        let input = render.0.stdin.as_mut().unwrap();
        input.write_all(&b"some words\n".repeat(20_000)).unwrap();
        assert_ended_by(signal, render);
    }
}

#[test]
fn guard_run_without_a_git_is_ended_by_both_signals_themselves() {
    for signal in [Signal::Int, Signal::Quit] {
        let dir = tempfile::tempdir().unwrap();
        let mut command = common::pathlamp();
        command
            .args(["run", "--batch"])
            .env("XDG_RUNTIME_DIR", dir.path());
        let mut run = piped(&mut common::without_core(&command));
        let request = r#"{"jsonrpc":"2.0","id":1,"method":"job.list","params":{}}"#;
        writeln!(run.0.stdin.as_mut().unwrap(), "{request}").unwrap();
        let mut answer = String::new();
        let answers = run.0.stdout.as_mut().unwrap();
        BufReader::new(answers).read_line(&mut answer).unwrap();
        assert!(answer.contains("jobs"), "{answer}");
        assert_ended_by(signal, run);
    }
}
