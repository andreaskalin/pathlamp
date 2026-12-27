//! `sel.yank target=line` on a drawing copies the source of its block
//! (markdown 6, mermaid-copy).

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::copied;
use serde_json::json;

fn copy_line(v: &mut Viewer) -> String {
    ok(&mut v.view, "sel.yank", json!({"target": "line"}));
    copied().pop().unwrap()
}

#[test]
fn on_any_row_of_a_drawing_the_line_is_its_block() {
    for source in [AB, GANTT] {
        for text in [
            format!("above one\n\n{}\nbelow\n", fenced(source)),
            format!("above one\n\n{}", block(source)).replace('\n', "\r\n"),
        ] {
            let mut v = copying(&text);
            let whole = &text[blocks(&text)[0].clone()];
            put(&mut v, (4, 1));
            for at in rows_to_stand_on(&mut v, 0) {
                assert_eq!(row(&mut v), at);
                assert_eq!(copy_line(&mut v), whole, "row {at}");
                assert_eq!(row(&mut v), at, "the cursor stays");
                down(&mut v);
            }
        }
    }
}

/// Without the cursor mode, and the text round the drawing is as it was.
#[test]
fn it_is_the_block_the_cursor_is_on_and_no_other() {
    let text = two();
    let mut v = copying(&text);
    for (line, expected) in [
        (1, "above one".to_owned()),
        (4, block(AB)),
        (5, block(AB)),
        (8, "between two".to_owned()),
        (11, block(CD)),
        (15, "below three".to_owned()),
    ] {
        ok(&mut v.view, "view.cursor", json!({"line": line}));
        assert_eq!(copy_line(&mut v), expected, "line {line}");
    }
    assert_eq!(painted_frames(&mut v.view).len(), 2, "still drawn");
}

/// The line follows what is shown: the block while it is drawn, a line of
/// its code while it is not.
#[test]
fn it_is_a_line_of_the_code_again_when_the_source_is_shown() {
    let mut v = copying(&two());
    ok(&mut v.view, "view.cursor", json!({"line": 5}));
    assert_eq!(copy_line(&mut v), block(AB));
    set_draw(&mut v.view, false);
    ok(&mut v.view, "view.cursor", json!({"line": 5}));
    assert_eq!(copy_line(&mut v), "    a[Alpha] --> b[Beta]");
    set_draw(&mut v.view, true);
    settle(&mut v.view);
    assert_eq!(copy_line(&mut v), block(AB));
}
