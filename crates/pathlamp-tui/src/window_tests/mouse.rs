//! The mouse on the large document scrolled to line 50 000: a click and
//! a drag place the column cursor and select the text today's view
//! selects, and a drag past the screen's bottom edge goes on selecting,
//! while the window stays within the bound and the view lays out a
//! window per jump, not the file.
//!
//! The screen is [`SIZE`] with no line numbers: row 1 is the breadcrumbs,
//! rows 2 to 23 show source lines 50 000 to 50 021, one to a row, and
//! the cell in column `c` of a row shows the line's character `c`
//! (1-based cells, as the terminal counts them, and so as the mouse
//! reports them). What today's view does with them is
//! `docs/configuration.md`'s: in the cursor mode a click is `view.cursor`
//! with the line and column clicked; a drag selects from the press cell
//! to the release cell, the characters under both included, and in the
//! cursor mode leaves the cursor at the release; a pointer below the
//! document area stands for its last row.

use pathlamp_core::runtime::{Mouse, MouseButton};
use serde_json::json;

use super::{
    Event, EventLoop, SIZE, assert_bounded, laid_out, large, large_text, line_start, mouse_caps,
    ok, viewing_with, window_bound,
};

/// The source line row 2, the first of the document, shows.
const TOP: usize = 50_000;

fn gesture(view: &mut EventLoop, gesture: Mouse) {
    view.sender().send(Event::Mouse(gesture)).unwrap();
    view.turn().unwrap();
}

/// The offset of the character the cell (`col`, `row`) shows.
fn offset_at(col: u16, row: u16) -> usize {
    line_start(TOP + usize::from(row) - 2) + usize::from(col) - 1
}

/// The selection's source range, as `sel.get` gives it, and its text.
fn selected(view: &mut EventLoop) -> (u64, u64, String) {
    let got = ok(view, "sel.get", json!({}));
    (
        got["range"]["start"]["offset"].as_u64().unwrap(),
        got["range"]["end"]["offset"].as_u64().unwrap(),
        got["text"].as_str().unwrap().to_owned(),
    )
}

#[test]
fn a_click_and_a_drag_far_down_the_large_document_select_what_today_selects() {
    let (_tmp, large_path) = large();
    let (mut view, runs) = viewing_with(&large_path, SIZE, false, mouse_caps());
    let mut total = laid_out(&runs);
    let mut step = |view: &mut EventLoop, what: &str| {
        assert_bounded(view, SIZE.height, what);
        total += laid_out(&runs);
        assert!(
            total <= 2 * window_bound(SIZE.height),
            "{what}: {total} blocks laid out, at most two windows' worth ({}) allowed",
            2 * window_bound(SIZE.height)
        );
    };
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": TOP}),
    );
    let info = ok(&mut view, "view.info", json!({}));
    assert_eq!(
        info["top"],
        json!(TOP - 1),
        "scrolled to line {TOP}: {info}"
    );
    step(&mut view, "view.goto target=line value=50000");

    // A click in the cursor mode puts the column cursor on the
    // character clicked.
    ok(&mut view, "view.column", json!({"enabled": true}));
    step(&mut view, "view.column enabled=true");
    gesture(
        &mut view,
        Mouse::Click {
            button: MouseButton::Left,
            col: 10,
            row: 5,
        },
    );
    let cursor = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(cursor["line"], json!(TOP + 3), "the click's line: {cursor}");
    assert_eq!(cursor["col"], json!(10), "the click's column: {cursor}");
    assert_eq!(cursor["offset"], json!(offset_at(10, 5)), "{cursor}");
    step(&mut view, "a click at (10, 5)");

    // A drag in the cursor mode selects from the press to the release,
    // both included, and leaves the cursor at the release.
    gesture(
        &mut view,
        Mouse::Drag {
            button: MouseButton::Left,
            from: (3, 4),
            to: (20, 9),
        },
    );
    let (start, end) = (offset_at(3, 4), offset_at(20, 9) + 1);
    assert_eq!(
        selected(&mut view),
        (start as u64, end as u64, large_text(start, end)),
        "the drag from (3, 4) to (20, 9)"
    );
    let cursor = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(cursor["offset"], json!(offset_at(20, 9)), "{cursor}");
    step(&mut view, "a drag from (3, 4) to (20, 9)");

    ok(&mut view, "sel.clear", json!({}));
    ok(&mut view, "view.column", json!({"enabled": false}));
    step(&mut view, "sel.clear, view.column enabled=false");

    // A drag whose pointer goes past the screen's bottom edge selects
    // from the press on, at least to the column it is at on the
    // document's last row, and what it selects is the source between.
    let below = SIZE.height + 6;
    let press = (3, 4);
    gesture(
        &mut view,
        Mouse::Motion {
            button: MouseButton::Left,
            from: press,
            to: (20, below),
        },
    );
    step(&mut view, "the pointer past the bottom edge");
    gesture(
        &mut view,
        Mouse::Drag {
            button: MouseButton::Left,
            from: press,
            to: (20, below),
        },
    );
    let (start, end, text) = selected(&mut view);
    let last_row = SIZE.height - 1;
    assert_eq!(start, offset_at(press.0, press.1) as u64, "from the press");
    assert!(
        end > offset_at(20, last_row) as u64,
        "the drag past the bottom edge selects to the last row and on: ends at {end}"
    );
    assert!(
        text == large_text(start as usize, end as usize),
        "the drag past the bottom edge selects the source between its ends"
    );
    step(&mut view, "the release past the bottom edge");
}
