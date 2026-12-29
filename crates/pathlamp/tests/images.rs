//! The images of a document in the real viewer, on a terminal that says that it
//! shows pictures (markdown 6, images-in-the-terminal): they come without a key,
//! and scrolling, another size, a pane, Ctrl-Z and the end leave nothing of
//! them, also when one is half sent. What is on the screen says the model of a
//! terminal that `pathlamp-term`'s tests have too ([`terminal`]).
#![cfg(all(unix, feature = "pictures"))]

#[path = "../../../test-support/png_pixels.rs"]
mod png_pixels;
#[path = "../../../test-support/png_writer.rs"]
mod png_writer;
#[path = "../../../test-support/picture_terminal/mod.rs"]
mod terminal;

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Reading, Screen, Size};
use tempfile::TempDir;
use terminal::{Shown, Terminal};

/// Generous, so a loaded machine does not fail a test; every wait ends as
/// soon as its condition holds.
const TIMEOUT: Duration = Duration::from_secs(30);

const SIZE: Size = Size { cols: 80, rows: 24 };

const LEAVE: &[u8] = b"\x1b[?1049l";

/// The question for the size of a cell in pixels, and its answer.
const CELL_SIZE: &[u8] = b"\x1b[16t";
const CELL_SIZE_REPLY: &[u8] = b"\x1b[6;20;10t";

/// The end of all questions, which every terminal answers.
const LAST_QUESTION: &[u8] = b"\x1b[c";

/// The background, the colour of the text, that pictures are shown, the size
/// of a cell, and the answer to the last question.
const REPLIES: &[u8] = b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\
    \x1b_Gi=31;OK\x1b\\\x1b[6;20;10t\x1b[?62;22c";

/// The colour of the small image, which is 200 by 100 pixels: 20 by 5 cells.
const RED: [u8; 3] = [200, 40, 40];

/// A document with an image on its third line and many rows under it.
struct Fixture(TempDir);

impl Fixture {
    /// With the small image.
    fn small() -> Fixture {
        Fixture::new(&png_writer::png(200, 100, |_, _| RED))
    }

    /// With one of noise as wide as the screen, which is some hundred
    /// thousand bytes however it is written.
    fn large() -> Fixture {
        Fixture::new(&png_writer::png(780, 320, |x, y| {
            let at = (x.wrapping_mul(0x9e37_79b9) ^ y.wrapping_mul(0x85eb_ca6b)).rotate_left(13);
            let noise = (at ^ (at >> 15)).wrapping_mul(0x2c1b_3c6d);
            let noise = noise ^ (noise >> 12);
            [noise as u8, (noise >> 8) as u8, (noise >> 16) as u8]
        }))
    }

    fn new(png: &[u8]) -> Fixture {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-images-")
            .tempdir()
            .unwrap();
        let rows: String = (1..=100).map(|n| format!("\nrow {n}\n")).collect();
        let text = format!("# above\n\n![a](a.png)\n{rows}");
        let write = |name: &str, bytes: &[u8]| std::fs::write(dir.path().join(name), bytes);
        write("doc.md", text.as_bytes()).unwrap();
        write("a.png", png).unwrap();
        let keys = "[keys.document]\n\
                    \"z\" = \"pane.open name=toc focus=false\"\n\
                    \"Z\" = \"pane.close name=toc\"\n\
                    \"x\" = \"view.scroll unit=line count=3\"\n\
                    \"X\" = \"view.scroll unit=line count=-3\"\n";
        write("config.toml", keys.as_bytes()).unwrap();
        Fixture(dir)
    }

    fn line(&self) -> String {
        let dir = self.0.path().display();
        format!(
            "env HOME='{dir}' XDG_CONFIG_HOME='{dir}' XDG_STATE_HOME='{dir}' \
             XDG_CACHE_HOME='{dir}' '{}' --no-socket --query-timeout 60000 \
             --config '{dir}/config.toml' '{dir}/doc.md'",
            env!("CARGO_BIN_EXE_pathlamp")
        )
    }

    /// The viewer, alone on a terminal that has not answered.
    fn unanswered(&self) -> Harness {
        let harness = spawn(&["-c", &format!("exec {}", self.line())]);
        asked(&harness);
        harness
    }

    fn start(&self) -> Harness {
        let harness = self.unanswered();
        harness.send_raw(REPLIES).unwrap();
        harness
    }

    /// The viewer as a job of an interactive shell, which has not answered.
    fn start_as_a_job(&self) -> Harness {
        // Without line editing, so that it changes no mode of its own.
        let harness = spawn(&["+o", "emacs", "+o", "vi", "-i"]);
        harness.wait_for(prompt_last, TIMEOUT).unwrap();
        harness.send_keys(&format!("{}\r", self.line())).unwrap();
        asked(&harness);
        harness
    }
}

fn spawn(arguments: &[&str]) -> Harness {
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    Harness::spawn(Path::new("/bin/sh"), arguments, SIZE, options).unwrap()
}

/// Waits for the first frame, which has come without an answer, and the
/// questions.
#[track_caller]
fn asked(harness: &Harness) {
    harness
        .wait_for(|screen| screen.contains("[image: a]"), TIMEOUT)
        .unwrap();
    harness
        .wait_for_output(|output| count(output, LAST_QUESTION) == 1, TIMEOUT)
        .unwrap();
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

/// The terminal as far as a test has seen what is on it.
struct Watch {
    terminal: Terminal,
    length: usize,
}

impl Watch {
    fn new() -> Watch {
        Watch {
            terminal: read(b""),
            length: 0,
        }
    }

    /// Reads on until `wanted` holds for the terminal, on which nothing is
    /// wrong.
    #[track_caller]
    fn until(&mut self, harness: &Harness, wanted: impl Fn(&Terminal) -> bool) -> &Terminal {
        let seen = RefCell::new(self);
        let waited = harness.wait_for_output(
            |output| {
                let watch = &mut *seen.borrow_mut();
                // A piece at a time, so that what was there only for a moment
                // is seen.
                while !wanted(&watch.terminal) {
                    if watch.length == output.len() {
                        return false;
                    }
                    let end = output.len().min(watch.length + 1000);
                    watch.terminal.feed(&output[watch.length..end]);
                    watch.length = end;
                }
                true
            },
            TIMEOUT,
        );
        let watch = seen.into_inner();
        if waited.is_err() {
            panic!(
                "never so in {} bytes: {} pictures begun, on the screen {:?}\n{}",
                watch.length,
                watch.terminal.transfers(),
                watch.terminal.shown(),
                harness.screen()
            );
        }
        assert_eq!(watch.terminal.faults(), [] as [&str; 0]);
        &watch.terminal
    }
}

/// The place of the only picture on the screen, when there is just one and the
/// row `below` is under it.
fn place(terminal: &Terminal, below: &str) -> Option<((u32, u32), [u32; 4])> {
    let shown = terminal.shown();
    let [Shown { x, y, part, .. }] = shown.as_slice() else {
        return None;
    };
    let row = terminal.row(y + part[3] + 1);
    (row.trim_end().ends_with(below)).then_some(((*x, *y), *part))
}

/// All of the small image where it is at first: under the heading.
fn is_shown(terminal: &Terminal) -> bool {
    place(terminal, "row 1") == Some(((1, 3), [0, 0, 20, 5]))
}

fn is_half_sent(terminal: &Terminal) -> bool {
    terminal.is_in_a_transfer()
}

/// A picture was sent, and nothing of it is left.
#[track_caller]
fn nothing_is_left(terminal: &Terminal) {
    assert!(terminal.transfers() > 0, "no picture was sent");
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    assert!(terminal.is_clean(), "{:?}", terminal.shown());
}

/// `q`, after which the viewer has given the terminal back `times` times.
#[track_caller]
fn quit(harness: &Harness, times: usize) {
    harness.send_keys("q").unwrap();
    harness
        .wait_for_output(|output| count(output, LEAVE) == times, TIMEOUT)
        .unwrap();
    nothing_is_left(&read(&harness.output()));
}

/// Answers the question for the size of a cell when it is asked the `nth` time.
#[track_caller]
fn answer(harness: &Harness, nth: usize) {
    harness
        .wait_for_output(|output| count(output, CELL_SIZE) == nth, TIMEOUT)
        .unwrap();
    harness.send_raw(CELL_SIZE_REPLY).unwrap();
}

#[test]
fn it_comes_without_a_key_once_the_terminal_has_answered_and_nothing_is_left_at_the_end() {
    let mut watch = Watch::new();
    let fixture = Fixture::small();
    let harness = fixture.unanswered();
    assert_eq!(read(&harness.output()).transfers(), 0);
    harness.send_raw(REPLIES).unwrap();
    let terminal = watch.until(&harness, is_shown);
    let png = terminal.png(terminal.shown()[0].picture).unwrap();
    let pixels = png_pixels::read(png).unwrap();
    assert_eq!((pixels.width, pixels.height), (200, 100));
    let [red, green, blue] = RED;
    assert_eq!(pixels.at(100, 50), [red, green, blue, 255]);
    quit(&harness, 1);
}

/// Out of the screen and back.
#[test]
fn scrolling_leaves_no_picture_where_it_was() {
    let mut watch = Watch::new();
    let fixture = Fixture::small();
    let harness = fixture.start();
    watch.until(&harness, is_shown);
    let scrolled = |by: u32| {
        // Its first row is the third of the document.
        let (at, part) = if by <= 2 {
            ((1, 3 - by), [0, 0, 20, 5])
        } else {
            ((1, 1), [0, by - 2, 20, 7 - by])
        };
        move |terminal: &Terminal| place(terminal, "row 1") == Some((at, part))
    };
    // The cursor on the row from which it takes the text with it, up and down.
    harness.send_keys("jj").unwrap();
    // By three rows.
    let one = |back: bool| harness.send_keys(if back { "X" } else { "x" }).unwrap();
    for by in [3, 6] {
        one(false);
        watch.until(&harness, scrolled(by));
    }
    one(false);
    let gone = |terminal: &Terminal| {
        terminal.shown().is_empty() && (1..6).any(|y| terminal.row(y).trim_end() == "row 2")
    };
    watch.until(&harness, gone);
    for by in [6, 3, 0] {
        one(true);
        watch.until(&harness, scrolled(by));
    }
    quit(&harness, 1);
}

/// Three quarters of 13 rows are 9, those of 11 are 8; the columns of the
/// picture are fewer than its own in 16.
#[test]
fn another_size_of_the_terminal_leaves_one_picture_of_the_new_size() {
    let mut watch = Watch::new();
    let fixture = Fixture::small();
    let harness = fixture.start();
    watch.until(&harness, is_shown);
    for (nth, (cols, rows), part) in [
        (2, (16, 20), [0, 0, 14, 4]),
        (3, (60, 7), [0, 0, 12, 3]),
        (4, (80, 24), [0, 0, 20, 5]),
    ] {
        harness.resize(Size { cols, rows }).unwrap();
        answer(&harness, nth);
        // On the lowest screen the row under it is not seen.
        let is_new = |terminal: &Terminal| {
            let shown = terminal.shown();
            shown.len() == 1 && shown[0].part == part && (shown[0].x, shown[0].y) == (1, 3)
        };
        let terminal = watch.until(&harness, is_new);
        assert_eq!(terminal.shown().len(), 1, "{cols} by {rows}");
    }
    quit(&harness, 1);
}

#[test]
fn a_pane_beside_the_document_moves_it_and_leaves_nothing_under_the_pane() {
    let mut watch = Watch::new();
    let fixture = Fixture::small();
    let harness = fixture.start();
    watch.until(&harness, is_shown);
    harness.send_keys("z").unwrap();
    let moved = |terminal: &Terminal| place(terminal, "row 1") == Some(((33, 3), [0, 0, 20, 5]));
    watch.until(&harness, moved);
    harness.send_keys("Z").unwrap();
    watch.until(&harness, is_shown);
    quit(&harness, 1);
}

/// Waits until the shell says that the viewer is stopped.
#[track_caller]
fn wait_until_stopped(harness: &Harness) -> Terminal {
    harness
        .wait_for(
            |screen| screen.contains("Stopped") && prompt_last(screen),
            TIMEOUT,
        )
        .unwrap();
    read(&harness.output())
}

#[test]
fn ctrl_z_leaves_nothing_of_it_and_after_fg_it_comes_back() {
    let mut watch = Watch::new();
    let fixture = Fixture::small();
    let harness = fixture.start_as_a_job();
    harness.send_raw(REPLIES).unwrap();
    watch.until(&harness, is_shown);
    harness.send_raw(b"\x1a").unwrap();
    let stopped = wait_until_stopped(&harness);
    nothing_is_left(&stopped);
    harness.send_keys("fg\r").unwrap();
    answer(&harness, 2);
    let before = stopped.transfers();
    watch.until(&harness, |terminal| {
        terminal.transfers() > before && is_shown(terminal)
    });
    quit(&harness, 2);
}

/// The terminal takes little at a time, so that all of it takes seconds.
fn slowly(harness: &Harness) {
    harness.read(Reading::Slowly {
        bytes: 2048,
        pause: Duration::from_millis(10),
    });
}

#[test]
fn ctrl_z_with_it_half_sent_leaves_nothing_of_it_and_after_fg_it_comes_whole() {
    let mut watch = Watch::new();
    let fixture = Fixture::large();
    let harness = fixture.start_as_a_job();
    slowly(&harness);
    harness.send_raw(REPLIES).unwrap();
    let half = watch.until(&harness, is_half_sent);
    assert_eq!(half.shown(), []);
    harness.send_raw(b"\x1a").unwrap();
    harness.read(Reading::All);
    let stopped = wait_until_stopped(&harness);
    nothing_is_left(&stopped);
    let placed = stopped.commands().iter().any(|keys| keys.contains("a=p"));
    assert!(!placed, "it was whole before the viewer stopped");
    harness.send_keys("fg\r").unwrap();
    answer(&harness, 2);
    let is_whole = |terminal: &Terminal| {
        place(terminal, "row 1").is_some_and(|(at, part)| at == (1, 3) && part == [0, 0, 78, 16])
    };
    watch.until(&harness, is_whole);
    quit(&harness, 2);
}

#[test]
fn quitting_with_it_half_sent_leaves_nothing_of_it() {
    let mut watch = Watch::new();
    let fixture = Fixture::large();
    let harness = fixture.unanswered();
    slowly(&harness);
    harness.send_raw(REPLIES).unwrap();
    watch.until(&harness, is_half_sent);
    harness.send_keys("q").unwrap();
    harness.read(Reading::All);
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    let terminal = read(&harness.output());
    nothing_is_left(&terminal);
    let placed = terminal.commands().iter().any(|keys| keys.contains("a=p"));
    assert!(!placed, "it was whole before the viewer ended");
}

/// `G` and `g` are answered while it is sent.
#[test]
fn a_key_typed_while_it_is_sent_is_answered_before_it_is_there() {
    let mut watch = Watch::new();
    let fixture = Fixture::large();
    let harness = fixture.unanswered();
    slowly(&harness);
    harness.send_raw(REPLIES).unwrap();
    watch.until(&harness, is_half_sent);
    harness.send_keys("G").unwrap();
    let is_at_the_end =
        |terminal: &Terminal| (1..23).any(|y| terminal.row(y).trim_end() == "row 100");
    let terminal = watch.until(&harness, is_at_the_end);
    assert_eq!(terminal.shown(), [], "the key waited for the picture");
    harness.read(Reading::All);
    quit(&harness, 1);
}
