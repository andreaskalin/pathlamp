//! Searching in the cursor mode: the search prompt (`/`, `?`) keeps the
//! mode, accepting a search and `search.next` and `search.prev` put the
//! column cursor on the first character of the match, a selection's free
//! end goes with it, and cancelling puts the cursor and the view back.
//! The jumps that are no search (history, a mark, another document) still
//! leave the mode (`cursor_mode.rs`); the command prompt keeps it too
//! (`prompt_keeps_selection.rs`).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// Source lines (from 1): 1 to 4 plain, 5 `five needle one`, 30 `thirty
/// needle two`, 31 to 39 plain, 40 `forty needle three`.
fn text() -> String {
    let mut text = String::new();
    for line in 1..=40 {
        text.push_str(
            match line {
                5 => "five needle one\n".to_owned(),
                30 => "thirty needle two\n".to_owned(),
                40 => "forty needle three\n".to_owned(),
                n => format!("plain {n}\n"),
            }
            .as_str(),
        );
    }
    text
}

fn doc() -> (EventLoop, tempfile::TempDir) {
    selecting_wide(&text(), "doc.txt")
}

fn is_on(view: &mut EventLoop) -> bool {
    report(view).get("col").is_some()
}

fn top(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["top"].as_u64().unwrap()
}

/// Types `pattern` into the open search prompt.
fn type_in(view: &mut EventLoop, pattern: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": pattern }),
    );
}

fn search(view: &mut EventLoop, pattern: &str) {
    key(view, "/");
    type_in(view, pattern);
    key(view, "enter");
}

/// Whether the keys resolve in the `cursor` context: `z`, bound there
/// only, runs.
fn in_the_cursor_context(view: &mut EventLoop) -> bool {
    ok(
        view,
        "keys.bind",
        json!({ "context": "cursor", "keys": "z", "command": "view.info" }),
    );
    let fed = ok(view, "keys.feed", json!({ "keys": "z" }));
    fed["dispatched"][0]["command"] == "view.info"
}

fn anchor(view: &mut EventLoop) {
    ok(view, "sel.start", json!({ "mode": "char" }));
}

// ---- accepting and cancelling -----------------------------------------

#[test]
fn accepting_a_search_in_the_mode_puts_the_cursor_on_the_first_character_of_the_match() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);

    key(&mut view, "/");
    assert!(is_on(&mut view), "the prompt opening keeps the mode");
    type_in(&mut view, "needle");
    key(&mut view, "enter");

    assert!(is_on(&mut view));
    assert_eq!(here(&mut view), (5, 6));
    assert!(in_the_cursor_context(&mut view));
}

#[test]
fn a_backward_search_in_the_mode_goes_to_the_match_before_the_cursor() {
    let (mut view, _tmp) = doc();
    place(&mut view, 32, 1);

    key(&mut view, "?");
    assert!(is_on(&mut view));
    type_in(&mut view, "needle");
    key(&mut view, "enter");

    assert_eq!(here(&mut view), (30, 8));
    assert!(in_the_cursor_context(&mut view));
}

#[test]
fn cancelling_a_search_in_the_mode_puts_the_cursor_and_the_view_back_and_keeps_the_mode() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    let (at, shown) = (here(&mut view), top(&mut view));

    key(&mut view, "/");
    type_in(&mut view, "needle two");
    assert_ne!(top(&mut view), shown, "the incremental search scrolls");
    key(&mut view, "esc");

    assert!(is_on(&mut view));
    assert_eq!(here(&mut view), at);
    assert_eq!(top(&mut view), shown);
    assert!(in_the_cursor_context(&mut view));
}

#[test]
fn a_cursor_moved_by_rows_is_where_it_was_while_typing_and_after_cancelling() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    go(&mut view, "row", "next", 2);
    let at = here(&mut view);
    assert_eq!(at.0, 4);

    key(&mut view, "/");
    type_in(&mut view, "needle");
    assert_eq!(here(&mut view), at);
    key(&mut view, "esc");

    assert_eq!(here(&mut view), at);
    assert!(is_on(&mut view));
}

#[test]
fn the_cursor_stays_where_it_was_while_the_search_is_typed_and_the_mode_stays_on() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);

    key(&mut view, "/");
    type_in(&mut view, "needle");

    assert!(is_on(&mut view));
    assert_eq!(here(&mut view), (2, 3));
}

#[test]
fn typing_in_the_search_prompt_types_it_and_does_not_run_the_cursor_keys() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    key(&mut view, "/");
    key(&mut view, "j");
    key(&mut view, "y");

    key(&mut view, "esc");
    assert_eq!(here(&mut view), (2, 3));
    assert!(copied().is_empty());
}

// ---- n and N ----------------------------------------------------------

#[test]
fn n_and_capital_n_move_the_cursor_from_match_to_match() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    search(&mut view, "needle");
    assert_eq!(here(&mut view), (5, 6));

    key(&mut view, "n");
    assert_eq!(here(&mut view), (30, 8));
    assert!(in_the_cursor_context(&mut view));

    key(&mut view, "n");
    assert_eq!(here(&mut view), (40, 7));

    key(&mut view, "N");
    assert_eq!(here(&mut view), (30, 8));
    assert!(is_on(&mut view));
}

#[test]
fn n_at_the_last_match_does_what_it_does_outside_the_mode_and_the_mode_stays() {
    let (mut outside, _tmp) = doc();
    ok(&mut outside, "view.cursor", json!({ "line": 2 }));
    search(&mut outside, "needle");
    ok(&mut outside, "search.next", json!({}));
    ok(&mut outside, "search.next", json!({}));
    let wrapped = ok(&mut outside, "search.next", json!({}));

    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    search(&mut view, "needle");
    key(&mut view, "n");
    key(&mut view, "n");
    key(&mut view, "n");

    assert!(is_on(&mut view));
    assert_eq!(wrapped["wrapped"], true);
    assert_eq!(here(&mut view).0, wrapped["pos"]["line"]);
    assert_eq!(here(&mut view), (5, 6));
}

#[test]
fn search_next_run_as_a_command_in_the_mode_moves_the_cursor_too() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    search(&mut view, "needle");

    ok(&mut view, "search.next", json!({}));

    assert!(is_on(&mut view));
    assert_eq!(here(&mut view), (30, 8));
}

// ---- a selection ------------------------------------------------------

#[test]
fn with_an_anchor_accepting_a_search_and_n_extend_the_selection_to_the_match() {
    let (mut view, _tmp) = doc();
    place(&mut view, 4, 3);
    anchor(&mut view);

    search(&mut view, "needle");
    assert_eq!(selected(&mut view).as_deref(), Some("ain 4\nfive n"));

    key(&mut view, "n");
    let selected = selected(&mut view).unwrap();
    assert!(
        selected.starts_with("ain 4\nfive needle one\n"),
        "{selected}"
    );
    assert!(selected.ends_with("thirty n"), "{selected}");
}

#[test]
fn y_after_a_search_copies_from_the_anchor_to_the_match() {
    let (mut view, _tmp) = doc();
    place(&mut view, 4, 3);
    anchor(&mut view);
    search(&mut view, "needle");

    key(&mut view, "y");

    assert_eq!(copied(), vec!["ain 4\nfive n".to_owned()]);
    assert!(!is_on(&mut view), "yanking leaves the mode");
}

#[test]
fn cancelling_a_search_keeps_the_selection_as_it_was() {
    let (mut view, _tmp) = doc();
    place(&mut view, 4, 3);
    anchor(&mut view);
    go(&mut view, "char", "next", 2);
    let before = selected(&mut view);

    key(&mut view, "/");
    type_in(&mut view, "needle");
    key(&mut view, "esc");

    assert_eq!(selected(&mut view), before);
    assert!(is_on(&mut view));
}

// ---- the view ---------------------------------------------------------

#[test]
fn a_match_off_the_screen_scrolls_the_view_as_outside_the_mode_and_the_cursor_is_on_it() {
    let (mut outside, _tmp) = doc();
    search(&mut outside, "two");
    let scrolled = top(&mut outside);
    assert!(scrolled > 0);

    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    search(&mut view, "two");

    assert_eq!(top(&mut view), scrolled);
    assert_eq!(here(&mut view), (30, 15));
}

#[test]
fn a_match_on_the_screen_does_not_move_the_view() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    assert_eq!(top(&mut view), 0);

    search(&mut view, "needle one");

    assert_eq!(here(&mut view), (5, 6));
    assert_eq!(top(&mut view), 0);
}

// ---- what still leaves the mode ---------------------------------------

#[test]
fn the_history_after_a_search_leaves_the_mode() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    search(&mut view, "needle");
    assert!(is_on(&mut view));

    ok(&mut view, "nav.back", json!({}));

    assert!(!is_on(&mut view));
    assert_eq!(selected(&mut view), None);
}

#[test]
fn a_jump_while_the_search_prompt_is_not_open_still_leaves_the_mode() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    search(&mut view, "needle");
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();

    ok(&mut view, "nav.goto", json!({ "path": path, "line": 12 }));

    assert!(!is_on(&mut view));
}

#[test]
fn the_command_prompt_keeps_the_mode_too() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);

    key(&mut view, ":");

    assert!(is_on(&mut view));
}

#[test]
fn a_pane_taking_the_focus_after_a_search_leaves_the_mode() {
    let (mut view, _tmp) = doc();
    place(&mut view, 2, 3);
    search(&mut view, "needle");

    ok(&mut view, "pane.open", json!({ "name": "toc" }));

    assert!(!is_on(&mut view));
}

// ---- outside the mode -------------------------------------------------

#[test]
fn outside_the_mode_a_search_does_not_turn_the_cursor_on() {
    let (mut view, _tmp) = doc();

    search(&mut view, "needle");
    key(&mut view, "n");

    assert!(!is_on(&mut view));
}

// ---- a cursor on a row that is not the first of its line ---------------

/// Source lines (from 1): 1 `intro words`, 2 blank, 3 `## Heading here`
/// (drawn with a spacer row above it), 4 blank, 5 a paragraph of one
/// source line that wraps at 40 columns.
const MARKDOWN: &str = "intro words\n\n## Heading here\n\nalpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon\n";

fn markdown() -> (EventLoop, tempfile::TempDir) {
    selecting(MARKDOWN, "doc.md", 40, 14)
}

/// The cursor's `(col, index, offset)` and the first cell drawn
/// reversed, which is the cursor's: the search marks that go with the
/// pattern typed come and go.
fn state(view: &mut EventLoop) -> (Vec<serde_json::Value>, Option<Cell>) {
    let at = report(view);
    let shown = vec![at["col"].clone(), at["index"].clone(), at["offset"].clone()];
    (shown, highlight(view, 40, 14).first().copied())
}

/// Puts the cursor on `pattern`'s match by a search, in the mode, and
/// checks that nothing typed afterwards moves it, and that cancelling
/// puts it back, the cell drawn where it was.
fn holds(view: &mut EventLoop, line: u64, index: u64, pattern: &str) {
    column_on(view);
    search(view, pattern);
    let at = report(view);
    // The fixture: the row of the match is not the first layout row
    // that starts at its source line (the spacer row above a heading,
    // the first row of a wrapped line).
    assert_eq!(
        (at["line"].as_u64(), at["index"].as_u64()),
        (Some(line), Some(index))
    );
    let before = state(view);
    assert!(before.1.is_some(), "the cursor is drawn");

    key(view, "/");
    type_in(view, "zzzz");
    assert_eq!(state(view), before, "typing what is not found");
    key(view, "esc");
    assert_eq!(state(view), before, "cancelling it");

    key(view, "/");
    type_in(view, "intro");
    key(view, "esc");
    assert_eq!(state(view), before, "cancelling what was found elsewhere");
    assert!(is_on(view));
}

#[test]
fn a_cursor_on_a_heading_under_its_spacer_row_stays_while_typing_and_after_cancelling() {
    let (mut view, _tmp) = markdown();
    holds(&mut view, 3, 3, "Heading");
}

#[test]
fn a_cursor_on_the_second_row_of_a_wrapped_line_stays_while_typing_and_after_cancelling() {
    let (mut view, _tmp) = markdown();
    holds(&mut view, 5, 6, "kappa");
}

#[test]
fn a_cursor_under_a_spacer_row_survives_a_match_off_the_screen_typed_on_the_way() {
    let mut text = String::from("intro words\n\n## Heading here\n\n");
    for n in 1..=30 {
        text.push_str(&format!("filler {n}\n\n"));
    }
    text.push_str("last zebra word\n");
    let (mut view, _tmp) = selecting(&text, "doc.md", 40, 14);
    column_on(&mut view);
    search(&mut view, "Heading");
    let before = state(&mut view);
    assert_eq!(report(&mut view)["index"], 3, "the fixture: under a spacer");
    let shown = top(&mut view);

    key(&mut view, "/");
    type_in(&mut view, "zebra");
    assert_ne!(top(&mut view), shown, "the match is off the screen");
    type_in(&mut view, "zzzz");
    assert_eq!(state(&mut view), before, "typing what is not found");
    key(&mut view, "esc");

    assert_eq!(state(&mut view), before);
    assert_eq!(top(&mut view), shown);
}
