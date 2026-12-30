//! What selects and copies takes the source of an image whole, as it is
//! written, with the link round it: a selection by characters that has any of
//! it or an end on its picture, one by lines with the lines that it is on, and
//! `Y`. The picture keeps its look; the blank columns beside it show whether it
//! is selected.

use std::ops::Range;

use pathlamp_tui::EventLoop;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

use crate::draw_common::*;
use crate::image_common::*;
use crate::inside;
use crate::mouse_select_common::{copied, drag, highlighted, motion, release, sel_range, set};

/// 10 by 3 cells.
fn green() -> [(&'static str, Vec<u8>); 1] {
    [("green.png", image("green.png", (100, 60)))]
}

fn shown(text: &str) -> Viewer {
    let mut v = showing(text, &green(), (60, 30));
    assert_eq!(
        files_on(&mut v.view),
        ["green.png"],
        "the premise: {text:?}"
    );
    v
}

const IMAGES: [&str; 3] = [
    "![an *image*](green.png \"title\")",
    "[![a](green.png)](other.md)",
    "[ ![a](green.png) ](https://e.test)",
];

/// Each with the image, which is in it once: between two rows of a text, in
/// every container, alone, and with the line ends of either kind.
fn texts() -> Vec<(String, Range<usize>)> {
    let mut texts = Vec::new();
    for image in IMAGES {
        let one = format!("one above\n{image}\nbelow two");
        for text in [
            format!("{one}\n"),
            one.replace('\n', "\r\n"),
            inside(&one, "- ", "  "),
            inside(&one, "> ", "> "),
            inside(&one, "- > ", "  > "),
            format!("start[^1]\n\n{}", inside(&one, "[^1]: ", "    ")),
            format!("above\n\n{image}\n\nbelow\n"),
        ] {
            let source = place(&text, image);
            texts.push((text, source));
        }
    }
    texts
}

/// The source of `needle`, which is in `text` once.
fn place(text: &str, needle: &str) -> Range<usize> {
    let at = text.find(needle).unwrap();
    at..at + needle.len()
}

/// `range` out to whole lines of `text`, the last line's end included.
fn whole_lines(text: &str, range: &Range<usize>) -> Range<usize> {
    let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[range.end..].find('\n');
    start..end.map_or(text.len(), |at| range.end + at + 1)
}

/// The line and the column, from 1, of the offset `at` of `text`.
fn line_and_col(text: &str, at: usize) -> (usize, usize) {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    (text[..at].matches('\n').count() + 1, at - start + 1)
}

/// The cursor mode's cursor at the offset `at` of `text`.
fn stand(v: &mut Viewer, text: &str, at: usize) {
    ok(&mut v.view, "view.column", json!({"enabled": true}));
    let (line, col) = line_and_col(text, at);
    ok(
        &mut v.view,
        "view.cursor",
        json!({"line": line, "col": col}),
    );
}

fn down(view: &mut EventLoop) {
    let row = json!({"target": "row", "direction": "next"});
    ok(view, "view.goto", row);
}

fn index(view: &mut EventLoop) -> u64 {
    let at = ok(view, "view.cursor", json!({}));
    at["index"].as_u64().unwrap()
}

/// The rows of the screen the picture is on, 1-based, and the columns beside it.
fn edges(view: &mut EventLoop) -> (Range<u16>, [u16; 2]) {
    let shown = images_on(view).remove(0);
    let first = shown.at.1 + 1;
    (
        first..first + shown.part[3],
        [shown.at.0, shown.at.0 + shown.part[2] + 1],
    )
}

/// Checks that `range` is selected and is what is copied, and that the blank
/// columns beside the picture are painted if it has the image at `source`, and
/// else not. The cursor is seen on them too, so its row is not looked at.
#[track_caller]
fn assert_selected(
    v: &mut Viewer,
    text: &str,
    source: &Range<usize>,
    range: &Range<usize>,
    what: &str,
) {
    let copies = text[range.clone()].to_owned();
    assert_copies(v, text, source, range, &copies, what);
}

/// [`assert_selected`], where `y` copies `copies`.
fn assert_copies(
    v: &mut Viewer,
    text: &str,
    source: &Range<usize>,
    range: &Range<usize>,
    copies: &str,
    what: &str,
) {
    let view = &mut v.view;
    let got = sel_range(view).map(|(start, end)| start..end);
    let of = |range: &Range<usize>| text[range.clone()].to_owned();
    assert_eq!(got.as_ref().map(of), Some(of(range)), "{what}: {text:?}");
    assert_eq!(got.as_ref(), Some(range), "{what}: {text:?}");
    let has_it = range.start <= source.start && source.end <= range.end;
    let (rows, cols) = edges(view);
    let cursor = index(view) - top(view) + 2;
    for row in rows.filter(|row| u64::from(*row) != cursor) {
        for col in cols {
            let painted = highlighted(view, (col, row));
            assert_eq!(painted, has_it, "{what}: ({col}, {row}): {text:?}");
        }
    }
    assert_eq!(files_on(view), ["green.png"], "{what}: {text:?}");
    // Which ends the selection.
    ok(view, "sel.yank", json!({"target": "selection"}));
    assert_eq!(
        copied().last().map(String::as_str),
        Some(copies),
        "{what}: {text:?}"
    );
}

#[test]
fn from_any_row_of_its_picture_a_selection_is_the_image_and_by_lines_its_lines() {
    for (text, source) in texts() {
        let mut v = shown(&text);
        let lines = whole_lines(&text, &source);
        for n in 0..3 {
            stand(&mut v, &text, source.start);
            let first = index(&mut v.view);
            (0..n).for_each(|_| down(&mut v.view));
            assert_eq!(index(&mut v.view), first + n, "the premise: {text:?}");
            for (mode, range) in [("char", &source), ("line", &lines)] {
                ok(&mut v.view, "sel.start", json!({"mode": mode}));
                let what = format!("{mode}, row {n}");
                assert_selected(&mut v, &text, &source, range, &what);
                ok(&mut v.view, "sel.clear", json!({}));
            }
            key(&mut v.view, "Y");
            let line = text[lines.clone()].trim_end();
            assert_eq!(copied().last().unwrap(), line, "row {n}: {text:?}");
        }
    }
}

#[test]
fn the_line_of_the_text_beside_it_is_copied_without_it() {
    for (text, _) in texts() {
        let mut v = shown(&text);
        for word in ["above", "below"] {
            let at = place(&text, word);
            stand(&mut v, &text, at.start);
            key(&mut v.view, "Y");
            let line = text[whole_lines(&text, &at)].trim_end();
            assert_eq!(copied().last().unwrap(), line, "{word}: {text:?}");
        }
    }
}

#[test]
fn from_the_text_beside_it_a_selection_takes_it_whole() {
    for (text, source) in texts() {
        let mut v = shown(&text);
        let (above, below) = (place(&text, "above"), place(&text, "below"));
        for (at, range) in [
            (above.start, above.start..source.end),
            (below.end - 1, source.start..below.end),
        ] {
            let lines = whole_lines(&text, &range);
            for (mode, range) in [("char", &range), ("line", &lines)] {
                for (anchor, free) in [(at, source.start), (source.start, at)] {
                    ok(&mut v.view, "sel.clear", json!({}));
                    stand(&mut v, &text, anchor);
                    ok(&mut v.view, "sel.start", json!({"mode": mode}));
                    stand(&mut v, &text, free);
                    let what = format!("{mode}, {anchor} to {free}");
                    assert_selected(&mut v, &text, &source, range, &what);
                }
            }
        }
    }
}

/// Set to the character, by a script.
#[test]
fn a_range_that_touches_it_has_all_of_it_and_one_beside_it_none() {
    for (text, source) in texts() {
        let mut v = shown(&text);
        let (above, below) = (place(&text, "above"), place(&text, "below"));
        for (range, right) in [
            (above.clone(), above.clone()),
            (above.start..source.start, above.start..source.start),
            (source.end..below.end, source.end..below.end),
            (below.clone(), below.clone()),
            (above.start..source.start + 1, above.start..source.end),
            (source.end - 1..below.end, source.start..below.end),
            (source.start + 4..source.start + 5, source.clone()),
        ] {
            set(&mut v.view, range.start, range.end);
            let what = format!("{range:?}");
            assert_selected(&mut v, &text, &source, &right, &what);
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

/// In the blank columns beside it, which are of no link.
#[test]
fn a_double_and_a_triple_click_beside_it_select_it() {
    let text = "one above\n![a](green.png)\nbelow two\n";
    let source = place(text, "![a](green.png)");
    let mut v = shown(text);
    let (rows, cols) = edges(&mut v.view);
    for row in rows {
        for col in cols {
            for count in [2, 3] {
                clicks(&mut v, (col, row), count);
                let what = format!("{count} clicks at ({col}, {row})");
                // Three clicks take the whole line, its end included.
                let end = if count == 3 { "\n" } else { "" };
                let copies = format!("{}{end}", &text[source.clone()]);
                assert_copies(&mut v, text, &source, &source, &copies, &what);
                ok(&mut v.view, "sel.clear", json!({}));
            }
        }
    }
}

/// Which is no click on its link.
#[test]
fn a_drag_on_it_and_to_it_takes_it_whole() {
    for image in ["![a](green.png)", "[![a](green.png)](other.md)"] {
        let text = format!("one above\n{image}\nbelow two\n");
        let source = place(&text, image);
        let mut v = shown(&text);
        let (above, below) = (place(&text, "above"), place(&text, "below"));
        let over = cell_of(&mut v.view, "above", 0);
        let under = cell_of(&mut v.view, "below", 4);
        for at in [(1, 3), (2, 3), (6, 4), (11, 5), (12, 5)] {
            for (from, to, range) in [
                (over, at, above.start..source.end),
                (at, under, source.start..below.end),
            ] {
                for (from, to) in [(from, to), (to, from)] {
                    let what = format!("{from:?} to {to:?}");
                    motion(&mut v.view, from, to);
                    assert_selected(&mut v, &text, &source, &range, &what);
                    release(&mut v.view, from, to);
                    assert_selected(&mut v, &text, &source, &range, &what);
                    ok(&mut v.view, "sel.clear", json!({}));
                }
            }
        }
        for (from, to) in [((3, 3), (8, 3)), ((8, 5), (3, 3)), ((1, 4), (12, 4))] {
            drag(&mut v.view, from, to);
            let what = format!("on it, {from:?} to {to:?}");
            assert_selected(&mut v, &text, &source, &source, &what);
            ok(&mut v.view, "sel.clear", json!({}));
        }
        assert_eq!(current(&mut v.view), "doc.md");
    }
}

/// Off the screen it is text, of which a part is selected as of any.
#[test]
fn as_text_it_is_selected_as_text() {
    let text = "one\n\n![some words](green.png)\n";
    let mut v = shown(text);
    let word = place(text, "words");
    set(&mut v.view, word.start, word.end);
    let whole = sel_range(&mut v.view).unwrap();
    assert_eq!(&text[whole.0..whole.1], "![some words](green.png)");
    set_images(&mut v.view, false);
    settle(&mut v.view);
    let part = sel_range(&mut v.view).unwrap();
    assert_eq!(&text[part.0..part.1], "words");
}
