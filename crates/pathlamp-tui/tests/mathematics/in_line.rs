//! Formulas within the lines of a text, drawn by the core and shown by the
//! viewer (inline-formulas): each is over the cells that the words leave it.
//!
//! What is wrapped round them, in every kind of text, is what is wrapped round
//! as many letters, so a second viewer with those says where all is
//! ([`assert_as_letters`]).

use std::collections::BTreeSet;

use pathlamp_core::PictureLook;
use pathlamp_core::jobs::State;
use pathlamp_tui::{Size, Viewing};
use serde_json::json;

use crate::common::plain_caps;
use crate::viewer::{LARGE, SIZE, SMALL, Setup, TOLD, Viewer, caps, in_line, look, right, whole};

/// The letter in the place of each cell of the formula `n`: one column wide,
/// and in no text here.
fn letter(n: usize) -> char {
    char::from_u32(0x1401 + n as u32).unwrap()
}

/// `text` with letters in the place of its formulas, which are all within
/// lines, and the TeX of each.
fn lettered(text: &str, look: PictureLook) -> (String, Vec<String>) {
    let (mut twin, mut found) = (String::new(), Vec::new());
    for (n, part) in text.split('$').enumerate() {
        if n % 2 == 0 {
            twin.push_str(part);
            continue;
        }
        let cols = in_line(part, look).cols;
        twin.extend((0..cols).map(|_| letter(found.len())));
        found.push(part.to_owned());
    }
    (twin, found)
}

/// Checks that `viewer` shows `text` as it would with letters in the place of
/// each formula, and that each picture is where those are.
#[track_caller]
pub fn assert_as_letters(viewer: &mut Viewer, text: &str, look: PictureLook, what: &str) {
    let (twin, formulas) = lettered(text, look);
    let size = viewer.view.view_mut().size().unwrap();
    let setup = Setup {
        size,
        ..Setup::default()
    };
    let rows = Viewer::drawn(&twin, setup).rows();
    let (mut expected, mut blank) = (Vec::new(), rows.clone());
    for (n, tex) in formulas.iter().enumerate() {
        // Not in the bars over and under the document, which name headings.
        for (y, row) in rows.iter().enumerate().take(rows.len() - 1).skip(1) {
            if let Some(x) = row.chars().position(|c| c == letter(n)) {
                expected.push(whole(&in_line(tex, look), x as u32, y as u32));
                blank[y] = blank[y].replace(letter(n), " ");
            }
        }
    }
    expected.sort();
    let height = rows.len();
    let blank: Vec<_> = blank.iter().map(|row| row.trim_end()).collect();
    assert_eq!(viewer.rows()[1..height - 1], blank[1..height - 1], "{what}");
    assert_eq!(viewer.shown(), expected, "{what}: {rows:#?}");
}

/// The pictures the terminal was sent, by the numbers they have there. One is
/// sent again after a frame that clears the screen, which may lose it, under
/// the same number; one that was made anew has another.
fn sent(viewer: &Viewer) -> BTreeSet<String> {
    let commands = viewer.reader.terminal.commands().iter();
    let keys = commands.map(|command| command.split(',').collect::<Vec<_>>());
    let begun = keys.filter(|keys| keys.contains(&"a=t"));
    let number = |keys: Vec<&str>| {
        let number = keys.into_iter().find(|key| key.starts_with("i="));
        number.expect("a picture has a number").to_owned()
    };
    begun.map(number).collect()
}

fn setup(cell: (u16, u16), width: u16) -> Setup {
    Setup {
        size: Size { width, ..SIZE },
        caps: caps(cell),
        ..Setup::default()
    }
}

// ---- Where they are ----

pub const SENTENCE: &str = "Of $x_1$ and ($y^2$), it is $\\bar{x}$ or so with $x_1$ and\n\
    *all $\\sqrt{z}$* of it, and in the end **$E = mc^2$**.\n";

#[test]
fn a_formula_in_a_sentence_is_over_the_cells_the_words_leave_it() {
    for cell in [SMALL, LARGE] {
        let mut viewer = Viewer::drawn("so $x_1$ is ($y^2$),\nand\n", setup(cell, 60));
        let [x, y] = ["x_1", "y^2"].map(|tex| in_line(tex, look(cell, TOLD)));
        let blanks = |cols: u16| " ".repeat(cols.into());
        let row = format!("so {} is ({}), and", blanks(x.cols), blanks(y.cols));
        assert_eq!(viewer.body()[0], row, "{cell:?}");
        let second = u32::from(3 + x.cols + 5);
        let mut expected = [whole(&x, 3, 1), whole(&y, second, 1)];
        expected.sort();
        assert_eq!(viewer.shown(), expected, "{cell:?}");
        assert_eq!(viewer.inks(), [TOLD; 2]);
    }
}

/// Wrapped round each as round a word, in every kind of text there is.
#[test]
fn in_every_kind_of_text_the_words_are_wrapped_round_the_pictures() {
    let texts = [
        SENTENCE.to_owned(),
        format!("# On $x_1$ and $f(x)$\n\n{SENTENCE}"),
        "- one $x_1$\n- two of $y^2$ and it is long enough to be wrapped round $\\alpha_i$\n  \
         1. $g$\n"
            .into(),
        "> so $x_1$ is and it is long enough to be wrapped round $\\alpha_i$ here\n".into(),
        "a [link $x_1$ to](other.md) and [$y^2$](other.md)\n".into(),
        "| name | what $y^2$ is |\n|:--|--:|\n| $x_1$ | the one that is $\\alpha_i$ |\n\
         | a | *so* |\n"
            .into(),
    ];
    for cell in [SMALL, LARGE] {
        for text in &texts {
            let mut viewer = Viewer::drawn(text, setup(cell, 60));
            for width in [60, 34, 24] {
                let size = json!({"width": width, "height": SIZE.height});
                viewer.run("view.resize", size);
                viewer.settle();
                let what = format!("{width} columns, {cell:?}");
                assert_as_letters(&mut viewer, text, look(cell, TOLD), &what);
            }
        }
    }
}

#[test]
fn a_formula_too_tall_for_the_row_and_a_wrong_one_are_their_source_in_it() {
    let text = "so $\\frac{a}{b}$ and $x$ or $\\nosuch$ is\n";
    let mut viewer = Viewer::drawn(text, Setup::default());
    let x = in_line("x", look(SMALL, TOLD));
    let blanks = " ".repeat(x.cols.into());
    let row = format!("so $\\frac{{a}}{{b}}$ and {blanks} or $\\nosuch$ is");
    assert_eq!(viewer.body()[0], row);
    let before = "so $\\frac{a}{b}$ and ".len();
    assert_eq!(viewer.shown(), [whole(&x, before as u32, 1)]);
    let states = viewer.drawings();
    assert!(states.iter().all(|state| *state == State::Done));
    viewer.run("view.redraw", json!({}));
    viewer.settle();
    assert_eq!(viewer.drawings(), states, "it is not tried again");
}

// ---- How they come ----

/// The terminal has not answered when the first frame is drawn, and nothing
/// waits for a worker after it.
#[test]
fn the_first_frame_has_the_source_and_the_formulas_come_by_themselves() {
    let setup = Setup {
        caps: plain_caps(),
        foreground: None,
        open: false,
        ..Setup::default()
    };
    let mut viewer = Viewer::new(SENTENCE, setup);
    assert!(viewer.has_source("$x_1$"));
    assert_eq!(viewer.drawings(), []);
    viewer.answer(&caps(SMALL), Some(TOLD));
    assert!(viewer.is_drawing(), "nothing was started");
    assert!(viewer.has_source("$x_1$"));
    assert_eq!(viewer.shown(), []);
    viewer.gate.open();
    viewer.turn_until(|viewer| viewer.shown().len() == 6);
    assert_as_letters(&mut viewer, SENTENCE, look(SMALL, TOLD), "come");
}

/// Of five hundred those on the screen are one job, and some of the others one
/// more: with both held the first frame is there, and a key is answered.
#[test]
fn the_first_frame_of_five_hundred_waits_for_none() {
    let held = Setup {
        open: false,
        ..Setup::default()
    };
    let mut viewer = Viewer::new(&sentences(500), held);
    assert!(viewer.has_source("so $x_{0}$ is"));
    assert_eq!(viewer.drawings(), [State::Running; 2]);
    viewer.run("view.scroll", json!({"unit": "page", "count": 1}));
    assert!(viewer.has_source("so $x_{12}$ is"));
    assert!(viewer.drawings().len() <= 4);
}

/// The text moves once: those of the lines and the blocks on the screen are
/// there in the same frame, however many there are below it.
#[test]
fn all_that_is_on_the_screen_comes_in_one_frame() {
    let more: String = (0..200).map(|n| format!("so $x_{{{n}}}$ is\n\n")).collect();
    let text = format!(
        "{SENTENCE}\n$$\n\\frac{{a}}{{b}}\n$$\n\n# On $g$\n\n| $f$ |\n|---|\n| $h$ |\n\n\
         {}{more}",
        "words\n\n".repeat(12)
    );
    let held = Setup {
        open: false,
        ..Setup::default()
    };
    let mut viewer = Viewer::new(&text, held);
    let mut seen = BTreeSet::from([viewer.shown().len()]);
    viewer.gate.open();
    viewer.settle_with(|viewer| {
        seen.insert(viewer.shown().len());
    });
    // Six in the sentence, the block, the heading and two in the table.
    assert_eq!(seen, BTreeSet::from([0, 10]));
}

/// Two rows as they are written, and one with their pictures.
#[test]
fn the_text_at_the_top_of_the_screen_stays_when_they_come() {
    let setup = Setup {
        caps: plain_caps(),
        foreground: None,
        ..Setup::default()
    };
    let tex = |n: usize| format!("\\mathbf{{x}}_{{{n}}} + \\mathrm{{\\mathit{{y}}}}");
    let one = |n: usize| {
        let tex = tex(n);
        format!("Above{n}. and so it is with ${tex}$ as well, is it\n\n")
    };
    let text: String = (1..=40).map(one).collect();
    let mut viewer = Viewer::drawn(&text, setup);
    let line = 19 * 2 + 1;
    viewer.run("view.goto", json!({"target": "line", "value": line}));
    let is_first = |viewer: &mut Viewer| viewer.body()[0].starts_with("Above20. and");
    assert!(is_first(&mut viewer), "the premise");
    assert!(viewer.body()[1].contains("is it"), "the premise: two rows");
    let top = viewer.run("view.info", json!({}))["top"].clone();
    viewer.answer(&caps(SMALL), Some(TOLD));
    viewer.settle_with(|viewer| assert!(is_first(viewer), "{:#?}", viewer.body()));
    let top_now = viewer.run("view.info", json!({}))["top"].clone();
    assert_ne!(top, top_now, "those above have other rows");
    let picture = in_line(&tex(20), look(SMALL, TOLD));
    let at = "Above20. and so it is with ".len() as u32;
    let shown = viewer.shown();
    assert!(shown.contains(&whole(&picture, at, 1)), "{shown:?}");
}

// ---- How often ----

/// Neither narrower nor wider; one that has no place on its line is its source,
/// and has its picture again without a job.
#[test]
fn a_resize_makes_no_picture_anew() {
    let long = "a + b + c + d + e + f";
    let text = format!("{SENTENCE}\nIt is ${long}$.\n");
    let mut viewer = Viewer::drawn(&text, Setup::default());
    let cols = in_line(long, look(SMALL, TOLD)).cols;
    assert!((14..30).contains(&cols), "the premise: {cols}");
    let (jobs, before) = (viewer.drawings(), sent(&viewer));
    assert_eq!(before.len(), 6, "the premise: one is there twice");
    let mut had_place = true;
    for width in [59, 40, cols, 80, cols - 1, 80, cols - 1, 33, 60] {
        let size = json!({"width": width, "height": SIZE.height});
        viewer.run("view.resize", size);
        viewer.settle();
        let picture = whole(&in_line(long, look(SMALL, TOLD)), 0, 0).picture;
        let is_there = viewer.shown().iter().any(|one| one.picture == picture);
        assert_eq!(is_there, width >= cols, "{width} columns");
        let source = viewer.body().join(" ").contains("$a");
        assert_eq!(source, width < cols, "{width} columns");
        assert_eq!(viewer.drawings(), jobs, "{width} columns");
        // One that has had no place may be a new one to the terminal.
        had_place &= width >= cols;
        assert!(!had_place || sent(&viewer) == before, "{width} columns");
    }
    assert_as_letters(&mut viewer, &text, look(SMALL, TOLD), "at the end");
}

/// The same twice in lines is one, and in a block another.
#[test]
fn of_the_same_formula_one_picture_is_sent_for_lines_and_one_for_blocks() {
    let text = "so $x^2$ is\n\n$$x^2$$\n\n- and $x^2$ and $$x^2$$.\n\n> $$x^2$$\n";
    let mut viewer = Viewer::drawn(text, Setup::default());
    let line = in_line("x^2", look(SMALL, TOLD));
    let block = right("x^2", look(SMALL, TOLD));
    let list = 3 + u32::from(block.rows) + 1;
    let first = "• and ".chars().count() as u32;
    let mut expected = [
        whole(&line, 3, 1),
        whole(&block, 1, 3),
        whole(&line, first, list),
        whole(&line, first + u32::from(line.cols) + 5, list),
        whole(&block, 3, list + 2),
    ];
    expected.sort();
    assert_eq!(viewer.shown(), expected, "{:#?}", viewer.rows());
    assert_eq!(viewer.reader.terminal.transfers(), 2);
}

/// `count` paragraphs with a formula each, all different.
fn sentences(count: usize) -> String {
    (0..count)
        .map(|n| format!("so $x_{{{n}}}$ is\n\n"))
        .collect()
}

/// As many as the story is for: what is not on the screen costs a turn no
/// question, and is not sent.
#[test]
fn of_five_hundred_those_on_the_screen_are_asked_for_and_sent() {
    let mut viewer = Viewer::drawn(&sentences(500), Setup::default());
    let pictures = |viewer: &Viewer| -> BTreeSet<u64> {
        let shown = viewer.shown().into_iter();
        shown.map(|one| one.picture).collect()
    };
    let mut seen = pictures(&viewer);
    assert_eq!(seen.len(), 11, "one on every second row");
    for (method, params) in [
        ("view.scroll", json!({"unit": "page", "count": 1})),
        ("view.scroll", json!({"unit": "page", "count": -1})),
        ("view.scroll", json!({"unit": "line", "count": 3})),
        ("view.cursor", json!({"line": 20})),
        ("view.goto", json!({"target": "line", "value": 700})),
        ("view.redraw", json!({})),
    ] {
        let jobs = viewer.drawings().len();
        let before = viewer.view.session_mut().bitmaps_asked();
        viewer.run(method, params);
        let asked = viewer.view.session_mut().bitmaps_asked() - before;
        let shown = pictures(&viewer);
        assert!(shown.len() >= 10, "{shown:?} after {method}");
        assert!(asked <= 3 * (shown.len() + 1), "{asked} after {method}");
        seen.extend(shown);
        assert_eq!(sent(&viewer).len(), seen.len(), "after {method}");
        assert_eq!(viewer.drawings().len(), jobs, "after {method}");
    }
}
