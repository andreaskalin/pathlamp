//! Where the cursor mode starts: on the first search mark of the cursor
//! line when a search is active, and where the reader clicks; and what
//! the mouse does while the mode is on. A click places the column
//! cursor and follows nothing; with a selection anchored it extends it;
//! a double or a triple click and a drag select as they do outside the
//! mode, and the selection is then the mode's, its free end the
//! cursor's. A click outside the mode is `mouse_nav.rs`'s.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use codeless_tui::mouse::MULTI_CLICK_INTERVAL;
use column_motions_common::*;
use mouse_select_common::*;
use serde_json::json;

/// Source lines (from 1): 1 `intro line`, 2 two matches of `ab`, 3 no
/// match, 4 a line wider than the 40 columns of the narrow viewer.
const TEXT: &str = "intro line\nxx ab yy ab zz\nplain words here\n\
    0123456789 0123456789 0123456789 0123456789 ab 0123456789 ab\n";

const WORDS: &str = "alpha beta, gamma_1 delta\nsecond line here\nthird line ends\n";

fn search(view: &mut EventLoop, pattern: &str) {
    key(view, "/");
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": pattern}),
    );
    key(view, "enter");
}

fn is_on(view: &mut EventLoop) -> bool {
    report(view).get("col").is_some()
}

fn apart(view: &mut EventLoop) {
    view.front_end_mut()
        .advance_clock(MULTI_CLICK_INTERVAL / 10);
}

fn double(view: &mut EventLoop, at: Cell) {
    click(view, at.0, at.1);
    apart(view);
    click(view, at.0, at.1);
}

fn words() -> (EventLoop, tempfile::TempDir) {
    selecting_wide(WORDS, "doc.txt")
}

// ---- entering with a search active ------------------------------------

#[test]
fn entering_after_a_search_stands_on_the_first_mark_of_the_cursor_line() {
    let (mut view, _tmp) = selecting_wide(TEXT, "doc.txt");
    search(&mut view, "ab");
    ok(&mut view, "view.cursor", json!({ "line": 2 }));

    column_on(&mut view);

    assert_eq!(here(&mut view), (2, 4));
}

#[test]
fn entering_on_a_line_without_a_mark_stands_on_its_first_drawn_character() {
    let (mut view, _tmp) = selecting_wide(TEXT, "doc.txt");
    search(&mut view, "ab");
    ok(&mut view, "view.cursor", json!({ "line": 3 }));

    column_on(&mut view);

    assert_eq!(here(&mut view), (3, 1));
}

#[test]
fn entering_without_a_search_or_after_it_was_cleared_stands_on_the_first_character() {
    let (mut view, _tmp) = selecting_wide(TEXT, "doc.txt");
    ok(&mut view, "view.cursor", json!({ "line": 2 }));
    column_on(&mut view);
    assert_eq!(here(&mut view), (2, 1));
    column_off(&mut view);

    search(&mut view, "ab");
    ok(&mut view, "search.clear", json!({}));
    ok(&mut view, "view.cursor", json!({ "line": 2 }));
    column_on(&mut view);
    assert_eq!(here(&mut view), (2, 1));
}

#[test]
fn on_a_wrapped_line_the_first_mark_in_source_order_is_the_one() {
    let (mut view, _tmp) = selecting(TEXT, "doc.txt", 40, 14);
    search(&mut view, "ab");
    ok(&mut view, "view.cursor", json!({ "line": 4 }));

    column_on(&mut view);

    assert_eq!(here(&mut view), (4, 45));
}

#[test]
fn a_column_that_is_on_already_stays_where_it_is_when_a_search_is_active() {
    let (mut view, _tmp) = selecting_wide(TEXT, "doc.txt");
    ok(&mut view, "view.cursor", json!({ "line": 2, "col": 1 }));
    search(&mut view, "ab");
    ok(&mut view, "view.cursor", json!({ "line": 2, "col": 2 }));

    column_on(&mut view);

    assert_eq!(here(&mut view), (2, 2));
}

// ---- a click in the mode ----------------------------------------------

#[test]
fn a_click_in_the_mode_places_the_cursor_at_the_clicked_character() {
    let (mut view, _tmp) = words();
    column_on(&mut view);
    let at = cell_of(&mut view, "line here", 5);

    click(&mut view, at.0, at.1);

    assert_eq!(here(&mut view), (2, 13));
    assert!(is_on(&mut view), "the mode stays");
    let at = cell_of(&mut view, "gamma_1", 2);
    click(&mut view, at.0, at.1);
    assert_eq!(here(&mut view), (1, 15));
}

#[test]
fn a_click_past_the_end_of_the_text_and_on_a_gutter_takes_the_nearest_unit_of_the_row() {
    let (mut view, _tmp) = words();
    column_on(&mut view);
    let (_, row) = cell_of(&mut view, "second", 0);
    click(&mut view, 90, row);
    assert_eq!(here(&mut view), (2, 16));

    toggle(&mut view, "view.line_numbers");
    let (col, row) = cell_of(&mut view, "third", 0);
    click(&mut view, 1, row);
    assert_eq!(here(&mut view), (3, 1), "the gutter is left of col {col}");
    assert!(is_on(&mut view));
}

#[test]
fn a_click_on_a_row_that_shows_no_text_takes_that_line_and_leaves_the_mode_on() {
    let (mut view, _tmp) = selecting_wide("one\n\n```rust\nfn x() {}\n```\n", "doc.md");
    column_on(&mut view);
    let (_, fence) = cell_of(&mut view, "fn x", 0);

    click(&mut view, 3, fence - 1);
    let top = here(&mut view);
    assert_eq!(top.0, 3, "the top of the frame is the fence's line");
    assert!(is_on(&mut view));

    click(&mut view, 1, 3);
    assert_eq!(here(&mut view), (2, 1), "the empty line");
    assert!(is_on(&mut view));
}

#[test]
fn a_click_on_a_link_in_the_mode_follows_nothing() {
    let (mut view, _tmp) = selecting_wide("See [the other](other.md) page.\n", "doc.md");
    column_on(&mut view);
    let before = current(&mut view);
    let at = cell_of(&mut view, "other", 1);

    click(&mut view, at.0, at.1);

    assert_eq!(current(&mut view), before);
    assert_eq!(here(&mut view), (1, 11));
    assert!(is_on(&mut view));
}

#[test]
fn a_click_with_an_anchor_extends_the_selection_to_the_clicked_unit_and_y_copies_it() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 7);
    ok(&mut view, "sel.start", json!({ "mode": "char" }));
    let at = cell_of(&mut view, "gamma_1", 4);

    click(&mut view, at.0, at.1);

    assert_eq!(selected(&mut view).as_deref(), Some("beta, gamma"));
    assert!(is_on(&mut view));
    key(&mut view, "y");
    assert_eq!(copied(), ["beta, gamma"]);
    assert!(!is_on(&mut view), "copying leaves the mode");
}

#[test]
fn a_click_outside_the_mode_does_not_turn_the_column_on() {
    let (mut view, _tmp) = words();
    let at = cell_of(&mut view, "line here", 5);

    click(&mut view, at.0, at.1);

    assert!(!is_on(&mut view));
    assert_eq!(report(&mut view)["line"], 2);
}

// ---- double and triple click, drag in the mode ------------------------

#[test]
fn a_double_click_in_the_mode_selects_the_word_and_the_motions_extend_from_its_end() {
    let (mut view, _tmp) = words();
    column_on(&mut view);
    let at = cell_of(&mut view, "gamma_1", 3);

    double(&mut view, at);

    assert_eq!(selected(&mut view).as_deref(), Some("gamma_1"));
    assert!(is_on(&mut view));
    go(&mut view, "char", "next", 1);
    assert_eq!(selected(&mut view).as_deref(), Some("gamma_1 "));
}

#[test]
fn a_triple_click_in_the_mode_selects_the_line_and_stays_in_the_mode() {
    let (mut view, _tmp) = words();
    column_on(&mut view);
    let at = cell_of(&mut view, "second", 2);

    double(&mut view, at);
    apart(&mut view);
    click(&mut view, at.0, at.1);

    assert_eq!(selected(&mut view).as_deref(), Some("second line here"));
    assert!(is_on(&mut view));
}

#[test]
fn a_drag_in_the_mode_selects_and_the_motions_extend_from_the_release_cell() {
    let (mut view, _tmp) = words();
    column_on(&mut view);
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "gamma", 0);

    drag(&mut view, from, to);

    assert_eq!(selected(&mut view).as_deref(), Some("beta, g"));
    assert!(is_on(&mut view));
    assert_eq!(here(&mut view), (1, 13));
    go(&mut view, "char", "next", 1);
    assert_eq!(selected(&mut view).as_deref(), Some("beta, ga"));
}

#[test]
fn a_drag_backwards_in_the_mode_keeps_the_press_as_the_anchor() {
    let (mut view, _tmp) = words();
    column_on(&mut view);
    let from = cell_of(&mut view, "gamma", 0);
    let to = cell_of(&mut view, "beta", 0);

    drag(&mut view, from, to);

    assert_eq!(selected(&mut view).as_deref(), Some("beta, g"));
    assert_eq!(here(&mut view), (1, 7));
    go(&mut view, "char", "prev", 1);
    assert_eq!(selected(&mut view).as_deref(), Some(" beta, g"));
    go(&mut view, "char", "next", 3);
    assert_eq!(selected(&mut view).as_deref(), Some("ta, g"));
}

#[test]
fn a_drag_in_the_mode_with_copy_on_select_copies_and_leaves_the_mode() {
    let (mut view, _tmp) = words();
    copy_on_select(&mut view, true);
    column_on(&mut view);
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "gamma", 0);

    drag(&mut view, from, to);

    assert_eq!(copied(), ["beta, g"]);
    assert!(!is_on(&mut view));
    assert_eq!(selected(&mut view).as_deref(), Some("beta, g"));
}
