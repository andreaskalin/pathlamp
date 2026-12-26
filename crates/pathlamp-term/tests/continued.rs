//! A process that is continued (`SIGCONT`), after a suspend of its own and
//! without one, through the `pathlamp-term-fixture` binary: what it writes
//! to take the terminal again.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Screen, Signal, Size};

/// Generous, so a loaded machine does not fail a test; every wait ends as
/// soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const ENTERED: Modes = Modes {
    raw: true,
    alternate_screen: true,
    cursor_visible: false,
    bracketed_paste: true,
};

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

const ENTER: &str = "\x1b[?1049h";
const LEAVE: &str = "\x1b[?1049l";
const PUSH: &str = "\x1b[22;2t";
const POP: &str = "\x1b[23;2t";
const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1006h";
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1002l\x1b[?1000l";
const PASTE_ON: &str = "\x1b[?2004h";
const TITLE: &str = "\x1b]2;review\x1b\\";
const CLEAR: &str = "\x1b[2J";

/// What the fixture's `hold` step shows.
const HOLDING: &str = "fixture holding, q to quit";

fn fixture() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"))
}

fn output(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

/// Waits until `done` holds for all that was written.
#[track_caller]
fn wait(harness: &Harness, done: impl Fn(&str) -> bool) {
    let found = |output: &[u8]| done(&String::from_utf8_lossy(output));
    if let Err(error) = harness.wait_for_output(found, TIMEOUT) {
        panic!("{error}\n{:?}", output(harness));
    }
}

#[track_caller]
fn wait_for(harness: &Harness, done: impl Fn(&Screen) -> bool) {
    if let Err(error) = harness.wait_for(done, TIMEOUT) {
        panic!("{error}\n{:?}", output(harness));
    }
}

/// Whether the shell's prompt (`$`, or `#` for root) is the last line with
/// anything on it.
fn prompt_last(screen: &Screen) -> bool {
    let mut rows = screen.rows().iter().rev();
    rows.find(|row| !row.is_empty())
        .is_some_and(|row| row.trim_end().ends_with(['$', '#']))
}

/// Types a line at the shell, also while the terminal is in raw mode, in
/// which a carriage return does not end one.
fn type_line(harness: &Harness, line: &str) {
    harness.send_keys(&format!("{line}\n")).unwrap();
}

/// The fixture running `steps` as a job of an interactive shell, which has
/// no line editing, so that it writes no sequence and changes no mode
/// itself.
fn under_a_shell(steps: &str) -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let arguments = ["+o", "emacs", "+o", "vi", "-i"];
    let harness = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    wait_for(&harness, prompt_last);
    type_line(&harness, &format!("'{}' {steps}", fixture().display()));
    harness
}

// A suspend and its resume.

/// One session of the fixture: how it takes the terminal, and how it gives
/// it back.
struct Session {
    steps: &'static str,
    taken: String,
    given_back: String,
}

fn sessions() -> [Session; 2] {
    [
        Session {
            steps: "mouse title-allow title=review enter hold leave",
            taken: format!("{ENTER}\x1b[?25l{PASTE_ON}{MOUSE_ON}{PUSH}{TITLE}"),
            given_back: format!("{MOUSE_OFF}{POP}\x1b[?2004l\x1b[0m{LEAVE}\x1b[?25h"),
        },
        Session {
            steps: "in-place mouse title-allow title=review enter hold leave",
            taken: format!(
                "{}\x1b[1;1H\x1b[?25l{PASTE_ON}{MOUSE_ON}{PUSH}{TITLE}",
                "\r\n".repeat(24)
            ),
            given_back: format!("{MOUSE_OFF}{POP}\x1b[?2004l\x1b[0m\x1b[24;1H\x1b[2K\x1b[?25h"),
        },
    ]
}

/// Every byte of a session that `suspend` suspends, `fg` continues and `q`
/// ends; what is between is the shell's, which writes no sequence.
#[track_caller]
fn writes_what_it_always_did(suspend: impl Fn(&Harness)) {
    for session in sessions() {
        let harness = under_a_shell(session.steps);
        wait_for(&harness, |screen| screen.contains(HOLDING));
        suspend(&harness);
        wait_for(&harness, |s| s.contains("Stopped") && prompt_last(s));
        assert_eq!(harness.modes().unwrap(), RESTORED);
        type_line(&harness, "fg");
        wait_for(&harness, |screen| screen.contains("(resumed 1)"));
        harness.send_keys("q").unwrap();
        wait_for(&harness, |s| s.contains("done") && prompt_last(s));
        assert_eq!(harness.modes().unwrap(), RESTORED);

        let output = output(&harness);
        let Session {
            taken, given_back, ..
        } = &session;
        let first = format!("{taken}\x1b[1;1H{HOLDING}{given_back}");
        let second =
            format!("{taken}{CLEAR}\x1b[1;1H\x1b[1;1H{HOLDING} (resumed 1){given_back}done");
        let (before, rest) = output
            .split_once(&first)
            .unwrap_or_else(|| panic!("no {first:?}\nin {output:?}"));
        let (stopped, after) = rest
            .split_once(&second)
            .unwrap_or_else(|| panic!("no {second:?}\nin {rest:?}"));
        for shell in [before, stopped, after] {
            assert!(!shell.contains('\x1b'), "{shell:?}\nin {output:?}");
        }
    }
}

#[test]
fn guard_ctrl_z_and_fg_write_what_they_always_did() {
    writes_what_it_always_did(|harness| harness.send_raw(&[0x1a]).unwrap());
}

#[test]
fn guard_a_sigtstp_from_outside_and_fg_write_what_they_always_did() {
    writes_what_it_always_did(|harness| harness.signal_foreground(Signal::Tstp).unwrap());
}

// A stop without a suspend.

/// The update the terminal is in the middle of ends before anything else is
/// written: some terminals show nothing until then.
#[test]
fn guard_a_frame_that_a_sigstop_cut_in_two_is_ended_before_the_terminal_is_taken_again() {
    let steps = ["mouse", "enter", "stopped-frame", "hold", "leave"];
    let harness = Harness::spawn(fixture(), &steps, SIZE, Options::default()).unwrap();
    wait(&harness, |output| output.contains("half a frame"));
    harness.wait_stopped(TIMEOUT).unwrap();
    harness.set_cooked().unwrap();
    harness.signal(Signal::Cont).unwrap();
    wait(&harness, |output| {
        output.contains(HOLDING) && output.matches(MOUSE_ON).count() == 2
    });
    assert_eq!(harness.modes().unwrap(), ENTERED);
    let output = output(&harness);
    let (_, update) = output.split_once("\x1b[?2026h").unwrap();
    let (update, after) = update.split_once("\x1b[?2026l").unwrap();
    assert!(update.contains("the other half"), "{output:?}");
    assert!(!update.contains("\x1b[?1"), "{output:?}");
    assert!(!after.contains("\x1b[?2026"), "{output:?}");
    assert!(after.contains(MOUSE_ON), "{output:?}");
}
