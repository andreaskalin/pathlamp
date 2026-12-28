//! A formula that has a picture is shown as the picture, in a room of its own
//! in the document (markdown 6, room-for-pictures): where it is on the screen
//! as the document is scrolled, resized and scrolled sideways, and how the
//! cursor and the motions go over it. The tests give the pictures.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::{Value, json};

const TEX: &str = "x^2";

fn lines(count: usize) -> String {
    (0..count).map(|n| format!("line {n}\n\n")).collect()
}

/// The rows of the document on the screen, without the blanks at their ends.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let rows = body(view).into_iter();
    rows.map(|row| row.trim_end().to_owned()).collect()
}

fn index(view: &mut EventLoop) -> u64 {
    let at = ok(view, "view.cursor", json!({}));
    at["index"].as_u64().unwrap()
}

fn goto(view: &mut EventLoop, params: Value) {
    ok(view, "view.goto", params);
}

/// Scrolls by the row until `wanted` is the top.
fn scroll_to(view: &mut EventLoop, wanted: u64) {
    while top(view) < wanted {
        key(view, "j");
    }
    while top(view) > wanted {
        key(view, "k");
    }
}

/// What there is on the screen of a picture of 10 columns and `rows` rows
/// whose first row is the row `first` of the document, with `top` at the top
/// of a screen of `height` rows of the document.
fn in_view(first: i32, rows: i32, top: i32, height: i32) -> Vec<OnScreen> {
    let from = (top - first).max(0);
    let to = rows.min(top + height - first);
    if from >= to {
        return Vec::new();
    }
    let cells = |n: i32| u16::try_from(n).unwrap();
    vec![OnScreen {
        tex: TEX.to_owned(),
        at: (1, cells(first - top + from + 1)),
        part: [0, cells(from), 10, cells(to - from)],
    }]
}

#[test]
fn a_formula_is_shown_as_its_picture_in_every_container() {
    for (formula, tex) in [
        ("$$x^2$$\n", "x^2"),
        ("$$\nx^2\n= y\n$$\n", "x^2 = y"),
        ("```math\nx^2\n= y\n```\n", "x^2 = y"),
    ] {
        for (first, others, shown) in [
            ("", "", ""),
            ("- ", "  ", "•"),
            ("> ", "> ", "│"),
            ("- > ", "  > ", "• │"),
            ("[^1]: ", "    ", ""),
        ] {
            let written = formula.lines().enumerate();
            let written: String = written
                .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
                .collect();
            let text = format!("above[^1]\n\n{written}\nbelow\n");
            let mut v = pictured(&text, (60, 20), &Pictures::of([(tex, (10, 3))]));
            let col = 1 + u16::try_from(first.chars().count()).unwrap();
            let col = if first.starts_with('[') { 1 } else { col };
            let picture = whole(tex, (col, 3), (10, 3));
            assert_eq!(pictures_on(&mut v.view), [picture], "{text}");
            let rows = rows(&mut v.view);
            assert_eq!(rows[2], shown, "{text}");
            for row in &rows[3..5] {
                let bars = row.trim_start();
                let bar = if first.contains('>') { "│" } else { "" };
                assert_eq!(bars, bar, "{text}: {rows:#?}");
            }
            assert_eq!(rows[5..7], ["", "below"], "{text}");
        }
    }
}

#[test]
fn pictures_of_any_size_stand_one_below_the_other() {
    let pictures = Pictures::of([("a", (1, 1)), ("b", (1, 4)), ("c", (38, 1)), ("d", (12, 2))]);
    let text = "$$a$$\n\n$$b$$\n\n$$c$$\n\n$$none$$\n\n```math\nd\n```\n";
    let mut v = pictured(text, (40, 30), &pictures);
    let expected = [
        whole("a", (1, 1), (1, 1)),
        whole("b", (1, 3), (1, 4)),
        whole("c", (1, 8), (38, 1)),
        whole("d", (1, 12), (12, 2)),
    ];
    assert_eq!(pictures_on(&mut v.view), expected);
    assert_eq!(rows(&mut v.view)[9], "$$none$$", "without a picture");
}

/// The size alone makes the room; another size makes another.
#[test]
fn a_picture_that_comes_and_one_that_changes_are_shown_at_the_next_turn() {
    let pictures = Pictures::default();
    let text = "above\n\n$$x^2$$\n\nbelow\n";
    let mut v = pictured(text, (40, 20), &pictures);
    let view = &mut v.view;
    assert_eq!(rows(view)[..5], ["above", "", "$$x^2$$", "", "below"]);
    pictures.put_size(TEX, (10, 3));
    pictures.size(view.session_mut());
    settle(view);
    let room = ["above", "", "", "", "", "", "below"];
    assert_eq!(rows(view)[..7], room, "its size");
    assert_eq!(pictures_on(view), []);
    pictures.put(TEX, (10, 3));
    pictures.size(view.session_mut());
    settle(view);
    assert_eq!(rows(view)[..7], room);
    assert_eq!(pictures_on(view), [whole(TEX, (1, 3), (10, 3))]);
    pictures.put(TEX, (6, 1));
    pictures.size(view.session_mut());
    settle(view);
    assert_eq!(rows(view)[..5], ["above", "", "", "", "below"]);
    assert_eq!(pictures_on(view), [whole(TEX, (1, 3), (6, 1))]);
}

#[test]
fn as_written_and_with_nothing_drawn_the_formula_is_its_source() {
    let text = "above\n\n$$x^2$$\n\nbelow\n";
    let mut v = pictured(text, (40, 20), &Pictures::of([(TEX, (10, 3))]));
    let view = &mut v.view;
    let picture = [whole(TEX, (1, 3), (10, 3))];
    let source = ["above", "", "$$x^2$$", "", "below"];
    for _ in 0..2 {
        assert_eq!(pictures_on(view), picture);
        key(view, "=");
        settle(view);
        assert_eq!(pictures_on(view), [], "as written");
        assert_eq!(rows(view)[..5], source, "as written");
        key(view, "=");
        settle(view);
        assert_eq!(pictures_on(view), picture);
        set_draw(view, false);
        assert_eq!(pictures_on(view), [], "view.draw");
        assert_eq!(rows(view)[..5], source, "view.draw");
        set_draw(view, true);
        settle(view);
    }
}

/// Row by row from the top of the document to its end and back, with the
/// picture whole, half out at either edge, and, on the small screen, higher
/// than that.
#[test]
fn scrolled_by_a_row_the_first_row_is_the_right_row_of_the_picture() {
    // Ten lines and their blanks are above it.
    let text = format!("{}$$x^2$$\n\n{}", lines(10), lines(20));
    for height in [5, 14] {
        let pictures = Pictures::of([(TEX, (10, 7))]);
        let mut v = pictured(&text, (40, height + 2), &pictures);
        let view = &mut v.view;
        // Its seven rows have a blank one under them.
        let last = 20 + 7 + 1 + 39 - u64::from(height);
        for wanted in (0..=last).chain((0..last).rev()) {
            scroll_to(view, wanted);
            let what = format!("{wanted} at the top of {height}");
            assert_eq!(top(view), wanted, "{what}");
            let wanted = i32::try_from(wanted).unwrap();
            let expected = in_view(20, 7, wanted, height.into());
            assert_eq!(pictures_on(view), expected, "{what}");
        }
    }
}

/// The keys of the reader, from the first row to the last and back.
#[test]
fn j_and_k_go_over_a_picture_a_row_at_a_time() {
    let text = "above\n\n$$x^2$$\n\nbelow\n";
    // Everything is on the screen, or no more than four rows.
    for height in [4, 20] {
        for on in [false, true] {
            let mut v = pictured(text, (40, height + 2), &Pictures::of([(TEX, (10, 6))]));
            let view = &mut v.view;
            ok(view, "view.column", json!({"enabled": on}));
            let last = 2 + 6 + 1;
            for (motion, on_row) in [
                ("j", (1..=last).collect::<Vec<_>>()),
                ("k", (0..last).rev().collect()),
            ] {
                for at in on_row {
                    let what = format!("{motion} to {at}, {height} rows, the cursor mode {on}");
                    key(view, motion);
                    assert_eq!(index(view), at, "{what}");
                    let top = i32::try_from(top(view)).unwrap();
                    let expected = in_view(2, 6, top, height.into());
                    assert_eq!(pictures_on(view), expected, "{what}");
                }
            }
        }
    }
}

/// With text above that has other rows at the other width, the cursor on the
/// picture and under it.
#[test]
fn a_resize_there_and_back_keeps_the_first_row() {
    let long = "words that wrap where the window is narrow ".repeat(4);
    let text = format!("{long}\n\n{long}\n\n$$x^2$$\n\n{}", lines(30));
    for on in [false, true] {
        for hidden in 0..7u16 {
            for under in [false, true] {
                // The cursor keeps two rows from the edge.
                if !under && hidden > 4 {
                    continue;
                }
                let mut v = pictured(&text, (80, 16), &Pictures::of([(TEX, (10, 7))]));
                let view = &mut v.view;
                ok(view, "view.column", json!({"enabled": on}));
                goto(view, json!({"target": "line", "value": 5}));
                let first = index(view);
                scroll_to(view, first + u64::from(hidden));
                while !under && index(view) > first + 6 {
                    key(view, "k");
                }
                let part = [0, hidden, 10, 7 - hidden];
                let at = (1, 1);
                let picture = [OnScreen {
                    tex: TEX.into(),
                    at,
                    part,
                }];
                let what = format!("{hidden} rows out, under it: {under}, {on}");
                assert_eq!(pictures_on(view), picture, "{what}: the premise");
                let (first, cursor) = (top(view), index(view));
                for (width, height) in [(30, 16), (30, 30), (80, 12)] {
                    resize(view, width, height);
                    settle(view);
                    if height == 16 {
                        let shown = pictures_on(view);
                        assert_eq!(shown, picture, "{what}: {width}");
                    }
                    resize(view, 80, 16);
                    settle(view);
                    let what = format!("{what}: {width} by {height} and back");
                    assert_eq!(pictures_on(view), picture, "{what}");
                    assert_eq!(top(view), first, "{what}");
                    // On a lower screen it may have had to go up.
                    if height >= 16 {
                        assert_eq!(index(view), cursor, "{what}");
                    }
                }
            }
        }
    }
}

/// As every line does, one that is wider than the window is scrolled
/// sideways and one that is not stays.
#[test]
fn a_picture_wider_than_the_window_is_cut_at_the_left_when_scrolled_sideways() {
    let code = "0123456789".repeat(12);
    let text = format!("```text\n{code}\n```\n\n$$wide$$\n\n> $$wide$$\n\n$$x^2$$\n");
    let mut v = pictured(
        &text,
        (40, 30),
        &Pictures::of([("wide", (60, 2)), (TEX, (10, 2))]),
    );
    let view = &mut v.view;
    ok(view, "view.wrap", json!({"enabled": false}));
    // Under the three rows of the frame and a blank one, from 1.
    let part = |at, part| OnScreen {
        tex: "wide".into(),
        at,
        part,
    };
    let narrow = whole(TEX, (1, 11), (10, 2));
    for (offset, top, quoted) in [
        (0, part((1, 5), [0, 0, 39, 2]), part((3, 8), [0, 0, 37, 2])),
        (1, part((0, 5), [0, 0, 40, 2]), part((2, 8), [0, 0, 38, 2])),
        (7, part((0, 5), [6, 0, 40, 2]), part((0, 8), [4, 0, 40, 2])),
        (
            22,
            part((0, 5), [21, 0, 39, 2]),
            part((0, 8), [19, 0, 40, 2]),
        ),
        (0, part((1, 5), [0, 0, 39, 2]), part((3, 8), [0, 0, 37, 2])),
    ] {
        ok(view, "view.hscroll", json!({"offset": offset}));
        assert_eq!(info(view)["hscroll"], offset, "the premise");
        let expected = [top, quoted, narrow.clone()];
        assert_eq!(pictures_on(view), expected, "scrolled by {offset}");
    }
}

#[test]
fn a_pane_beside_the_document_moves_its_pictures() {
    let text = "# One\n\n$$x^2$$\n\nbelow\n";
    let mut v = pictured(text, (80, 20), &Pictures::of([(TEX, (10, 3))]));
    let view = &mut v.view;
    ok(view, "pane.toggle", json!({"name": "toc"}));
    settle(view);
    let rows = rows(view);
    let under = rows.iter().rev().find_map(|row| row.strip_suffix("below"));
    let right = under.unwrap_or_else(|| panic!("{rows:#?}"));
    let col = u16::try_from(right.chars().count()).unwrap();
    assert_eq!(pictures_on(view), [whole(TEX, (col + 1, 3), (10, 3))]);
}

/// The motions that go by blocks and lines, a mark and the way back.
#[test]
fn a_jump_to_a_formula_is_to_the_first_row_of_its_room() {
    let text = format!("{}$$\nx^2\n$$\n\n{}", lines(10), lines(30));
    let path = |v: &Viewer| v.path.to_str().unwrap().to_owned();
    let mut v = pictured(&text, (40, 14), &Pictures::of([(TEX, (10, 5))]));
    let path = path(&v);
    let view = &mut v.view;
    let to = |view: &mut EventLoop, what: &str| {
        assert_eq!(index(view), 20, "{what}");
        assert!((21..=23).contains(&cursor(view)), "{what}");
    };
    for line in 21..=23 {
        ok(view, "nav.goto", json!({"path": path, "line": 1}));
        goto(view, json!({"target": "line", "value": line}));
        to(view, "view.goto line");
        ok(view, "nav.goto", json!({"path": path, "line": 1}));
        ok(view, "nav.goto", json!({"path": path, "line": line}));
        to(view, "nav.goto");
        ok(view, "nav.goto", json!({"path": path, "line": 1}));
        ok(view, "nav.back", json!({}));
        to(view, "nav.back");
    }
    for (from, direction) in [(19, "next"), (25, "prev")] {
        ok(view, "view.cursor", json!({"line": from}));
        goto(view, json!({"target": "block", "direction": direction}));
        to(view, direction);
        assert_eq!(top(view), 20, "at the top of the screen");
        assert_eq!(pictures_on(view), in_view(20, 5, 20, 12));
    }
    ok(view, "mark.set", json!({"name": "a"}));
    goto(view, json!({"target": "block", "direction": "next"}));
    assert_eq!(cursor(view), 25, "the next block is under all of the room");
    ok(view, "mark.jump", json!({"name": "a"}));
    to(view, "a mark");
    ok(view, "view.column", json!({"enabled": true}));
    for at in 21..=24 {
        goto(view, json!({"target": "row", "direction": "next"}));
        assert_eq!(index(view), at, "a row");
    }
}

/// The labels are those of the links round it, on their rows.
#[test]
fn the_hints_leave_a_picture_as_it_is() {
    let text = "[one](other.md)\n\n$$x^2$$\n\n[two](third.md)\n";
    let mut v = pictured(text, (40, 14), &Pictures::of([(TEX, (10, 3))]));
    let view = &mut v.view;
    let before = pictures_on(view);
    assert_eq!(before, [whole(TEX, (1, 3), (10, 3))]);
    let shown = ok(view, "hints.show", json!({}));
    let labels = shown["labels"]
        .as_array()
        .unwrap_or_else(|| panic!("{shown}"));
    assert_eq!(labels.len(), 2, "{shown}");
    assert_eq!(pictures_on(view), before);
    let rows = rows(view);
    assert_eq!(rows[1..6], ["", "", "", "", ""]);
}
