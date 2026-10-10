//! Selecting with the mouse: a left-button drag selects by character
//! from the press cell to the pointer, through the layout's position
//! map, and releasing copies it.
//!
//! What the terminal layer delivers for a drag, and so what these tests
//! send: one `Mouse::Motion { from, to }` for every motion report with
//! the button held (`from` the press cell, `to` the pointer), then at
//! the release one `Mouse::Drag { from, to }`, or a `Mouse::Click` when
//! the release is at the press cell. A press alone is no event.
//!
//! Decisions where the story is silent (each is pinned by a test here):
//!
//! * The selection is the source between the two mapped offsets, the
//!   lower one up to but not including the higher one: the cell under
//!   the pointer when dragging forward, or the cell the press was on
//!   when dragging back, is not in it. This is `sel.set`'s range from
//!   the anchor to the position, as the story has it.
//! * A cell that shows nothing of the source stands for the nearest
//!   position on its row: the row's start for a gutter cell, its end
//!   (before the line end) for space right of the text; a row with no
//!   line clamps to the nearest row that has one.
//! * A drag that starts outside the document area does not select; one
//!   that starts in it and moves outside is clamped to the document
//!   area. Dragging does not scroll.
//! * A motion back to the press cell selects nothing.

mod mouse_common;
mod mouse_select_common;

use codeless_tui::mouse::{Hit, hit, source_offset};
use codeless_tui::{EventLoop, Viewing};
use mouse_select_common::*;
use serde_json::json;

const UNKNOWN_METHOD: i64 = -32601;
const NO_SELECTION: i64 = 1002;

const WORDS: &str = "alpha beta gamma delta\nsecond line here\nthird line ends\n";
const CODE: &str = "Intro line.\n\n```rust\nfn main() {\n    let x = 1;\n    println!(\"{x}\");\n}\n```\n\nAfter.\n";
const NUMBERED: &str = "alpha\nbeta\ngamma\ndelta\n";

fn find(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("{needle:?} is not in {text:?}"))
}

fn no_selection(view: &mut EventLoop) {
    let error = dispatch(view, "sel.get", json!({})).unwrap_err();
    assert_ne!(error["code"], UNKNOWN_METHOD, "sel.get is a command");
    assert_eq!(error["code"], NO_SELECTION, "{error}");
}

fn status_line(view: &mut EventLoop) -> String {
    status(view)
}

/// The first character a clipboard must not receive.
fn forbidden(text: &str) -> Option<char> {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().find_map(|(i, &c)| {
        let bad = match c {
            '\t' | '\n' => false,
            '\r' => chars.get(i + 1) != Some(&'\n'),
            '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' => true,
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => true,
            _ => false,
        };
        bad.then_some(c)
    })
}

// ----- acceptance 1: no line numbers, no frame

#[test]
fn dragging_down_a_numbered_code_block_selects_the_code_and_no_number_or_frame() {
    let mut view = selecting(CODE, "doc.md", 50, 16);
    toggle(&mut view, "view.code_line_numbers");
    let from = cell_of(&mut view, "fn main", 0);
    let to = cell_of(&mut view, "println", 0);
    assert!(from.0 > 3, "the fixture draws a gutter: {from:?}");

    motion(&mut view, from, to);

    let wanted = &CODE[find(CODE, "fn main")..find(CODE, "println")];
    assert_eq!(wanted, "fn main() {\n    let x = 1;\n    ");
    let got = selected(&mut view).expect("a selection");
    assert_eq!(got, wanted);
    for frame in ['┌', '│', '└', '─'] {
        assert!(!got.contains(frame), "{got:?}");
    }
    release(&mut view, from, to);
    assert_eq!(copied(), [wanted]);
}

#[test]
fn dragging_down_a_numbered_source_file_selects_the_source_and_no_line_number() {
    let mut view = selecting(NUMBERED, "doc.txt", 40, 12);
    toggle(&mut view, "view.line_numbers");
    let from = cell_of(&mut view, "alpha", 0);
    let to = cell_of(&mut view, "gamma", 2);
    assert!(from.0 > 1, "the fixture draws a gutter: {from:?}");

    motion(&mut view, from, to);

    assert_eq!(selected(&mut view).as_deref(), Some("alpha\nbeta\nga"));
    release(&mut view, from, to);
    assert_eq!(copied(), ["alpha\nbeta\nga"]);
}

#[test]
fn a_drag_that_starts_in_the_number_gutter_starts_at_the_start_of_its_row() {
    let mut view = selecting(NUMBERED, "doc.txt", 40, 12);
    toggle(&mut view, "view.line_numbers");
    let (_, row) = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "delta", 0);

    motion(&mut view, (1, row), to);

    assert_eq!(selected(&mut view).as_deref(), Some("beta\ngamma\n"));
}

// ----- acceptance 2: one cell

#[test]
fn a_press_and_release_on_one_cell_clears_a_selection_and_copies_nothing() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    set(&mut view, 0, 5);
    let cursor_before = cursor(&mut view);
    let at = cell_of(&mut view, "line", 1);

    release(&mut view, at, at);

    no_selection(&mut view);
    assert!(copied().is_empty(), "{:?}", copied());
    assert_eq!(cursor(&mut view), cursor_before, "the cursor did not move");
    assert_eq!(current(&mut view), "doc.txt");
}

#[test]
fn a_press_and_release_on_a_link_with_a_selection_clears_it_and_follows_nothing() {
    let mut view = selecting("[go](other.md) and words\n", "start.md", 40, 12);
    set(&mut view, 15, 20);
    let at = cell_of(&mut view, "go", 0);

    release(&mut view, at, at);

    no_selection(&mut view);
    assert_eq!(current(&mut view), "start.md");
    assert!(copied().is_empty());
}

#[test]
fn a_drag_that_comes_back_to_its_press_cell_selects_nothing_and_copies_nothing() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "beta", 0);
    let away = cell_of(&mut view, "gamma", 0);

    motion(&mut view, from, away);
    assert!(selected(&mut view).is_some(), "the drag selects while away");
    motion(&mut view, from, from);
    no_selection(&mut view);
    release(&mut view, from, from);

    no_selection(&mut view);
    assert!(copied().is_empty());
}

#[test]
fn two_cells_of_one_wide_character_are_the_same_position_and_nothing_is_copied() {
    let text = "日本語 text\nsecond\n";
    let mut view = selecting(text, "doc.txt", 40, 12);
    let (col, row) = cell_of(&mut view, "日", 0);
    let offset = |view: &mut EventLoop, col| source_offset(view.view_mut(), col, row);
    assert_eq!(
        offset(&mut view, col),
        offset(&mut view, col + 1),
        "premise: both cells of the wide character map to one offset"
    );
    set(&mut view, 15, 21);

    motion(&mut view, (col, row), (col + 1, row));
    release(&mut view, (col, row), (col + 1, row));

    no_selection(&mut view);
    assert!(copied().is_empty(), "{:?}", copied());
}

// ----- acceptance 3: release copies

#[test]
fn releasing_after_a_drag_hands_clip_copy_the_dragged_text_and_ends_the_selection() {
    let mut view = selecting_wide(WORDS, "doc.txt");
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "gamma", 0);

    drag(&mut view, from, to);

    assert_eq!(copied(), ["beta "]);
    no_selection(&mut view);
}

#[test]
fn the_message_line_says_how_much_was_copied() {
    let mut view = selecting_wide(WORDS, "doc.txt");
    let from = cell_of(&mut view, "alpha", 0);
    let to = cell_of(&mut view, "second", 0);
    assert!(!status_line(&mut view).contains("copied"));

    drag(&mut view, from, to);

    let wanted = &WORDS[..find(WORDS, "second")];
    assert_eq!(copied(), [wanted]);
    let message = status_line(&mut view);
    assert!(
        message.contains(&wanted.len().to_string()),
        "{} bytes in {message:?}",
        wanted.len()
    );
}

#[test]
fn nothing_is_copied_while_the_button_is_still_held_and_the_selection_follows_the_pointer() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "gamma", 0);

    motion(&mut view, from, to);

    assert_eq!(selected(&mut view).as_deref(), Some("beta "));
    assert!(copied().is_empty());
}

#[test]
fn a_drag_whose_motion_was_never_reported_selects_and_copies_the_same() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "line", 0);

    drag_jump(&mut view, from, to);

    let wanted = &WORDS[find(WORDS, "beta")..find(WORDS, "line")];
    assert_eq!(copied(), [wanted]);
    no_selection(&mut view);
}

#[test]
fn a_second_drag_after_a_copy_copies_again() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let alpha = cell_of(&mut view, "alpha", 0);
    let beta = cell_of(&mut view, "beta", 0);
    let gamma = cell_of(&mut view, "gamma", 0);

    drag(&mut view, alpha, beta);
    drag(&mut view, beta, gamma);

    assert_eq!(copied(), ["alpha ", "beta "]);
}

#[test]
fn a_refused_copy_leaves_the_selection_and_the_message_line_shows_the_refusal() {
    let mut view = selecting_wide(WORDS, "doc.txt");
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "gamma", 0);
    refuse_copies(true);

    drag(&mut view, from, to);

    assert!(copied().is_empty());
    assert_eq!(selected(&mut view).as_deref(), Some("beta "));
    let message = status_line(&mut view);
    assert!(
        message.contains("the text is more than one copy takes"),
        "{message:?}"
    );
}

// ----- acceptance 4: tables

const WIDE: &str = "\
short words

| name-aaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| row1-aaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |

tail
";

fn wide_table() -> EventLoop {
    selecting(WIDE, "wide.md", 40, 12)
}

#[test]
fn a_drag_across_a_wide_tables_column_separators_leaves_the_separators_out() {
    let mut view = wide_table();
    let from = cell_of(&mut view, "row1-aaaa", 0);
    let to = cell_of(&mut view, "b2-b", 0);
    let row = usize::from(from.1) - 1;
    assert!(
        screen(&mut view)[row].contains('│'),
        "the fixture draws separators"
    );
    let (a, b) = (
        source_offset(view.view_mut(), from.0, from.1).unwrap(),
        source_offset(view.view_mut(), to.0, to.1).unwrap(),
    );
    assert_eq!((a, b), (find(WIDE, "row1-aaaa"), find(WIDE, "b2-bbbb")));

    motion(&mut view, from, to);

    let got = selected(&mut view).unwrap();
    assert_eq!(got, &WIDE[a..b]);
    assert!(!got.contains('│'), "{got:?}");
    release(&mut view, from, to);
    assert_eq!(copied(), [&WIDE[a..b]]);
}

#[test]
fn scrolled_sideways_a_drag_selects_the_cells_as_drawn_across_the_frozen_column() {
    let mut view = wide_table();
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    assert_eq!(info(&mut view)["hscroll"], 20);
    let from = cell_of(&mut view, "row1-aaaa", 0);
    let to = cell_of(&mut view, "c2-c", 0);

    motion(&mut view, from, to);

    let wanted = &WIDE[find(WIDE, "row1-aaaa")..find(WIDE, "c2-ccc")];
    assert_eq!(selected(&mut view).as_deref(), Some(wanted));

    let scrolled_from = cell_of(&mut view, "c1-c", 0);
    motion(&mut view, scrolled_from, to);
    let wanted = &WIDE[find(WIDE, "c1-ccc")..find(WIDE, "c2-ccc")];
    assert_eq!(selected(&mut view).as_deref(), Some(wanted));
}

// ----- following the pointer

#[test]
fn after_each_motion_the_selection_is_the_range_from_the_press_to_the_pointer() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "beta", 0);
    for needle in ["gamma", "delta", "line", "third", "ends"] {
        let to = cell_of(&mut view, needle, 0);
        motion(&mut view, from, to);
        let (a, b) = (find(WORDS, "beta"), find(WORDS, needle));
        assert_eq!(sel_range(&mut view), Some((a.min(b), a.max(b))), "{needle}");
    }
    for needle in ["alpha", "second"] {
        let to = cell_of(&mut view, needle, 0);
        motion(&mut view, from, to);
        let (a, b) = (find(WORDS, "beta"), find(WORDS, needle));
        assert_eq!(sel_range(&mut view), Some((a.min(b), a.max(b))), "{needle}");
    }
}

#[test]
fn dragging_up_or_left_gives_the_same_text_as_dragging_down_or_right() {
    for (first, second) in [("beta", "line"), ("beta", "alpha"), ("ends", "gamma")] {
        let (a, b) = (find(WORDS, first), find(WORDS, second));
        let wanted = &WORDS[a.min(b)..a.max(b)];
        let mut results = Vec::new();
        for backwards in [false, true] {
            let mut view = selecting(WORDS, "doc.txt", 40, 12);
            let (x, y) = (cell_of(&mut view, first, 0), cell_of(&mut view, second, 0));
            let (lo, hi) = if a < b { (x, y) } else { (y, x) };
            let (press, to) = if backwards { (hi, lo) } else { (lo, hi) };
            motion(&mut view, press, to);
            assert_eq!(
                selected(&mut view).as_deref(),
                Some(wanted),
                "{first} {second}"
            );
            release(&mut view, press, to);
            results.push(copied());
        }
        assert_eq!(results, [vec![wanted.to_owned()], vec![wanted.to_owned()]]);
    }
}

#[test]
fn the_highlight_covers_exactly_the_cells_of_the_selected_text() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "line", 0);

    motion(&mut view, from, to);

    // "beta gamma delta" to the end of the first row, "second " on the next.
    let first_row = from.1;
    let mut wanted: Vec<Cell> = (from.0..=22).map(|col| (col, first_row)).collect();
    wanted.extend((1..=7).map(|col| (col, first_row + 1)));
    assert_eq!(highlight(&view, 40, 12), wanted);
}

#[test]
fn the_highlight_follows_the_pointer_back_and_forth() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "beta", 0);
    let gamma = cell_of(&mut view, "gamma", 0);
    let alpha = cell_of(&mut view, "alpha", 0);

    motion(&mut view, from, gamma);
    assert_eq!(highlight(&view, 40, 12).len(), 5);
    motion(&mut view, from, alpha);
    assert_eq!(
        highlight(&view, 40, 12),
        (alpha.0..from.0)
            .map(|col| (col, from.1))
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_drag_replaces_a_selection_made_with_the_keyboard() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    set(&mut view, 0, 3);
    let from = cell_of(&mut view, "gamma", 0);
    let to = cell_of(&mut view, "delta", 0);

    motion(&mut view, from, to);

    assert_eq!(selected(&mut view).as_deref(), Some("gamma "));
}

#[test]
fn a_drag_that_starts_on_a_link_selects_and_follows_nothing() {
    let mut view = selecting("[go](other.md) and words here\n", "start.md", 40, 12);
    let from = cell_of(&mut view, "go", 0);
    let to = cell_of(&mut view, "words", 0);

    drag(&mut view, from, to);

    assert_eq!(current(&mut view), "start.md");
    assert_eq!(copied(), ["go and "]);
}

// ----- cells that show nothing of the source

#[test]
fn space_right_of_a_short_line_is_the_end_of_that_line() {
    let mut view = selecting(NUMBERED, "doc.txt", 40, 12);
    toggle(&mut view, "view.line_numbers");
    let from = cell_of(&mut view, "alpha", 0);
    let (_, row) = cell_of(&mut view, "beta", 0);

    motion(&mut view, from, (35, row));

    assert_eq!(selected(&mut view).as_deref(), Some("alpha\nbeta"));
}

#[test]
fn a_drag_that_starts_in_space_right_of_a_short_line_starts_at_its_end() {
    let mut view = selecting(NUMBERED, "doc.txt", 40, 12);
    let (_, row) = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "delta", 0);

    motion(&mut view, (35, row), to);

    assert_eq!(selected(&mut view).as_deref(), Some("\ngamma\n"));
}

#[test]
fn rows_below_the_last_line_clamp_to_the_end_of_the_last_line() {
    let mut view = selecting(NUMBERED, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "alpha", 0);

    motion(&mut view, from, (5, 10));

    assert_eq!(
        selected(&mut view).as_deref(),
        Some("alpha\nbeta\ngamma\ndelta")
    );
}

// ----- chrome, panes and the edge of the screen

const LINES: &str = "line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nline 9\nline 10\nline 11\nline 12\nline 13\nline 14\nline 15\n";

fn range_after(setup: impl Fn(&mut EventLoop), from: Cell, to: Cell) -> Option<(usize, usize)> {
    let mut view = selecting(LINES, "doc.txt", 40, 10);
    setup(&mut view);
    motion(&mut view, from, to);
    sel_range(&mut view)
}

#[test]
fn a_drag_that_ends_over_the_status_row_or_the_breadcrumbs_is_clamped_to_the_document() {
    let from = (3, 5);
    assert_eq!(
        range_after(|_| {}, from, (5, 10)),
        range_after(|_| {}, from, (5, 9)),
        "the status row is the last document row"
    );
    assert!(range_after(|_| {}, from, (5, 9)).is_some());
    assert_eq!(
        range_after(|_| {}, from, (5, 1)),
        range_after(|_| {}, from, (5, 2)),
        "the breadcrumbs are the first document row"
    );
    assert!(range_after(|_| {}, from, (5, 2)).is_some());
}

#[test]
fn a_drag_that_ends_outside_the_screen_is_clamped_to_the_document_area() {
    let from = (3, 5);
    let left = range_after(|_| {}, from, (1, 7));
    assert!(left.is_some());
    assert_eq!(range_after(|_| {}, from, (0, 7)), left);
    let right = range_after(|_| {}, from, (40, 7));
    assert!(right.is_some());
    assert_eq!(range_after(|_| {}, from, (41, 7)), right);
    assert_eq!(range_after(|_| {}, from, (u16::MAX, 7)), right);
    let bottom = range_after(|_| {}, from, (5, 9));
    assert_eq!(range_after(|_| {}, from, (5, 11)), bottom);
    assert_eq!(range_after(|_| {}, from, (5, u16::MAX)), bottom);
    assert_eq!(
        range_after(|_| {}, from, (u16::MAX, u16::MAX)),
        range_after(|_| {}, from, (40, 9))
    );
}

#[test]
fn a_drag_that_ends_over_a_pane_is_clamped_to_the_documents_first_column() {
    let setup = |view: &mut EventLoop| {
        ok(view, "pane.toggle", json!({"name": "toc"}));
        ok(view, "pane.focus", json!({"name": "document"}));
    };
    let mut probe = selecting(LINES, "doc.txt", 80, 12);
    setup(&mut probe);
    let doc = (1..=80)
        .find(|&col| matches!(hit(probe.view_mut(), col, 4), Hit::Document(_)))
        .unwrap();
    let run = |to: Cell| {
        let mut view = selecting(LINES, "doc.txt", 80, 12);
        setup(&mut view);
        motion(&mut view, (doc + 4, 6), to);
        sel_range(&mut view)
    };
    let edge = run((doc, 4));
    assert!(edge.is_some());
    assert_eq!(run((5, 4)), edge);
    assert_eq!(run((doc - 1, 4)), edge);
}

// ----- sanitising

#[test]
fn what_a_drag_copies_is_what_doc_text_returns_for_the_range_and_holds_no_control() {
    let text = "x\u{1b}[31mred\u{7}bell\u{85}c1\u{202e}rtl end\nsecond line\nthird\n";
    let mut view = selecting(text, "doc.txt", 60, 12);
    let from = cell_of(&mut view, "x", 0);
    let to = cell_of(&mut view, "third", 0);
    let end = find(text, "third");

    drag(&mut view, from, to);

    let wanted = doc_text(&mut view, 0, end);
    assert_eq!(copied(), std::slice::from_ref(&wanted));
    assert_eq!(forbidden(&wanted), None, "{wanted:?}");
    assert!(wanted.contains("second line"));
}
