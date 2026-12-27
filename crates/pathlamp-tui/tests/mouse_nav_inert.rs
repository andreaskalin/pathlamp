//! What the mouse must not do, and the loop must survive: gestures
//! that are not a left click or a wheel tick, cells that are nowhere,
//! and any sequence of events at all.
//!
//! These pass whenever mouse events are dropped, so they are pins, not
//! red tests: they hold the loop to doing nothing where nothing is
//! meant, once `mouse_nav.rs` makes the mouse do something.
//!
//! * A left-button drag in the document selects (`mouse_select.rs`); it
//!   follows no link and moves no cursor.
//! * Only the left button navigates. Modifier bits do not reach the
//!   loop (`pathlamp_term::input::parse_sgr_mouse` drops them, pinned in
//!   `pathlamp-term/tests/mouse.rs`), so a modifier-click and a
//!   ctrl-wheel cannot be told from a plain one here.
//! * A click on a cell that shows no line (a divider, a header, the
//!   breadcrumbs and status rows, the rows below the document) does
//!   nothing.
//! * Any-motion input (mode 1003, button code 35 with no button held)
//!   is never requested: `pathlamp_term::mouse` turns on 1000, 1002 and
//!   1006 only (`pathlamp/tests/mouse.rs`,
//!   `starting_turns_on_exactly_modes_1000_1002_and_1006_and_never_1003`),
//!   and the aggregator has no event for a motion without a press
//!   (`pathlamp-term/tests/mouse.rs`). The loop therefore has no event
//!   for it; the end-to-end test of such input on a PTY is in
//!   `pathlamp/tests/mouse_nav.rs`.

mod mouse_common;

use mouse_common::*;
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_tui::{Event, EventLoop, Size};
use proptest::prelude::*;
use serde_json::json;

const DOC: &str = "\
# Title

Some words before the [link text that wraps across rows](other.md) and then more.

| a | b |
|---|---|
| [cell](other.md) | x |

See [web](https://example.com/x) and [gone](missing.md).

a plain paragraph here

short

end
";

fn size() -> Size {
    Size {
        width: 40,
        height: 20,
    }
}

fn viewer() -> (EventLoop, tempfile::TempDir) {
    viewing_file("doc.md", DOC, size(), true)
}

#[test]
fn a_drag_follows_no_link_and_moves_no_cursor() {
    // A left-button drag in the document selects now, and its release
    // copies (`mouse_select.rs`); this viewer has no `clip.copy`, so
    // the selection stays. What still holds: no link is followed, and
    // neither the cursor nor the view moves.
    let (mut view, _tmp) = viewer();
    let before = state(&mut view);
    let (col, row) = cell_of(&mut view, "link text", 1);
    let (to_col, to_row) = cell_of(&mut view, "plain", 1);
    for (from, to) in [
        ((col, row), (to_col, to_row)),
        ((to_col, to_row), (col, row)),
        ((col, row), (col + 3, row)),
    ] {
        mouse(
            &mut view,
            Mouse::Drag {
                button: MouseButton::Left,
                from,
                to,
            },
        );
        let after = state(&mut view);
        for part in ["doc", "history", "panes"] {
            assert_eq!(after[part], before[part], "{part}: {from:?} to {to:?}");
        }
        for part in ["cursor", "top"] {
            assert_eq!(
                after["view"][part], before["view"][part],
                "{part}: {from:?} to {to:?}"
            );
        }
        ok(&mut view, "sel.get", json!({}));
    }
}

#[test]
fn the_middle_and_right_buttons_do_nothing() {
    let (mut view, _tmp) = viewer();
    let before = state(&mut view);
    let (col, row) = cell_of(&mut view, "link text", 1);
    let (plain_col, plain_row) = cell_of(&mut view, "plain", 1);
    for button in [MouseButton::Middle, MouseButton::Right] {
        click_with(&mut view, button, col, row);
        click_with(&mut view, button, plain_col, plain_row);
        assert_eq!(state(&mut view), before, "{button:?}");
    }
}

#[test]
fn a_click_outside_the_screen_is_ignored() {
    let (mut view, _tmp) = viewer();
    let before = state(&mut view);
    for (col, row) in [
        (0, 0),
        (0, 5),
        (5, 0),
        (41, 5),
        (5, 21),
        (41, 21),
        (u16::MAX, 5),
        (5, u16::MAX),
        (u16::MAX, u16::MAX),
    ] {
        click(&mut view, col, row);
        wheel(&mut view, true, col, row);
        wheel(&mut view, false, col, row);
    }
    // A wheel tick outside the screen is no tick at all.
    assert_eq!(state(&mut view), before);
}

#[test]
fn a_click_on_a_row_that_shows_no_line_does_nothing() {
    // Decision: the cursor goes to the line of the clicked row if the
    // row shows one, and a row that shows none (the breadcrumbs, the
    // status row, the empty rows below the document's end) does nothing.
    let (mut view, _tmp) = viewer();
    ok(&mut view, "view.cursor", json!({"line": 11}));
    let before = state(&mut view);
    let rows = u16::try_from(screen(&mut view).len()).unwrap();
    click(&mut view, 3, 1);
    assert_eq!(state(&mut view), before, "the breadcrumbs row");
    click(&mut view, 3, rows);
    assert_eq!(state(&mut view), before, "the status row");
    click(&mut view, 3, rows - 1);
    assert_eq!(state(&mut view), before, "an empty row below the end");
    let (_, end) = cell_of(&mut view, "end", 0);
    click(&mut view, 3, end + 1);
    assert_eq!(state(&mut view), before, "the row below the last line");
}

fn two_panes_beside_a_document() -> (EventLoop, tempfile::TempDir) {
    let tmp = workdir();
    std::fs::write(tmp.path().join("a.md"), "# A\n\nThe file a.\n").unwrap();
    std::fs::write(tmp.path().join("b.md"), "# B\n\nThe file b.\n").unwrap();
    let mut view = viewing_path(
        &tmp.path().join("a.md"),
        Size {
            width: 80,
            height: 15,
        },
        true,
    );
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    (view, tmp)
}

#[test]
fn a_click_on_a_pane_s_title_row_or_divider_does_nothing() {
    let (mut view, _tmp) = two_panes_beside_a_document();
    let before = state(&mut view);
    // The title is the row below the breadcrumbs; the divider is the
    // 32nd column, between the pane's 31 and the document.
    click(&mut view, 5, 2);
    assert_eq!(state(&mut view), before, "the title row");
    for row in [3, 4, 8, 12] {
        click(&mut view, 32, row);
        assert_eq!(state(&mut view), before, "the divider at row {row}");
    }
}

#[test]
fn a_wheel_tick_over_a_pane_does_not_scroll_the_document_or_change_the_focus() {
    // Decision: the wheel scrolls the thing under the pointer; a pane
    // with no cursor of its own to scroll leaves the document alone.
    let (mut view, _tmp) = two_panes_beside_a_document();
    let before = (top(&mut view), cursor(&mut view), focus(&mut view));
    wheel(&mut view, true, 5, 4);
    wheel(&mut view, false, 5, 4);
    assert_eq!(
        (top(&mut view), cursor(&mut view), focus(&mut view)),
        before
    );
    assert_eq!(current(&mut view), "a.md");
}

// ----- any sequence of events

#[derive(Debug, Clone)]
enum Op {
    Click(MouseButton, u16, u16),
    Drag(MouseButton, (u16, u16), (u16, u16)),
    Wheel(bool, u16, u16),
    Key(&'static str),
    Resize(u16, u16),
}

fn coordinate() -> impl Strategy<Value = u16> {
    prop_oneof![
        8 => 0u16..=45,
        1 => Just(u16::MAX),
        1 => 46u16..=u16::MAX,
    ]
}

fn button() -> impl Strategy<Value = MouseButton> {
    prop_oneof![
        6 => Just(MouseButton::Left),
        1 => Just(MouseButton::Middle),
        1 => Just(MouseButton::Right),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        6 => (button(), coordinate(), coordinate()).prop_map(|(b, c, r)| Op::Click(b, c, r)),
        2 => (button(), (coordinate(), coordinate()), (coordinate(), coordinate()))
            .prop_map(|(b, from, to)| Op::Drag(b, from, to)),
        3 => (any::<bool>(), coordinate(), coordinate()).prop_map(|(d, c, r)| Op::Wheel(d, c, r)),
        2 => prop::sample::select(vec![
            "j", "k", "G", "h", "l", "esc", "enter", "tab", "f", "/", "g", "ctrl-l",
        ])
        .prop_map(Op::Key),
        1 => (10u16..=80, 6u16..=30).prop_map(|(w, h)| Op::Resize(w, h)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// The loop never panics or fails, the screen renders, and the
    /// cursor line stays within the document, whatever the mouse and
    /// the keyboard do and wherever the cells are.
    #[test]
    fn any_sequence_of_mouse_events_keys_and_resizes_leaves_a_sane_view(
        ops in prop::collection::vec(op(), 0..40),
    ) {
        let (mut view, _tmp) = viewer();
        for op in ops {
            match op {
                Op::Click(button, col, row) => click_with(&mut view, button, col, row),
                Op::Drag(button, from, to) => mouse(&mut view, Mouse::Drag { button, from, to }),
                Op::Wheel(down, col, row) => wheel(&mut view, down, col, row),
                Op::Key(notation) => key(&mut view, notation),
                Op::Resize(width, height) => {
                    view.sender().send(Event::Resize(Size { width, height })).unwrap();
                    view.turn().unwrap();
                }
            }
            let rendered = screen(&mut view);
            prop_assert!(!rendered.is_empty());
            let info = ok(&mut view, "doc.info", json!({}));
            prop_assert!(info.get("parse_failed").is_none(), "{info}");
            let lines = ok(&mut view, "doc.text", json!({}))["text"]
                .as_str()
                .unwrap()
                .lines()
                .count() as u64;
            let line = cursor(&mut view);
            prop_assert!((1..=lines.max(1)).contains(&line), "cursor {line} of {lines}");
        }
    }
}
