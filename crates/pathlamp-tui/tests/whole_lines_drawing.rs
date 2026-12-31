//! A triple click above a drawing in a quote, and the free end then moved
//! down onto it: a selection by rows like any other, which has the drawing
//! with the whole lines it is on, also after the view is laid out anew
//! (release 5, send-takes-whole-lines). What else is taken of a selection
//! by lines is in `whole_lines.rs`.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::sel_range;
use pathlamp_tui::mouse::MULTI_CLICK_INTERVAL;
use pathlamp_tui::{Event, Size};
use serde_json::json;

/// `count` clicks on one cell.
fn clicks(v: &mut Viewer, at: (u16, u16), count: usize) {
    v.view
        .front_end_mut()
        .advance_clock(MULTI_CLICK_INTERVAL * 2);
    for _ in 0..count {
        click(&mut v.view, at.0, at.1);
    }
}

#[test]
fn a_resize_keeps_the_drawing_in_a_quote_that_the_free_end_was_moved_onto() {
    let quoted: String = fenced(AB)
        .lines()
        .map(|line| format!("> {line}\n"))
        .collect();
    let text = format!("above\n\n{quoted}\nbelow\n");
    let mut v = copying(&text);
    let block = blocks(&text)[0].clone();
    let at = cell_of(&mut v.view, "above", 1);
    ok(&mut v.view, "view.column", json!({"enabled": true}));
    clicks(&mut v, at, 3);
    let reached = |v: &mut Viewer| sel_range(&mut v.view).unwrap().1 >= block.end;
    while !reached(&mut v) {
        assert!(down(&mut v), "the drawing is below");
    }
    let before = sel_range(&mut v.view).unwrap();
    assert_eq!(before, (0, block.end + 1), "the whole lines of the block");

    let size = Size {
        width: 60,
        height: 30,
    };
    v.view.sender().send(Event::Resize(size)).unwrap();
    v.view.turn().unwrap();
    settle(&mut v.view);
    assert_eq!(sel_range(&mut v.view).unwrap(), before);
}
