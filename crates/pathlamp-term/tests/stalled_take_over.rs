//! A resume, or an entering, that is under way when the terminal is given
//! back past it, through the `pathlamp-term-fixture` binary. A terminal that
//! takes no output holds it up; here it is another thread that has standard
//! output, which it gets when the terminal is the shell's again.
#![cfg(unix)]

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Modes, Options, Signal, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const LEAVE: &str = "\x1b[?1049l";

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

fn start(steps: &[&str]) -> Harness {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap()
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

/// Waits for raw mode, which a take-over sets before it writes anything:
/// from then on it has the lock of the terminal, and waits for standard
/// output.
#[track_caller]
fn wait_until_raw(harness: &Harness) {
    let limit = Instant::now() + TIMEOUT;
    while !harness.modes().unwrap().raw {
        assert!(Instant::now() < limit, "{:?}", output(harness));
        thread::sleep(Duration::from_millis(5));
    }
}

/// Nothing of a take-over is in `after`, which came after the terminal was
/// given back. That may be done once more.
#[track_caller]
fn nothing_was_taken(after: &str) {
    for (what, sequence) in [
        ("the alternate screen", "\x1b[?1049h"),
        ("the hidden cursor", "\x1b[?25l"),
        ("the paste mode", "\x1b[?2004h"),
        ("the mouse", "\x1b[?1000h"),
        ("the pushed title", "\x1b[22;2t"),
        ("the title", "\x1b]2;"),
        ("the cleared screen", "\x1b[2J"),
        ("the redraw", "drawn again"),
    ] {
        assert!(!after.contains(sequence), "{what} in {after:?}");
    }
}

#[test]
fn a_resume_writes_nothing_after_a_panic_gave_the_terminal_back_past_it() {
    let harness = start(&[
        "panic-limit=100",
        "mouse",
        "title-allow",
        "enter",
        "title=review",
        "panic-beside-a-stalled-resume",
    ]);
    wait(&harness, |output| output.contains("output held"));
    harness.set_cooked().unwrap();
    harness.signal(Signal::Cont).unwrap();
    wait_until_raw(&harness);
    harness.send_raw(b"\n").unwrap();
    wait(&harness, |output| {
        // To the end of that line, or the echo of what is typed next is in it.
        output.contains("the resume is over, entered: false") && output.matches(LEAVE).count() == 2
    });
    let modes = harness.modes().unwrap();
    harness.send_raw(b"\n").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = output(&harness);
    assert_eq!(status.exit_code(), 0, "{output:?}");
    let (_, after) = output.split_once(LEAVE).unwrap();
    nothing_was_taken(after);
    assert!(after.contains("entered: false"), "{after:?}");
    assert_eq!(modes, RESTORED, "{after:?}");
}

/// As when the program the viewer waited for has ended.
#[test]
fn an_entering_writes_nothing_after_a_signal_gave_the_terminal_back_past_it() {
    let harness = start(&[
        "limit=100",
        "mouse",
        "title-allow",
        "enter",
        "title=review",
        "leave",
        "stalled-enter",
    ]);
    wait(&harness, |output| output.contains("output held"));
    wait_until_raw(&harness);
    harness.signal(Signal::Term).unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    let output = output(&harness);
    assert_eq!(status.exit_code(), 143, "{output:?}");
    let (_, after) = output.split_once("output held").unwrap();
    assert!(after.contains(LEAVE), "{after:?}");
    nothing_was_taken(after);
    assert!(after.contains("entered: false"), "{after:?}");
    assert_eq!(harness.modes().unwrap(), RESTORED, "{after:?}");
}
