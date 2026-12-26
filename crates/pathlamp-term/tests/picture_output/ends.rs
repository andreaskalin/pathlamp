//! Every way pathlamp gives the terminal back takes its pictures away
//! before it leaves the alternate screen, in a real pseudo-terminal
//! through the `pathlamp-term-fixture` binary. The model
//! ([`crate::terminal`]) makes it a fault to leave that screen, or to
//! enter it again, with a picture on it.

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Signal, Size};

use crate::terminal::Terminal;

/// Generous, so a loaded machine does not fail a test; every wait ends
/// as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const LEAVE: &str = "\x1b[?1049l";
const ENTER: &str = "\x1b[?1049h";

fn fixture() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"))
}

/// The fixture for a terminal with pictures, running `steps`.
fn start(steps: &[&str]) -> Harness {
    let steps = [&["cell=10x20"], steps].concat();
    Harness::spawn(fixture(), &steps, SIZE, Options::default()).unwrap()
}

fn read(output: &[u8]) -> Terminal {
    Terminal::after((10, 20), output)
}

/// What the terminal was sent once the fixture has ended, with `status`.
#[track_caller]
fn output_after(harness: &Harness, status: u32) -> String {
    let exit = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(exit.exit_code(), status, "{}", harness.screen());
    String::from_utf8(harness.output()).unwrap()
}

/// Waits until `wanted` holds for what the terminal shows.
#[track_caller]
fn wait_until(harness: &Harness, wanted: impl Fn(&Terminal) -> bool) -> Terminal {
    // Reads on from where it was: there may be megabytes.
    let seen = RefCell::new((0, read(b"")));
    let waited = harness.wait_for_output(
        |output| {
            let (length, terminal) = &mut *seen.borrow_mut();
            terminal.feed(&output[*length..]);
            *length = output.len();
            wanted(terminal)
        },
        TIMEOUT,
    );
    waited.unwrap();
    seen.into_inner().1
}

/// How often a picture was placed.
fn placements(terminal: &Terminal) -> usize {
    let commands = terminal.commands().iter();
    commands.filter(|keys| keys.contains("a=p")).count()
}

/// The session showed a picture whole, or was sending one, and left
/// nothing of it.
#[track_caller]
fn nothing_is_left(terminal: &Terminal, placed: bool) {
    assert!(terminal.transfers() > 0, "no picture was sent");
    assert_eq!(placements(terminal) > 0, placed);
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    assert!(terminal.is_clean(), "{:?}", terminal.shown());
}

#[test]
fn quitting_deletes_the_pictures_before_the_alternate_screen_is_left() {
    for (step, placed) in [("picture", true), ("half-picture", false)] {
        let output = output_after(&start(&["enter", step, "leave"]), 0);
        assert!(output.contains(LEAVE), "{step}");
        nothing_is_left(&read(output.as_bytes()), placed);
    }
}

/// In place the screen is not left, and what is on it stays.
#[test]
fn quitting_without_the_alternate_screen_deletes_the_pictures_too() {
    for (step, placed) in [("picture", true), ("half-picture", false)] {
        let output = output_after(&start(&["in-place", "enter", step, "leave"]), 0);
        assert!(!output.contains(LEAVE), "{step}");
        nothing_is_left(&read(output.as_bytes()), placed);
    }
}

#[test]
fn a_panic_deletes_the_pictures_before_the_alternate_screen_is_left() {
    for (step, placed) in [("picture", true), ("half-picture", false)] {
        let output = output_after(&start(&["enter", step, "panic"]), 101);
        assert!(output.contains(LEAVE), "{step}");
        nothing_is_left(&read(output.as_bytes()), placed);
    }
}

#[test]
fn a_panic_on_another_thread_leaves_the_pictures_where_they_are() {
    let output = output_after(&start(&["enter", "picture", "worker-panic"]), 0);
    let terminal = read(output.as_bytes());
    assert_eq!(terminal.shown().len(), 1);
    assert_eq!(terminal.faults(), [] as [&str; 0]);
}

/// The panic comes while the lock of the terminal is held.
#[test]
fn a_panic_in_a_frame_deletes_the_pictures_before_the_alternate_screen_is_left() {
    for (step, placed) in [("picture", true), ("half-picture", false)] {
        let output = output_after(&start(&["enter", step, "frame-panic"]), 101);
        assert!(output.contains(LEAVE), "{step}: the terminal was not left");
        let mut terminal = Terminal::new((10, 20));
        terminal.doubt();
        terminal.feed(output.as_bytes());
        nothing_is_left(&terminal, placed);
    }
}

/// What sending the small picture and placing it writes.
fn bytes_of_the_small_picture() -> String {
    let output = output_after(&start(&["enter", "picture"]), 0);
    let from = output.find("\x1b_G").unwrap();
    let placed = from + output[from..].find("a=p").unwrap();
    let end = placed + output[placed..].find("\x1b\\").unwrap();
    output[from..end].to_owned()
}

/// Wherever the turn was cut off, the terminal does not take what gives it
/// back, nor the message, for a part of the picture.
#[test]
fn a_panic_in_a_turn_of_sending_leaves_no_picture_and_shows_its_message() {
    let picture = bytes_of_the_small_picture();
    let second = 1 + picture[1..].find("\x1b_G").unwrap();
    let placing = picture.find("a=p").unwrap();
    for (place, bytes) in [
        ("the keys of the first chunk", 10),
        ("the data of the first chunk", 100),
        ("the end of the first chunk", second - 1),
        ("between two chunks", second),
        ("the keys of the second chunk", second + 6),
        ("the data of the second chunk", second + 100),
        ("the placement", placing + 3),
    ] {
        let harness = start(&["print", "enter", &format!("turn-panic={bytes}")]);
        let output = output_after(&harness, 101);
        assert!(output.contains(LEAVE), "{place}: the terminal was not left");
        let restored = Modes {
            raw: false,
            alternate_screen: false,
            cursor_visible: true,
            bracketed_paste: false,
        };
        assert_eq!(harness.modes().unwrap(), restored, "{place}");
        let screen = harness.screen();
        assert_eq!(screen.rows()[0], "before", "{place}\n{screen}");

        let cut = output.find("\x1b_G").unwrap() + bytes;
        assert!(
            output[cut - bytes..].starts_with(&picture[..bytes]),
            "{place}"
        );
        let mut terminal = Terminal::new((10, 20));
        terminal.feed(&output.as_bytes()[..cut]);
        terminal.cut_off();
        terminal.feed(&output.as_bytes()[cut..]);
        assert_eq!(terminal.faults(), [] as [&str; 0], "{place}");
        assert!(terminal.is_clean(), "{place}: {:?}", terminal.shown());
        let mut rows = (0..u32::from(SIZE.rows)).map(|y| terminal.row(y));
        assert!(
            rows.any(|row| row.contains("the main thread panics in a turn")),
            "{place}: no message in {:?}",
            &output[cut..]
        );
    }
}

/// It neither cuts the picture off nor writes anything into it.
#[test]
fn a_panic_on_another_thread_while_a_picture_is_sent_lets_it_come_whole() {
    for bytes in [10, 100, 6000] {
        let turn = format!("turn-worker-panic={bytes}");
        let output = output_after(&start(&["enter", &turn, "leave"]), 0);
        let (session, after) = output.split_once(LEAVE).unwrap();
        let (sent, _) = session.split_once("\x1b_Gq=2,a=d").unwrap();
        assert_eq!(read(sent.as_bytes()).shown().len(), 1, "{turn}");
        assert!(!session.contains("a worker panics"), "{turn}");
        assert!(after.contains("a worker panics"), "{turn}: {after:?}");
        nothing_is_left(&read(output.as_bytes()), true);
    }
}

#[test]
fn sigterm_deletes_the_pictures_before_the_alternate_screen_is_left() {
    for (step, placed) in [("picture", true), ("half-picture", false)] {
        let harness = start(&["enter", step, "hold"]);
        harness
            .wait_for(|screen| screen.contains("fixture holding"), TIMEOUT)
            .unwrap();
        harness.signal(Signal::Term).unwrap();
        let output = output_after(&harness, 143);
        assert!(output.contains(LEAVE), "{step}");
        nothing_is_left(&read(output.as_bytes()), placed);
    }
}

/// The terminal is given back past the frame that holds its lock: who
/// does it cannot know what that frame has written.
#[test]
fn a_forced_end_deletes_the_pictures_before_the_alternate_screen_is_left() {
    for (step, placed) in [("picture", true), ("half-picture", false)] {
        let output = output_after(&start(&["enter", step, "limit=200", "stuck-frame"]), 143);
        assert!(output.contains(LEAVE), "{step}");
        let mut terminal = Terminal::new((10, 20));
        terminal.doubt();
        terminal.feed(output.as_bytes());
        nothing_is_left(&terminal, placed);
    }
}

#[test]
fn no_picture_is_sent_or_placed_once_the_terminal_was_given_back() {
    for (steps, status) in [
        (&["enter", "picture", "leave", "picture"][..], 0),
        (&["enter", "picture", "limit=200", "held-frame=600"], 143),
    ] {
        let output = output_after(&start(steps), status);
        let (session, after) = output.split_once(LEAVE).unwrap();
        assert!(session.contains("a=p"), "no picture was shown");
        for late in ["a=t", "a=p"] {
            assert!(!after.contains(late), "{late} in {after:?}");
        }
    }
}

#[test]
fn a_session_that_sent_no_picture_ends_without_graphics() {
    // The same end where one was sent, so that this says something.
    let with = output_after(&start(&["enter", "picture", "leave"]), 0);
    assert!(with.contains("\x1b_G"));
    for steps in [
        &["enter", "leave"][..],
        &["enter", "text-frame", "leave"],
        &["enter", "text-frame", "limit=200", "stuck-frame"],
    ] {
        let status = if steps.contains(&"leave") { 0 } else { 143 };
        let output = output_after(&start(steps), status);
        assert!(output.contains(LEAVE));
        assert!(!output.contains("\x1b_"), "{steps:?}: {output:?}");
    }
}

// Ctrl-Z and `fg`.

/// `show` as a job of an interactive shell, with its picture on the
/// screen.
fn showing_under_a_shell() -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    // Without line editing, so that it changes no mode of its own.
    let arguments = ["+o", "emacs", "+o", "vi", "-i"];
    let harness = Harness::spawn(Path::new("/bin/sh"), &arguments, SIZE, options).unwrap();
    let line = format!("'{}' cell=10x20 enter show leave\r", fixture().display());
    harness.send_keys(&line).unwrap();
    wait_until(&harness, |terminal| terminal.shown().len() == 1);
    harness
}

fn wait_until_stopped(harness: &Harness) -> Terminal {
    harness
        .wait_for(|screen| screen.contains("Stopped"), TIMEOUT)
        .unwrap();
    read(&harness.output())
}

#[test]
fn ctrl_z_deletes_the_pictures_and_after_fg_they_come_back() {
    let harness = showing_under_a_shell();
    let before = read(&harness.output()).shown();
    harness.send_keys("\x1a").unwrap();
    let stopped = wait_until_stopped(&harness);
    nothing_is_left(&stopped, true);
    harness.send_keys("fg\r").unwrap();
    let resumed = wait_until(&harness, |terminal| {
        terminal.transfers() > stopped.transfers() && !terminal.shown().is_empty()
    });
    assert_eq!(resumed.shown(), before);
    harness.send_keys("q").unwrap();
    harness
        .wait_for_output(|output| count(output, LEAVE) == 2, TIMEOUT)
        .unwrap();
    nothing_is_left(&read(&harness.output()), true);
}

fn count(output: &[u8], sequence: &str) -> usize {
    String::from_utf8_lossy(output).matches(sequence).count()
}

/// The large picture is not whole after the one turn there is between
/// the two keys, which are typed at once.
#[test]
fn ctrl_z_while_a_picture_is_half_sent_ends_it_and_after_fg_it_comes_whole() {
    let harness = showing_under_a_shell();
    harness.send_keys("b\x1a").unwrap();
    let stopped = wait_until_stopped(&harness);
    nothing_is_left(&stopped, true);
    assert_eq!(stopped.transfers(), 2);
    assert_eq!(placements(&stopped), 1, "the large picture was whole");
    harness.send_keys("fg\r").unwrap();
    let resumed = wait_until(&harness, |terminal| terminal.shown().len() == 2);
    assert_eq!(resumed.faults(), [] as [&str; 0]);
}

/// A `SIGCONT` while the terminal is not given back, as after a
/// `SIGSTOP`: everything is taken over again, the alternate screen too.
#[test]
fn a_continued_viewer_that_was_not_suspended_shows_its_pictures_again() {
    let harness = start(&["enter", "show", "leave"]);
    let before = wait_until(&harness, |terminal| terminal.shown().len() == 1);
    harness.signal(Signal::Cont).unwrap();
    wait_until(&harness, |terminal| {
        terminal.transfers() == 2 && terminal.shown() == before.shown()
    });
    assert_eq!(count(&harness.output(), ENTER), 2);
    harness.send_keys("q").unwrap();
    let output = output_after(&harness, 0);
    nothing_is_left(&read(output.as_bytes()), true);
}

/// Through the real loop, lock and output, which [`crate::sending`] has
/// at a time of its own.
#[test]
fn a_key_typed_while_3_mb_are_sent_is_answered_before_they_are_there() {
    let harness = start(&["enter", "show", "leave"]);
    wait_until(&harness, |terminal| terminal.shown().len() == 1);
    // The first shows the large picture, the second moves the small one
    // while it is sent.
    harness.send_keys("bj").unwrap();
    wait_until(&harness, |terminal| terminal.shown().len() == 2);
    let output = harness.output();
    let output = String::from_utf8_lossy(&output);
    let answered = output.find("keys 2").expect("an answer");
    let then = read(&output.as_bytes()[..answered]);
    assert!(then.is_in_a_transfer(), "{:?}", then.commands());
    assert_eq!(then.shown().len(), 1);
    harness.send_keys("q").unwrap();
    let output = output_after(&harness, 0);
    nothing_is_left(&read(output.as_bytes()), true);
}
