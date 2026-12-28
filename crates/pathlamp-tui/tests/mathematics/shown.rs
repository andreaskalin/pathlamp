//! A formula has its rows in the document and its picture in them, and comes
//! by itself once the terminal has answered.

use pathlamp_core::jobs::State;
use pathlamp_term::{Caps, Images};
use pathlamp_tui::Size;
use serde_json::json;

use crate::common::plain_caps;
use crate::viewer::{
    LARGE, LIGHT_GREY, SIZE, SMALL, Setup, TOLD, Viewer, caps, look, made, many, numbered, right,
    whole,
};

const FRACTION: &str = "\\frac{a}{b}";
const ROOT: &str = "\\sqrt{x}";

/// A formula of each kind, on the third row of the document and further down.
fn two() -> String {
    format!("above\n\n$$\n{FRACTION}\n$$\n\nbetween\n\n```math\n{ROOT}\n```\n\nbelow\n")
}

#[test]
fn a_formula_takes_the_rows_of_its_picture_which_is_placed_there() {
    for cell in [SMALL, LARGE] {
        let setup = Setup {
            caps: caps(cell),
            ..Setup::default()
        };
        let mut viewer = Viewer::drawn(&two(), setup);
        let [fraction, root] = [FRACTION, ROOT].map(|tex| right(tex, look(cell, TOLD)));
        // A blank row above and below, and a blank column at each side.
        let first = 3;
        let between = first + u32::from(fraction.rows) + 1;
        let second = between + 2;
        let below = second + u32::from(root.rows) + 1;
        let mut expected = [whole(&fraction, 1, first), whole(&root, 1, second)];
        expected.sort();
        assert_eq!(viewer.shown(), expected, "{cell:?}");
        let rows = viewer.rows();
        let text: Vec<_> = (0..).zip(&rows).skip(1).take(22).collect();
        let text: Vec<_> = text
            .into_iter()
            .filter(|(_, row)| !row.is_empty())
            .collect();
        let words = [(1, "above"), (between, "between"), (below, "below")];
        assert_eq!(text.len(), 3, "{rows:#?}");
        for ((y, row), word) in text.into_iter().zip(words) {
            assert_eq!((y, row.as_str()), word, "{rows:#?}");
        }
    }
}

/// The terminal has not answered when the first frame is drawn. In the turn
/// of its answer the formulas are begun, and no key is needed for them.
#[test]
fn the_first_frame_has_the_source_and_the_answer_starts_the_pictures() {
    let setup = Setup {
        caps: plain_caps(),
        foreground: None,
        open: false,
        ..Setup::default()
    };
    let mut viewer = Viewer::new(&two(), setup);
    assert!(viewer.has_source(FRACTION));
    assert_eq!(viewer.drawings(), []);
    viewer.answer(&caps(SMALL), Some(TOLD));
    assert!(viewer.is_drawing(), "nothing was started");
    assert_eq!(viewer.shown(), []);
    assert!(viewer.has_source(FRACTION));
    viewer.gate.open();
    viewer.turn_until(|viewer| viewer.shown().len() == 2);
    assert_eq!(viewer.inks(), [TOLD; 2]);
}

/// A terminal that is known to show pictures from the start does not have the
/// first frame wait for one either.
#[test]
fn the_first_frame_waits_for_no_picture() {
    let setup = Setup {
        open: false,
        ..Setup::default()
    };
    let mut viewer = Viewer::new(&two(), setup);
    assert!(viewer.is_drawing(), "nothing was started");
    assert!(viewer.has_source(FRACTION));
    assert_eq!(viewer.shown(), []);
    viewer.gate.open();
    viewer.turn_until(|viewer| viewer.shown().len() == 2);
}

/// Whatever is answered first. Until the colour is told the ink is the grey
/// for the background.
#[test]
fn the_answers_may_come_in_any_order() {
    let all = caps(SMALL);
    let graphics = Caps {
        cell_size: None,
        ..all.clone()
    };
    let cell = Caps {
        images: Images::None,
        ..all.clone()
    };
    let none = plain_caps();
    let orders = [
        [(&none, true), (&cell, true), (&all, true)],
        [(&cell, false), (&cell, true), (&all, true)],
        [(&graphics, false), (&graphics, true), (&all, true)],
        [(&cell, false), (&all, false), (&all, true)],
        [(&graphics, false), (&all, false), (&all, true)],
    ];
    for order in orders {
        let setup = Setup {
            caps: plain_caps(),
            foreground: None,
            ..Setup::default()
        };
        let mut viewer = Viewer::drawn(&two(), setup);
        for (caps, told) in order {
            viewer.answer(caps, told.then_some(TOLD));
            if caps.picture_cell().is_none() {
                viewer.settle();
                assert_eq!(viewer.shown(), []);
                continue;
            }
            let ink = if told { TOLD } else { LIGHT_GREY };
            viewer.turn_until(|viewer| {
                let shown = viewer.shown();
                let is = |tex| {
                    let picture = whole(&right(tex, look(SMALL, ink)), 0, 0).picture;
                    shown.iter().any(|one| one.picture == picture)
                };
                is(FRACTION) && is(ROOT)
            });
            assert_eq!(viewer.inks(), [ink; 2]);
        }
    }
}

/// The formulas above the screen come with those on it, and have other rows
/// than their sources had.
#[test]
fn the_text_at_the_top_of_the_screen_stays_when_the_pictures_come() {
    let setup = Setup {
        caps: plain_caps(),
        foreground: None,
        ..Setup::default()
    };
    // One row as they are written, and more as pictures.
    let one = |n: usize| format!("Above{n}.\n\n$${}$$\n\n", numbered(n));
    let text: String = (1..=30).map(one).collect();
    let mut viewer = Viewer::drawn(&text, setup);
    let line = 14 * 4 + 1;
    viewer.run("view.goto", json!({"target": "line", "value": line}));
    assert_eq!(viewer.body()[0], "Above15.", "the premise");
    let top = viewer.run("view.info", json!({}))["top"].clone();
    viewer.answer(&caps(LARGE), Some(TOLD));
    let picture = right(&numbered(15), look(LARGE, TOLD));
    assert_ne!(picture.rows, 1, "the premise");
    viewer.settle_with(|viewer| assert_eq!(viewer.body()[0], "Above15."));
    let top_now = viewer.run("view.info", json!({}))["top"].clone();
    assert_ne!(top, top_now, "the premise: those above have other rows");
    let shown = viewer.shown();
    assert!(shown.contains(&whole(&picture, 1, 3)), "{shown:?}");
}

#[test]
fn a_formula_that_cannot_be_drawn_stays_its_source_beside_those_that_are() {
    let text = format!("$$\n\\nosuch\n$$\n\n$$\n{ROOT}\n$$\n\n$$\n$$\n\nbelow\n");
    let mut viewer = Viewer::drawn(&text, Setup::default());
    let root = right(ROOT, look(SMALL, TOLD));
    assert_eq!(viewer.shown(), [whole(&root, 1, 3)]);
    let body = viewer.body();
    assert_eq!(body[0], "$$ \\nosuch $$", "{body:#?}");
    let after = 2 + usize::from(root.rows) + 1;
    assert!(body[after].starts_with("$$"), "as it is written: {body:#?}");
    let states = viewer.drawings();
    assert!(states.iter().all(|state| *state == State::Done));
    viewer.run("view.redraw", json!({}));
    viewer.settle();
    assert_eq!(viewer.drawings(), states, "it is not tried again");
}

/// Eighty-eight columns at its whole size, and half of that at the least.
#[test]
fn a_formula_wider_than_its_room_is_smaller_and_one_far_wider_its_source() {
    let tex = "\\rule{50em}{1em}";
    let text = format!("$$\n{tex}\n$$\n\nbelow\n");
    let mut viewer = Viewer::drawn(&text, Setup::default());
    for (width, is_picture) in [(80, true), (60, true), (30, false), (70, true)] {
        let size = json!({"width": width, "height": SIZE.height});
        viewer.run("view.resize", size);
        viewer.settle();
        // A blank column at each side.
        let bitmap = made(tex, look(SMALL, TOLD), width - 2);
        assert_eq!(bitmap.is_some(), is_picture, "the premise at {width}");
        let expected: Vec<_> = bitmap.iter().map(|bitmap| whole(bitmap, 1, 1)).collect();
        assert_eq!(viewer.shown(), expected, "{width} columns");
        let has_source = viewer.has_source("rule");
        assert_eq!(has_source, !is_picture, "{width} columns");
    }
}

/// The option is the switch, in both directions, while the viewer runs.
#[test]
fn view_draw_takes_the_pictures_away_and_brings_them_back() {
    let mut viewer = Viewer::drawn(&two(), Setup::default());
    let shown = viewer.shown();
    assert_eq!(shown.len(), 2);
    let jobs = viewer.drawings().len();
    let set = |on: bool| json!({"name": "view.draw", "value": on});
    viewer.run("config.set", set(false));
    assert_eq!(viewer.shown(), []);
    assert!(viewer.has_source(FRACTION));
    viewer.settle();
    assert_eq!(viewer.drawings().len(), jobs);
    viewer.run("config.set", set(true));
    viewer.settle();
    assert_eq!(viewer.shown(), shown);
}

/// `=` shows the document as it is written, and a search what it found.
#[test]
fn the_source_is_shown_by_the_equals_sign_and_by_a_search() {
    let mut viewer = Viewer::drawn(&two(), Setup::default());
    let shown = viewer.shown();
    for enabled in [false, true] {
        viewer.run("view.format", json!({"enabled": enabled}));
        viewer.settle();
        assert_eq!(viewer.has_source(FRACTION), !enabled);
        assert_eq!(viewer.shown().len(), if enabled { 2 } else { 0 });
    }
    let find = json!({"pattern": "frac", "mode": "plain"});
    viewer.run("search.start", find);
    viewer.settle();
    assert!(viewer.has_source(FRACTION));
    assert_eq!(viewer.shown().len(), 1, "the other stays a picture");
    viewer.run("search.clear", json!({}));
    viewer.settle();
    assert_eq!(viewer.shown(), shown);
}

/// Half of it is above the screen, or below.
#[test]
fn a_formula_half_out_of_the_screen_shows_the_part_that_is_in() {
    let setup = Setup {
        size: Size {
            width: 60,
            height: 6,
        },
        ..Setup::default()
    };
    let tex = "\\begin{matrix}a\\\\b\\\\c\\\\d\\end{matrix}";
    let text = format!("$$\n{tex}\n$$\n\n{}", many(5));
    let mut viewer = Viewer::drawn(&text, setup);
    let bitmap = right(tex, look(SMALL, TOLD));
    let rows = u32::from(bitmap.rows);
    assert!(rows > 4, "the premise: {rows}");
    let all = whole(&bitmap, 1, 1);
    let [_, _, cols, _] = all.part;
    let part = |top, rows| {
        let mut shown = all;
        shown.part = [0, top, cols, rows];
        shown
    };
    assert_eq!(viewer.shown(), [part(0, 4)]);
    let mut top = 0;
    while top + 1 < rows {
        // The first step moves the cursor only.
        let scrolled = viewer.run("view.scroll", json!({"unit": "line", "count": 1}));
        top = scrolled["top"].as_u64().unwrap() as u32;
        let shown = viewer.shown();
        let seen = (rows - top).min(4);
        assert!(shown.contains(&part(top, seen)), "{top}: {shown:?}");
    }
}
