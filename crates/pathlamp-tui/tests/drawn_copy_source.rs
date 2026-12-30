//! What copying a drawing leaves as it is (markdown 6, mermaid-copy): a
//! diagram shown as its source is selected as any code block, and a
//! selection that touches no drawing is not widened to one.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{copied, drag, sel_range, set};
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

/// Not a diagram that can be drawn, with [`AB`]'s second line.
const BROKEN: &str = "flowchart LR\n    a[Alpha] --> b[Beta]\n  ((c\n";

/// A viewer that shows a diagram as its source, and why.
fn shown_as_source() -> Vec<(&'static str, String, Viewer)> {
    let text = |source: &str| format!("above one\n\n{}\nbelow\n", fenced(source));
    let not_yet = Setup {
        open: false,
        ..Setup::default()
    };
    let off = Setup {
        draw: false,
        ..Setup::default()
    };
    let mut written = copying(&text(AB));
    ok(&mut written.view, "view.format", json!({}));
    vec![
        ("not drawn yet", text(AB), copying_with(&text(AB), not_yet)),
        ("cannot be drawn", text(BROKEN), copying(&text(BROKEN))),
        ("view.draw off", text(AB), copying_with(&text(AB), off)),
        ("as it is written", text(AB), written),
    ]
}

#[test]
fn a_diagram_shown_as_its_source_is_copied_as_code() {
    for (why, text, mut v) in shown_as_source() {
        let v = &mut v;
        let alpha = text.find("Alpha").unwrap();
        let line = "    a[Alpha] --> b[Beta]";

        set(&mut v.view, alpha, alpha + 5);
        assert_eq!(sel_range(&mut v.view), Some((alpha, alpha + 5)), "{why}");
        assert_copies_it(v, why);

        select(v, "char", (4, 1), (5, 6));
        assert_copies_it(v, why);
        let first = text.lines().nth(3).unwrap();
        assert_eq!(copied().pop().unwrap(), format!("{first}\n    a["), "{why}");

        select(v, "line", (5, 6), (5, 6));
        assert_copies_it(v, why);
        assert_eq!(copied().pop().unwrap(), format!("{line}\n"), "{why}");

        ok(&mut v.view, "view.cursor", json!({"line": 5}));
        ok(&mut v.view, "sel.yank", json!({"target": "line"}));
        assert_eq!(copied().pop().unwrap(), line, "{why}");

        let (col, row) = cell_of(&mut v.view, "Alpha", 0);
        drag(&mut v.view, (col + 1, row), (col + 3, row));
        key(&mut v.view, "y");
        assert_eq!(copied().pop().unwrap(), "lph", "{why}");

        // Three clicks take the whole line, its end included.
        let whole = format!("{line}\n");
        for (count, expected) in [(2, "Alpha"), (3, whole.as_str())] {
            v.view
                .front_end_mut()
                .advance_clock(MULTI_CLICK_INTERVAL * 2);
            for _ in 0..count {
                click(&mut v.view, col, row);
            }
            key(&mut v.view, "y");
            assert_eq!(copied().pop().unwrap(), expected, "{why}");
        }
    }
}

/// Beside one that is drawn: each is taken for what it is shown as.
#[test]
fn a_block_that_cannot_be_drawn_is_code_beside_one_that_is_drawn() {
    let text = format!("{}\n{}\nend\n", fenced(BROKEN), fenced(CD));
    let mut v = copying(&text);
    let alpha = text.find("Alpha").unwrap();
    set(&mut v.view, alpha, alpha + 5);
    assert_eq!(sel_range(&mut v.view), Some((alpha, alpha + 5)));
    let second = blocks(&text)[1].clone();
    set(&mut v.view, alpha, second.start);
    assert_eq!(sel_range(&mut v.view), Some((alpha, second.start)));
}

/// It ends where the block begins, or begins where it ends.
#[test]
fn a_selection_up_to_a_drawing_or_from_its_end_leaves_it_out() {
    let text = two();
    let mut v = copying(&text);
    let [ab, cd] = blocks(&text).try_into().unwrap();
    for range in [
        0..ab.start,
        ab.start - 1..ab.start,
        ab.end..ab.end + 1,
        ab.end..cd.start,
        cd.end..text.len(),
    ] {
        set(&mut v.view, range.start, range.end);
        assert_selected(&mut v, &text, range.clone(), &format!("{range:?}"));
    }
    for (anchor, free, expected) in [
        ((1, 1), (2, 1), "above one\n\n"),
        ((7, 1), (9, 1), "\nbetween two\n\n"),
        ((15, 1), (14, 1), "\nbelow three\n"),
    ] {
        select(&mut v, "line", anchor, free);
        let start = text.find(expected).unwrap();
        let what = format!("rows {anchor:?} to {free:?}");
        assert_selected(&mut v, &text, start..start + expected.len(), &what);
    }
}

/// With no line between them, the end of one is a line end from the other.
#[test]
fn of_two_drawings_one_after_the_other_one_is_selected_alone() {
    let text = format!("{}{}", fenced(AB), fenced(CD));
    let mut v = copying(&text);
    let [ab, cd] = blocks(&text).try_into().unwrap();
    assert_eq!(cd.start, ab.end + 1);
    set(&mut v.view, ab.start, cd.start);
    assert_selected(
        &mut v,
        &text,
        ab.start..cd.start,
        "the first and its line end",
    );
    set(&mut v.view, ab.end, text.len());
    assert_selected(&mut v, &text, ab.end..text.len(), "the second");
}

/// The rows of the frame draw no text: a drag that ends on the upper one
/// from above is the text above, as with any code block.
#[test]
fn a_drag_from_the_text_to_the_border_of_a_drawing_leaves_it_out() {
    let text = two();
    let mut v = copying(&text);
    let frame = painted_frames(&mut v.view).remove(0);
    let above = cell_of(&mut v.view, "one", 0);
    let between = cell_of(&mut v.view, "between", 3);
    drag(&mut v.view, above, (9, frame.row));
    let (start, end) = sel_range(&mut v.view).unwrap();
    assert_eq!(text[start..end].trim_end(), "one");
    assert_agrees(&mut v, &text, "to the upper border");
    drag(&mut v.view, between, (9, frame.bottom()));
    let (start, end) = sel_range(&mut v.view).unwrap();
    assert_eq!(text[start..end].trim_start(), "betw");
    assert_agrees(&mut v, &text, "to the lower border");
}
