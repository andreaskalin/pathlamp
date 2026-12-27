//! A selection that touches a drawing covers the whole source of its block
//! (markdown 6, mermaid-copy): what `sel.get` returns, what is copied and
//! what is painted, with the selection made by commands and keys. The mouse
//! is in `drawn_copy_mouse.rs`.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{copied, sel_range, selected, set};
use serde_json::json;

const MODES: [&str; 2] = ["char", "line"];

/// `range` as a selection by `mode` has it.
fn by(mode: &str, text: &str, range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    if mode == "line" {
        whole_lines(text, range)
    } else {
        range
    }
}

/// The gantt chart has a blank row, and all of them lead to the block.
#[test]
fn on_any_row_of_a_drawing_a_selection_is_its_block() {
    for source in [AB, GANTT] {
        let text = format!("above one\n\n{}\nbelow\n", fenced(source));
        let mut v = copying(&text);
        let expected = blocks(&text)[0].clone();
        assert_eq!(text[expected.clone()], block(source));
        let rows = rows_to_stand_on(&mut v, 0);
        assert!(rows.end - rows.start > 5, "{rows:?}");
        for mode in MODES {
            put(&mut v, (4, 1));
            for at in rows.clone() {
                assert_eq!(row(&mut v), at);
                ok(&mut v.view, "sel.start", json!({"mode": mode}));
                let expected = by(mode, &text, expected.clone());
                assert_selected(&mut v, &text, expected, &format!("{mode}, row {at}"));
                assert_eq!(row(&mut v), at, "the cursor stays");
                ok(&mut v.view, "sel.clear", json!({}));
                down(&mut v);
            }
            put(&mut v, (4, 1));
            ok(&mut v.view, "sel.start", json!({"mode": mode}));
            assert_copies_it(&mut v, mode);
        }
        let block = block(source);
        assert!(copied().ends_with(&[block.clone(), format!("{block}\n")]));
    }
}

/// The two ends, a selection by characters of them, and one by lines.
type Case = ((usize, usize), (usize, usize), String, String);

/// Every place the ends can have in [`two`], in both orders.
fn cases() -> Vec<Case> {
    let (ab, cd) = (block(AB), block(CD));
    let (above, on_ab, between, on_cd, below) = ((1, 7), (4, 1), (8, 4), (11, 1), (15, 5));
    let lines = "between two\n";
    let forward = [
        (
            above,
            on_ab,
            format!("one\n\n{ab}"),
            format!("above one\n\n{ab}\n"),
        ),
        (
            above,
            between,
            format!("one\n\n{ab}\n\nbetw"),
            format!("above one\n\n{ab}\n\n{lines}"),
        ),
        (
            on_ab,
            between,
            format!("{ab}\n\nbetw"),
            format!("{ab}\n\n{lines}"),
        ),
        (
            on_ab,
            on_cd,
            format!("{ab}\n\n{lines}\n{cd}"),
            format!("{ab}\n\n{lines}\n{cd}\n"),
        ),
        (
            above,
            on_cd,
            format!("one\n\n{ab}\n\n{lines}\n{cd}"),
            format!("above one\n\n{ab}\n\n{lines}\n{cd}\n"),
        ),
        (
            on_cd,
            below,
            format!("{cd}\n\nbelow"),
            format!("{cd}\n\nbelow three\n"),
        ),
    ];
    let backward = forward
        .clone()
        .map(|(anchor, free, chars, rows)| (free, anchor, chars, rows));
    forward.into_iter().chain(backward).collect()
}

#[test]
fn from_the_text_into_a_drawing_it_is_that_text_and_the_whole_block() {
    let text = two();
    let mut v = copying(&text);
    for (anchor, free, chars, rows) in cases() {
        for (mode, expected) in [("char", chars), ("line", rows)] {
            let what = format!("{mode}, {anchor:?} to {free:?}");
            select(&mut v, mode, anchor, free);
            let start = text.find(&expected).unwrap();
            assert_selected(&mut v, &text, start..start + expected.len(), &what);
            assert_eq!(cursor(&mut v.view), free.0 as u64, "{what}: the cursor");
            assert_copies_it(&mut v, &what);
            assert_eq!(copied().last(), Some(&expected), "{what}");
        }
    }
}

/// Down into the drawing, past it and back, a row at a time: only what is
/// selected is widened, not where the ends are.
#[test]
fn extended_past_a_drawing_and_back_it_is_what_it_was() {
    let text = two();
    let mut v = copying(&text);
    for (mode, anchor) in [("char", (1, 7)), ("line", (1, 7)), ("char", (4, 1))] {
        select(&mut v, mode, anchor, anchor);
        let mut ranges = Vec::new();
        for _ in 0..16 {
            ranges.push(assert_agrees(&mut v, &text, mode));
            assert!(down(&mut v));
        }
        assert!(ranges.contains(&by(
            mode,
            &text,
            match anchor.0 {
                1 => 6..blocks(&text)[0].end,
                _ => blocks(&text)[0].clone(),
            }
        )));
        for range in ranges.into_iter().rev() {
            ok(
                &mut v.view,
                "view.goto",
                json!({"target": "row", "direction": "prev"}),
            );
            assert_selected(&mut v, &text, range, &format!("{mode}, going back"));
        }
    }
}

#[test]
fn the_mode_of_a_selection_on_a_drawing_can_be_changed() {
    let text = two();
    let mut v = copying(&text);
    let ab = blocks(&text)[0].clone();
    select(&mut v, "char", (4, 1), (4, 1));
    assert_selected(&mut v, &text, ab.clone(), "char");
    ok(&mut v.view, "sel.start", json!({"mode": "line"}));
    assert_selected(&mut v, &text, whole_lines(&text, ab.clone()), "line");
    ok(&mut v.view, "sel.start", json!({"mode": "char"}));
    assert_selected(&mut v, &text, ab, "char again");
}

/// A range that has any byte of the block, its fences included.
#[test]
fn a_range_set_in_a_block_that_is_drawn_is_the_whole_block() {
    let text = two();
    let mut v = copying(&text);
    let [ab, cd] = blocks(&text).try_into().unwrap();
    let alpha = text.find("Alpha").unwrap();
    for (set_to, expected) in [
        (ab.start..ab.start + 1, ab.clone()),
        (ab.end - 1..ab.end, ab.clone()),
        (alpha..alpha + 5, ab.clone()),
        (ab.clone(), ab.clone()),
        (ab.start - 1..ab.start + 1, ab.start - 1..ab.end),
        (ab.end - 1..ab.end + 1, ab.start..ab.end + 1),
        (6..alpha, 6..ab.end),
        (alpha..cd.start, ab.start..cd.start),
        (alpha..cd.start + 1, ab.start..cd.end),
        (ab.end..cd.start + 1, ab.end..cd.end),
    ] {
        set(&mut v.view, set_to.start, set_to.end);
        let what = format!("{set_to:?}");
        assert_selected(&mut v, &text, expected, &what);
        assert_copies_it(&mut v, &what);
    }
}

/// `sel.extend` returns the range, and that is the one there is.
#[test]
fn sel_extend_into_a_drawing_answers_with_the_whole_block() {
    let text = two();
    let mut v = copying(&text);
    let ab = blocks(&text)[0].clone();
    set(&mut v.view, 6, 7);
    for (to, expected) in [
        (text.find("Alpha").unwrap(), 6..ab.end),
        (ab.start, 6..ab.end),
        (ab.start - 1, 6..ab.start),
        (8, 6..9),
    ] {
        let said = ok(&mut v.view, "sel.extend", json!({"to": {"offset": to}}));
        let end = |name: &str| said["range"][name]["offset"].as_u64().unwrap();
        assert_eq!(
            (end("start"), end("end")),
            (expected.start as u64, expected.end as u64)
        );
        assert_selected(&mut v, &text, expected, &format!("to {to}"));
    }
}

/// At the very start and the very end of the file, with either line end and
/// either fence.
#[test]
fn a_block_that_is_the_whole_file_is_selected_whole() {
    let lf = fenced(AB);
    for text in [
        lf.clone(),
        block(AB),
        lf.replace('\n', "\r\n"),
        block(AB).replace('\n', "\r\n"),
        lf.replace("```", "~~~"),
        // Code that begins with an empty line.
        lf.replacen('\n', "\n\n", 1),
        // Characters of several bytes, the last of them before the fence.
        lf.replace("[Beta]", "[Bèta 日本]"),
    ] {
        let mut v = copying(&text);
        let whole = blocks(&text)[0].clone();
        assert_eq!(whole, 0..text.trim_end().len());
        for mode in MODES {
            select(&mut v, mode, (2, 1), (2, 1));
            let expected = by(mode, &text, whole.clone());
            assert_selected(
                &mut v,
                &text,
                expected.clone(),
                &format!("{mode}: {text:?}"),
            );
            assert_copies_it(&mut v, mode);
            assert_eq!(copied().last().unwrap(), &text[expected]);
        }
        set(&mut v.view, text.len() / 2, text.len() / 2 + 1);
        assert_selected(&mut v, &text, whole, &format!("set: {text:?}"));
    }
}

/// The bottom of its frame stands for no line of the file.
#[test]
fn a_block_without_a_closing_fence_is_selected_whole() {
    for end in ["", "\n"] {
        let text = format!("above one\n\n```mermaid\n{}{end}", AB.trim_end());
        let mut v = copying(&text);
        let whole = blocks(&text)[0].clone();
        for mode in MODES {
            select(&mut v, mode, (4, 1), (4, 1));
            let expected = by(mode, &text, whole.clone());
            assert_selected(&mut v, &text, expected, &format!("{mode}, {end:?}"));
        }
    }
}

/// Far more text than the viewer has laid out at once.
#[test]
fn a_drawing_far_from_the_screen_is_selected_whole() {
    let far: String = (0..3000).map(|n| format!("paragraph {n}\n\n")).collect();
    let text = format!("{far}{}\n{far}", fenced(AB));
    let mut v = copying(&text);
    let whole = blocks(&text)[0].clone();
    let alpha = text.find("Alpha").unwrap();
    for (from, to, expected) in [
        (alpha, alpha + 1, whole.clone()),
        (3, alpha, 3..whole.end),
        (alpha, text.len() - 5, whole.start..text.len() - 5),
    ] {
        set(&mut v.view, from, to);
        let got = sel_range(&mut v.view);
        assert_eq!(got, Some((expected.start, expected.end)), "{from}..{to}");
        assert_copies_it(&mut v, "far away");
    }
}

/// `y` ends the selection and the mode, on the drawing it was made on.
#[test]
fn with_the_keys_a_drawing_is_copied_and_stays() {
    let text = two();
    let mut v = copying(&text);
    let ab = block(AB);
    for (key_of, expected) in [
        ("v", format!("one\n\n{ab}")),
        ("V", format!("above one\n\n{ab}\n")),
    ] {
        let before = frames(&mut v.view);
        put(&mut v, (1, 7));
        key(&mut v.view, key_of);
        for _ in 0..4 {
            key(&mut v.view, "j");
        }
        key(&mut v.view, "y");
        assert_eq!(copied().last(), Some(&expected), "{key_of}");
        assert_eq!(selected(&mut v.view), None);
        assert_eq!(cursor(&mut v.view), 1, "at the start of the selection");
        assert_eq!(frames(&mut v.view), before);
    }
    // From the drawing down, the start of the selection is in the drawing.
    select(&mut v, "char", (4, 1), (8, 4));
    key(&mut v.view, "y");
    assert_eq!(copied().last(), Some(&format!("{ab}\n\nbetw")));
    let at = cursor(&mut v.view);
    assert!((3..=6).contains(&at), "a line of the block: {at}");
}
