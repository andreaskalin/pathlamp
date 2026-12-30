//! A formula shown as its picture is selected and copied as a drawn diagram
//! is (markdown 6, room-for-pictures): whole, as its source with its marks,
//! wherever in its room a selection has an end. That it is selected, or under
//! the cursor, is seen at the blank columns beside the picture, whose own
//! cells keep their look ([`pictures_on`] checks it at each reading).

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use std::ops::Range;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{copied, copy_on_select, drag, motion, release, sel_range, set};
use pathlamp_theme::Style as ThemeStyle;
use pathlamp_tui::EventLoop;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

const TEX: &str = "x^2 = y";
const SIZE: (u16, u16) = (10, 4);

fn pictures() -> Pictures {
    Pictures::of([(TEX, SIZE)])
}

fn shown(text: &str) -> Viewer {
    pictured(text, (60, 40), &pictures())
}

const FORMULAS: [&str; 3] = [
    "$$x^2 = y$$\n",
    "$$\nx^2\n= y\n$$\n",
    "```math\nx^2\n= y\n```\n",
];

/// `formula` with `first` before its first line and `others` before the
/// others.
fn inside(formula: &str, first: &str, others: &str) -> String {
    let lines = formula.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
        .collect()
}

/// Every formula in every container, text over and under it where it can be.
fn texts() -> Vec<String> {
    let mut texts = Vec::new();
    for formula in FORMULAS {
        let within = |first, others| inside(formula, first, others);
        texts.extend([
            format!("above\n\n{formula}\nbelow\n"),
            format!("above\n\n{}", formula.trim_end()).replace('\n', "\r\n"),
            formula.to_owned(),
            format!("- above\n\n{}\n- below\n", within("  ", "  ")),
            format!("{}- below\n", within("- ", "  ")),
            format!("> above\n>\n{}>\n> below\n", within("> ", "> ")),
            format!("- above\n\n{}", within("  > ", "  > ")),
            format!("above[^1]\n\n{}", within("[^1]: ", "    ")),
            // Two in one list, one right after the other.
            within("- ", "  ").repeat(2),
        ]);
    }
    texts
}

/// The rows of the document the picture `n` on the screen stands on.
fn room(v: &mut Viewer, n: usize) -> Range<u64> {
    let picture = nth_picture(&mut v.view, n);
    let first = u64::from(picture.at.1) - 1 + top(&mut v.view);
    first..first + u64::from(picture.part[3])
}

/// The cursor mode's cursor on the row `at` of the document, which has the
/// source line `line` near it.
fn stand_on(v: &mut Viewer, line: usize, at: u64) {
    put(v, (line, 1));
    for direction in ["next", "prev"] {
        while (row(v) < at) == (direction == "next") && row(v) != at {
            let there = json!({"target": "row", "direction": direction});
            ok(&mut v.view, "view.goto", there);
        }
    }
    assert_eq!(row(v), at, "the premise");
}

/// The line, from 1, that the offset `at` of `text` is on.
fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

#[test]
fn from_any_row_a_selection_is_the_block_and_by_lines_its_whole_lines() {
    for text in texts() {
        let mut v = shown(&text);
        for (n, block) in blocks(&text).into_iter().enumerate() {
            let whole = whole_lines(&text, block.clone());
            let line = line_of(&text, block.start);
            let rows = room(&mut v, n);
            assert_eq!(rows.end - rows.start, u64::from(SIZE.1), "{text:?}");
            for at in rows {
                let what = format!("row {at}: {text:?}");
                stand_on(&mut v, line, at);
                ok(&mut v.view, "sel.yank", json!({"target": "line"}));
                let copy = copied().pop().unwrap();
                assert_eq!(copy, text[whole.clone()].trim_end(), "{what}: the line");
                assert_eq!(row(&mut v), at, "{what}: the cursor stays");
                for (mode, range) in [("char", &block), ("line", &whole)] {
                    ok(&mut v.view, "sel.start", json!({"mode": mode}));
                    assert_selected(&mut v, &text, range.clone(), &format!("{mode}, {what}"));
                    assert_copies_it(&mut v, &what);
                    assert_eq!(copied().pop().unwrap(), text[range.clone()], "{what}");
                    ok(&mut v.view, "sel.clear", json!({}));
                }
            }
        }
    }
}

/// From the text over it and from that under it, by characters and lines.
#[test]
fn from_the_text_round_it_a_selection_takes_the_block() {
    for text in texts() {
        let block = blocks(&text)[0].clone();
        let within = line_of(&text, block.start);
        let above = text.find("above").filter(|at| *at < block.start);
        let below = text.find("below").map(|at| at + 1);
        for (at, range) in [
            (above, above.map(|at| at..block.end)),
            (below, below.map(|at| block.start..at)),
        ] {
            let (Some(at), Some(range)) = (at, range) else {
                continue;
            };
            let mut v = shown(&text);
            let line = line_of(&text, at);
            let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
            // On the `a` of above, or the `b` of below.
            let col = if at > block.start {
                at - start
            } else {
                at - start + 1
            };
            for (mode, range) in [
                ("char", range.clone()),
                ("line", whole_lines(&text, range.clone())),
            ] {
                select(&mut v, mode, (line, col), (within, 1));
                assert_selected(&mut v, &text, range.clone(), &format!("{mode}: {text:?}"));
                select(&mut v, mode, (within, 1), (line, col));
                assert_selected(&mut v, &text, range, &format!("{mode}, back: {text:?}"));
            }
        }
    }
}

/// Any part of its source set as the selection, its marks too.
#[test]
fn a_range_with_any_of_its_source_is_widened_to_the_block() {
    for text in texts() {
        let block = blocks(&text)[0].clone();
        let mut v = shown(&text);
        for at in block.clone() {
            if text.is_char_boundary(at) && !text[at..].starts_with('\n') {
                set(&mut v.view, at, at + 1);
                assert_selected(&mut v, &text, block.clone(), &format!("{at}: {text:?}"));
            }
        }
        if block.start > 0 {
            set(&mut v.view, 0, 1);
            assert_selected(&mut v, &text, 0..1, "over it");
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

/// The columns of a room, its edges too, and some right of it, with each row,
/// from 1.
fn cells_of(v: &mut Viewer) -> Vec<(u16, u16)> {
    let picture = nth_picture(&mut v.view, 0);
    let ((x, y), [_, _, cols, rows]) = (picture.at, picture.part);
    let row =
        move |y: u16| [x, x + 1, x + cols / 2, x + cols, x + cols + 1].map(|col| (col, y + 1));
    (y..y + rows).flat_map(row).collect()
}

/// As a click on any row of a diagram does: all show the same source.
#[test]
fn a_click_on_any_part_of_it_puts_the_cursor_on_its_first_row() {
    for text in [
        "above\n\n$$x^2 = y$$\n\nbelow\n",
        "> above\n>\n> $$x^2 = y$$\n",
    ] {
        for on in [false, true] {
            let mut v = shown(text);
            ok(&mut v.view, "view.column", json!({"enabled": on}));
            for at in cells_of(&mut v) {
                clicks(&mut v, (1, 2), 1);
                clicks(&mut v, at, 1);
                assert_eq!(row(&mut v), 2, "{at:?}: {text:?}");
                assert_eq!(cursor(&mut v.view), 3, "{at:?}: {text:?}");
                assert_eq!(sel_range(&mut v.view), None, "{at:?}: {text:?}");
            }
        }
    }
}

#[test]
fn two_and_three_clicks_on_any_part_of_it_select_the_block() {
    for text in [
        "above\n\n$$x^2 = y$$\n\nbelow\n",
        "> above\n>\n> $$x^2 = y$$\n",
    ] {
        let mut v = shown(text);
        let block = blocks(text)[0].clone();
        for at in cells_of(&mut v) {
            for count in [2, 3] {
                clicks(&mut v, at, count);
                let what = format!("{count} clicks at {at:?}: {text:?}");
                assert!(sel_range(&mut v.view).is_some(), "nothing: {what}");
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

#[test]
fn a_drag_with_an_end_on_any_part_of_it_takes_the_block() {
    let text = "above one\n\n$$x^2 = y$$\n\nbelow two\n";
    let mut v = shown(text);
    let block = blocks(text)[0].clone();
    let above = cell_of(&mut v.view, "one", 0);
    let below = cell_of(&mut v.view, "below", 4);
    let cells = cells_of(&mut v);
    let first = cells[0];
    for &at in &cells {
        for (from, to, range) in [
            (above, at, 6..block.end),
            (at, below, block.start..block.end + 7),
        ] {
            for (from, to) in [(from, to), (to, from)] {
                let what = format!("{from:?} to {to:?}");
                motion(&mut v.view, from, to);
                assert_selected(&mut v, text, range.clone(), &what);
                release(&mut v.view, from, to);
                assert_selected(&mut v, text, range.clone(), &what);
                ok(&mut v.view, "sel.clear", json!({}));
            }
        }
        if at != first {
            drag(&mut v.view, first, at);
            let what = format!("from {first:?} to {at:?}");
            assert_selected(&mut v, text, block.clone(), &what);
            ok(&mut v.view, "sel.clear", json!({}));
        }
    }
    copy_on_select(&mut v.view, true);
    let before = copied().len();
    drag(&mut v.view, first, cells[1]);
    assert_eq!(copied()[before..], ["$$x^2 = y$$"]);
    assert_selected(&mut v, text, block, "it stands after the copy");
}

/// The styles of the cells left and right of the picture on each of its rows,
/// a row an entry.
fn edges(view: &mut EventLoop) -> Vec<[Option<ThemeStyle>; 2]> {
    let picture = nth_picture(view, 0);
    let ((x, y), [_, _, cols, rows]) = (picture.at, picture.part);
    let style = |x, y| view.front_end().style_at(x, y);
    let row = |y| [style(x - 1, y), style(x + cols, y)];
    (y..y + rows).map(row).collect()
}

/// The line cursor is bold in this theme, on the row it is on and on no other.
#[test]
fn the_edges_of_the_row_under_the_cursor_show_it() {
    let text = "above\n\n$$x^2 = y$$\n\nbelow\n";
    let mut v = shown(text);
    let rows = room(&mut v, 0);
    let plain = edges(&mut v.view);
    let bold = |style: &Option<ThemeStyle>| {
        let style = style.unwrap();
        Some(ThemeStyle {
            bold: true,
            ..style
        })
    };
    let under = plain[0].each_ref().map(bold);
    assert_ne!(under, plain[0], "the premise");
    presses(&mut v.view, "j", 2);
    for (n, at) in rows.enumerate() {
        assert_eq!(row(&mut v), at);
        let mut expected = plain.clone();
        expected[n] = under;
        assert_eq!(edges(&mut v.view), expected, "on row {n}");
        key(&mut v.view, "j");
    }
    assert_eq!(edges(&mut v.view), plain, "under it");
}

#[test]
fn the_column_cursor_on_a_row_is_seen_at_both_edges_of_that_row() {
    for text in [
        "above\n\n$$x^2 = y$$\n\nbelow\n",
        "> above\n>\n> $$x^2 = y$$\n",
    ] {
        let mut v = shown(text);
        for (n, at) in room(&mut v, 0).enumerate() {
            stand_on(&mut v, 3, at);
            let mut expected = [Painted::Nothing; SIZE.1 as usize];
            expected[n] = Painted::All;
            let frame = painted_frames(&mut v.view).remove(0);
            assert_eq!(frame.rows, expected, "on row {n}: {text:?}");
        }
        stand_on(&mut v, 1, 0);
        let frame = painted_frames(&mut v.view).remove(0);
        assert!(frame.is(Painted::Nothing), "over it: {frame:?}");
    }
}

/// The rows of a room that are on the screen, when the first or the last are
/// not, and the one edge of a picture whose other edge is scrolled off.
#[test]
fn what_is_on_the_screen_of_a_room_is_painted_as_selected() {
    let lines: String = (0..20).map(|n| format!("line {n}\n\n")).collect();
    let text = format!("{lines}$$x^2 = y$$\n\n{lines}");
    let mut v = pictured(&text, (60, 12), &pictures());
    let block = blocks(&text)[0].clone();
    set(&mut v.view, block.start, block.end);
    let mut parts = Vec::new();
    while top(&mut v.view) < 45 {
        key(&mut v.view, "j");
        let Some(picture) = pictures_on(&mut v.view).pop() else {
            continue;
        };
        let frame = painted_frames(&mut v.view).remove(0);
        assert!(frame.is(Painted::All), "{picture:?}: {frame:?}");
        assert_eq!(frame.rows.len(), usize::from(picture.part[3]));
        parts.push((picture.part[1], picture.part[3]));
    }
    parts.dedup();
    assert_eq!(
        parts,
        [(0, 1), (0, 2), (0, 3), (0, 4), (1, 3), (2, 2), (3, 1)]
    );

    let wide = "$$x^2 = y$$\n\nbelow\n";
    let mut v = pictured(wide, (60, 12), &Pictures::of([(TEX, (90, 3))]));
    set(&mut v.view, 0, 11);
    for offset in [0, 5, 32] {
        ok(&mut v.view, "view.hscroll", json!({"offset": offset}));
        let frame = painted_frames(&mut v.view).remove(0);
        // In the middle neither edge is on the screen.
        let expected = if offset == 5 {
            Painted::Nothing
        } else {
            Painted::All
        };
        assert!(frame.is(expected), "scrolled by {offset}: {frame:?}");
    }
}

/// The blank row over a formula has the block's name and is not its room's: it
/// is as the one over a diagram.
#[test]
fn the_blank_line_over_it_is_as_the_one_over_a_diagram() {
    let said = |block: &str| {
        let text = format!("above\n\n{block}\nbelow\n");
        let mut v = shown(&text);
        let mut said = Vec::new();
        stand_on(&mut v, 1, 1);
        let frame = painted_frames(&mut v.view).remove(0);
        assert!(frame.is(Painted::Nothing), "{frame:?}");
        let copy = dispatch(&mut v.view, "sel.yank", json!({"target": "line"}));
        let copy = copy.map(|_| copied().pop());
        said.push(format!("{copy:?}"));
        for mode in ["char", "line"] {
            for motions in [0, 1, 3] {
                stand_on(&mut v, 1, 1);
                ok(&mut v.view, "sel.start", json!({"mode": mode}));
                for _ in 0..motions {
                    down(&mut v);
                }
                let got = dispatch(&mut v.view, "sel.get", json!({}));
                let got = got.map(|got| got["text"].as_str().unwrap().to_owned());
                said.push(format!("{mode}, {motions}: {got:?}"));
                ok(&mut v.view, "sel.clear", json!({}));
            }
        }
        clicks(&mut v, (3, 3), 1);
        said.push(format!("a click: {} {}", row(&mut v), cursor(&mut v.view)));
        for count in [2, 3] {
            clicks(&mut v, (3, 3), count);
            said.push(format!("{count} clicks: {:?}", sel_range(&mut v.view)));
            ok(&mut v.view, "sel.clear", json!({}));
        }
        let written = format!("{:?}", block.trim_end());
        let written = written.trim_matches('"');
        said.into_iter()
            .map(|said| said.replace(written, "BLOCK"))
            .collect::<Vec<_>>()
    };
    let diagram = said(&fenced(AB));
    for formula in FORMULAS {
        assert_eq!(said(formula), diagram, "{formula:?}");
    }
}

/// A selection that stands while the picture comes and goes: the block while
/// it is shown, and the reader's own range while its source is.
#[test]
fn a_range_in_the_source_is_the_block_while_the_picture_is_shown() {
    let text = "above\n\n$$x^2 = y$$\n\nbelow\n";
    let given = Pictures::default();
    let mut v = pictured(text, (60, 20), &given);
    let block = blocks(text)[0].clone();
    let own = Some((block.start + 2, block.start + 5));
    set(&mut v.view, block.start + 2, block.start + 5);
    assert_eq!(sel_range(&mut v.view), own);
    given.put(TEX, SIZE);
    given.size(v.view.session_mut());
    settle(&mut v.view);
    assert_selected(&mut v, text, block.clone(), "it came");
    for off in ["as written", "view.draw"] {
        let switch = |v: &mut Viewer, on: bool| {
            if off == "view.draw" {
                set_draw(&mut v.view, on);
            } else {
                key(&mut v.view, "=");
            }
            settle(&mut v.view);
        };
        switch(&mut v, false);
        assert_eq!(sel_range(&mut v.view), own, "{off}");
        switch(&mut v, true);
        assert_selected(&mut v, text, block.clone(), off);
    }
}
