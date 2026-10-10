//! Navigating with the mouse in the real viewer on a PTY: raw SGR
//! mouse reports written to the terminal are read, turned into
//! gestures and answered by commands. Verified through `codeless ctl`.
//!
//! The behaviour in detail (cells to lines, links, panes, modal state)
//! is `codeless-tui/tests/mouse_nav.rs`; these tests are the path from
//! the bytes to the loop.

mod mouse_nav_common;

use mouse_nav_common::*;

/// `start.md`: the heading is on screen row 2, the paragraph with the
/// link on row 4, where `other doc` starts at column 7.
const LINK_COL: u16 = 9;
const LINK_ROW: u16 = 4;

#[test]
fn a_click_written_to_the_terminal_on_a_link_follows_it() {
    let scratch = Scratch::new();
    let harness = scratch.view("n1", "start.md");
    assert_eq!(scratch.current("n1"), "start.md");

    click(&harness, LINK_COL, LINK_ROW);

    scratch.until(|| scratch.current("n1") == "other.md");
    harness
        .wait_for(|s| s.contains("body of other"), TIMEOUT)
        .unwrap();
    quit(&harness);
}

#[test]
fn a_click_written_to_the_terminal_on_plain_text_places_the_cursor() {
    let scratch = Scratch::new();
    let harness = scratch.view("n2", "start.md");
    assert_eq!(scratch.cursor("n2"), 1);

    click(&harness, 4, 6);

    scratch.until(|| scratch.cursor("n2") == 5);
    assert_eq!(scratch.current("n2"), "start.md");
    quit(&harness);
}

#[test]
fn wheel_ticks_written_to_the_terminal_scroll_as_j_does() {
    let scratch = Scratch::new();
    let harness = scratch.view("n3", "long.txt");
    assert_eq!(scratch.cursor("n3"), 1);
    // A tick is `j`: the view scrolls a line and the cursor keeps its
    // margin from the edge, so it goes 1, 4, 6 and back to 5.

    wheel(&harness, true, 10, 10);
    scratch.until(|| scratch.cursor("n3") == 4);
    for _ in 0..2 {
        wheel(&harness, true, 10, 10);
    }
    scratch.until(|| scratch.cursor("n3") == 6);
    wheel(&harness, false, 10, 10);
    scratch.until(|| scratch.cursor("n3") == 5);
    quit(&harness);
}
