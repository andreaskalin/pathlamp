//! The process ends while a suspend, or what comes of one, is under way,
//! through the `pathlamp-term-fixture` binary as a job of a shell.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_platform::signals::{self, Signal};
use pathlamp_ptytest::{Harness, Modes, Options, Screen, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// How often a race is run.
const TIMES: usize = 10;

/// Whether the shell's prompt (`$`, or `#` for root) is the last line with
/// anything on it.
fn prompt_last(screen: &Screen) -> bool {
    let mut rows = screen.rows().iter().rev();
    rows.find(|row| !row.is_empty())
        .is_some_and(|row| row.trim_end().ends_with(['$', '#']))
}

#[track_caller]
fn wait_for(harness: &Harness, done: impl Fn(&Screen) -> bool) {
    if let Err(error) = harness.wait_for(done, TIMEOUT) {
        let output = harness.output();
        panic!("{error}\n{:?}", String::from_utf8_lossy(&output));
    }
}

/// The fixture running `steps` as a job of an interactive shell, which says
/// the status it ends with.
fn under_a_shell(steps: &str) -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let arguments = ["+o", "emacs", "+o", "vi", "-i"];
    let harness = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    wait_for(&harness, prompt_last);
    let fixture = env!("CARGO_BIN_EXE_pathlamp-term-fixture");
    let line = format!("'{fixture}' {steps}; echo status=$?\n");
    harness.send_keys(&line).unwrap();
    harness
}

#[test]
fn guard_a_panic_right_after_a_suspend_leaves_every_mode_given_back() {
    // With the clean-up, the resume has its time after the terminal is given
    // back.
    for steps in ["enter suspend-panic", "slow-clean-up enter suspend-panic"] {
        for _ in 0..TIMES {
            let harness = under_a_shell(steps);
            wait_for(&harness, |s| s.contains("Stopped") && prompt_last(s));
            harness.send_keys("fg\n").unwrap();
            wait_for(&harness, |s| s.contains("panics after") && prompt_last(s));
            // `fg` ends with the status of its job, but the first `echo`
            // was for the stop.
            harness.send_keys("echo status=$?\n").unwrap();
            wait_for(&harness, |s| s.contains("status=101") && prompt_last(s));
            let output = String::from_utf8_lossy(&harness.output()).into_owned();
            assert_eq!(harness.modes().unwrap(), RESTORED, "{steps}: {output:?}");
        }
    }
}

/// The output is never taken: the terminal is given back past it.
#[test]
fn guard_sigterm_ends_a_process_whose_sigtstp_waits_for_the_output() {
    let harness = under_a_shell("limit=200 enter stalled-tstp");
    wait_for(&harness, |s| s.contains("status=143") && prompt_last(s));
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    assert_eq!(harness.modes().unwrap(), RESTORED, "{output:?}");
}

/// The stop waits for the output while the `SIGTERM` comes: once it has the
/// output it gives the terminal back and does not stop.
#[test]
fn a_sigterm_that_comes_while_a_sigtstp_gives_the_terminal_back_ends_the_process() {
    let harness = under_a_shell("enter released-tstp");
    wait_for(&harness, |s| {
        (s.contains("status=143") || s.contains("Stopped")) && prompt_last(s)
    });
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    assert!(!output.contains("Stopped"), "{output:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{output:?}");
}

/// The state of the process `pid`, as `ps` calls it (`T` is stopped); empty
/// once it is reaped.
fn state_of(pid: u32) -> String {
    let told = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("ps runs");
    String::from_utf8_lossy(&told.stdout).trim().to_owned()
}

/// Raw mode could not be switched off as the job stopped, and the shell ends
/// it as its `kill` does: `SIGTERM`, then `SIGCONT`, in the background. To
/// switch it off from there would stop the process again (`SIGTTOU`), for
/// ever. Nothing is written on the shell's screen either.
///
/// The keys are read as the viewer reads them, which waits outside a read: one
/// that is under way in the background stops the process too (`SIGTTIN`).
///
/// `bash`, which gives the terminal its modes back when a job stops.
#[test]
fn a_stopped_process_that_has_something_left_ends_when_it_is_killed() {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let arguments = ["--norc", "--noprofile", "--noediting", "-i"];
    let harness = Harness::spawn(Path::new("/bin/bash"), &arguments, SIZE, options).unwrap();
    wait_for(&harness, prompt_last);
    let fixture = env!("CARGO_BIN_EXE_pathlamp-term-fixture");
    let line = format!("'{fixture}' pid fail-raw-mode enter hold-as-the-viewer\n");
    harness.send_keys(&line).unwrap();
    wait_for(&harness, |s| s.contains("fixture holding"));
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    let (_, pid) = output.split_once("\npid ").unwrap();
    let pid: u32 = pid.split('\r').next().unwrap().parse().unwrap();

    signals::send(pid, Signal::Tstp).unwrap();
    wait_for(&harness, |s| s.contains("Stopped") && prompt_last(s));
    let stopped = harness.output().len();
    harness.send_keys("kill %1\n").unwrap();
    // Gone, or only its status left.
    let limit = Instant::now() + TIMEOUT;
    while !matches!(state_of(pid).chars().next(), None | Some('Z')) {
        if Instant::now() >= limit {
            let state = state_of(pid);
            let _ = signals::send(pid, Signal::Kill);
            let shown = String::from_utf8_lossy(&harness.output()[stopped..]).into_owned();
            panic!("it runs on, or stands stopped: {state:?}; the shell after the stop: {shown:?}");
        }
        thread::sleep(Duration::from_millis(5));
    }
    harness
        .send_keys(&format!("wait {pid}; echo status=$?\n"))
        .unwrap();
    wait_for(&harness, |s| s.contains("status=143") && prompt_last(s));
    let after = String::from_utf8_lossy(&harness.output()[stopped..]).into_owned();
    assert!(!after.contains("\x1b[?"), "{after:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{after:?}");
}

/// An interactive `bash` that runs `line`, in which `FIXTURE` is the fixture
/// with the steps `pid hold-as-the-viewer`; and the process id it says.
fn in_bash(line: &str) -> (Harness, u32) {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let arguments = ["--norc", "--noprofile", "--noediting", "-i"];
    let harness = Harness::spawn(Path::new("/bin/bash"), &arguments, SIZE, options).unwrap();
    wait_for(&harness, prompt_last);
    let fixture = env!("CARGO_BIN_EXE_pathlamp-term-fixture");
    let line = line.replace("FIXTURE", &format!("'{fixture}' pid hold-as-the-viewer"));
    harness.send_keys(&format!("{line}\n")).unwrap();
    wait_for(&harness, |s| s.contains("fixture holding"));
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    let (_, pid) = output.split_once("\npid ").unwrap();
    (harness, pid.split('\r').next().unwrap().parse().unwrap())
}

/// Waits until the process `pid` is gone, or only its status is left.
#[track_caller]
fn wait_until_gone(pid: u32) {
    let limit = Instant::now() + TIMEOUT;
    while !matches!(state_of(pid).chars().next(), None | Some('Z')) {
        if Instant::now() >= limit {
            let state = state_of(pid);
            let _ = signals::send(pid, Signal::Kill);
            panic!("it is left behind: {state:?}");
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// Something is typed at the shell while the process is in the background: a
/// read there would stop it (`SIGTTIN`), for good when that comes just before
/// it is to end. What is typed is for whoever is in the foreground.
#[test]
fn a_process_in_the_background_is_not_stopped_by_what_is_typed() {
    // The shell waits for another program, and takes nothing of it.
    let (harness, pid) = in_bash("FIXTURE & sleep 1000");
    harness.send_keys("typed\n").unwrap();
    let limit = Instant::now() + Duration::from_millis(500);
    while Instant::now() < limit {
        let state = state_of(pid);
        if state.starts_with('T') || state.is_empty() {
            let _ = signals::send(pid, Signal::Kill);
            panic!("it is stopped, or gone: {state:?}");
        }
        thread::sleep(Duration::from_millis(5));
    }

    // In the foreground the keys are its own again. Ctrl-C has thrown away
    // what was typed before it.
    harness.send_keys("\x03").unwrap();
    wait_for(&harness, prompt_last);
    harness.send_keys("fg\n").unwrap();
    wait_for(&harness, |s| !prompt_last(s));
    harness.send_keys("q\n").unwrap();
    wait_for(&harness, |s| {
        s.rows().iter().any(|row| row.trim_end() == "done") && prompt_last(s)
    });
}

/// The shell that started it is gone, so nobody can bring it to the
/// foreground: the read fails, and it ends.
#[test]
fn guard_a_process_that_no_shell_can_bring_back_ends_when_something_is_typed() {
    let (harness, pid) = in_bash("(FIXTURE &); sleep 1000");
    harness.send_keys("typed\n").unwrap();
    wait_until_gone(pid);
}

/// By whatever comes first: the end of the input, an error, or a `SIGHUP`.
#[test]
fn guard_a_process_in_the_background_ends_with_its_terminal() {
    for typed in ["", "typed\n"] {
        let (harness, pid) = in_bash("FIXTURE & sleep 1000");
        harness.send_keys(typed).unwrap();
        drop(harness);
        wait_until_gone(pid);
    }
}
