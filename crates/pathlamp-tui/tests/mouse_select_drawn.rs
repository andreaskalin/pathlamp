//! Selecting with the mouse, as charged and as cleared: a motion that
//! leaves the selection as it is draws nothing, a click with a
//! selection active clears it wherever it is, and a drag in the
//! document gives the document the focus, as a click there does.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::mouse::{Hit, hit};
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::json;

const WORDS: &str = "alpha beta gamma delta\nsecond line here\nthird line ends\n";

#[test]
fn a_motion_that_leaves_the_selection_as_it_is_draws_nothing() {
    let (mut view, _tmp) = selecting("日本語 text\nsecond\n", "doc.txt", 40, 12);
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
    let (mut view, _tmp) = selecting(WORDS, "doc.txt", 40, 12);
    focus_lost(&mut view);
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

const LINES: &str = "# Top\n\nline one here\nline two here\nline three\n";

/// A viewer with the table of contents open and focused, and the first
/// column of the document area beside it.
fn pane_focused() -> (EventLoop, u16, tempfile::TempDir) {
    let (mut view, tmp) = selecting(LINES, "doc.md", 80, 12);
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    assert_eq!(focus(&mut view), "toc");
    let doc = (1..=80)
        .find(|&col| matches!(hit(view.view_mut(), col, 4), Hit::Document(_)))
        .unwrap();
    (view, doc, tmp)
}

#[test]
fn a_drag_in_the_document_gives_the_document_the_focus_as_a_click_there_does() {
    let (mut view, doc, _tmp) = pane_focused();
    copy_on_select(&mut view, true);
    let from = cell_of(&mut view, "one", 0);
    let to = cell_of(&mut view, "two", 0);
    assert!(from.0 >= doc);

    motion(&mut view, from, to);

    assert_eq!(focus(&mut view), "document");
    assert_eq!(selected(&mut view).as_deref(), Some("one here\nline t"));
    release(&mut view, from, to);
    assert_eq!(copied(), ["one here\nline t"]);
    assert_eq!(focus(&mut view), "document");
}

#[test]
fn a_release_with_no_motion_before_it_gives_the_document_the_focus_too() {
    let (mut view, _, _tmp) = pane_focused();
    copy_on_select(&mut view, true);
    let from = cell_of(&mut view, "one", 0);
    let to = cell_of(&mut view, "two", 0);

    drag_jump(&mut view, from, to);

    assert_eq!(focus(&mut view), "document");
    assert_eq!(copied(), ["one here\nline t"]);
}

#[test]
fn a_drag_that_starts_in_the_pane_leaves_the_focus_with_the_pane() {
    let (mut view, doc, _tmp) = pane_focused();
    let to = cell_of(&mut view, "two", 0);

    drag(&mut view, (doc - 5, 4), to);

    assert_eq!(focus(&mut view), "toc");
    assert_eq!(selected(&mut view), None);
    assert!(copied().is_empty());
}
