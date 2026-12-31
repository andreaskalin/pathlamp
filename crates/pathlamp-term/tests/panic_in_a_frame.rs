//! A panic while a frame is drawn, which holds the lock of the terminal,
//! in a real pseudo-terminal through the `pathlamp-term-fixture` binary
//! (story panic-in-a-frame). The same in a turn of sending pictures is
//! in `picture_output/ends.rs`; a panic outside a frame is in
//! `lifecycle.rs` and `panic_message.rs`.
//!
//! A Windows console writes sequences of its own, so what is read here
//! byte by byte is read on a Unix.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Size};

/// Only so that a hook that waits for its own thread fails the test: every
/// wait ends as soon as the fixture does.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const LEAVE: &str = "\x1b[?1049l";

/// The end of giving the terminal back: the cursor is shown.
const SHOW: &str = "\x1b[?25h";

const MESSAGE: &str = "the main thread panics in a frame";

const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// The fixture after `steps`, which ended with `status`.
#[track_caller]
fn ended(steps: &[&str], status: u32) -> Harness {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let harness = Harness::spawn(fixture, steps, SIZE, Options::default()).unwrap();
    let exit = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(exit.exit_code(), status, "{steps:?}\n{}", harness.screen());
    harness
}

fn output(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

// Another thread: the program survives it, and so does the frame.

#[test]
fn a_panic_on_another_thread_in_a_frame_lets_it_and_the_next_one_be_drawn() {
    let harness = ended(&["enter", "frame-worker-panic", "text-frame", "leave"], 0);
    let output = output(&harness);
    let (session, after) = output.split_once(LEAVE).unwrap();
    for drawn in ["the frame begins", "the frame goes on", "text only"] {
        assert!(session.contains(drawn), "no {drawn:?} in {session:?}");
    }
    assert!(!session.contains("a worker panics"), "{session:?}");
    assert_eq!(after.matches("a worker panics").count(), 1, "{after:?}");
}

#[test]
fn a_panic_on_another_thread_in_a_frame_leaves_the_terminal_entered() {
    let harness = ended(&["enter", "frame-worker-panic"], 0);
    let entered = Modes {
        raw: true,
        alternate_screen: true,
        cursor_visible: false,
        bracketed_paste: true,
    };
    assert_eq!(harness.modes().unwrap(), entered, "{}", harness.screen());
    let output = output(&harness);
    assert!(!output.contains("a worker panics"), "{output:?}");
}

// The thread that draws: the program ends, and the terminal is given back
// past the lock that thread holds itself.

/// Ends with a panic, whose message the reader sees in a terminal that is
/// as it was.
#[track_caller]
fn panicked(steps: &[&str]) -> Harness {
    panicked_with(steps, MESSAGE)
}

#[track_caller]
fn panicked_with(steps: &[&str], message: &str) -> Harness {
    let harness = ended(steps, 101);
    let screen = harness.screen();
    assert_eq!(harness.modes().unwrap(), RESTORED, "{steps:?}\n{screen}");
    assert!(screen.contains(message), "{steps:?}\n{screen}");
    harness
}

#[test]
fn a_panic_in_a_frame_gives_the_shell_its_screen_back_with_the_message_below() {
    let harness = panicked(&["print", "enter", "frame-panic"]);
    let screen = harness.screen();
    assert_eq!(screen.rows()[0], "before", "{screen}");
    assert!(!screen.contains("half a frame"), "{screen}");
}

/// In place the screen stays, and only the modes are given back.
#[test]
fn a_panic_in_a_frame_drawn_in_place_gives_the_terminal_back_too() {
    let harness = panicked(&["in-place", "enter", "frame-panic"]);
    let output = output(&harness);
    assert!(!output.contains(LEAVE), "{output:?}");
}

#[test]
fn a_panic_in_a_frame_undoes_every_mode_before_the_message_is_written() {
    let harness = panicked(&["mouse", "title-allow", "enter", "frame-panic"]);
    let output = output(&harness);
    let message = output.find(MESSAGE).unwrap();
    for (on, off) in [
        ("\x1b[?1000h", "\x1b[?1000l"),
        ("\x1b[?1002h", "\x1b[?1002l"),
        ("\x1b[?1006h", "\x1b[?1006l"),
        ("\x1b[?1004h", "\x1b[?1004l"),
        // The title of the shell.
        ("\x1b[22;2t", "\x1b[23;2t"),
        // A frame that is never closed is not shown, nor what follows it.
        ("\x1b[?2026h", "\x1b[?2026l"),
    ] {
        let last_on = output.rfind(on).unwrap_or_else(|| panic!("no {on:?}"));
        let undone = output.rfind(off);
        assert!(
            undone.is_some_and(|at| last_on < at && at < message),
            "no {off:?} between {on:?} and the message: {output:?}"
        );
    }
}

/// Nor is what the frame had written, but not flushed, written there as
/// the process exits.
#[test]
fn a_panic_in_a_frame_writes_only_text_after_the_terminal_is_given_back() {
    let harness = panicked(&["enter", "frame-panic"]);
    let output = output(&harness);
    let (_, after) = output.rsplit_once(SHOW).unwrap();
    assert!(after.contains(MESSAGE), "{output:?}");
    assert!(!after.contains('\x1b'), "{output:?}");
    let (_, after) = output.split_once(LEAVE).unwrap();
    assert!(!after.contains("half a frame"), "{output:?}");
}

/// A terminal reads such a string on to its end, whatever comes.
#[test]
fn a_panic_in_the_middle_of_a_sequence_ends_that_before_anything_else() {
    let harness = panicked(&["enter", "cut-frame-panic"]);
    let output = output(&harness);
    let (_, after) = output.split_once("https://example.org/half").unwrap();
    assert!(after.starts_with("\x1b\\"), "{after:?}");
}

/// As after a panic outside a frame.
#[test]
fn a_panic_in_a_frame_writes_the_kept_messages_and_runs_the_clean_up_first() {
    let harness = panicked(&["clean-up", "enter", "worker-panic", "frame-panic"]);
    let output = output(&harness);
    let (_, after) = output.split_once(LEAVE).unwrap();
    let kept = after.find("a worker panics");
    assert!(kept < after.find(MESSAGE) && kept.is_some(), "{after:?}");
    // Once for each panic, the worker's while the terminal is entered.
    assert_eq!(output.matches("the clean-up runs").count(), 2);
    let ran = after.find("the clean-up runs");
    assert!(ran < after.find(MESSAGE) && ran.is_some(), "{after:?}");
}

/// Whoever comes after the panic, as the thread unwinds or on another one,
/// finds a terminal that is not entered.
#[test]
fn a_terminal_given_back_in_a_frame_is_neither_drawn_on_nor_given_back_again() {
    let steps = [
        "title-allow",
        "enter",
        "caught-frame-panic",
        "text-frame",
        "leave",
    ];
    let harness = ended(&steps, 0);
    let output = output(&harness);
    assert_eq!(harness.modes().unwrap(), RESTORED, "{output:?}");
    assert_eq!(output.matches(LEAVE).count(), 1, "{output:?}");
    assert_eq!(output.matches("\x1b[23;2t").count(), 1, "{output:?}");
    assert!(!output.contains("text only"), "{output:?}");
    assert!(harness.screen().contains(MESSAGE), "{output:?}");
}

// The thread that entered panics while another one holds the lock: it
// waits for that one, but not for ever.

const BESIDE: &str = "the main thread panics beside another";

/// As long as the test itself waits at most, so that the lock comes free in
/// time on a loaded machine too.
const PATIENT: &str = "panic-limit=20000";

/// `output` up to where the terminal was given back, which happened once
/// and was followed by text only.
#[track_caller]
fn session(output: &str) -> &str {
    assert_eq!(output.matches(LEAVE).count(), 1, "{output:?}");
    let (session, after) = output.split_once(LEAVE).unwrap();
    let (_, after) = after.split_once(SHOW).unwrap();
    assert!(!after.contains('\x1b'), "{output:?}");
    session
}

#[test]
fn a_panic_beside_a_frame_that_ends_gives_the_terminal_back_after_it() {
    let steps = [PATIENT, "print", "enter", "panic-beside-a-frame"];
    let harness = panicked_with(&steps, BESIDE);
    let screen = harness.screen();
    assert_eq!(screen.rows()[0], "before", "{screen}");
    let output = output(&harness);
    let session = session(&output);
    for drawn in ["the other frame begins", "the other frame ends"] {
        assert!(session.contains(drawn), "no {drawn:?} in {output:?}");
    }
    assert!(!output.contains("late frame"), "{output:?}");
}

/// The wait is one second; that it is not much shorter is all that a
/// loaded machine lets a test say.
#[test]
fn a_panic_beside_a_frame_that_never_ends_waits_and_gives_the_terminal_back() {
    let harness = panicked_with(&["print", "enter", "panic-beside-a-stuck-frame"], BESIDE);
    let screen = harness.screen();
    assert_eq!(screen.rows()[0], "before", "{screen}");
    let output = output(&harness);
    session(&output);
    let (_, after) = output.split_once("https://example.org/half").unwrap();
    assert!(after.starts_with("\x1b\\"), "{after:?}");
    let (_, waited) = output.split_once("waited ").unwrap();
    let (waited, _) = waited.split_once(" ms").unwrap();
    let waited: u32 = waited.parse().unwrap();
    assert!(waited >= 500, "only {waited} ms");
}

/// Longer than the usual second, so that the wait tells which limit it had.
#[test]
fn a_panic_waits_as_long_as_it_was_told_for_a_frame_that_never_ends() {
    let steps = ["panic-limit=3000", "enter", "panic-beside-a-stuck-frame"];
    let harness = panicked_with(&steps, BESIDE);
    let output = output(&harness);
    let (_, waited) = output.split_once("waited ").unwrap();
    let (waited, _) = waited.split_once(" ms").unwrap();
    let waited: u32 = waited.parse().unwrap();
    assert!(waited >= 3000, "only {waited} ms");
}

#[test]
fn a_panic_beside_a_resume_gives_the_terminal_back_after_it() {
    let harness = panicked_with(&[PATIENT, "enter", "panic-beside-a-resume"], BESIDE);
    let output = output(&harness);
    // Taken by `enter`, and given back and taken again by the resume, since
    // no suspend came before it.
    let (entered, resumed) = output.split_once(LEAVE).unwrap();
    let session = session(resumed);
    for taken in [entered, session] {
        assert_eq!(taken.matches("\x1b[?1049h").count(), 1, "{output:?}");
    }
    assert!(session.contains("drawn again"), "{output:?}");
}
