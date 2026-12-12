//! What a drag must not do, pinned: these pass while drags are ignored
//! and hold the story to doing nothing where nothing is meant.
//!
//! * A drag that starts outside the document (the breadcrumbs, the
//!   status row, a pane) selects and copies nothing.
//! * Only the left button selects; no drag selects while the prompt,
//!   the hints or a question is open, nor with the mouse released or
//!   unavailable.
//! * In the record view a drag selects values only: never a label or
//!   the separator.
//! * Dragging does not scroll: no auto-scroll at the edges.
//! * The conversion of the terminal layer's motion to the loop's.

mod mouse_common;
mod mouse_select_common;

use codeless_core::runtime::{Mouse, MouseButton};
use codeless_term::input::{Button, Cell as TermCell, MouseEvent};
use codeless_tui::mouse::{Hit, hit};
use codeless_tui::{EventLoop, Viewing};
use mouse_select_common::*;
use serde_json::json;

const LINES: &str = "line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9\nline 10\nline 11\nline 12\nline 13\nline 14\nline 15\n";
const WORDS: &str = "alpha beta gamma delta\nsecond line here\nthird line ends\n";

fn no_selection(view: &mut EventLoop) {
    let error = dispatch(view, "sel.get", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
}

/// Everything a drag may not change in these states: the whole state,
/// and what `clip.copy` was handed.
fn unchanged_by(view: &mut EventLoop, from: Cell, to: Cell, what: &str) {
    let before = state(view);
    motion(view, from, to);
    release(view, from, to);
    assert_eq!(state(view), before, "{what}");
    assert!(copied().is_empty(), "{what}: {:?}", copied());
}

#[test]
fn a_drag_that_starts_on_the_breadcrumbs_or_the_status_row_does_not_select() {
    for press in [(5, 1), (5, 10), (40, 10)] {
        let (mut view, _tmp) = selecting(LINES, "doc.txt", 40, 10);
        motion(&mut view, press, (5, 5));
        no_selection(&mut view);
        release(&mut view, press, (5, 5));
        no_selection(&mut view);
        assert!(copied().is_empty(), "{press:?}");
    }
}

#[test]
fn a_drag_that_starts_in_a_pane_does_not_select() {
    let (mut view, _tmp) = selecting(LINES, "doc.txt", 80, 12);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    let doc = (1..=80)
        .find(|&col| matches!(hit(view.view_mut(), col, 4), Hit::Document(_)))
        .expect("the document is beside the pane");
    assert!(doc > 10, "the pane is on the left: {doc}");

    motion(&mut view, (5, 4), (doc + 3, 6));
    no_selection(&mut view);
    release(&mut view, (5, 4), (doc + 3, 6));

    no_selection(&mut view);
    assert!(copied().is_empty());
}

#[test]
fn the_middle_and_right_buttons_select_nothing() {
    for button in [MouseButton::Middle, MouseButton::Right] {
        let (mut view, _tmp) = selecting(WORDS, "doc.txt", 40, 12);
        let before = state(&mut view);
        let from = cell_of(&mut view, "beta", 0);
        let to = cell_of(&mut view, "line", 0);
        mouse(&mut view, Mouse::Motion { button, from, to });
        mouse(&mut view, Mouse::Drag { button, from, to });
        no_selection(&mut view);
        assert_eq!(state(&mut view), before, "{button:?}");
        assert!(copied().is_empty(), "{button:?}");
    }
}

#[test]
fn no_drag_selects_while_the_prompt_is_open() {
    let (mut view, _tmp) = selecting(WORDS, "doc.txt", 40, 12);
    key(&mut view, "/");
    let (from, to) = ((3, 2), (9, 3));
    unchanged_by(&mut view, from, to, "prompt");
}

#[test]
fn no_drag_selects_while_the_hints_are_showing() {
    let (mut view, _tmp) = selecting(
        "[go](other.md) and words here\nsecond line\n",
        "start.md",
        40,
        12,
    );
    key(&mut view, "f");
    unchanged_by(&mut view, (20, 2), (3, 3), "hints");
}

#[test]
fn no_drag_selects_while_a_question_is_open() {
    let url = "https://example.com/x";
    let text = format!("See [web]({url}) and words\n\nsecond line\n");
    let (mut view, _tmp) = selecting(&text, "ask.md", 60, 12);
    ok(
        &mut view,
        "config.set",
        json!({"name": "nav.external_open", "value": "ask"}),
    );
    ok(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    key(&mut view, "enter");
    assert!(status(&mut view).contains("y/n"), "{}", status(&mut view));
    unchanged_by(&mut view, (20, 2), (3, 4), "question");
    assert!(status(&mut view).contains("y/n"), "the question stays");
}

#[test]
fn no_drag_selects_with_the_mouse_released_or_unavailable() {
    let (mut view, _tmp) = selecting(WORDS, "doc.txt", 40, 12);
    view.front_end_mut().set_virtual_mouse(false);
    ok(&mut view, "view.info", json!({}));
    unchanged_by(&mut view, (3, 2), (9, 3), "released");

    let (mut view, _tmp) = viewing_file(
        "doc.txt",
        WORDS,
        codeless_tui::Size {
            width: 40,
            height: 12,
        },
        false,
    );
    unchanged_by(&mut view, (3, 2), (9, 3), "no mouse");
}

#[test]
fn a_drag_in_the_record_view_from_a_label_selects_values_only() {
    let wide = "short words\n\n| name-aaaa | col-bbbbbbbbbb |\n|---|---|\n| row1-aaaa | b1-bbbbbbbbbbb |\n| row2-aaaa | b2-bbbbbbbbbbb |\n\ntail\n";
    let (mut view, _tmp) = selecting(wide, "wide.md", 40, 12);
    ok(&mut view, "view.cursor", json!({"line": 5}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    let value = cell_of(&mut view, "b1-bbbbbbbbbbb", 0);
    assert_eq!(value.1, 3, "{:#?}", screen(&mut view));
    // From the label `col-bbbbbbbbbb` to a blank row below the record:
    // the second value whole, no label, no separator.
    motion(&mut view, (3, 3), (20, 5));
    release(&mut view, (3, 3), (20, 5));
    assert_eq!(selected(&mut view).as_deref(), Some("b1-bbbbbbbbbbb"));
    let cells: Vec<Cell> = (value.0..value.0 + 14).map(|x| (x, 3)).collect();
    assert_eq!(highlight(&view, 40, 12), cells);
}

#[test]
fn dragging_to_the_edge_of_the_screen_does_not_scroll_the_view() {
    let (mut view, _tmp) = selecting(LINES, "doc.txt", 40, 10);
    let before = (top(&mut view), cursor(&mut view));
    for to in [(5, 10), (5, 9), (5, 1), (5, u16::MAX)] {
        motion(&mut view, (3, 5), to);
        assert_eq!(top(&mut view), before.0, "{to:?}");
    }
    release(&mut view, (3, 5), (5, 9));
    assert_eq!(top(&mut view), before.0);
}

#[test]
fn the_terminal_layers_motion_reaches_the_loop_as_a_motion_with_the_same_cells() {
    let at = |col, row| TermCell { col, row };
    assert_eq!(
        codeless_tui::input::mouse(MouseEvent::Motion {
            button: Button::Left,
            from: at(5, 3),
            to: at(9, 4),
        }),
        Mouse::Motion {
            button: MouseButton::Left,
            from: (5, 3),
            to: (9, 4),
        }
    );
}
