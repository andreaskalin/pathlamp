//! Formulas as pictures in the real viewer, on a terminal that the test
//! answers for: the first frame waits for nothing, the pictures come without
//! a key once the terminal has answered, and a new size of a cell, Ctrl-Z and
//! the end leave none of an old one. What is on the screen says the model of a
//! terminal that `pathlamp-term`'s tests have too ([`terminal`]).
#![cfg(unix)]
// Without them only the tests that no formula is a picture are left.
#![cfg_attr(not(feature = "pictures"), allow(dead_code))]

mod common;
#[path = "../../../test-support/png_pixels.rs"]
mod png_pixels;
#[path = "../../../test-support/picture_terminal/mod.rs"]
mod terminal;

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use pathlamp_draw::{
    Bitmap, CellPixels, Ink, PictureLook, formula_bitmap, formula_line_bitmap, formula_svg,
};
use pathlamp_ptytest::{Harness, Options, Screen, Size};
use tempfile::TempDir;
use terminal::{Shown, Terminal, fingerprint};

/// Generous, so a loaded machine does not fail a test; every wait ends as
/// soon as its condition holds.
const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size { cols: 80, rows: 24 };

const ENTER: &[u8] = b"\x1b[?1049h";
const LEAVE: &[u8] = b"\x1b[?1049l";

/// The question for the size of a cell in pixels, and those for the colours
/// of the background and of the text.
const CELL_SIZE: &[u8] = b"\x1b[16t";
const BACKGROUND: &[u8] = b"\x1b]11;?\x1b\\";
const FOREGROUND: &[u8] = b"\x1b]10;?\x1b\\";

/// The end of all questions, which every terminal answers.
const LAST_QUESTION: &[u8] = b"\x1b[c";

const DARK: &[u8] = b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\";
const LIGHT: &[u8] = b"\x1b]11;rgb:efef/f1f1/f5f5\x1b\\";
const INK_REPLY: &[u8] = b"\x1b]10;rgb:c8c8/b4b4/a0a0\x1b\\";
/// That pictures are shown, cells of 10 by 20 pixels, and the answer to the
/// last question.
const PICTURES: &[u8] = b"\x1b_Gi=31;OK\x1b\\\x1b[6;20;10t\x1b[?62;22c";

const INK: Ink = Ink {
    red: 0xc8,
    green: 0xb4,
    blue: 0xa0,
};
const LIGHT_GREY: Ink = Ink {
    red: 0xd0,
    green: 0xd0,
    blue: 0xd0,
};
const DARK_GREY: Ink = Ink {
    red: 0x30,
    green: 0x30,
    blue: 0x30,
};

const CELL: (u32, u32) = (10, 20);

const FIRST: &str = "\\frac{a}{b}";
const SECOND: &str = "\\sqrt{x}";
const TEXT: &str = "above\n\n$$\n\\frac{a}{b}\n$$\n\nbetween\n\n$$\n\\sqrt{x}\n$$\n\nbelow\n";

/// Formulas within lines, one of them twice.
const IN_LINES: &str = "so $x_1$ is ($y^2$) and\n\n| $x_1$ |\n|---|\n| b |\n\nbelow\n";

/// A document in a directory that is also the reader's home.
struct Fixture(TempDir);

impl Fixture {
    fn new(text: &str) -> Fixture {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-mathematics-")
            .tempdir()
            .unwrap();
        std::fs::write(dir.path().join("doc.md"), text).unwrap();
        std::fs::write(dir.path().join("config.toml"), "").unwrap();
        Fixture(dir)
    }

    /// The line for a shell that shows the document, with `args`.
    fn line(&self, args: &str) -> String {
        let dir = self.0.path().display();
        format!(
            "env HOME='{dir}' XDG_CONFIG_HOME='{dir}' XDG_STATE_HOME='{dir}' \
             XDG_CACHE_HOME='{dir}' '{}' --no-socket --config '{dir}/config.toml' \
             {args} '{dir}/doc.md'",
            env!("CARGO_BIN_EXE_pathlamp")
        )
    }

    /// The viewer, alone on a terminal that has not answered. It waits for the
    /// answers for a minute, which is more than a test waits for a picture.
    fn start(&self) -> Harness {
        self.start_with("--query-timeout 60000", Vec::new())
    }

    fn start_with(&self, args: &str, env: Vec<(String, String)>) -> Harness {
        let line = format!("exec {}", self.line(args));
        let harness = spawn(&["-c", &line], env);
        asked(&harness);
        harness
    }

    /// The viewer as a job of an interactive shell.
    fn start_as_a_job(&self) -> Harness {
        // Without line editing, so that it changes no mode of its own.
        let harness = spawn(&["+o", "emacs", "+o", "vi", "-i"], Vec::new());
        harness.wait_for(prompt_last, TIMEOUT).unwrap();
        let line = self.line("--query-timeout 60000");
        harness.send_keys(&format!("{line}\r")).unwrap();
        asked(&harness);
        harness
    }
}

fn spawn(arguments: &[&str], env: Vec<(String, String)>) -> Harness {
    let options = Options {
        no_query: false,
        env,
        ..Options::default()
    };
    Harness::spawn(Path::new("/bin/sh"), arguments, SIZE, options).unwrap()
}

/// Waits for the first frame, which has come without an answer.
#[track_caller]
fn asked(harness: &Harness) {
    let first = |screen: &Screen| {
        let rows = screen.rows();
        rows.last().is_some_and(|row| row.contains("doc.md"))
            || rows.iter().any(|row| row.trim_end() == "below")
    };
    harness.wait_for(first, TIMEOUT).unwrap();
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
    Terminal::after(CELL, output)
}

/// Waits until `wanted` holds for the terminal, whose cells are `cell` from
/// byte `from` of what it is sent on; the terminal then.
#[track_caller]
fn wait_in(
    harness: &Harness,
    (cell, from): ((u32, u32), usize),
    wanted: impl Fn(&Terminal) -> bool,
) -> Terminal {
    // Reads on from where it was, a piece at a time, so that what was there
    // only for a moment is seen.
    let seen = RefCell::new((read(b""), 0, false));
    let waited = harness.wait_for_output(
        |output| {
            let (terminal, length, holds) = &mut *seen.borrow_mut();
            while !*holds && *length < output.len() {
                let mut end = output.len().min(*length + 1000);
                if *length < from {
                    end = end.min(from);
                }
                if *length == from {
                    terminal.set_cell(cell);
                }
                terminal.feed(&output[*length..end]);
                *length = end;
                *holds = wanted(terminal);
            }
            *holds
        },
        TIMEOUT,
    );
    let (terminal, length, _) = seen.into_inner();
    if waited.is_err() {
        panic!(
            "never so in {length} bytes: {} pictures begun, on the screen {:?}\n{}",
            terminal.transfers(),
            terminal.shown(),
            harness.screen()
        );
    }
    terminal
}

#[track_caller]
fn wait_until(harness: &Harness, wanted: impl Fn(&Terminal) -> bool) -> Terminal {
    let terminal = wait_in(harness, (CELL, 0), wanted);
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    terminal
}

/// The formula `tex` as it is in cells of `cell` pixels.
fn right(tex: &str, (width, height): (u32, u32), ink: Ink) -> Bitmap {
    let cell = CellPixels {
        width: width as u16,
        height: height as u16,
    };
    let look = PictureLook { cell, ink };
    formula_bitmap(&formula_svg(tex, true).unwrap(), look, 60).unwrap()
}

/// Both formulas of [`TEXT`] where they belong, in cells of `cell` pixels.
fn both(cell: (u32, u32), ink: Ink) -> Vec<Shown> {
    let mut y = 3;
    let mut shown = Vec::new();
    for tex in [FIRST, SECOND] {
        let bitmap = right(tex, cell, ink);
        shown.push(Shown {
            picture: fingerprint(&bitmap.png),
            x: 1,
            y,
            part: [0, 0, bitmap.cols.into(), bitmap.rows.into()],
        });
        y += u32::from(bitmap.rows) + 3;
    }
    shown.sort();
    shown
}

/// The formulas of [`IN_LINES`] where they belong, in cells of [`CELL`], and
/// the line that the first two are in.
fn in_lines(ink: Ink) -> (Vec<Shown>, String) {
    let cell = CellPixels {
        width: CELL.0 as u16,
        height: CELL.1 as u16,
    };
    let [x, y] = ["x_1", "y^2"].map(|tex| {
        let set = formula_svg(tex, false).unwrap();
        let look = PictureLook { cell, ink };
        formula_line_bitmap(&set, look).unwrap_or_else(|why| panic!("{why:?}: {tex}"))
    });
    let whole = |bitmap: &Bitmap, x: usize, y: u32| Shown {
        picture: fingerprint(&bitmap.png),
        x: x as u32,
        y,
        part: [0, 0, bitmap.cols.into(), 1],
    };
    let before = format!("so {} is (", " ".repeat(x.cols.into()));
    let line = format!("{before}{}) and", " ".repeat(y.cols.into()));
    let second = before.len();
    let mut shown = vec![whole(&x, 3, 1), whole(&y, second, 1), whole(&x, 1, 3)];
    shown.sort();
    (shown, line)
}

/// Waits until the formulas of [`IN_LINES`] are there in `ink` and all else is
/// too: the last row of the frame is the last thing written in it.
#[track_caller]
fn wait_for_in_lines(harness: &Harness, ink: Ink) -> Terminal {
    let (expected, line) = in_lines(ink);
    let terminal = wait_until(harness, |terminal| {
        terminal.shown() == expected
            && terminal.row(1).trim_end() == line
            && terminal.row(7).trim_end() == "below"
    });
    assert_ink(&terminal, ink);
    terminal
}

/// The ink of the pictures on the screen, as their pixels are.
#[track_caller]
fn assert_ink(terminal: &Terminal, ink: Ink) {
    for one in terminal.shown() {
        let png = terminal.png(one.picture).unwrap();
        let pixels = png_pixels::read(png).unwrap().pixels;
        let opaque: Vec<_> = pixels.iter().filter(|pixel| pixel[3] == 255).collect();
        assert!(!opaque.is_empty());
        let is = |pixel: &&[u8; 4]| pixel[..3] == [ink.red, ink.green, ink.blue];
        assert!(opaque.iter().all(is));
    }
}

/// The source of both comes on the screen, whose frame may come in parts,
/// and no picture was sent.
#[track_caller]
fn assert_source(harness: &Harness) {
    let both = |screen: &Screen| {
        let rows = screen.rows();
        let shown = |tex: &str| rows.iter().any(|row| row.contains(tex));
        shown(FIRST) && shown(SECOND)
    };
    harness.wait_for(both, TIMEOUT).unwrap();
    assert_eq!(read(&harness.output()).transfers(), 0);
}

#[cfg(feature = "pictures")]
#[test]
fn the_first_frame_has_the_source_and_the_formulas_come_without_a_key() {
    let fixture = Fixture::new(TEXT);
    let harness = fixture.start();
    // Nothing is answered yet.
    assert_source(&harness);
    let replies = [DARK, INK_REPLY, PICTURES].concat();
    harness.send_raw(&replies).unwrap();
    let expected = both(CELL, INK);
    let terminal = wait_until(&harness, |terminal| terminal.shown() == expected);
    assert_ink(&terminal, INK);
    assert_eq!(terminal.row(1).trim_end(), "above");
}

#[cfg(feature = "pictures")]
#[test]
fn formulas_in_lines_are_sent_and_placed_where_the_words_leave_them_room() {
    let fixture = Fixture::new(IN_LINES);
    let harness = fixture.start();
    // Nothing is answered yet.
    let source = |screen: &Screen| {
        let rows = screen.rows();
        rows[1].trim_end() == "so $x_1$ is ($y^2$) and" && rows[7].trim_end() == "below"
    };
    harness.wait_for(source, TIMEOUT).unwrap();
    assert_eq!(read(&harness.output()).transfers(), 0);
    let replies = [DARK, INK_REPLY, PICTURES].concat();
    harness.send_raw(&replies).unwrap();
    let terminal = wait_for_in_lines(&harness, INK);
    assert_eq!(terminal.transfers(), 2, "one is there twice");
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    let terminal = read(&harness.output());
    assert!(terminal.is_clean(), "{:?}", terminal.shown());
}

/// The text at the top is far down in the document, and the formulas above it
/// get other rows than their sources had.
#[cfg(feature = "pictures")]
#[test]
fn the_text_at_the_top_of_the_screen_stays_in_its_place() {
    let one = |n: usize| format!("Above{n}.\n\n$${FIRST}+{n}$$\n\n");
    let text: String = (1..=30).map(one).collect();
    let fixture = Fixture::new(&(text + "below\n"));
    let harness = fixture.start();
    harness.send_keys("57G").unwrap();
    let screen = harness
        .wait_for(
            |screen| {
                screen.rows()[1..23]
                    .iter()
                    .any(|row| row.contains("Above15."))
            },
            TIMEOUT,
        )
        .unwrap();
    let top = screen.rows()[1].trim_end().to_owned();
    assert!(top.starts_with("Above"), "the premise: {screen}");
    let replies = [DARK, INK_REPLY, PICTURES].concat();
    harness.send_raw(&replies).unwrap();
    let row = |terminal: &Terminal| terminal.row(1).trim_end().to_owned();
    let terminal = wait_until(&harness, |terminal| terminal.shown().len() >= 3);
    assert_eq!(row(&terminal), top);
    assert!(right(FIRST, CELL, INK).rows > 1, "the premise");
}

/// Each answer at a time of its own, in several orders. What the ink is while
/// the colour is not told is the grey for the background, and a picture does
/// not wait for that answer.
#[cfg(feature = "pictures")]
#[test]
fn the_colour_may_be_told_before_the_cell_size_after_it_or_never() {
    let told = both(CELL, INK);
    let shows = |harness: &Harness, expected: &[Shown], ink| {
        let terminal = wait_until(harness, |terminal| terminal.shown() == expected);
        assert_ink(&terminal, ink);
    };
    let fixture = Fixture::new(TEXT);
    // Before: it is known to be read when the background is, which is light.
    let harness = fixture.start();
    harness.send_raw(&[INK_REPLY, LIGHT].concat()).unwrap();
    harness
        .wait_for_output(|output| count(output, b"\x1b[2J") == 2, TIMEOUT)
        .unwrap();
    assert_source(&harness);
    harness.send_raw(PICTURES).unwrap();
    shows(&harness, &told, INK);
    // Late, or never.
    for (background, grey) in [(DARK, LIGHT_GREY), (LIGHT, DARK_GREY)] {
        let harness = fixture.start();
        harness.send_raw(&[background, PICTURES].concat()).unwrap();
        shows(&harness, &both(CELL, grey), grey);
        harness.send_raw(INK_REPLY).unwrap();
        shows(&harness, &told, INK);
    }
}

/// The font is made larger: the window has other cells, and the terminal says
/// their size when it is asked.
#[cfg(feature = "pictures")]
#[test]
fn after_a_new_cell_size_the_pictures_are_new_ones_of_that_size() {
    let fixture = Fixture::new(TEXT);
    let harness = fixture.start();
    let replies = [DARK, INK_REPLY, PICTURES].concat();
    harness.send_raw(&replies).unwrap();
    let old = both(CELL, INK);
    wait_until(&harness, |terminal| terminal.shown() == old);
    harness.resize(Size { cols: 72, rows: 22 }).unwrap();
    harness
        .wait_for_output(|output| count(output, CELL_SIZE) == 2, TIMEOUT)
        .unwrap();
    // In a size of which the old pictures are not whole cells.
    let from = harness.output().len();
    harness.send_raw(b"\x1b[6;26;12t").unwrap();
    let new = (12, 26);
    let expected = both(new, INK);
    let terminal = wait_in(&harness, (new, from), |terminal| {
        terminal.shown() == expected
    });
    assert_right_but_for(&terminal, &old);
    assert_ink(&terminal, INK);
}

/// That nothing is wrong with what the terminal was sent, except that `old`
/// pictures, made for cells of [`CELL`], may be placed once more: in a frame
/// that comes after the font has changed and before the terminal has said so.
#[cfg(feature = "pictures")]
#[track_caller]
fn assert_right_but_for(terminal: &Terminal, old: &[Shown]) {
    let is_old = |fault: &String| {
        old.iter().any(|one| {
            let [_, _, cols, rows] = one.part;
            let size = format!(",w={},h={},", cols * CELL.0, rows * CELL.1);
            fault.starts_with("a part that is not whole cells") && fault.contains(&size)
        })
    };
    let faults: Vec<_> = terminal.faults().iter().filter(|f| !is_old(f)).collect();
    assert!(faults.is_empty(), "{faults:?}");
}

#[cfg(feature = "pictures")]
#[test]
fn ctrl_z_takes_the_pictures_away_and_fg_brings_those_for_the_cells_there_are_then() {
    let fixture = Fixture::new(TEXT);
    let harness = fixture.start_as_a_job();
    let replies = [DARK, INK_REPLY, PICTURES].concat();
    harness.send_raw(&replies).unwrap();
    let old = both(CELL, INK);
    wait_until(&harness, |terminal| terminal.shown() == old);
    // The font is as it was the first time, and larger after the second.
    let fonts = [
        (CELL, &b"\x1b[6;20;10t"[..]),
        ((12, 26), &b"\x1b[6;26;12t"[..]),
    ];
    for (asked, (cell, reply)) in (2..).zip(fonts) {
        harness.send_raw(b"\x1a").unwrap();
        harness
            .wait_for(
                |screen| screen.contains("Stopped") && prompt_last(screen),
                TIMEOUT,
            )
            .unwrap();
        let output = harness.output();
        let stopped = read(&output);
        assert!(stopped.is_clean(), "{:?}", stopped.shown());
        assert_eq!(stopped.faults(), [] as [&str; 0]);
        let entered = count(&output, ENTER);
        harness.send_keys("fg\r").unwrap();
        harness
            .wait_for_output(
                |output| count(output, CELL_SIZE) == asked && count(output, ENTER) > entered,
                TIMEOUT,
            )
            .unwrap();
        let from = harness.output().len();
        harness.send_raw(reply).unwrap();
        let expected = both(cell, INK);
        let transfers = stopped.transfers();
        let terminal = wait_in(&harness, (cell, from), |terminal| {
            terminal.transfers() > transfers && terminal.shown() == expected
        });
        assert_right_but_for(&terminal, &old);
    }
    harness.send_keys("q").unwrap();
    harness
        .wait_for_output(|output| count(output, LEAVE) == 3, TIMEOUT)
        .unwrap();
}

/// The reader has changed the colours of the terminal while the viewer was
/// stopped: the formulas are in the new ones, with the theme for the new
/// background, and no answer is typed.
#[cfg(feature = "pictures")]
#[test]
fn after_fg_the_formulas_are_in_the_colours_the_terminal_has_then() {
    const NEW_INK: Ink = Ink {
        red: 0x4c,
        green: 0x4f,
        blue: 0x69,
    };
    let fixture = Fixture::new(TEXT);
    let harness = fixture.start_as_a_job();
    let replies = [DARK, INK_REPLY, PICTURES].concat();
    harness.send_raw(&replies).unwrap();
    let old = both(CELL, INK);
    wait_until(&harness, |terminal| terminal.shown() == old);
    harness.send_raw(b"\x1a").unwrap();
    harness
        .wait_for(
            |screen| screen.contains("Stopped") && prompt_last(screen),
            TIMEOUT,
        )
        .unwrap();
    harness.send_keys("fg\r").unwrap();
    let asked = [CELL_SIZE, FOREGROUND, BACKGROUND].concat();
    harness
        .wait_for_output(|output| count(output, &asked) == 1, TIMEOUT)
        .unwrap();
    let changed = b"\x1b]10;rgb:4c4c/4f4f/6969\x1b\\";
    let answers = [&b"\x1b[6;20;10t"[..], changed, LIGHT].concat();
    harness.send_raw(&answers).unwrap();
    let new = both(CELL, NEW_INK);
    let terminal = wait_until(&harness, |terminal| terminal.shown() == new);
    assert_ink(&terminal, NEW_INK);
    assert_eq!(terminal.row(1).trim_end(), "above");
    // They come once more, and are not keys: a `g` in one would scroll.
    harness.send_raw(&answers).unwrap();
    harness.send_keys("q").unwrap();
    harness
        .wait_for_output(|output| count(output, LEAVE) == 2, TIMEOUT)
        .unwrap();
    let terminal = read(&harness.output());
    assert!(terminal.is_clean(), "{:?}", terminal.shown());
}

#[cfg(feature = "pictures")]
#[test]
fn after_fg_the_formulas_in_lines_are_in_the_colours_there_are_then() {
    let fixture = Fixture::new(IN_LINES);
    let harness = fixture.start_as_a_job();
    let replies = [DARK, INK_REPLY, PICTURES].concat();
    harness.send_raw(&replies).unwrap();
    wait_for_in_lines(&harness, INK);
    harness.send_raw(b"\x1a").unwrap();
    harness
        .wait_for(
            |screen| screen.contains("Stopped") && prompt_last(screen),
            TIMEOUT,
        )
        .unwrap();
    let stopped = read(&harness.output());
    assert!(stopped.is_clean(), "{:?}", stopped.shown());
    harness.send_keys("fg\r").unwrap();
    let asked = [CELL_SIZE, FOREGROUND, BACKGROUND].concat();
    harness
        .wait_for_output(|output| count(output, &asked) == 1, TIMEOUT)
        .unwrap();
    let changed = b"\x1b]10;rgb:4c4c/4f4f/6969\x1b\\";
    let answers = [&b"\x1b[6;20;10t"[..], changed, LIGHT].concat();
    harness.send_raw(&answers).unwrap();
    let ink = Ink {
        red: 0x4c,
        green: 0x4f,
        blue: 0x69,
    };
    wait_for_in_lines(&harness, ink);
    harness.send_keys("q").unwrap();
    harness
        .wait_for_output(|output| count(output, LEAVE) == 2, TIMEOUT)
        .unwrap();
}

#[cfg(feature = "pictures")]
#[test]
fn quitting_leaves_nothing_of_the_formulas() {
    let fixture = Fixture::new(TEXT);
    let harness = fixture.start();
    let replies = [DARK, INK_REPLY, PICTURES].concat();
    harness.send_raw(&replies).unwrap();
    wait_until(&harness, |terminal| terminal.shown().len() == 2);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    let terminal = read(&harness.output());
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    assert!(terminal.is_clean(), "{:?}", terminal.shown());
}

/// The colour of the text is asked for where that of the background is, once,
/// and nothing about pictures where there are none.
#[test]
fn the_colour_of_the_text_is_asked_for_with_the_background_and_nowhere_else() {
    let env = |name: &str, value: &str| vec![(name.to_owned(), value.to_owned())];
    let fixture = Fixture::new(TEXT);
    let cases = [
        ("a plain terminal", Vec::new(), 1),
        ("tmux", env("TMUX", "/nonexistent/tmux-1/default,1,0"), 1),
        ("the console", env("TERM", "linux"), 0),
    ];
    for (what, env, times) in cases {
        let line = format!("exec {}", fixture.line("--query-timeout 300"));
        let harness = spawn(&["-c", &line], env);
        harness
            .wait_for(|screen| screen.contains("below"), TIMEOUT)
            .unwrap();
        harness.send_keys("q").unwrap();
        harness.wait_exit(TIMEOUT).unwrap();
        let output = harness.output();
        assert_eq!(count(&output, BACKGROUND), times, "{what}");
        assert_eq!(count(&output, FOREGROUND), times, "{what}");
    }
}

/// A terminal that answers no question about pictures, or says no, and one
/// that says yes where the option is off or the build has no pictures.
#[test]
fn without_pictures_the_formulas_stay_their_source() {
    const NO_PICTURES: &[u8] = b"\x1b[6;20;10t\x1b[?62;22c";
    const NO_CELL_SIZE: &[u8] = b"\x1b_Gi=31;OK\x1b\\\x1b[?62;22c";
    let tmux = (
        "TMUX".to_owned(),
        "/nonexistent/tmux-1/default,1,0".to_owned(),
    );
    let mut cases = vec![
        ("no graphics", NO_PICTURES, "", vec![]),
        ("no cell size", NO_CELL_SIZE, "", vec![]),
        ("tmux", PICTURES, "", vec![tmux]),
        ("view.draw", PICTURES, "[view]\ndraw = false\n", vec![]),
    ];
    if cfg!(not(feature = "pictures")) {
        cases.push(("a build without pictures", PICTURES, "", vec![]));
    }
    for (what, answers, config, env) in cases {
        let fixture = Fixture::new(TEXT);
        std::fs::write(fixture.0.path().join("config.toml"), config).unwrap();
        let harness = fixture.start_with("--query-timeout 60000", env);
        let replies = [INK_REPLY, answers, LIGHT].concat();
        harness.send_raw(&replies).unwrap();
        // All of it is read: the theme for a light background is shown.
        harness
            .wait_for_output(|output| count(output, b"\x1b[2J") >= 2, TIMEOUT)
            .unwrap();
        // A key more, and its frame, by when a picture would have been begun.
        harness.send_keys("=").unwrap();
        harness.send_keys("=").unwrap();
        harness.send_keys("G").unwrap();
        harness
            .wait_for(|screen| screen.rows()[23].ends_with("100%"), TIMEOUT)
            .unwrap_or_else(|error| panic!("{what}: {error}"));
        assert_source(&harness);
    }
}

/// Not a byte about a picture but the question whether there are any.
#[test]
fn without_pictures_the_formulas_in_lines_stay_their_source() {
    const NO_PICTURES: &[u8] = b"\x1b[6;20;10t\x1b[?62;22c";
    let mut cases = vec![
        ("no graphics", NO_PICTURES, ""),
        ("view.draw", PICTURES, "[view]\ndraw = false\n"),
    ];
    if cfg!(not(feature = "pictures")) {
        cases.push(("a build without pictures", PICTURES, ""));
    }
    for (what, answers, config) in cases {
        let fixture = Fixture::new(IN_LINES);
        std::fs::write(fixture.0.path().join("config.toml"), config).unwrap();
        let harness = fixture.start();
        let replies = [INK_REPLY, answers, LIGHT].concat();
        harness.send_raw(&replies).unwrap();
        // All of it is read: the theme for a light background is shown.
        harness
            .wait_for_output(|output| count(output, b"\x1b[2J") >= 2, TIMEOUT)
            .unwrap();
        // Keys more, and their frames, by when a picture would have been begun.
        harness.send_keys("=").unwrap();
        harness.send_keys("=").unwrap();
        harness.send_keys("G").unwrap();
        let is_source = |screen: &Screen| {
            let rows = screen.rows();
            rows[1].trim_end() == "so $x_1$ is ($y^2$) and"
                && rows[3].contains("$x_1$")
                && rows[23].ends_with("100%")
        };
        harness
            .wait_for(is_source, TIMEOUT)
            .unwrap_or_else(|error| panic!("{what}: {error}"));
        let output = harness.output();
        let questions = count(&output, b"\x1b_Gi=31");
        assert_eq!(count(&output, b"\x1b_G"), questions, "{what}");
    }
}
