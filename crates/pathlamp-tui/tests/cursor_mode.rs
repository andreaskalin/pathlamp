//! The cursor mode at the level of its commands: with the column cursor
//! on, `sel.start` anchors at the cursor's character and the motions of
//! the column cursor move the selection's free end, the character under
//! the cursor included; `sel.yank target=selection` copies and leaves
//! the mode; a jump and a pane taking the focus leave it, the command
//! prompt does not; and the key context is `cursor` while it lasts. The
//! keys are in `cursor_mode_keys.rs`.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

/// Source lines (from 1): 1 the six words, 2 `second line of words`,
/// 3 blank, 4 `last`.
const WORDS: &str = "one two three four five six\nsecond line of words\n\nlast\n";

fn words() -> (EventLoop, tempfile::TempDir) {
    selecting_wide(WORDS, "doc.txt")
}

fn anchor(view: &mut EventLoop) {
    ok(view, "sel.start", json!({ "mode": "char" }));
}

/// Whether the column cursor is on: `view.cursor` reports a column then.
fn column_is_on(view: &mut EventLoop) -> bool {
    report(view).get("col").is_some()
}

/// Binds `z` in `context` to a command that changes nothing, to ask
/// which context the keys resolve in.
fn probe(view: &mut EventLoop, context: &str) {
    ok(
        view,
        "keys.bind",
        json!({ "context": context, "keys": "z", "command": "view.info" }),
    );
}

/// Whether `z`, bound by [`probe`] in one context only, runs.
fn probed(view: &mut EventLoop) -> bool {
    let fed = ok(view, "keys.feed", json!({ "keys": "z" }));
    fed["dispatched"][0]["command"] == "view.info"
}

fn is_none(error: &Value) -> bool {
    error["code"] == 1002 && error["data"]["kind"] == "sel.none"
}

// ---- the context ------------------------------------------------------

#[test]
fn the_cursor_context_is_in_effect_while_the_column_is_on_and_stays_with_a_selection() {
    let (mut view, _tmp) = words();
    probe(&mut view, "cursor");
    assert!(!probed(&mut view), "the column is off");

    column_on(&mut view);
    assert!(probed(&mut view));

    anchor(&mut view);
    go(&mut view, "word", "next", 1);
    assert!(probed(&mut view), "a selection started in the mode");

    column_off(&mut view);
    assert!(!probed(&mut view));
}

#[test]
fn a_selection_with_the_column_off_is_in_the_select_context_and_not_in_cursor() {
    let (mut view, _tmp) = words();
    probe(&mut view, "select");
    set(&mut view, 0, 3);
    assert!(probed(&mut view), "a selection without the column");

    column_on(&mut view);
    assert!(!probed(&mut view), "the mode's context, not `select`");
}

// ---- anchor and free end ----------------------------------------------

#[test]
fn sel_start_anchors_at_the_cursor_and_the_motions_move_the_free_end_inclusive() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 9);
    anchor(&mut view);
    assert_eq!(selected(&mut view).as_deref(), Some("t"));

    go(&mut view, "word_end", "next", 1);
    assert_eq!(selected(&mut view).as_deref(), Some("three"));
    go(&mut view, "word", "next", 1);
    assert_eq!(selected(&mut view).as_deref(), Some("three f"));
    go(&mut view, "char", "next", 2);
    assert_eq!(selected(&mut view).as_deref(), Some("three fou"));
    ok(&mut view, "view.goto", json!({ "target": "line_end" }));
    assert_eq!(selected(&mut view).as_deref(), Some("three four five six"));
    seek(&mut view, "find", "v", "prev", 1);
    assert_eq!(selected(&mut view).as_deref(), Some("three four fiv"));
    seek(&mut view, "till", "f", "prev", 2);
    assert_eq!(selected(&mut view).as_deref(), Some("three fo"));
    assert_eq!(sel_range(&mut view), Some((8, 16)));
}

#[test]
fn extending_backwards_over_the_anchor_selects_the_other_way_and_keeps_the_anchors_character() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 9);
    anchor(&mut view);
    go(&mut view, "word", "next", 1);
    assert_eq!(selected(&mut view).as_deref(), Some("three f"));

    go(&mut view, "word", "prev", 2);
    assert_eq!(selected(&mut view).as_deref(), Some("two t"));
    ok(&mut view, "view.goto", json!({ "target": "line_start" }));
    assert_eq!(selected(&mut view).as_deref(), Some("one two t"));

    // Back on the anchor the selection is its character alone.
    place(&mut view, 1, 9);
    assert_eq!(selected(&mut view).as_deref(), Some("t"));
}

#[test]
fn the_line_motions_and_view_cursor_move_the_free_end_to_the_cursors_character() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 5);
    anchor(&mut view);

    // Down a line the cursor keeps its column: the `n` of `second`.
    down(&mut view);
    assert_eq!(here(&mut view), (2, 5));
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("two three four five six\nsecon")
    );
    up(&mut view);
    assert_eq!(selected(&mut view).as_deref(), Some("t"));

    place(&mut view, 2, 8);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("two three four five six\nsecond l")
    );
    place(&mut view, 1, 1);
    assert_eq!(selected(&mut view).as_deref(), Some("one t"));
}

#[test]
fn sel_start_by_line_in_the_mode_selects_whole_lines() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 9);
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("one two three four five six\n")
    );
    go(&mut view, "word", "next", 1);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("one two three four five six\n")
    );
    down(&mut view);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("one two three four five six\nsecond line of words\n")
    );

    // Back to characters: the anchor is where the mode was entered.
    anchor(&mut view);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("three four five six\nsecond line of ")
    );
}

#[test]
fn a_range_set_with_the_column_on_stands_until_the_cursor_moves() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 9);
    set(&mut view, 0, 3);
    assert_eq!(selected(&mut view).as_deref(), Some("one"));

    go(&mut view, "char", "next", 1);
    assert_eq!(selected(&mut view).as_deref(), Some("one two th"));
}

#[test]
fn sel_extend_with_the_column_on_puts_the_free_end_until_the_cursor_moves() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 9);
    anchor(&mut view);
    ok(&mut view, "sel.extend", json!({ "to": { "offset": 17 } }));
    assert_eq!(selected(&mut view).as_deref(), Some("three four"));

    go(&mut view, "char", "next", 1);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("th"),
        "from the cursor again"
    );
}

// ---- what is selected -------------------------------------------------

#[test]
fn a_selection_in_a_numbered_code_block_holds_no_gutter_and_no_frame() {
    let doc = "before\n\n```\nl1 x\nl2 y\nl3 z\n```\n\nafter\n";
    let (mut view, _tmp) = selecting(doc, "doc.md", 40, 14);
    toggle(&mut view, "view.code_line_numbers");
    assert!(
        screen(&mut view)
            .iter()
            .any(|row| row.starts_with("│ 2 l2")),
        "the fixture shows its gutter: {:?}",
        screen(&mut view)
    );
    place(&mut view, 4, 1);
    anchor(&mut view);
    down(&mut view);
    down(&mut view);
    ok(&mut view, "view.goto", json!({ "target": "line_end" }));

    let got = selected(&mut view).unwrap();
    assert_eq!(got, "l1 x\nl2 y\nl3 z");
    let (start, end) = sel_range(&mut view).unwrap();
    assert_eq!(got, doc_text(&mut view, start, end));
    for shown in ["│", "┌", "└", " 1 ", " 2 "] {
        assert!(!got.contains(shown), "{shown} in {got:?}");
    }

    // Over the frame's bottom row and on to the text after it: the
    // cursor is never on the frame.
    go(&mut view, "char", "next", 1);
    assert_eq!(here(&mut view), (9, 1));
    let got = selected(&mut view).unwrap();
    assert_eq!(got, "l1 x\nl2 y\nl3 z\n```\n\na");
    let (start, end) = sel_range(&mut view).unwrap();
    assert_eq!(got, doc_text(&mut view, start, end));
}

#[test]
fn a_selection_across_table_cells_is_the_source_between_them_with_no_drawn_bar() {
    let doc = "| ab | cd |\n|---|---|\n| ef | gh |\n";
    let (mut view, _tmp) = selecting(doc, "doc.md", 40, 14);
    place(&mut view, 1, 3);
    anchor(&mut view);
    go(&mut view, "word", "next", 1);
    go(&mut view, "char", "next", 1);

    let got = selected(&mut view).unwrap();
    assert_eq!(got, "ab | cd");
    assert!(!got.contains('│'), "{got:?}");
    let (start, end) = sel_range(&mut view).unwrap();
    assert_eq!(got, doc_text(&mut view, start, end));
}

#[test]
fn what_is_copied_is_sanitised_as_doc_text_is() {
    let doc = "plain a\u{1b}b end\n";
    let (mut view, _tmp) = selecting_wide(doc, "doc.txt");
    place(&mut view, 1, 1);
    anchor(&mut view);
    ok(&mut view, "view.goto", json!({ "target": "line_end" }));
    let (start, end) = sel_range(&mut view).unwrap();
    let expected = doc_text(&mut view, start, end);
    assert!(!expected.contains('\u{1b}'), "{expected:?}");

    ok(&mut view, "sel.yank", json!({ "target": "selection" }));
    assert_eq!(copied(), [expected]);
}

// ---- leaving ----------------------------------------------------------

#[test]
fn yanking_the_selection_in_the_mode_copies_it_once_ends_it_and_turns_the_column_off() {
    let (mut view, _tmp) = words();
    probe(&mut view, "cursor");
    place(&mut view, 1, 9);
    anchor(&mut view);
    go(&mut view, "word_end", "next", 2);

    ok(&mut view, "sel.yank", json!({ "target": "selection" }));

    assert_eq!(copied(), ["three four"]);
    assert_eq!(selected(&mut view), None);
    assert!(!column_is_on(&mut view));
    assert!(!probed(&mut view));
}

#[test]
fn a_yank_with_nothing_selected_or_refused_stays_in_the_mode() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 9);
    let error = dispatch(&mut view, "sel.yank", json!({ "target": "selection" })).unwrap_err();
    assert!(is_none(&error), "{error}");
    assert!(column_is_on(&mut view));

    anchor(&mut view);
    refuse_copies(true);
    dispatch(&mut view, "sel.yank", json!({ "target": "selection" })).unwrap_err();
    assert!(column_is_on(&mut view));
    assert_eq!(selected(&mut view).as_deref(), Some("t"));
    assert!(copied().is_empty());
}

#[test]
fn yanking_the_line_in_the_mode_stays_in_it() {
    let (mut view, _tmp) = words();
    place(&mut view, 2, 3);
    anchor(&mut view);
    ok(&mut view, "sel.yank", json!({ "target": "line" }));
    assert_eq!(copied(), ["second line of words"]);
    assert!(column_is_on(&mut view));
    assert_eq!(selected(&mut view).as_deref(), Some("c"));
}

#[test]
fn turning_the_column_off_leaves_with_nothing_copied_and_no_selection() {
    let (mut view, _tmp) = words();
    place(&mut view, 1, 9);
    anchor(&mut view);
    go(&mut view, "word", "next", 1);

    column_off(&mut view);

    assert!(copied().is_empty());
    assert_eq!(selected(&mut view), None);
    assert!(!column_is_on(&mut view));
}

fn in_the_mode_with_a_selection() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = words();
    place(&mut view, 1, 9);
    anchor(&mut view);
    go(&mut view, "word", "next", 1);
    assert_eq!(selected(&mut view).as_deref(), Some("three f"));
    (view, tmp)
}

fn left(view: &mut EventLoop) {
    assert!(!column_is_on(view), "the column is off");
    assert_eq!(selected(view), None, "the selection is cleared");
    assert!(copied().is_empty());
}

#[test]
fn a_jump_within_the_document_leaves_the_mode() {
    let (mut view, _tmp) = in_the_mode_with_a_selection();
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();

    ok(&mut view, "nav.goto", json!({ "path": path, "line": 4 }));
    left(&mut view);

    column_on(&mut view);
    anchor(&mut view);
    ok(&mut view, "nav.back", json!({}));
    left(&mut view);
}

#[test]
fn a_jump_to_another_document_leaves_the_mode() {
    let (mut view, _tmp) = in_the_mode_with_a_selection();
    let (_tmp, other) = file("other.txt", "elsewhere\n");

    ok(
        &mut view,
        "nav.goto",
        json!({ "path": other.to_str().unwrap() }),
    );
    left(&mut view);

    ok(&mut view, "nav.back", json!({}));
    left(&mut view);
}

#[test]
fn a_pane_taking_the_focus_leaves_the_mode() {
    let (mut view, _tmp) = in_the_mode_with_a_selection();

    ok(&mut view, "pane.open", json!({ "name": "toc" }));
    assert_eq!(focus(&mut view), "toc");
    left(&mut view);

    // Back in the document the mode is not come back to.
    ok(&mut view, "pane.focus", json!({ "name": "document" }));
    left(&mut view);
}

#[test]
fn a_pane_opened_without_the_focus_does_not_leave_the_mode() {
    let (mut view, _tmp) = in_the_mode_with_a_selection();
    ok(
        &mut view,
        "pane.open",
        json!({ "name": "toc", "focus": false }),
    );
    assert!(column_is_on(&mut view));
    assert_eq!(selected(&mut view).as_deref(), Some("three f"));
}

#[test]
fn the_command_prompt_opening_keeps_the_mode() {
    let (mut view, _tmp) = in_the_mode_with_a_selection();

    ok(&mut view, "prompt.open", json!({ "kind": "command" }));
    assert!(column_is_on(&mut view));
    assert_eq!(selected(&mut view).as_deref(), Some("three f"));

    ok(&mut view, "prompt.abort", json!({}));
    assert!(column_is_on(&mut view));
    assert_eq!(selected(&mut view).as_deref(), Some("three f"));
}

#[test]
fn a_column_turned_on_while_a_pane_has_the_focus_stays_and_is_the_mode_once_the_document_has_it() {
    let (mut view, _tmp) = words();
    probe(&mut view, "cursor");
    ok(&mut view, "pane.open", json!({ "name": "toc" }));

    column_on(&mut view);
    assert!(column_is_on(&mut view));
    assert!(!probed(&mut view), "the pane has the keys");

    ok(&mut view, "pane.focus", json!({ "name": "document" }));
    assert!(column_is_on(&mut view));
    assert!(probed(&mut view));
}

#[test]
fn a_selection_made_without_the_column_is_kept_by_a_pane_taking_the_focus() {
    let (mut view, _tmp) = words();
    set(&mut view, 0, 3);
    ok(&mut view, "pane.open", json!({ "name": "toc" }));
    assert_eq!(selected(&mut view).as_deref(), Some("one"));
}
