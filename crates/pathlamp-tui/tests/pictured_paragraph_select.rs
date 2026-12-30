//! A formula shown as its picture in a paragraph is selected and copied whole,
//! with its dollar signs, and the paragraph round it is not (markdown 6,
//! formula-in-a-paragraph): by a selection that has any of its source or an end
//! on its room, and by none that ends where it begins or begins where it ends.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use std::ops::Range;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{copied, motion, release, sel_range, set};
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

const SIZE: (u16, u16) = (10, 3);

fn shown(text: &str) -> Viewer {
    let pictures = Pictures::of([("x^2 = y", SIZE), ("z", (6, 2))]);
    pictured(text, (60, 40), &pictures)
}

/// `lines` with `first` before the first and `others` before the others.
fn inside(lines: &str, first: &str, others: &str) -> String {
    let lines = lines.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
        .collect()
}

/// The words of the text are written once, `above` and `below` right beside
/// the formula: in every container, with the formula on one line and more,
/// with another under it, and with the line ends of either kind.
fn texts() -> Vec<String> {
    let mut texts = Vec::new();
    for formula in ["$$x^2 = y$$", "$$\nx^2\n= y\n$$", "$$x^2\n= y$$"] {
        let one = format!("one above\n{formula}\nbelow two");
        texts.extend([
            format!("{one}\n"),
            one.replace('\n', "\r\n"),
            format!("start\n\n{one}\n$$z$$\nthree\n"),
            inside(&one, "- ", "  "),
            inside(&one, "> ", "> "),
            inside(&one, "- > ", "  > "),
            format!("start[^1]\n\n{}", inside(&one, "[^1]: ", "    ")),
        ]);
    }
    texts.push("> one above\n$$x^2 = y$$\nbelow two\n".into());
    texts
}

/// The source of `needle`, which is in `text` once.
fn place(text: &str, needle: &str) -> Range<usize> {
    let at = text.find(needle).unwrap();
    at..at + needle.len()
}

/// The line and the column, from 1, of the offset `at` of `text`.
fn line_and_col(text: &str, at: usize) -> (usize, usize) {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    (text[..at].matches('\n').count() + 1, at - start + 1)
}

/// The cursor mode's cursor on the row `n` of the first room.
fn stand_on(v: &mut Viewer, text: &str, n: u64) {
    let block = blocks(text)[0].clone();
    put(v, line_and_col(text, block.start));
    let first = u64::from(nth_picture(&mut v.view, 0).at.1) - 1;
    assert_eq!(row(v), first, "the first row of the room");
    for _ in 0..n {
        down(v);
    }
    assert_eq!(row(v), first + n, "the premise");
}

#[test]
fn from_any_row_of_its_room_a_selection_is_the_formula_and_by_lines_its_lines() {
    for text in texts() {
        let mut v = shown(&text);
        let block = blocks(&text)[0].clone();
        let lines = whole_lines(&text, block.clone());
        for n in 0..u64::from(SIZE.1) {
            let what = format!("row {n}: {text:?}");
            stand_on(&mut v, &text, n);
            let at = row(&mut v);
            ok(&mut v.view, "sel.yank", json!({"target": "line"}));
            let copy = copied().pop().unwrap();
            assert_eq!(copy, text[lines.clone()].trim_end(), "{what}: the line");
            assert_eq!(row(&mut v), at, "{what}: the cursor stays");
            for (mode, range) in [("char", &block), ("line", &lines)] {
                ok(&mut v.view, "sel.start", json!({"mode": mode}));
                assert_selected(&mut v, &text, range.clone(), &format!("{mode}, {what}"));
                assert_copies_it(&mut v, &what);
                ok(&mut v.view, "sel.clear", json!({}));
            }
        }
    }
}

/// `Y` on the text copies its line, and on the formula those that it is on.
#[test]
fn the_line_of_the_text_beside_it_is_copied_without_it() {
    for text in texts() {
        let mut v = shown(&text);
        for word in ["above", "below"] {
            let at = place(&text, word);
            put(&mut v, line_and_col(&text, at.start));
            key(&mut v.view, "Y");
            let copy = copied().pop().unwrap();
            let line = &text[whole_lines(&text, at)];
            assert_eq!(copy, line.trim_end(), "{word}: {text:?}");
        }
        stand_on(&mut v, &text, 1);
        key(&mut v.view, "Y");
        let lines = whole_lines(&text, blocks(&text)[0].clone());
        let copy = copied().pop().unwrap();
        assert_eq!(copy, text[lines].trim_end(), "{text:?}");
    }
}

/// A word, all of the row, and the row by lines, over it and under it.
#[test]
fn a_selection_in_the_text_beside_it_leaves_it_out() {
    for text in texts() {
        let mut v = shown(&text);
        for (from, to) in [
            ("above", "above"),
            ("one", "above"),
            ("below", "below"),
            ("below", "two"),
        ] {
            let range = place(&text, from).start..place(&text, to).end;
            let ends = [range.start, range.end - 1].map(|at| line_and_col(&text, at));
            for (anchor, free) in [(ends[0], ends[1]), (ends[1], ends[0])] {
                let what = format!("{from} to {to}, {anchor:?}: {text:?}");
                select(&mut v, "char", anchor, free);
                assert_selected(&mut v, &text, range.clone(), &what);
                assert_copies_it(&mut v, &what);
                select(&mut v, "line", anchor, free);
                let lines = whole_lines(&text, range.clone());
                assert_selected(&mut v, &text, lines, &format!("lines, {what}"));
            }
            ok(&mut v.view, "sel.clear", json!({}));
        }
    }
}

/// Set to the character: up to the first dollar sign and from the last one on
/// it is not touched, whatever is between it and the text.
#[test]
fn a_range_that_ends_where_it_begins_or_begins_where_it_ends_does_not_touch_it() {
    for text in texts() {
        let mut v = shown(&text);
        let block = blocks(&text)[0].clone();
        let (above, below) = (place(&text, "above"), place(&text, "below"));
        for range in [
            above.start..above.end,
            above.start..block.start,
            block.end..below.end,
            below.start..below.end,
        ] {
            set(&mut v.view, range.start, range.end);
            assert_selected(
                &mut v,
                &text,
                range.clone(),
                &format!("{range:?}: {text:?}"),
            );
        }
        for (range, wide) in [
            (above.start..block.start + 1, above.start..block.end),
            (block.end - 1..below.end, block.start..below.end),
            (block.start + 3..block.start + 4, block.clone()),
            (
                above.end - 1..below.start + 1,
                above.end - 1..below.start + 1,
            ),
        ] {
            set(&mut v.view, range.start, range.end);
            assert_selected(&mut v, &text, wide, &format!("{range:?}: {text:?}"));
        }
    }
}

/// From a word of the text to the room and back, by characters and by lines.
#[test]
fn from_the_text_beside_it_a_selection_takes_the_formula_whole() {
    for text in texts() {
        let mut v = shown(&text);
        let block = blocks(&text)[0].clone();
        let (above, below) = (place(&text, "above"), place(&text, "below"));
        let within = line_and_col(&text, block.start);
        for (at, range) in [
            (above.start, above.start..block.end),
            (below.end - 1, block.start..below.end),
        ] {
            let at = line_and_col(&text, at);
            for (mode, range) in [
                ("char", range.clone()),
                ("line", whole_lines(&text, range.clone())),
            ] {
                for (anchor, free) in [(at, within), (within, at)] {
                    select(&mut v, mode, anchor, free);
                    let what = format!("{mode}, {anchor:?} to {free:?}: {text:?}");
                    assert_selected(&mut v, &text, range.clone(), &what);
                    assert_copies_it(&mut v, &what);
                }
            }
        }
    }
}

/// `count` clicks on one cell, with none before that count.
fn clicks(v: &mut Viewer, at: (u16, u16), count: usize) {
    let clock = v.view.front_end_mut();
    clock.advance_clock(MULTI_CLICK_INTERVAL * 2);
    for _ in 0..count {
        click(&mut v.view, at.0, at.1);
    }
}

/// Some cells of each row of the first room, its edges too, from 1.
fn cells_of(v: &mut Viewer) -> Vec<(u16, u16)> {
    let picture = nth_picture(&mut v.view, 0);
    let ((x, y), [_, _, cols, rows]) = (picture.at, picture.part);
    let row = move |y: u16| [x, x + 1, x + cols / 2, x + cols + 1].map(|col| (col, y + 1));
    (y..y + rows).flat_map(row).collect()
}

const CLICKED: [&str; 2] = [
    "one above\n$$x^2 = y$$\nbelow two\n",
    "> one above\n> $$x^2 = y$$\n> below two\n",
];

/// One click puts the cursor on the first row of the room; two and three
/// select the formula.
#[test]
fn clicks_on_any_part_of_its_room_are_on_the_formula() {
    for text in CLICKED {
        let block = blocks(text)[0].clone();
        for on in [false, true] {
            let mut v = shown(text);
            for at in cells_of(&mut v) {
                ok(&mut v.view, "view.column", json!({"enabled": on}));
                let what = format!("{at:?}, {on}: {text:?}");
                clicks(&mut v, (4, 2), 1);
                assert_eq!(row(&mut v), 0, "{what}: the premise");
                clicks(&mut v, at, 1);
                assert_eq!(row(&mut v), 1, "{what}");
                assert_eq!(cursor(&mut v.view), 2, "{what}");
                assert_eq!(sel_range(&mut v.view), None, "{what}");
                for count in [2, 3] {
                    clicks(&mut v, at, count);
                    let what = format!("{count} clicks at {what}");
                    assert_selected(&mut v, text, block.clone(), &what);
                    key(&mut v.view, "y");
                    // Three clicks take whole lines, a quote's mark and the
                    // line end included.
                    let line = text[..block.start].rfind('\n').map_or(0, |end| end + 1);
                    let taken = match count {
                        3 => line..block.end + 1,
                        _ => block.clone(),
                    };
                    assert_eq!(copied().last().unwrap(), &text[taken], "{what}");
                    ok(&mut v.view, "sel.clear", json!({}));
                }
            }
        }
    }
}

/// Clicks on the text beside it are on the text: its character, its word and
/// its row.
#[test]
fn clicks_on_the_text_beside_it_are_on_the_text() {
    for text in CLICKED {
        let mut v = shown(text);
        for (word, at_row) in [("above", 0), ("below", 1 + u64::from(SIZE.1))] {
            let at = cell_of(&mut v.view, word, 2);
            let source = place(text, word);
            clicks(&mut v, at, 1);
            assert_eq!(row(&mut v), at_row, "{word}: {text:?}");
            clicks(&mut v, at, 2);
            assert_selected(&mut v, text, source.clone(), &format!("{word}: {text:?}"));
            clicks(&mut v, at, 3);
            let shown = if word == "above" {
                "one above"
            } else {
                "below two"
            };
            let got = sel_range(&mut v.view).unwrap();
            assert!(text[got.0..got.1].ends_with(shown), "{got:?}: {text:?}");
            assert_agrees(&mut v, text, &format!("the row of {word}: {text:?}"));
            assert!(!text[got.0..got.1].contains('$'), "{got:?}: {text:?}");
            ok(&mut v.view, "sel.clear", json!({}));
        }
    }
}

#[test]
fn a_drag_between_the_text_and_its_room_takes_the_formula() {
    for text in CLICKED {
        let mut v = shown(text);
        let block = blocks(text)[0].clone();
        let (above, below) = (place(text, "above"), place(text, "below"));
        let over = cell_of(&mut v.view, "above", 0);
        let under = cell_of(&mut v.view, "below", 4);
        for at in cells_of(&mut v) {
            for (from, to, range) in [
                (over, at, above.start..block.end),
                (at, under, block.start..below.end),
                (over, under, above.start..below.end),
            ] {
                for (from, to) in [(from, to), (to, from)] {
                    let what = format!("{from:?} to {to:?}: {text:?}");
                    motion(&mut v.view, from, to);
                    assert_selected(&mut v, text, range.clone(), &what);
                    release(&mut v.view, from, to);
                    assert_selected(&mut v, text, range.clone(), &what);
                    ok(&mut v.view, "sel.clear", json!({}));
                }
            }
        }
        // In the text alone.
        let end = cell_of(&mut v.view, "above", 4);
        motion(&mut v.view, over, end);
        assert_selected(&mut v, text, above, "over it");
    }
}

/// Of two in a paragraph a selection takes the one it has a part of.
#[test]
fn of_two_in_a_paragraph_the_other_is_left_out() {
    let text = "one\n$$x^2 = y$$\n$$z$$\ntwo\n$$x^2 = y$$\n";
    let mut v = shown(text);
    let all = blocks(text);
    assert_eq!(all.len(), 3, "the premise");
    for block in &all {
        for mode in ["char", "line"] {
            let at = line_and_col(text, block.start);
            select(&mut v, mode, at, at);
            let range = match mode {
                "char" => block.clone(),
                _ => whole_lines(text, block.clone()),
            };
            assert_selected(&mut v, text, range, &format!("{mode}: {block:?}"));
        }
    }
    let ends = [1, 4].map(|line| (line, 1));
    select(&mut v, "char", ends[0], ends[1]);
    let two = place(text, "two");
    assert_selected(&mut v, text, 0..two.start + 1, "over the first two");
}

/// The cursor on the text is one cell, and no room is painted; on a row of the
/// room it is at both its edges.
#[test]
fn the_column_cursor_is_seen_on_the_row_it_is_on_alone() {
    for text in CLICKED {
        let mut v = shown(text);
        for word in ["above", "below"] {
            put(&mut v, line_and_col(text, place(text, word).start));
            let (col, y) = cell_of(&mut v.view, word, 0);
            let lit = |view: &pathlamp_tui::EventLoop, x: u16| {
                view.front_end().style_at(x, y - 1).unwrap().reverse
            };
            let on: Vec<u16> = (0..60).filter(|x| lit(&v.view, *x)).collect();
            assert_eq!(on, [col - 1], "{word}: {text:?}");
            let frame = painted_frames(&mut v.view).remove(0);
            assert!(frame.is(Painted::Nothing), "{word}: {frame:?}");
        }
        for n in 0..SIZE.1 {
            stand_on(&mut v, text, n.into());
            let mut expected = [Painted::Nothing; SIZE.1 as usize];
            expected[usize::from(n)] = Painted::All;
            let frame = painted_frames(&mut v.view).remove(0);
            assert_eq!(frame.rows, expected, "on row {n}: {text:?}");
        }
    }
}

/// While its source is shown the range is the reader's own.
#[test]
fn a_range_in_the_source_is_the_formula_while_the_picture_is_shown() {
    let text = CLICKED[0];
    let given = Pictures::default();
    let mut v = pictured(text, (60, 20), &given);
    let block = blocks(text)[0].clone();
    let own = (block.start + 2, block.start + 5);
    set(&mut v.view, own.0, own.1);
    assert_eq!(sel_range(&mut v.view), Some(own));
    given.put("x^2 = y", SIZE);
    given.size(v.view.session_mut());
    settle(&mut v.view);
    assert_selected(&mut v, text, block, "it came");
    key(&mut v.view, "=");
    settle(&mut v.view);
    assert_eq!(sel_range(&mut v.view), Some(own), "as written");
}
