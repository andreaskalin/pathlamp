//! Selecting with the mouse, as charged and as cleared: a motion that
//! leaves the selection as it is draws nothing, and a click with a
//! selection active clears it wherever it is.
//!
//! Pins, written with the code.

mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use mouse_select_common::*;

const WORDS: &str = "alpha beta gamma delta\nsecond line here\nthird line ends\n";

#[test]
fn a_motion_that_leaves_the_selection_as_it_is_draws_nothing() {
    let mut view = selecting("日本語 text\nsecond\n", "doc.txt", 40, 12);
    let (col, row) = cell_of(&mut view, "日", 0);
    let from = cell_of(&mut view, "text", 0);
    let drawn = |view: &EventLoop| view.front_end().redraws().len();

    let before = drawn(&view);
    motion(&mut view, from, (col + 2, row));
    let selecting = drawn(&view);
    assert!(selecting > before, "a new selection is drawn");

    // The other cell of the same wide character, and the same cell again.
    motion(&mut view, from, (col + 3, row));
    motion(&mut view, from, (col + 3, row));
    assert_eq!(drawn(&view), selecting, "the same range draws nothing");

    motion(&mut view, from, (col, row));
    assert!(drawn(&view) > selecting, "another range is drawn");
}

#[test]
fn a_click_with_a_selection_clears_it_wherever_it_is_and_the_next_click_navigates_again() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    for at in [(5, 1), (5, 12), (5, 9)] {
        set(&mut view, 0, 5);
        click(&mut view, at.0, at.1);
        assert_eq!(selected(&mut view), None, "{at:?}");
    }
    let (col, row) = cell_of(&mut view, "third", 0);
    click(&mut view, col, row);
    assert_eq!(cursor(&mut view), 3);
    assert!(copied().is_empty());
}
