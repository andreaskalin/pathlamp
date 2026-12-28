//! A picture in the real viewer, on a terminal that says that it shows
//! pictures and how large a cell is: it comes without a key and holds none
//! up, and every way the viewer gives the terminal back leaves nothing of
//! it, also when it is half sent. What is on the screen says the model of a
//! terminal that `pathlamp-term`'s tests have too ([`terminal`]), for which
//! it is a fault to leave the alternate screen, or to enter it again, with a
//! picture on it.
//!
//! No document has pictures of its own yet: a test build puts the one that
//! `PATHLAMP_DEBUG_PICTURE` names in the document.
#![cfg(all(unix, debug_assertions))]

mod common;
mod signals_common;
#[path = "../../../test-support/picture_terminal/mod.rs"]
mod terminal;

use std::cell::RefCell;
use std::fmt::Write;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Reading, Screen, Signal, Size};
use tempfile::TempDir;
use terminal::{Shown, Terminal, fingerprint, png};

/// Generous, so a loaded machine does not fail a test; every wait ends as
/// soon as its condition holds.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const LEAVE: &[u8] = b"\x1b[?1049l";

/// The question for the size of a cell in pixels.
const CELL_SIZE: &[u8] = b"\x1b[16t";

/// The end of all questions, which every terminal answers.
const LAST_QUESTION: &[u8] = b"\x1b[c";

/// Cells are 10 by 20 pixels.
const CELL_SIZE_REPLY: &[u8] = b"\x1b[6;20;10t";

/// The background, that pictures are shown, the size of a cell, and the
/// answer to the last question.
const REPLIES: &[u8] =
    b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\x1b_Gi=31;OK\x1b\\\x1b[6;20;10t\x1b[?62;22c";

/// The bytes of a PNG that is there in a turn or two, and of one that takes
/// some hundred turns.
const SMALL: usize = 20_000;
const LARGE: usize = 8_000_000;

/// The size of the picture in cells, and its place on the screen: the
/// document area begins under the breadcrumbs.
const COLS: u32 = 20;
const ROWS: u32 = 6;
const AT: (u32, u32) = (30, 5);

/// A document, a picture for it and a program for the foreground, and what
/// the viewer writes to the terminal.
struct Fixture {
    dir: TempDir,
    fingerprint: u64,
}

impl Fixture {
    fn new(length: usize) -> Fixture {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-pictures-")
            .tempdir()
            .unwrap();
        let mut text = String::new();
        for n in 1..=200 {
            writeln!(text, "row {n}").unwrap();
        }
        let write = |name: &str, bytes: &[u8]| std::fs::write(dir.path().join(name), bytes);
        write("doc.txt", text.as_bytes()).unwrap();
        let png = png::noise(COLS * 10, ROWS * 20, length, 1);
        write("picture.png", &png).unwrap();
        // It says that it runs, and waits for a line.
        write("program", b"echo QUOKKA; read line\n").unwrap();
        let config = format!(
            "[commands.fg]\nrun = \"/bin/sh {}\"\nmode = \"foreground\"\n\n\
             [keys.document]\n\"z\" = \"user.fg\"\n",
            dir.path().join("program").display()
        );
        write("config.toml", config.as_bytes()).unwrap();
        Fixture {
            dir,
            fingerprint: fingerprint(&png),
        }
    }

    /// The line for a shell that shows the document with its picture.
    fn line(&self) -> String {
        let dir = self.dir.path().display();
        let (width, height) = (COLS * 10, ROWS * 20);
        let (x, y) = (AT.0, AT.1 - 1);
        format!(
            "env HOME='{dir}' XDG_CONFIG_HOME='{dir}' XDG_STATE_HOME='{dir}' \
             XDG_CACHE_HOME='{dir}' \
             PATHLAMP_DEBUG_PICTURE='{COLS}x{ROWS}+{x}+{y}:{width}x{height}:{dir}/picture.png' \
             '{}' --no-socket --query-timeout 60000 --config '{dir}/config.toml' '{dir}/doc.txt'",
            env!("CARGO_BIN_EXE_pathlamp")
        )
    }

    /// The viewer, alone on its terminal, which has answered.
    fn start(&self) -> Harness {
        let line = format!("exec {}", self.line());
        let harness = spawn(&["-c", &line]);
        answer(&harness);
        harness
    }

    /// The viewer as a job of an interactive shell, which has answered.
    fn start_as_a_job(&self) -> Harness {
        // Without line editing, so that it changes no mode of its own.
        let harness = spawn(&["+o", "emacs", "+o", "vi", "-i"]);
        harness.wait_for(prompt_last, TIMEOUT).unwrap();
        harness.send_keys(&format!("{}\r", self.line())).unwrap();
        answer(&harness);
        harness
    }

    fn is_shown(&self, terminal: &Terminal) -> bool {
        let whole = Shown {
            picture: self.fingerprint,
            x: AT.0,
            y: AT.1,
            part: [0, 0, COLS, ROWS],
        };
        terminal.shown() == [whole]
    }
}

fn spawn(arguments: &[&str]) -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    Harness::spawn(Path::new("/bin/sh"), arguments, SIZE, options).unwrap()
}

/// Answers the questions of the first frame.
fn answer(harness: &Harness) {
    harness
        .wait_for(|screen| screen.contains("row 1"), TIMEOUT)
        .unwrap();
    harness
        .wait_for_output(|output| count(output, LAST_QUESTION) == 1, TIMEOUT)
        .unwrap();
    assert_eq!(count(&harness.output(), CELL_SIZE), 1);
    harness.send_raw(REPLIES).unwrap();
}

/// Whether the shell's prompt (`$`, or `#` for root, as in a CI container)
/// is the last line with anything on it.
fn prompt_last(screen: &Screen) -> bool {
    let rows = screen.rows();
    let last = rows.iter().rev().find(|row| !row.is_empty());
    last.is_some_and(|row| row.ends_with(['$', '#']))
}

fn count(output: &[u8], sequence: &[u8]) -> usize {
    let windows = output.windows(sequence.len());
    windows.filter(|window| *window == sequence).count()
}

fn read(output: &[u8]) -> Terminal {
    Terminal::after((10, 20), output)
}

/// Waits until `wanted` holds for the terminal; the terminal then, and how
/// many bytes it had been sent.
#[track_caller]
fn wait_until(harness: &Harness, wanted: impl Fn(&Terminal) -> bool) -> (Terminal, usize) {
    // Reads on from where it was: there are megabytes. A piece at a time,
    // so that what was there only for a moment is seen.
    let seen = RefCell::new((read(b""), 0, false));
    let waited = harness.wait_for_output(
        |output| {
            let (terminal, length, holds) = &mut *seen.borrow_mut();
            while !*holds && *length < output.len() {
                let end = output.len().min(*length + 1000);
                terminal.feed(&output[*length..end]);
                *length = end;
                *holds = wanted(terminal);
            }
            *holds
        },
        TIMEOUT,
    );
    if waited.is_err() {
        let (terminal, length, _) = seen.into_inner();
        panic!(
            "never so in {length} bytes: {} pictures begun, on the screen {:?}\n{}",
            terminal.transfers(),
            terminal.shown(),
            harness.screen()
        );
    }
    let (terminal, length, _) = seen.into_inner();
    (terminal, length)
}

/// Waits until a picture is half sent.
#[track_caller]
fn wait_until_half_sent(harness: &Harness) {
    let (terminal, _) = wait_until(harness, Terminal::is_in_a_transfer);
    assert_eq!(terminal.shown(), []);
}

/// A picture was sent, whole or, when it was not `placed`, half, and nothing
/// of it is left.
#[track_caller]
fn nothing_is_left(terminal: &Terminal, placed: bool) {
    assert!(terminal.transfers() > 0, "no picture was sent");
    let commands = terminal.commands().iter();
    let placements = commands.filter(|keys| keys.contains("a=p")).count();
    assert_eq!(placements > 0, placed, "whether it was whole");
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    assert!(terminal.is_clean(), "{:?}", terminal.shown());
}

/// The viewer has ended with `status` and given the terminal back.
#[track_caller]
fn ended(harness: &Harness, status: u32) -> Terminal {
    let exit = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(exit.exit_code(), status, "{}", harness.screen());
    let output = harness.output();
    assert_eq!(count(&output, LEAVE), 1);
    read(&output)
}

#[test]
fn a_picture_comes_without_a_key_once_the_terminal_has_answered() {
    let fixture = Fixture::new(SMALL);
    let harness = fixture.start();
    let (terminal, _) = wait_until(&harness, |terminal| fixture.is_shown(terminal));
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    // The text is there, and none of it under the picture.
    assert!(terminal.row(1).replace(' ', "").contains("row1"));
    let under =
        |(x, y): &(u32, u32)| (AT.0..AT.0 + COLS).contains(x) && (AT.1..AT.1 + ROWS).contains(y);
    let mut cells = terminal.cells().iter().filter(|(at, _)| under(at));
    assert!(cells.all(|(_, glyph)| glyph.text == " "));
}

/// `G` shows the end of the document.
#[test]
fn a_key_typed_while_a_picture_is_sent_is_answered_before_it_is_there() {
    let fixture = Fixture::new(LARGE);
    let harness = fixture.start();
    wait_until_half_sent(&harness);
    harness.send_keys("G").unwrap();
    let has_the_end =
        |terminal: &Terminal| (1..23).any(|y| terminal.row(y).replace(' ', "").contains("row200"));
    let (terminal, _) = wait_until(&harness, has_the_end);
    assert_eq!(terminal.shown(), [], "the key waited for the picture");
    assert!(terminal.is_in_a_transfer());
    let (terminal, _) = wait_until(&harness, |terminal| fixture.is_shown(terminal));
    assert_eq!(terminal.faults(), [] as [&str; 0]);
}

#[test]
fn quitting_leaves_nothing_of_a_picture() {
    let fixture = Fixture::new(SMALL);
    let harness = fixture.start();
    wait_until(&harness, |terminal| fixture.is_shown(terminal));
    harness.send_keys("q").unwrap();
    nothing_is_left(&ended(&harness, 0), true);
}

#[test]
fn quitting_with_a_picture_half_sent_leaves_nothing_of_it() {
    let fixture = Fixture::new(LARGE);
    let harness = fixture.start();
    wait_until_half_sent(&harness);
    harness.send_keys("q").unwrap();
    nothing_is_left(&ended(&harness, 0), false);
}

#[test]
fn sigterm_leaves_nothing_of_a_picture() {
    let fixture = Fixture::new(SMALL);
    let harness = fixture.start();
    wait_until(&harness, |terminal| fixture.is_shown(terminal));
    harness.signal(Signal::Term).unwrap();
    nothing_is_left(&ended(&harness, 143), true);
}

#[test]
fn sigterm_with_a_picture_half_sent_leaves_nothing_of_it() {
    let fixture = Fixture::new(LARGE);
    let harness = fixture.start();
    wait_until_half_sent(&harness);
    harness.signal(Signal::Term).unwrap();
    nothing_is_left(&ended(&harness, 143), false);
}

#[test]
fn guard_sigterm_with_a_picture_half_sent_to_a_slow_terminal_cuts_no_sequence_off() {
    let fixture = Fixture::new(LARGE);
    let harness = fixture.start();
    wait_until_half_sent(&harness);
    harness.read(Reading::Slowly {
        bytes: 2048,
        pause: Duration::from_millis(100),
    });
    harness.signal(Signal::Term).unwrap();
    harness.wait_ended(TIMEOUT).unwrap();
    harness.read(Reading::All);
    nothing_is_left(&ended(&harness, 143), false);
    signals_common::pieces(&harness.output()).unwrap();
}

/// The terminal takes nothing more in the middle of a picture.
#[test]
fn sigterm_with_a_picture_half_sent_ends_the_viewer_when_the_terminal_takes_nothing() {
    let fixture = Fixture::new(LARGE);
    let harness = fixture.start();
    wait_until_half_sent(&harness);
    harness.read(Reading::Nothing);
    // Time for the rest to fill what the system holds for the terminal.
    std::thread::sleep(Duration::from_secs(1));
    let taken = harness.output().len();
    harness.signal(Signal::Term).unwrap();
    let Ok(status) = harness.wait_ended(Duration::from_secs(3)) else {
        panic!("the viewer runs on");
    };
    assert_eq!(status.exit_code(), 143);
    assert!(!harness.modes().unwrap().raw);
    assert_eq!(harness.output().len(), taken, "the terminal was read");
}

/// Waits until the shell says that the viewer is stopped.
fn wait_until_stopped(harness: &Harness) -> Terminal {
    harness
        .wait_for(
            |screen| screen.contains("Stopped") && prompt_last(screen),
            TIMEOUT,
        )
        .unwrap();
    read(&harness.output())
}

/// `fg`; the size of a cell is asked for once more, and answered.
fn fg(harness: &Harness) {
    harness.send_keys("fg\r").unwrap();
    harness
        .wait_for_output(|output| count(output, CELL_SIZE) == 2, TIMEOUT)
        .unwrap();
    harness.send_raw(CELL_SIZE_REPLY).unwrap();
}

#[test]
fn ctrl_z_leaves_nothing_of_a_picture_and_after_fg_it_comes_back() {
    let fixture = Fixture::new(SMALL);
    let harness = fixture.start_as_a_job();
    wait_until(&harness, |terminal| fixture.is_shown(terminal));
    harness.send_raw(b"\x1a").unwrap();
    let stopped = wait_until_stopped(&harness);
    nothing_is_left(&stopped, true);
    fg(&harness);
    wait_until(&harness, |terminal| {
        terminal.transfers() > stopped.transfers() && fixture.is_shown(terminal)
    });
    harness.send_keys("q").unwrap();
    harness
        .wait_for_output(|output| count(output, LEAVE) == 2, TIMEOUT)
        .unwrap();
    nothing_is_left(&read(&harness.output()), true);
}

#[test]
fn ctrl_z_with_a_picture_half_sent_leaves_nothing_of_it_and_after_fg_it_comes_whole() {
    let fixture = Fixture::new(LARGE);
    let harness = fixture.start_as_a_job();
    wait_until_half_sent(&harness);
    harness.send_raw(b"\x1a").unwrap();
    nothing_is_left(&wait_until_stopped(&harness), false);
    fg(&harness);
    let (terminal, _) = wait_until(&harness, |terminal| fixture.is_shown(terminal));
    assert_eq!(terminal.faults(), [] as [&str; 0]);
}

/// The program is run by `z`, and has the terminal until it has read a line.
#[test]
fn a_program_in_the_foreground_finds_nothing_of_a_picture_which_comes_back_after_it() {
    for (length, placed) in [(SMALL, true), (LARGE, false)] {
        let fixture = Fixture::new(length);
        let harness = fixture.start();
        if placed {
            wait_until(&harness, |terminal| fixture.is_shown(terminal));
        } else {
            wait_until_half_sent(&harness);
        }
        harness.send_keys("z").unwrap();
        harness
            .wait_for(|screen| screen.contains("QUOKKA"), TIMEOUT)
            .unwrap();
        let before = read(&harness.output());
        nothing_is_left(&before, placed);
        harness.send_keys("\r").unwrap();
        harness
            .wait_for_output(|output| count(output, CELL_SIZE) == 2, TIMEOUT)
            .unwrap();
        harness.send_raw(CELL_SIZE_REPLY).unwrap();
        let (after, _) = wait_until(&harness, |terminal| {
            terminal.transfers() > before.transfers() && fixture.is_shown(terminal)
        });
        assert_eq!(after.faults(), [] as [&str; 0]);
    }
}

/// Set for the process that [`leave_the_terminal_non_blocking`] is to do
/// something in.
const NON_BLOCKING: &str = "PATHLAMP_TEST_NON_BLOCKING";

/// Not a test but a program for the ones below: what another program does
/// that sets `O_NONBLOCK` on the terminal and ends without taking it back.
#[test]
fn leave_the_terminal_non_blocking() {
    if std::env::var_os(NON_BLOCKING).is_some() {
        let terminal = std::io::stdout().as_fd().try_clone_to_owned().unwrap();
        // The one way of the standard library, which works on any file.
        UnixStream::from(terminal).set_nonblocking(true).unwrap();
    }
}

impl Fixture {
    /// [`Fixture::start`], on a terminal that another program has left
    /// non-blocking.
    fn start_non_blocking(&self) -> Harness {
        let line = format!(
            "{NON_BLOCKING}=1 '{}' --exact leave_the_terminal_non_blocking && exec {}",
            std::env::current_exe().unwrap().display(),
            self.line()
        );
        let harness = spawn(&["-c", &line]);
        answer(&harness);
        harness
    }
}

/// The picture is far more than the terminal takes at once.
#[test]
fn a_picture_comes_whole_on_a_terminal_that_was_left_non_blocking() {
    let fixture = Fixture::new(LARGE);
    let harness = fixture.start_non_blocking();
    let (terminal, _) = wait_until(&harness, |terminal| fixture.is_shown(terminal));
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    assert_eq!(terminal.transfers(), 1);
    harness.send_keys("q").unwrap();
    nothing_is_left(&ended(&harness, 0), true);
}

#[test]
fn sigterm_with_a_picture_half_sent_leaves_nothing_on_a_non_blocking_terminal() {
    let fixture = Fixture::new(LARGE);
    let harness = fixture.start_non_blocking();
    wait_until_half_sent(&harness);
    harness.signal(Signal::Term).unwrap();
    nothing_is_left(&ended(&harness, 143), false);
}
