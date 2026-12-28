//! A terminal that prints a question it does not know, or the last
//! letter of it, as Apple's Terminal prints the `p` of `CSI ? 2026 $ p`
//! (DECRQM): the screen is the same as with `--no-query`, from the
//! first frame on. Were a letter printed after a frame, whose last
//! character is in the bottom right corner, it would wrap and scroll
//! the screen by a row, and every later change would be drawn a row
//! below its text.
//!
//! The harness's model of a terminal swallows a sequence it does not
//! know, so the test stands in for such a terminal ([`Prints`]): it
//! takes every byte the real binary wrote, puts the letter where the
//! question was, and shows the result on a model of its own. It starts
//! from the first byte each time, so how the output was cut into reads
//! does not matter.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its condition holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

/// The questions a terminal does not know, and what it prints of each.
type Prints = [(&'static str, &'static str)];

/// Knows every question; what `--no-query` is shown on.
const NOTHING: &Prints = &[];

/// Apple's Terminal: DECRQM alone is unknown.
const THE_P_OF_DECRQM: &Prints = &[("\x1b[?2026$p", "p")];

/// Knows no question at all: the last letter of each is printed.
const EVERY_LAST_LETTER: &Prints = &[
    ("\x1b[>c", "c"),
    ("\x1b[>0q", "q"),
    ("\x1b[?u", "u"),
    ("\x1b[?2026$p", "p"),
    ("\x1b]11;?\x1b\\", "\\"),
    ("\x1b]10;?\x1b\\", "\\"),
    ("\x1b[16t", "t"),
    ("\x1b[c", "c"),
];

/// What a terminal with a dark background answers, DA1 last. A light
/// one would have the whole screen drawn again, which hides the fault.
const DARK: &[u8] =
    b"\x1b[>1;95;0c\x1b]11;rgb:1e1e/1e1e/1e1e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\\x1b[?1;2c";

/// Erases the screen: at the start of every full redraw.
const ERASE: &str = "\x1b[2J";

/// The file the document mentions in its prose, so that the mention
/// becomes a link once a job has found the file: after the first frame.
const MENTION: &str = "other.md";

/// A document longer than the screen, with a mention of [`MENTION`] on
/// the first screen and on a later one.
struct Document {
    dir: tempfile::TempDir,
}

impl Document {
    fn new() -> Document {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-questions-")
            .tempdir()
            .unwrap();
        fs::write(dir.path().join(MENTION), "# Other\n").unwrap();
        let mut text = String::from("# Notes\n\n");
        for n in 1..=60 {
            match n {
                4 | 20 => text.push_str(&format!("Paragraph {n} is about {MENTION} here.\n\n")),
                _ => text.push_str(&format!("Paragraph {n}.\n\n")),
            }
        }
        fs::write(dir.path().join("notes.md"), text).unwrap();
        Document { dir }
    }

    fn path(&self) -> PathBuf {
        self.dir.path().join("notes.md")
    }
}

/// One cell: its text and how it looks.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    text: String,
    foreground: vt100::Color,
    background: vt100::Color,
    /// Bold, dim, italic, underlined, inverse.
    attributes: [bool; 5],
}

/// A whole screen, with its colours and attributes.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    cells: Vec<Vec<Cell>>,
}

impl Shown {
    fn of(screen: &vt100::Screen) -> Shown {
        let (rows, cols) = screen.size();
        let cell = |row, col| {
            let cell = screen.cell(row, col).unwrap();
            Cell {
                text: match cell.contents() {
                    "" => " ".to_owned(),
                    text => text.to_owned(),
                },
                foreground: cell.fgcolor(),
                background: cell.bgcolor(),
                attributes: [
                    cell.bold(),
                    cell.dim(),
                    cell.italic(),
                    cell.underline(),
                    cell.inverse(),
                ],
            }
        };
        Shown {
            cells: (0..rows)
                .map(|row| (0..cols).map(|col| cell(row, col)).collect())
                .collect(),
        }
    }

    fn rows(&self) -> Vec<String> {
        self.cells
            .iter()
            .map(|row| {
                let text: String = row.iter().map(|cell| cell.text.as_str()).collect();
                text.trim_end().to_owned()
            })
            .collect()
    }

    fn contains(&self, text: &str) -> bool {
        self.rows().iter().any(|row| row.contains(text))
    }

    /// Whether [`MENTION`] is on the screen and looks other than the
    /// prose before it: it is drawn as a link.
    fn has_the_link(&self) -> bool {
        self.rows()
            .iter()
            .zip(&self.cells)
            .any(|(text, cells)| match text.find("about other.md") {
                Some(at) => {
                    let at = text[..at].chars().count();
                    let (prose, link) = (&cells[at], &cells[at + "about ".len()]);
                    (prose.foreground, prose.attributes) != (link.foreground, link.attributes)
                }
                None => false,
            })
    }
}

impl std::fmt::Display for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.rows()
            .iter()
            .enumerate()
            .try_for_each(|(n, row)| writeln!(f, "{:2} |{row}", n + 1))
    }
}

/// The terminal that has received `output`, with room for the rows that
/// scroll off its main screen.
fn terminal(output: &[u8], prints: &Prints) -> vt100::Parser {
    let mut text = String::from_utf8_lossy(output).into_owned();
    for (question, printed) in prints {
        text = text.replace(question, printed);
    }
    let mut terminal = vt100::Parser::new(SIZE.rows, SIZE.cols, 100);
    terminal.process(text.as_bytes());
    terminal
}

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// The viewer on a document, in a terminal that prints `prints`.
struct Viewer {
    harness: Harness,
    prints: &'static Prints,
}

impl Viewer {
    /// With `--no-query`: how the screen should be.
    fn without_questions(document: &Document) -> Viewer {
        Viewer::spawn(document, true, NOTHING)
    }

    /// The deadline for replies is far off, so that a first frame which
    /// waited for them would not come in time.
    fn asking(document: &Document, prints: &'static Prints) -> Viewer {
        Viewer::spawn(document, false, prints)
    }

    fn spawn(document: &Document, no_query: bool, prints: &'static Prints) -> Viewer {
        let path = document.path();
        let harness = Harness::spawn(
            pathlamp(),
            &[
                "--no-socket",
                "--query-timeout",
                "60000",
                path.to_str().unwrap(),
            ],
            SIZE,
            Options {
                no_query,
                ..Options::default()
            },
        )
        .unwrap();
        Viewer { harness, prints }
    }

    fn terminal(&self) -> vt100::Parser {
        terminal(&self.harness.output(), self.prints)
    }

    fn shown(&self) -> Shown {
        Shown::of(self.terminal().screen())
    }

    fn written(&self) -> String {
        String::from_utf8_lossy(&self.harness.output()).into_owned()
    }

    /// Every question this terminal does not know was asked, once.
    /// Otherwise the stand-in prints nothing, and proves nothing.
    fn assert_was_asked(&self) {
        let written = self.written();
        for (question, _) in self.prints {
            assert_eq!(
                written.matches(question).count(),
                1,
                "{question:?} in {written:?}"
            );
        }
    }

    /// Nothing but the first frame drew the whole screen: another full
    /// redraw would hide what went wrong before it.
    fn assert_only_changes_were_drawn(&self) {
        let written = self.written();
        assert_eq!(written.matches(ERASE).count(), 1, "{written:?}");
    }
}

/// Waits until `expected` shows a screen for which `there` holds, and
/// `actual` shows the same.
fn assert_same(
    what: &str,
    actual: &Viewer,
    expected: &Viewer,
    there: impl Fn(&Shown) -> bool,
) -> Shown {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        let (is, should_be) = (actual.shown(), expected.shown());
        if there(&should_be) && is == should_be {
            return is;
        }
        if Instant::now() >= give_up {
            assert!(
                there(&should_be),
                "{what}: --no-query never got there:\n{should_be}"
            );
            let cell = is
                .cells
                .iter()
                .flatten()
                .zip(should_be.cells.iter().flatten())
                .position(|(is, should_be)| is != should_be)
                .map(|at| {
                    (
                        at / usize::from(SIZE.cols) + 1,
                        at % usize::from(SIZE.cols) + 1,
                    )
                });
            panic!(
                "{what}: not the screen of --no-query, first in (row, column) {cell:?}; \
                 it is\n{is}\nand should be\n{should_be}"
            );
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The walk of a reader, on a terminal that prints `prints` and answers
/// `replies`, beside the same walk with `--no-query`.
fn assert_the_screen_is_as_without_questions(prints: &'static Prints, replies: &[u8]) {
    let document = Document::new();
    let expected = Viewer::without_questions(&document);
    let actual = Viewer::asking(&document, prints);

    // The link is drawn after the first frame, over the plain mention.
    assert_same("the first screen", &actual, &expected, Shown::has_the_link);
    actual.assert_was_asked();
    assert!(actual.written().matches(MENTION).count() >= 2);

    // The replies are read before the keys that follow them.
    actual.harness.send_raw(replies).unwrap();
    for (what, keys, there) in [
        ("the cursor moved", "jj", " 3/122"),
        ("scrolled by rows", "jjjjjj", " 9/122"),
        ("scrolled by a screen", " ", " 31/122"),
        ("back at the top", "gg", " 1/122"),
    ] {
        for viewer in [&actual, &expected] {
            viewer.harness.send_keys(keys).unwrap();
        }
        assert_same(what, &actual, &expected, |shown| shown.contains(there));
    }
    actual.assert_only_changes_were_drawn();
    expected.assert_only_changes_were_drawn();
}

#[test]
fn the_p_of_decrqm_printed_does_not_move_the_screen() {
    assert_the_screen_is_as_without_questions(THE_P_OF_DECRQM, b"");
}

#[test]
fn the_p_of_decrqm_printed_on_a_dark_background_does_not_move_the_screen() {
    assert_the_screen_is_as_without_questions(THE_P_OF_DECRQM, DARK);
}

#[test]
fn the_last_letter_of_every_question_printed_does_not_move_the_screen() {
    assert_the_screen_is_as_without_questions(EVERY_LAST_LETTER, b"");
}

/// In place (`-X`) a row scrolled away is not only drawn over: it is
/// left in the reader's scrollback. The shell leaves a full screen
/// here, with the cursor in the bottom right corner.
#[test]
fn in_place_the_letters_printed_scroll_away_none_but_the_shells_rows() {
    let document = Document::new();
    let screen = |query: &str, prints| {
        let line = format!(
            "printf '%01920d' 0; exec '{}' {query} --no-socket -X '{}'",
            pathlamp().display(),
            document.path().display()
        );
        let options = Options {
            // `sh` is not pathlamp.
            no_query: false,
            ..Options::default()
        };
        Viewer {
            harness: Harness::spawn("/bin/sh", &["-c", &line], SIZE, options).unwrap(),
            prints,
        }
    };
    let expected = screen("--no-query", NOTHING);
    let actual = screen("--query-timeout 60000", EVERY_LAST_LETTER);
    let scrolled_away = |viewer: &Viewer| {
        let mut terminal = viewer.terminal();
        terminal.screen_mut().set_scrollback(usize::MAX);
        terminal.screen().scrollback()
    };
    assert_same("in place", &actual, &expected, Shown::has_the_link);
    actual.assert_was_asked();
    // Entering in place scrolls what the shell left, a whole screen here,
    // into the scrollback; nothing may follow it.
    let shell = usize::from(SIZE.rows);
    assert_eq!(scrolled_away(&expected), shell, "rows with --no-query");
    assert_eq!(scrolled_away(&actual), shell, "rows scrolled away");
}

/// The conditions the tests above need, whatever the order of questions
/// and frame: the first frame fills the screen to the bottom right
/// corner, and the stand-in wraps there and scrolls, as a real terminal
/// does.
#[test]
fn a_letter_printed_after_the_first_frame_would_scroll_the_stand_in() {
    let document = Document::new();
    let viewer = Viewer::without_questions(&document);
    viewer
        .harness
        .wait_for(|s| !s.rows().last().unwrap().is_empty(), TIMEOUT)
        .unwrap();
    let mut terminal = vt100::Parser::new(SIZE.rows, SIZE.cols, 0);
    let corner = viewer.harness.output().iter().any(|byte| {
        terminal.process(std::slice::from_ref(byte));
        terminal.screen().cursor_position() == (SIZE.rows - 1, SIZE.cols)
    });
    assert!(corner, "the frame ends in the bottom right corner");
    let frame = Shown::of(terminal.screen()).rows();
    terminal.process(b"p");
    let scrolled = Shown::of(terminal.screen()).rows();
    assert_eq!(scrolled[..scrolled.len() - 1], frame[1..]);
    assert_eq!(scrolled.last().unwrap(), "p");
}
