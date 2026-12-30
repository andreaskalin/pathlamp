//! Copying a drawing with the mouse (markdown 6, mermaid-copy): a drag, a
//! double and a triple click on one select its whole block.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{copied, copy_on_select, drag, drag_jump, motion, release, selected};
use pathlamp_tui::Size;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use serde_json::json;

/// `count` clicks on one cell, with none before that count.
fn clicks(v: &mut Viewer, at: (u16, u16), count: usize) {
    v.view
        .front_end_mut()
        .advance_clock(MULTI_CLICK_INTERVAL * 2);
    for _ in 0..count {
        click(&mut v.view, at.0, at.1);
    }
}

/// Along each row of a drawing, the blank one of the chart too, from the
/// left border to the right one, inside it, and in the blank right of what
/// is drawn.
#[test]
fn a_drag_along_any_row_of_a_drawing_selects_its_block() {
    for source in [AB, GANTT] {
        let text = format!("above one\n\n{}\nbelow\n", fenced(source));
        let mut v = copying(&text);
        let whole = blocks(&text)[0].clone();
        let frame = painted_frames(&mut v.view).remove(0);
        let right = frame.col + frame.width - 1;
        for y in frame.row + 1..frame.bottom() {
            for (from, to) in [
                (frame.col, right),
                (right, frame.col),
                (4, 6),
                (right - 4, right - 1),
            ] {
                drag(&mut v.view, (from, y), (to, y));
                let what = format!("row {y}, {from} to {to}");
                assert_selected(&mut v, &text, whole.clone(), &what);
                ok(&mut v.view, "sel.clear", json!({}));
            }
        }
        // The frame's own rows, with the drawing between them.
        for (from, to) in [(frame.row, frame.bottom()), (frame.bottom(), frame.row)] {
            drag(&mut v.view, (5, from), (5, to));
            assert_selected(&mut v, &text, whole.clone(), "border to border");
            ok(&mut v.view, "sel.clear", json!({}));
        }
    }
}

#[test]
fn a_drag_between_the_text_and_a_drawing_selects_that_text_and_the_whole_block() {
    let text = two();
    let mut v = copying(&text);
    let [ab, cd] = blocks(&text).try_into().unwrap();
    let above = cell_of(&mut v.view, "one", 0);
    let between = cell_of(&mut v.view, "between", 3);
    let in_ab = cell_of(&mut v.view, "Alpha", 2);
    let in_cd = cell_of(&mut v.view, "Delta", 2);
    let betw = text.find("between").unwrap() + 4;
    for (from, to, expected) in [
        (above, in_ab, 6..ab.end),
        (in_ab, between, ab.start..betw),
        (between, in_cd, betw - 1..cd.end),
        (in_ab, in_cd, ab.start..cd.end),
        (above, between, 6..betw),
    ] {
        for (from, to) in [(from, to), (to, from)] {
            let what = format!("{from:?} to {to:?}");
            motion(&mut v.view, from, to);
            assert_selected(&mut v, &text, expected.clone(), &what);
            release(&mut v.view, from, to);
            assert_selected(&mut v, &text, expected.clone(), &what);
            key(&mut v.view, "y");
            assert_eq!(copied().last().unwrap(), &text[expected.clone()], "{what}");
        }
    }
}

/// Into the drawing and back out before the button goes up.
#[test]
fn a_drag_that_leaves_the_drawing_again_leaves_it_out() {
    let text = two();
    let mut v = copying(&text);
    let from = cell_of(&mut v.view, "above", 0);
    let end = cell_of(&mut v.view, "one", 2);
    let inside = cell_of(&mut v.view, "Alpha", 2);
    let whole = blocks(&text)[0].end;
    motion(&mut v.view, from, end);
    assert_selected(&mut v, &text, 0..9, "before");
    motion(&mut v.view, from, inside);
    assert_selected(&mut v, &text, 0..whole, "in the drawing");
    motion(&mut v.view, from, end);
    assert_selected(&mut v, &text, 0..9, "back");
    release(&mut v.view, from, end);
    assert_selected(&mut v, &text, 0..9, "released");
}

/// Also where the code of the block begins with an empty line, which has no
/// word and no text.
#[test]
fn a_double_and_a_triple_click_on_a_drawing_select_its_block() {
    let empty_line = format!("\n{AB}");
    for source in [AB, GANTT, &empty_line] {
        let text = format!("above one\n\n{}\nbelow\n", fenced(source));
        let mut v = copying(&text);
        let whole = blocks(&text)[0].clone();
        let frame = painted_frames(&mut v.view).remove(0);
        for count in [2, 3] {
            for y in frame.row + 1..frame.bottom() {
                clicks(&mut v, (4, y), count);
                let what = format!("{count} clicks, row {y}: {source}");
                assert!(selected(&mut v.view).is_some(), "nothing: {what}");
                assert_selected(&mut v, &text, whole.clone(), &what);
                ok(&mut v.view, "sel.clear", json!({}));
            }
            clicks(&mut v, (4, frame.row + 1), count);
            key(&mut v.view, "y");
            // Three clicks take whole lines, line end included.
            let mut expected = block(source);
            expected.push_str(if count == 3 { "\n" } else { "" });
            assert_eq!(copied().last(), Some(&expected), "{count} clicks");
        }
    }
}

#[test]
fn a_drawing_is_copied_when_the_button_goes_up() {
    let text = two();
    let mut v = copying(&text);
    copy_on_select(&mut v.view, true);
    let ab = blocks(&text)[0].clone();
    let (col, row) = cell_of(&mut v.view, "Alpha", 0);
    drag(&mut v.view, (col, row), (col + 3, row));
    assert_eq!(copied(), [block(AB)]);
    assert_selected(&mut v, &text, ab.clone(), "it stands after the copy");
    ok(&mut v.view, "sel.clear", json!({}));
    clicks(&mut v, (col, row), 2);
    assert_eq!(copied(), [block(AB), block(AB)]);
    assert_selected(&mut v, &text, ab, "it stands after the clicks");
}

/// In the cursor mode the release anchors the selection, which the cursor
/// then extends.
#[test]
fn in_the_cursor_mode_the_mouse_selects_the_block_too() {
    let text = two();
    let mut v = copying(&text);
    let ab = blocks(&text)[0].clone();
    let above = cell_of(&mut v.view, "one", 0);
    let inside = cell_of(&mut v.view, "Alpha", 2);
    put(&mut v, (1, 1));
    drag_jump(&mut v.view, above, inside);
    assert_selected(&mut v, &text, 6..ab.end, "dragged");
    put(&mut v, (1, 9));
    assert_selected(&mut v, &text, 6..9, "taken back with the cursor");
    ok(&mut v.view, "sel.clear", json!({}));
    for count in [2, 3] {
        clicks(&mut v, inside, count);
        assert_selected(&mut v, &text, ab.clone(), &format!("{count} clicks"));
        ok(&mut v.view, "sel.clear", json!({}));
    }
}

/// All rows of a drawing show the same, so a click on one is on its first; of
/// a drawing taller than the screen that is the first one on the screen, and
/// nothing scrolls.
#[test]
fn a_click_in_a_drawing_taller_than_the_screen_scrolls_nothing() {
    let chain: String = (0..12)
        .map(|n| format!("  N{n} --> N{}\n", n + 1))
        .collect();
    let text = format!(
        "above\n\n{}\nbelow\n",
        fenced(&format!("graph TD\n{chain}"))
    );
    let size = Size {
        width: 60,
        height: 12,
    };
    let setup = Setup {
        size,
        ..Setup::default()
    };
    let mut v = copying_with(&text, setup);
    settle(&mut v.view);
    for mode in [false, true] {
        ok(&mut v.view, "view.goto", json!({"target": "top"}));
        ok(&mut v.view, "view.column", json!({ "enabled": mode }));
        let down = json!({"unit": "page", "count": 1});
        ok(&mut v.view, "view.scroll", down);
        let shown = top(&mut v.view);
        assert!(shown > 5, "in the drawing: {shown}");
        for row in [2, 5, size.height - 1] {
            click(&mut v.view, 3, row);
            let place = ok(&mut v.view, "view.cursor", json!({}));
            let what = format!("row {row}, column cursor {mode}: {place}");
            assert_eq!(top(&mut v.view), shown, "{what}");
            assert_eq!(place["index"], shown, "{what}");
            assert_eq!(place["offset"].as_u64(), mode.then_some(18), "{what}");
        }
    }
}
