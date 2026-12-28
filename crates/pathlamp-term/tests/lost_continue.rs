//! A `SIGTSTP` right after the `SIGCONT` that continues a suspended
//! process, through the `pathlamp-term-fixture` binary. The system then
//! takes back a `SIGCONT` that was not delivered yet (POSIX: a stop signal
//! discards a pending `SIGCONT`, whether it is caught or not), although the
//! process runs again. So `SIGTSTP` is all that it hears of.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_platform::signals::{self, Signal};
use pathlamp_ptytest::{Harness, Modes, Options, Screen, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const ENTERED: Modes = Modes {
    raw: true,
    alternate_screen: true,
    cursor_visible: false,
    bracketed_paste: true,
};

/// What the fixture's `hold` step shows.
const HOLDING: &str = "fixture holding, q to quit";

/// Whether the shell's prompt (`$`, or `#` for root) is the last line with
/// anything on it.
fn prompt_last(screen: &Screen) -> bool {
    let mut rows = screen.rows().iter().rev();
    rows.find(|row| !row.is_empty())
        .is_some_and(|row| row.ends_with(['$', '#']))
}

fn count(harness: &Harness, text: &str) -> usize {
    String::from_utf8_lossy(&harness.output())
        .matches(text)
        .count()
}

/// Whether `done` holds within [`TIMEOUT`].
fn comes_true(done: impl Fn() -> bool) -> bool {
    let limit = Instant::now() + TIMEOUT;
    while !done() {
        if Instant::now() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// The fixture as a job of an interactive shell, suspended, and its process.
fn suspended() -> (Harness, u32) {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let arguments = ["+o", "emacs", "+o", "vi", "-i"];
    let harness = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    harness.wait_for(prompt_last, TIMEOUT).unwrap();
    let line = format!("'{}' pid enter hold leave\r", fixture.display());
    harness.send_keys(&line).unwrap();
    harness.wait_for(|s| s.contains(HOLDING), TIMEOUT).unwrap();
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    let (_, pid) = output.split_once("\npid ").unwrap();
    let pid: u32 = pid.split('\r').next().unwrap().parse().unwrap();

    harness.send_raw(&[0x1a]).unwrap();
    let stopped = || count(&harness, "Stopped") >= 1 && prompt_last(&harness.screen());
    assert!(comes_true(stopped), "{}", harness.screen());
    (harness, pid)
}

/// The state of the process `pid`, as `ps` calls it (`T` is stopped); empty
/// once it has ended.
fn state_of(pid: u32) -> String {
    let asked = ["-o", "stat=", "-p", &pid.to_string()].map(str::to_owned);
    let output = Command::new("ps").args(asked).output().unwrap();
    let state = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if state.starts_with('Z') {
        return String::new();
    }
    state
}

/// Ends the shell and its terminal. The system sends a job that is stopped
/// then `SIGHUP` and `SIGCONT`, once: the process `pid` must end by that,
/// since nobody is left who would continue it.
#[track_caller]
fn assert_ends_with_its_shell(harness: Harness, pid: u32) {
    drop(harness);
    let limit = Instant::now() + Duration::from_secs(5);
    let mut state = state_of(pid);
    while !state.is_empty() && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(5));
        state = state_of(pid);
    }
    if !state.is_empty() {
        let _ = signals::send(pid, Signal::Kill);
        panic!("it was left behind, its state is {state}");
    }
}

/// Also when each `SIGCONT` before was followed by many `SIGTSTP`.
#[test]
fn a_suspended_process_ends_with_its_shell_however_often_it_was_stopped() {
    for _ in 0..20 {
        let (harness, pid) = suspended();
        for _ in 0..2 {
            signals::send(pid, Signal::Cont).unwrap();
            for _ in 0..60 {
                signals::send(pid, Signal::Tstp).unwrap();
            }
        }
        // The system sends nothing to a job that still runs, and the last
        // `SIGTSTP` may be on its way.
        let is_stopped = || state_of(pid).starts_with('T');
        assert!(comes_true(|| {
            let was = is_stopped();
            std::thread::sleep(Duration::from_millis(100));
            was && is_stopped()
        }));
        assert_ends_with_its_shell(harness, pid);
    }
}

/// The fixture in a job of its own that a shell could continue, but nobody
/// does: the shell has become a program that waits. It is not told of its
/// place in the background, in which it goes on to use the terminal.
fn left_alone() -> (Harness, u32) {
    let script = "trap '' TTOU TTIN; set -m; \"$0\" pid enter hold leave & exec sleep 100";
    let fixture = env!("CARGO_BIN_EXE_pathlamp-term-fixture");
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let arguments = ["-c", script, fixture];
    let harness = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    harness.wait_for(|s| s.contains(HOLDING), TIMEOUT).unwrap();
    let output = String::from_utf8_lossy(&harness.output()).into_owned();
    let (_, pid) = output.split_once("pid ").unwrap();
    let pid = pid.split('\r').next().unwrap().parse().unwrap();
    (harness, pid)
}

/// Ends the process `pid` when the test is over, whatever becomes of that.
struct Ended(u32);

impl Drop for Ended {
    fn drop(&mut self) {
        if !state_of(self.0).is_empty() {
            let _ = signals::send(self.0, Signal::Kill);
        }
    }
}

/// Longer than the viewer waits before it handles either signal, and than it
/// takes to do so.
const SETTLED: Duration = Duration::from_millis(400);

/// The last one sent decides, as the system has it for a program that does
/// nothing about them, however soon it comes after the other.
#[test]
fn a_sigcont_soon_after_a_sigtstp_leaves_the_process_running_with_the_terminal() {
    for gap in [200, 5_000, 15_000, 25_000].map(Duration::from_micros) {
        for round in 1..=3 {
            let (harness, pid) = left_alone();
            let _ended = Ended(pid);
            signals::send(pid, Signal::Tstp).unwrap();
            std::thread::sleep(gap);
            signals::send(pid, Signal::Cont).unwrap();
            std::thread::sleep(SETTLED);
            let state = state_of(pid);
            assert!(!state.starts_with('T'), "{gap:?}, {round}: it is stopped");
            assert_eq!(harness.modes().unwrap(), ENTERED, "{gap:?}, {round}");
            let screen = harness.screen();
            assert!(screen.contains(HOLDING), "{gap:?}, {round}\n{screen}");

            signals::send(pid, Signal::Term).unwrap();
            assert!(comes_true(|| state_of(pid).is_empty()), "{gap:?}, {round}");
            assert!(!harness.modes().unwrap().raw);
        }
    }
}

#[test]
fn guard_a_sigtstp_soon_after_a_sigcont_stops_the_process() {
    for gap in [200, 5_000, 25_000].map(Duration::from_micros) {
        let (_harness, pid) = left_alone();
        let _ended = Ended(pid);
        signals::send(pid, Signal::Cont).unwrap();
        std::thread::sleep(gap);
        signals::send(pid, Signal::Tstp).unwrap();
        assert!(comes_true(|| state_of(pid).starts_with('T')), "{gap:?}");
        std::thread::sleep(SETTLED);
        assert!(state_of(pid).starts_with('T'), "{gap:?}: it goes on");
    }
}

/// It has the terminal, or it is stopped and the shell has it. Which of the
/// two is a matter of when the last `SIGTSTP` came; a process that runs and
/// waits for a `SIGCONT` that it was sent already is neither, for good.
#[test]
fn a_continue_that_a_sigtstp_takes_back_does_not_leave_the_process_running_without_the_terminal() {
    let (harness, pid) = suspended();
    let stopped = |times| count(&harness, "Stopped") >= times && prompt_last(&harness.screen());
    // Each round is a try to come between the two: nearly every one does.
    for round in 1..=10 {
        let stops = count(&harness, "Stopped");
        let shown = count(&harness, "pid enter hold leave");
        harness.send_keys("fg\r").unwrap();
        // Nothing to a stopped process; `fg` writes the command and then
        // continues it.
        let mut until = None;
        let limit = Instant::now() + TIMEOUT;
        while until.is_none_or(|until| Instant::now() < until) {
            for _ in 0..100 {
                signals::send(pid, Signal::Tstp).unwrap();
            }
            assert!(
                Instant::now() < limit,
                "round {round}: no `fg`\n{}",
                harness.screen()
            );
            if until.is_none() && count(&harness, "pid enter hold leave") > shown {
                until = Some(Instant::now() + Duration::from_millis(20));
            }
        }
        let has_the_terminal = || harness.modes().unwrap() == ENTERED;
        assert!(
            comes_true(|| has_the_terminal() || stopped(stops + 1)),
            "round {round}: it runs, and does not take the terminal\n{}",
            harness.screen()
        );
        if !stopped(stops + 1) {
            // Not a key: a stop may be on its way, and the shell would read
            // the key then.
            signals::send(pid, Signal::Tstp).unwrap();
        }
        assert!(
            comes_true(|| stopped(stops + 1)),
            "round {round}: it is not suspended again\n{}",
            harness.screen()
        );
    }
    assert_ends_with_its_shell(harness, pid);
}
