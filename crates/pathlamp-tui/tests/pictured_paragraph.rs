//! A formula on lines of its own in a paragraph is shown as its picture between
//! the rows of the text (markdown 6, formula-in-a-paragraph): where it is on
//! the screen as the document is scrolled and resized, and how the cursor and
//! the motions go over it. The tests give the pictures.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::{Value, json};

const TEX: &str = "x^2";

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

fn join_lines(view: &mut EventLoop, on: bool) {
    let value = json!({"name": "view.join_lines", "value": on});
    ok(view, "config.set", value);
    settle(view);
}

fn paragraphs(count: usize) -> String {
    (0..count).map(|n| format!("line {n}\n\n")).collect()
}

/// `lines` with `first` before the first and `others` before the others.
fn inside(lines: &str, first: &str, others: &str) -> String {
    let lines = lines.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
        .collect()
}

#[test]
fn the_picture_stands_between_the_rows_of_the_text_with_no_blank_row() {
    for (formula, tex) in [
        ("$$x^2$$", "x^2"),
        ("$$\nx^2\n= y\n$$", "x^2 = y"),
        ("$$x^2\n= y$$  ", "x^2 = y"),
    ] {
        for (first, others, shown, col) in [
            ("", "", ["", ""], 0),
            ("- ", "  ", ["• ", "  "], 2),
            ("> ", "> ", ["│ ", "│ "], 2),
            ("- > ", "  > ", ["• │ ", "  │ "], 4),
            ("[^1]: ", "    ", ["", ""], 0),
        ] {
            for join in [true, false] {
                let paragraph = inside(&format!("above\n{formula}\nbelow"), first, others);
                let text = format!("start[^1]\n\n{paragraph}\nend\n");
                let mut v = pictured(&text, (60, 20), &Pictures::of([(tex, (10, 3))]));
                let view = &mut v.view;
                join_lines(view, join);
                let what = format!("{join}: {text:?}");
                assert_eq!(
                    pictures_on(view),
                    [whole(tex, (col + 1, 4), (10, 3))],
                    "{what}"
                );
                let room = shown[1].trim_end();
                let expected = [
                    "start[^1]",
                    "",
                    &format!("{}above", shown[0]),
                    room,
                    room,
                    room,
                    &format!("{}below", shown[1]),
                    "",
                    "end",
                ];
                assert_eq!(rows(view)[..9], expected, "{what}");
            }
        }
    }
}

/// First and last, two with text between and with none, and in the first row
/// of an item, beside its marker.
#[test]
fn a_formula_that_is_first_or_last_and_two_of_them_have_no_empty_row() {
    let pictures = Pictures::of([("a", (10, 2)), ("b", (6, 1))]);
    let (a, b) = ("$$a$$\n", "$$b$$\n");
    for (paragraph, shown, places) in [
        (format!("{a}t\n"), vec!["", "", "t"], vec![("a", 0)]),
        (format!("t\n{a}"), vec!["t", "", ""], vec![("a", 1)]),
        (
            format!("t\n{a}u\n{b}v\n"),
            vec!["t", "", "", "u", "", "v"],
            vec![("a", 1), ("b", 4)],
        ),
        (
            format!("t\n{b}{a}u\n"),
            vec!["t", "", "", "", "u"],
            vec![("b", 1), ("a", 2)],
        ),
        (
            format!("{a}{b}"),
            vec!["", "", ""],
            vec![("a", 0), ("b", 2)],
        ),
        (
            format!("{b}{b}{b}t\n"),
            vec!["", "", "", "t"],
            vec![("b", 0), ("b", 1), ("b", 2)],
        ),
    ] {
        for (first, others, col) in [("", "", 0), ("- ", "  ", 2)] {
            let text = format!("{}\nend\n", inside(&paragraph, first, others));
            let mut v = pictured(&text, (40, 20), &pictures);
            let expected = places.iter().map(|(tex, y)| {
                let size = if *tex == "a" { (10, 2) } else { (6, 1) };
                whole(tex, (col + 1, y + 1), size)
            });
            let expected: Vec<_> = expected.collect();
            assert_eq!(pictures_on(&mut v.view), expected, "{text:?}");
            let mut rows = rows(&mut v.view);
            assert_eq!(rows[0].starts_with('•'), col > 0, "{text:?}");
            rows.iter_mut()
                .for_each(|row| *row = row.trim_start_matches(['•', ' ']).to_owned());
            assert_eq!(rows[..shown.len()], shown, "{text:?}");
            let after = shown.len();
            assert_eq!(rows[after..after + 2], ["", "end"], "{text:?}");
        }
    }
}

/// The size alone makes the room, whichever of the two comes first; the
/// reader's text stays where it is on the screen.
#[test]
fn a_picture_that_comes_makes_its_room_and_leaves_the_reader_where_he_is() {
    for on in [false, true] {
        let pictures = Pictures::default();
        let above = paragraphs(6);
        let text = format!("{above}one\n$$a$$\ntwo\n$$b$$\nthree\n\n{}", paragraphs(20));
        let mut v = pictured(&text, (40, 16), &pictures);
        let view = &mut v.view;
        ok(view, "view.column", json!({"enabled": on}));
        ok(view, "view.cursor", json!({"line": 21}));
        let on_screen = |view: &mut EventLoop| index(view) - top(view);
        let row = on_screen(view);
        assert_eq!(rows(view)[usize::try_from(row).unwrap()], "line 1");
        for (tex, size) in [("b", (6, 5)), ("a", (10, 3))] {
            pictures.put(tex, size);
            pictures.size(view.session_mut());
            settle(view);
            let shown = rows(view);
            let at = usize::try_from(on_screen(view)).unwrap();
            assert_eq!(shown[at], "line 1", "{tex}, {on}: {shown:#?}");
            assert_eq!(on_screen(view), row, "{tex}, {on}");
            let given = pictures_on(view);
            assert!(given.iter().any(|p| p.tex == tex), "{tex}, {on}: {given:?}");
        }
    }
}

/// The document as written, and with `view.draw` off.
#[test]
fn as_written_and_with_nothing_drawn_the_paragraph_is_its_source() {
    let text = "above\n$$x^2$$\nbelow\n";
    let mut v = pictured(text, (40, 20), &Pictures::of([(TEX, (10, 3))]));
    let view = &mut v.view;
    let picture = [whole(TEX, (1, 2), (10, 3))];
    for _ in 0..2 {
        assert_eq!(pictures_on(view), picture);
        key(view, "=");
        settle(view);
        assert_eq!(pictures_on(view), [], "as written");
        assert_eq!(rows(view)[..3], ["above", "$$x^2$$", "below"]);
        key(view, "=");
        settle(view);
        assert_eq!(pictures_on(view), picture);
        set_draw(view, false);
        settle(view);
        assert_eq!(pictures_on(view), [], "view.draw");
        assert_eq!(rows(view)[..2], ["above $$x^2$$ below", ""]);
        set_draw(view, true);
        settle(view);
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

/// Row by row to the end and back: whole, half out at the top and at the
/// bottom, and higher than the screen.
#[test]
fn scrolled_by_a_row_the_first_row_is_the_right_row_of_the_picture() {
    // Ten lines and their blanks, and the text over it, are above it.
    let text = format!(
        "{}above\n$$x^2$$\nbelow\n\n{}",
        paragraphs(10),
        paragraphs(20)
    );
    for height in [5u16, 14] {
        let pictures = Pictures::of([(TEX, (10, 7))]);
        let mut v = pictured(&text, (40, height + 2), &pictures);
        let view = &mut v.view;
        let last = 21 + 7 + 2 + 39 - u64::from(height);
        for wanted in (0..=last).chain((0..last).rev()) {
            while top(view) < wanted {
                key(view, "j");
            }
            while top(view) > wanted {
                key(view, "k");
            }
            let what = format!("{wanted} at the top of {height}");
            assert_eq!(top(view), wanted, "{what}");
            let wanted = i32::try_from(wanted).unwrap();
            let expected = in_view(21, 7, wanted, height.into());
            assert_eq!(pictures_on(view), expected, "{what}");
            let below = usize::try_from(28 - wanted).ok();
            if let Some(row) = below.filter(|row| *row < usize::from(height)) {
                assert_eq!(rows(view)[row], "below", "{what}");
            }
        }
    }
}

/// From the text over it to that under it and back, in either mode.
#[test]
fn j_and_k_go_from_the_text_over_the_picture_a_row_at_a_time() {
    let text = "above\n$$x^2$$\nbelow\n\nend\n";
    for height in [4u16, 20] {
        for on in [false, true] {
            let mut v = pictured(text, (40, height + 2), &Pictures::of([(TEX, (10, 6))]));
            let view = &mut v.view;
            ok(view, "view.column", json!({"enabled": on}));
            for (motion, on_row) in [
                ("j", (1..=9).collect::<Vec<u64>>()),
                ("k", (0..9).rev().collect()),
            ] {
                for at in on_row {
                    let what = format!("{motion} to {at}, {height} rows, the cursor mode {on}");
                    key(view, motion);
                    assert_eq!(index(view), at, "{what}");
                    let line = match at {
                        0 => 1,
                        1..=6 => 2,
                        7 => 3,
                        8 => 4,
                        _ => 5,
                    };
                    if at != 8 {
                        assert_eq!(cursor(view), line, "{what}");
                    }
                    let top = i32::try_from(top(view)).unwrap();
                    let expected = in_view(1, 6, top, height.into());
                    assert_eq!(pictures_on(view), expected, "{what}");
                }
            }
        }
    }
}

/// A line of the formula leads to the first row of the room, one of the text
/// to its row, over it or under it.
#[test]
fn a_jump_to_a_line_is_to_the_row_that_shows_it() {
    let paragraph = "one\ntwo\n$$\nx^2\n$$\nthree\nfour\n";
    let text = format!("{}{paragraph}\n{}", paragraphs(10), paragraphs(30));
    let mut v = pictured(&text, (40, 14), &Pictures::of([(TEX, (10, 5))]));
    let path = v.path.to_str().unwrap().to_owned();
    let view = &mut v.view;
    for on in [false, true] {
        ok(view, "view.column", json!({"enabled": on}));
        for (line, row) in [
            (21, 20),
            (22, 20),
            (23, 21),
            (24, 21),
            (25, 21),
            (26, 26),
            (27, 26),
        ] {
            for from in [1, 60] {
                let what = format!("line {line} from {from}, {on}");
                goto(view, json!({"target": "line", "value": from}));
                goto(view, json!({"target": "line", "value": line}));
                assert_eq!(index(view), row, "{what}");
                goto(view, json!({"target": "line", "value": from}));
                ok(view, "nav.goto", json!({"path": path, "line": line}));
                assert_eq!(index(view), row, "nav.goto: {what}");
            }
        }
    }
}

/// The text over it has other rows at the other width.
#[test]
fn a_resize_there_and_back_keeps_the_rows_on_the_screen() {
    let long = "words that wrap where the window is narrow ".repeat(4);
    let text = format!("{long}\n\n{long}\n$$x^2$$\n{long}\n\n{}", paragraphs(30));
    for on in [false, true] {
        for hidden in 0..5u16 {
            let mut v = pictured(&text, (80, 16), &Pictures::of([(TEX, (10, 7))]));
            let view = &mut v.view;
            ok(view, "view.column", json!({"enabled": on}));
            goto(view, json!({"target": "line", "value": 4}));
            let first = index(view);
            while top(view) < first + u64::from(hidden) {
                key(view, "j");
            }
            while index(view) > first + 6 {
                key(view, "k");
            }
            let picture = [OnScreen {
                tex: TEX.into(),
                at: (1, 1),
                part: [0, hidden, 10, 7 - hidden],
            }];
            let what = format!("{hidden} rows out, {on}");
            assert_eq!(pictures_on(view), picture, "{what}: the premise");
            let at = (top(view), index(view));
            resize(view, 30, 16);
            settle(view);
            assert_eq!(pictures_on(view), picture, "{what}: narrow");
            resize(view, 80, 16);
            settle(view);
            assert_eq!(pictures_on(view), picture, "{what}: and back");
            assert_eq!((top(view), index(view)), at, "{what}: and back");
        }
    }
}
