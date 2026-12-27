//! A `SIGTSTP` right after the `SIGCONT` that continues a suspended
//! process, through the `pathlamp-term-fixture` binary. The system then
//! takes back a `SIGCONT` that was not delivered yet (POSIX: a stop signal
//! discards a pending `SIGCONT`, whether it is caught or not), although the
//! process runs again. So `SIGTSTP` is all that it hears of.
#![cfg(unix)]

use std::path::Path;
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

/// It has the terminal, or it is stopped and the shell has it. Which of the
/// two is a matter of when the last `SIGTSTP` came; a process that runs and
/// waits for a `SIGCONT` that it was sent already is neither, for good.
#[test]
fn a_continue_that_a_sigtstp_takes_back_does_not_leave_the_process_running_without_the_terminal() {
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

    let stopped = |times| count(&harness, "Stopped") >= times && prompt_last(&harness.screen());
    harness.send_raw(&[0x1a]).unwrap();
    assert!(comes_true(|| stopped(1)), "{}", harness.screen());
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
}
