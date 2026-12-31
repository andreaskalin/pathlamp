//! The first row of a formula's room, where a link definition or a task's box
//! is written right before the formula (markdown 6,
//! text-beside-a-formula-has-its-row): the box is beside the picture, and what
//! is selected, copied and clicked there is the formula, with its dollar signs,
//! and not what is before it. The same while the room is empty, its size known
//! and its picture not there yet.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use std::ops::Range;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{Cell, copied, release, sel_range};
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

const TEX: &str = "x^2";

/// The columns and the rows of its picture.
const SIZE: (u16, u16) = (7, 3);

/// Definitions before the formula: one, two and one over two lines, with text
/// under the formula, another formula and nothing, in a quote, a list, a list
/// in a list and a footnote.
const DEFINED: [&str; 11] = [
    "[a]: b\n$$x^2$$\nbelow\n",
    "[a]: b\r\n$$x^2$$\r\nbelow\r\n",
    "[a]: b\n[c]: d\n$$x^2$$\nbelow\n",
    "[a]:\n  b\n$$\nx^2\n$$\nbelow\n",
    "[a]: b\n$$x^2$$\n$$y$$\n",
    "start\n\n[a]: b\n$$x^2$$\n",
    "> [a]: b\n> $$x^2$$\n> below\n",
    "> [a]: b\n$$x^2$$\nbelow\n",
    "- [a]: b\n  $$x^2$$\n  below\n",
    "- one\n  - [a]: b\n    $$\n    x^2\n    $$\n    below\n",
    "start[^1]\n\n[^1]: [a]: b\n    $$x^2$$\n    below\n",
];

/// The box of a task before the formula, and what its row begins with.
const BOXED: [(&str, &str); 7] = [
    ("- [ ]\n  $$x^2$$\n  below\n", "• ☐"),
    ("- [x]\n  $$x^2$$\n", "• ☑"),
    ("- [ ]\r\n  $$x^2$$\r\n  below\r\n", "• ☐"),
    ("- [ ] \n  $$\n  x^2\n  $$\n  $$y$$\n", "• ☐"),
    ("> - [x]\n>   $$x^2$$\n>   below\n", "│ • ☑"),
    ("- one\n  - [ ]\n    $$x^2$$\n    below\n", "  ◦ ☐"),
    ("- [a]: b\n  [ ]\n  $$x^2$$\n  below\n", "• ☐"),
];

/// A viewer on `text` with the pictures of its formulas or, if not `there`,
/// with their sizes alone; and the cell of the first column and the first row
/// of the first room, the blank column before the picture, from 1.
fn shown(text: &str, there: bool) -> (Viewer, Cell) {
    let size = (40, 16);
    let pictures = [(TEX, SIZE), ("y", (4, 1))];
    let mut v = pictured(text, size, &Pictures::of(pictures));
    let (x, y) = nth_picture(&mut v.view, 0).at;
    if !there {
        let sizes = Pictures::default();
        for (tex, size) in pictures {
            sizes.put_size(tex, size);
        }
        let rows = screen(&mut v.view);
        v = pictured(text, size, &sizes);
        assert_eq!(pictures_on(&mut v.view), [], "the premise");
        assert_eq!(body(&mut v.view), rows[1..rows.len() - 1], "{text:?}");
    }
    (v, (x, y + 1))
}

/// The source of the first formula of `text`, and the whole lines it is on
/// without the end of the last.
fn formula(text: &str) -> (Range<usize>, &str) {
    let of = blocks(text)[0].clone();
    let lines = &text[whole_lines(text, of.clone())];
    (of, lines.trim_end())
}

fn every(mut test: impl FnMut(&str, bool)) {
    for text in DEFINED.into_iter().chain(BOXED.map(|(text, _)| text)) {
        for there in [true, false] {
            test(text, there);
        }
    }
}

/// `count` clicks on one cell, with none before that count.
fn clicks(v: &mut Viewer, at: Cell, count: usize) {
    v.view
        .front_end_mut()
        .advance_clock(MULTI_CLICK_INTERVAL * 2);
    for _ in 0..count {
        click(&mut v.view, at.0, at.1);
    }
}

fn cursor_mode(v: &mut Viewer, on: bool) {
    ok(&mut v.view, "view.column", json!({"enabled": on}));
}

#[track_caller]
fn assert_is(v: &mut Viewer, text: &str, range: &Range<usize>, what: &str) {
    let got = sel_range(&mut v.view);
    let shown = got.map(|(start, end)| &text[start..end]);
    assert_eq!(shown, Some(&text[range.clone()]), "{what}");
    assert_eq!(got, Some((range.start, range.end)), "{what}");
}

/// Copies with `with` and gives what was copied.
fn copy(v: &mut Viewer, with: &str) -> String {
    let before = copied().len();
    key(&mut v.view, with);
    let all = copied();
    assert_eq!(all.len(), before + 1, "{with} copies");
    all.last().unwrap().clone()
}

/// The text goes on under the picture, with no row between.
#[test]
fn the_box_is_on_the_first_row_of_the_picture() {
    for (text, before) in BOXED {
        for there in [true, false] {
            for join_lines in [true, false] {
                let (mut v, _) = shown(text, there);
                let value = json!({"name": "view.join_lines", "value": join_lines});
                ok(&mut v.view, "config.set", value);
                settle(&mut v.view);
                let what = format!("{there}, joined {join_lines}: {text:?}");
                let rows = body(&mut v.view);
                let with_box = |row: &&String| row.contains(['☐', '☑']);
                assert_eq!(rows.iter().filter(with_box).count(), 1, "{what}");
                let first = rows.iter().position(|row| with_box(&row)).unwrap();
                assert_eq!(rows[first].trim_end(), before, "{what}");
                let under = usize::from(SIZE.1) + usize::from(text.contains("$$y$$"));
                let of_room = &rows[first + 1..first + under];
                let blank = |row: &String| row.trim_matches([' ', '│']).is_empty();
                assert!(of_room.iter().all(blank), "{what}: {rows:#?}");
                if text.contains("below") {
                    let row = &rows[first + under];
                    assert!(row.ends_with("below"), "{what}: {rows:#?}");
                }
                if there {
                    let picture = nth_picture(&mut v.view, 0);
                    let col = u16::try_from(before.chars().count()).unwrap() + 2;
                    let at = (col, u16::try_from(first).unwrap() + 1);
                    assert_eq!(picture, whole(TEX, at, SIZE), "{what}");
                }
            }
        }
    }
}

/// In the cursor mode and without; one click is on the row and selects
/// nothing, two and three select.
#[test]
fn clicks_on_each_cell_of_the_first_row_are_on_the_formula_alone() {
    every(|text, there| {
        let (range, lines) = formula(text);
        let (mut v, (left, y)) = shown(text, there);
        for on in [false, true] {
            for x in left..left + SIZE.0 + 2 {
                let what = format!("({x}, {y}), {there}, {on}: {text:?}");
                cursor_mode(&mut v, on);
                clicks(&mut v, (x, y), 1);
                assert_eq!(row(&mut v), u64::from(y) - 2, "{what}");
                assert_eq!(sel_range(&mut v.view), None, "{what}");
                assert_eq!(copy(&mut v, "Y"), lines, "Y, {what}");
                for count in [2, 3] {
                    clicks(&mut v, (x, y), count);
                    let what = format!("{count} clicks at {what}");
                    assert_is(&mut v, text, &range, &what);
                    // Three clicks take whole lines, the last line end left
                    // out.
                    let taken = match count {
                        3 => text[whole_lines(text, range.clone())].trim_end_matches(['\r', '\n']),
                        _ => &text[range.clone()],
                    };
                    assert_eq!(copy(&mut v, "y"), taken, "{what}");
                    let _ = dispatch(&mut v.view, "sel.clear", json!({}));
                }
            }
        }
    });
}

/// `v` has the formula, and `V` the lines that it is on.
#[test]
fn a_selection_from_the_first_row_is_the_formula_alone() {
    every(|text, there| {
        let (range, _) = formula(text);
        let lines = whole_lines(text, range.clone());
        let (mut v, (_, y)) = shown(text, there);
        for (on, by, range) in [
            (true, "v", &range),
            (true, "V", &lines),
            (false, "V", &lines),
        ] {
            let what = format!("{by}, {there}, {on}: {text:?}");
            cursor_mode(&mut v, on);
            for up in [false, true] {
                come_to(&mut v, y, up);
                key(&mut v.view, by);
                assert_is(&mut v, text, range, &what);
                assert_eq!(copy(&mut v, "y"), text[range.clone()], "{what}");
                let _ = dispatch(&mut v.view, "sel.clear", json!({}));
                cursor_mode(&mut v, on);
            }
        }
    });
}

/// The cursor to the row `y` of the screen, a row at a time from the first row
/// or, if `up`, from the last.
fn come_to(v: &mut Viewer, y: u16, up: bool) {
    let row_of = u64::from(y) - 2;
    let (from, by) = if up { ("bottom", "k") } else { ("top", "j") };
    ok(&mut v.view, "view.goto", json!({"target": from}));
    for _ in 0..30 {
        if row(v) == row_of {
            return;
        }
        key(&mut v.view, by);
    }
    panic!("{by} does not come to row {row_of}");
}

/// As the document is opened and as the reader comes there row by row.
#[test]
fn y_on_the_first_row_copies_the_lines_of_the_formula() {
    every(|text, there| {
        let (_, lines) = formula(text);
        for on in [false, true] {
            let (mut v, (_, y)) = shown(text, there);
            let what = format!("{there}, {on}: {text:?}");
            cursor_mode(&mut v, on);
            if y == 2 {
                assert_eq!(row(&mut v), 0, "the premise");
                assert_eq!(copy(&mut v, "Y"), lines, "as opened, {what}");
            }
            for up in [false, true] {
                come_to(&mut v, y, up);
                assert_eq!(copy(&mut v, "Y"), lines, "up {up}, {what}");
            }
        }
    });
}

/// From each edge of the row to the text under the picture and back.
#[test]
fn a_drag_from_the_first_row_begins_with_the_formula() {
    every(|text, there| {
        let Some(below) = text.find("below") else {
            return;
        };
        let (range, _) = formula(text);
        let (mut v, (left, y)) = shown(text, there);
        let end = cell_of(&mut v.view, "below", 4);
        for x in [left, left + SIZE.0 + 1] {
            for (from, to) in [((x, y), end), (end, (x, y))] {
                let what = format!("{from:?} to {to:?}, {there}: {text:?}");
                release(&mut v.view, from, to);
                assert_is(&mut v, text, &(range.start..below + 5), &what);
                ok(&mut v.view, "sel.clear", json!({}));
            }
        }
    });
}
