//! The process ends while a suspend, or what comes of one, is under way,
//! through the `pathlamp-term-fixture` binary as a job of a shell.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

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
