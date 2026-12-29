//! An image on the virtual client, where no picture is drawn: it says
//! `[image: alt]`, and only the alt text is the document's.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use pathlamp_tui::Viewing;
use pathlamp_tui::mouse::source_offset;
use serde_json::{Value, json};

const W: u16 = 40;
const H: u16 = 12;

/// The image's `![` is at offset 4, its alt text at 6 to 9.
const SENTENCE: &str = "see ![abc](other.md) now\n";

fn view_of(text: &str) -> (EventLoop, tempfile::TempDir) {
    selecting(text, "doc.md", W, H)
}

/// The rows of the document that show something.
fn rows(view: &mut EventLoop) -> Vec<String> {
    let lines = screen(view);
    lines[1..lines.len() - 1]
        .iter()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// The source offset of each cell of the first document row, as far as `to`.
fn offsets(view: &mut EventLoop, to: u16) -> Vec<Option<usize>> {
    (1..=to)
        .map(|x| source_offset(view.view_mut(), x, 2))
        .collect()
}

fn search(view: &mut EventLoop, pattern: &str) {
    ok(view, "keys.feed", json!({"keys": "/"}));
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": pattern}),
    );
    ok(view, "keys.feed", json!({"keys": "enter"}));
}

fn cursor(view: &mut EventLoop) -> Value {
    ok(view, "view.cursor", json!({}))
}

#[test]
fn an_image_says_that_it_is_one() {
    let (mut view, _tmp) = view_of("see ![abc](other.md) now\n\n- ![](other.md)\n");
    assert_eq!(rows(&mut view), ["see [image: abc] now", "• [image]"]);
}

#[test]
fn only_the_alt_text_has_a_source() {
    let (mut view, _tmp) = view_of(SENTENCE);
    let mut want: Vec<Option<usize>> = (0..4).map(Some).collect();
    want.extend([None; 8]);
    want.extend([Some(6), Some(7), Some(8), None]);
    want.extend((20..24).map(Some));
    assert_eq!(offsets(&mut view, 20), want);
}

#[test]
fn a_match_in_the_alt_text_is_marked_on_it_alone() {
    let (mut view, _tmp) = view_of("x\n\nsee ![abc](other.md) now\n");
    search(&mut view, "abc");
    // Row 4: a blank line is between the paragraphs.
    assert_eq!(highlight(&view, W, H), [(13, 4), (14, 4), (15, 4)]);
}

#[test]
fn what_is_added_is_not_found() {
    let (mut view, _tmp) = view_of("x\n\nsee ![abc](other.md) now\n");
    search(&mut view, "image");
    assert!(rows(&mut view).contains(&"see [image: abc] now".to_owned()));
    // The last row of the document area is left to the message.
    let marked: Vec<_> = highlight(&view, W, H)
        .into_iter()
        .filter(|&(_, row)| row < H - 1)
        .collect();
    assert_eq!(marked, []);
}

#[test]
fn a_drag_over_all_of_an_image_selects_its_alt_text() {
    let (mut view, _tmp) = view_of(SENTENCE);
    // From the `[` to the `]`.
    drag(&mut view, (5, 2), (16, 2));
    assert_eq!(sel_range(&mut view), Some((6, 9)));
    assert_eq!(selected(&mut view).as_deref(), Some("abc"));
    ok(&mut view, "sel.yank", json!({"target": "selection"}));
    assert_eq!(copied(), ["abc"]);
}

#[test]
fn a_drag_into_an_image_starts_at_the_alt_text() {
    let (mut view, _tmp) = view_of(SENTENCE);
    // From a letter of the alt text to the `w` of `now`, over the `]`.
    drag(&mut view, (14, 2), (20, 2));
    assert_eq!(rows(&mut view), ["see [image: abc] now"]);
    assert_eq!(selected(&mut view).as_deref(), Some("bc](other.md) now"));
}

#[test]
fn the_column_cursor_stands_on_the_alt_text_and_never_on_what_is_added() {
    let (mut view, _tmp) = view_of(SENTENCE);
    ok(&mut view, "view.column", json!({"enabled": true}));
    let mut stood = Vec::new();
    for col in 1..=24 {
        ok(&mut view, "view.cursor", json!({"line": 1, "col": col}));
        let lit = highlight(&view, W, H);
        assert_eq!(lit.len(), 1, "column {col}: {lit:?}");
        stood.push(lit[0].0);
    }
    assert!(
        stood.iter().all(|x| !(5..=12).contains(x) && *x != 16),
        "{stood:?}"
    );
    // The columns of `abc`, counted from 1.
    assert_eq!(stood[6..9], [13, 14, 15]);
}

#[test]
fn a_line_that_is_only_an_image_without_alt_text_has_the_cursor() {
    let (mut view, _tmp) = view_of("x\n\n![](other.md)\n\ny\n");
    let mut lines = vec![cursor(&mut view)["line"].clone()];
    for _ in 0..4 {
        ok(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": 1}),
        );
        lines.push(cursor(&mut view)["line"].clone());
    }
    assert!(rows(&mut view).contains(&"[image]".to_owned()));
    assert_eq!(lines, [1, 2, 3, 4, 5]);
}
