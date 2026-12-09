//! Every blank row is a row (P53): `view.goto target=row` stops on each
//! blank row of the layout, the empty line of the source and the blank
//! the layout puts under a block alike, and a blank row inside a
//! selection shows one marked cell. A selection stays a range of the
//! source: a row contributes what it shows, an empty line its line end,
//! a blank the layout put there nothing.
//!
//! Cells are 1-based `(column, row)`; document rows are 2 to height - 1.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use column_motions_common::*;
use mouse_select_common::*;
use serde_json::json;

const W: u16 = 30;
const H: u16 = 16;

/// Screen rows 2 to 7: `text`, the empty line (offset 5), the blank
/// that stands for `# Head` (offset 6), `# Head`, the blank under the
/// heading that stands for `more` (offset 13), `more`.
const DOC: &str = "text\n\n# Head\nmore\n";

fn doc() -> (EventLoop, tempfile::TempDir) {
    let (mut view, tmp) = selecting(DOC, "h.md", W, H);
    let rows = screen(&mut view);
    assert_eq!(rows[1], "text");
    assert_eq!(rows[2], "");
    assert_eq!(rows[3], "");
    assert_eq!(rows[4], "# Head");
    assert_eq!(rows[5], "");
    assert_eq!(rows[6], "more");
    (view, tmp)
}

fn lit(view: &EventLoop) -> Vec<(u16, u16)> {
    highlight(view, W, H)
}

fn index(view: &mut EventLoop) -> usize {
    num(&report(view), "index")
}

fn row(view: &mut EventLoop, dir: &str) {
    go(view, "row", dir, 1);
}

fn rows(view: &mut EventLoop, dir: &str, count: usize) {
    for _ in 0..count {
        row(view, dir);
    }
}

fn start_rows(view: &mut EventLoop) {
    ok(view, "sel.start", json!({"mode": "line"}));
}

/// The cursor on the blank that stands for `# Head`, the column cursor
/// on.
fn on_spacer(view: &mut EventLoop) {
    place(view, 1, 1);
    rows(view, "next", 2);
    assert_eq!(index(view), 2);
}

fn is_nothing_selected(error: &serde_json::Value) -> bool {
    error["code"] == 1002 && error["data"]["kind"] == "sel.none"
}

// ---- the motion ------------------------------------------------------------

#[test]
fn row_stops_on_the_empty_line_the_blank_that_stands_for_the_heading_and_the_heading() {
    let (mut view, _tmp) = doc();
    place(&mut view, 1, 1);
    assert_eq!(index(&mut view), 0);
    let stops: Vec<usize> = (0..5)
        .map(|_| {
            row(&mut view, "next");
            index(&mut view)
        })
        .collect();
    assert_eq!(stops, [1, 2, 3, 4, 5], "five steps reach `more`");
    let back: Vec<usize> = (0..5)
        .map(|_| {
            row(&mut view, "prev");
            index(&mut view)
        })
        .collect();
    assert_eq!(back, [4, 3, 2, 1, 0]);
}

#[test]
fn the_cursor_is_one_cell_on_each_of_the_blank_rows() {
    let (mut view, _tmp) = doc();
    place(&mut view, 1, 1);
    row(&mut view, "next");
    assert_eq!(lit(&view), vec![(1, 3)], "the empty line");
    row(&mut view, "next");
    assert_eq!(lit(&view), vec![(1, 4)], "the blank above the heading");
    row(&mut view, "next");
    assert_eq!(lit(&view), vec![(3, 5)], "the H: the markup has no cell");
    row(&mut view, "next");
    assert_eq!(lit(&view), vec![(1, 6)], "the blank under the heading");
}

#[test]
fn the_cursor_on_a_blank_the_layout_put_there_is_at_the_start_of_the_line_it_stands_for() {
    let (mut view, _tmp) = doc();
    on_spacer(&mut view);
    let at = report(&mut view);
    assert_eq!(pos(&at), (3, 1));
    assert_eq!(num(&at, "offset"), 6);
    assert_eq!(
        pos(&ok(&mut view, "view.column", json!({"enabled": true}))),
        (3, 1)
    );
}

#[test]
fn a_count_of_rows_counts_the_blank_ones() {
    let (mut view, _tmp) = doc();
    place(&mut view, 1, 1);
    go(&mut view, "row", "next", 3);
    assert_eq!(index(&mut view), 3);
    go(&mut view, "row", "prev", 9);
    assert_eq!(index(&mut view), 0);
}

// ---- a selection by rows ---------------------------------------------------

#[test]
fn rows_over_the_empty_line_and_the_blank_are_the_text_and_its_line_ends() {
    let (mut view, _tmp) = doc();
    place(&mut view, 1, 1);
    start_rows(&mut view);
    row(&mut view, "next");
    assert_eq!(selected(&mut view).as_deref(), Some("text\n\n"));
    row(&mut view, "next");
    assert_eq!(selected(&mut view).as_deref(), Some("text\n\n"));
    assert_eq!(
        lit(&view),
        vec![(1, 2), (2, 2), (3, 2), (4, 2), (1, 3), (1, 4)],
        "the cells of `text` and one on each blank row"
    );
    row(&mut view, "next");
    assert_eq!(selected(&mut view).as_deref(), Some("text\n\n# Head\n"));
}

#[test]
fn rows_taken_back_from_the_spacer_are_the_text() {
    let (mut view, _tmp) = doc();
    on_spacer(&mut view);
    start_rows(&mut view);
    row(&mut view, "prev");
    assert_eq!(selected(&mut view).as_deref(), Some("\n"));
    row(&mut view, "prev");
    assert_eq!(selected(&mut view).as_deref(), Some("text\n\n"));
    assert_eq!(
        lit(&view),
        vec![(1, 2), (2, 2), (3, 2), (4, 2), (1, 3), (1, 4)]
    );
}

#[test]
fn from_the_spacer_down_it_is_the_heading_with_its_line_end() {
    let (mut view, _tmp) = doc();
    on_spacer(&mut view);
    start_rows(&mut view);
    row(&mut view, "next");
    assert_eq!(selected(&mut view).as_deref(), Some("# Head\n"));
}

#[test]
fn the_spacer_alone_selects_nothing_and_a_yank_copies_nothing_and_stays() {
    let (mut view, _tmp) = doc();
    on_spacer(&mut view);
    start_rows(&mut view);
    let error = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
    assert!(is_nothing_selected(&error), "{error}");
    let error = dispatch(&mut view, "sel.yank", json!({"target": "selection"})).unwrap_err();
    assert!(is_nothing_selected(&error), "{error}");
    assert!(copied().is_empty());
    key(&mut view, "y");
    assert!(copied().is_empty());
    assert!(
        report(&mut view).get("col").is_some(),
        "the mode stays: the cursor is on"
    );
    row(&mut view, "next");
    assert_eq!(selected(&mut view).as_deref(), Some("# Head\n"));
}

/// The blank under the heading and `more` report the same offset, the
/// start of `more`: the selection tells them apart by the row.
#[test]
fn from_the_spacer_down_onto_the_first_character_of_the_line_it_stands_for_is_that_line() {
    let (mut view, _tmp) = doc();
    place(&mut view, 1, 1);
    rows(&mut view, "next", 4);
    assert_eq!(index(&mut view), 4);
    start_rows(&mut view);
    row(&mut view, "next");
    assert_eq!((index(&mut view), here(&mut view)), (5, (4, 1)));
    assert_eq!(selected(&mut view).as_deref(), Some("more\n"));
    row(&mut view, "prev");
    let error = dispatch(&mut view, "sel.get", json!({})).unwrap_err();
    assert!(is_nothing_selected(&error), "{error}");
}

#[test]
fn a_yank_of_rows_over_blanks_copies_what_sel_get_says() {
    let (mut view, _tmp) = doc();
    place(&mut view, 1, 1);
    key(&mut view, "V");
    key(&mut view, "j");
    key(&mut view, "j");
    key(&mut view, "y");
    assert_eq!(copied(), ["text\n\n"]);
}

// ---- a selection by characters ---------------------------------------------

#[test]
fn a_selection_by_characters_over_a_blank_row_marks_one_cell_there() {
    let (mut view, _tmp) = selecting("alpha beta\n\ngamma delta\n", "p.md", W, H);
    let rows = screen(&mut view);
    assert_eq!(rows[2], "");
    set(&mut view, 6, 17);
    assert_eq!(selected(&mut view).as_deref(), Some("beta\n\ngamma"));
    let marked = lit(&view);
    let blank: Vec<_> = marked.iter().filter(|&&(_, y)| y == 3).collect();
    assert_eq!(blank.len(), 1, "{marked:?}");
    assert_eq!(selected(&mut view).as_deref(), Some("beta\n\ngamma"));
}

#[test]
fn the_same_in_the_mode_from_a_word_to_a_word() {
    let (mut view, _tmp) = selecting("alpha beta\n\ngamma delta\n", "p.md", W, H);
    place(&mut view, 1, 7);
    ok(&mut view, "sel.start", json!({}));
    rows(&mut view, "next", 2);
    assert_eq!(
        selected(&mut view).as_deref(),
        Some("beta\n\ngamma d"),
        "the cursor keeps its column: the d of delta"
    );
    let marked = lit(&view);
    assert_eq!(
        marked.iter().filter(|&&(_, y)| y == 3).count(),
        1,
        "{marked:?}"
    );
}

// ---- blank rows inside blocks ----------------------------------------------

#[test]
fn the_empty_line_of_a_quote_is_marked_inside_a_selection() {
    let (mut view, _tmp) = selecting("> quote\n>\n> more\n", "q.md", W, H);
    place(&mut view, 1, 3);
    start_rows(&mut view);
    rows(&mut view, "next", 2);
    assert_eq!(selected(&mut view).as_deref(), Some("> quote\n>\n> more\n"));
    let marked = lit(&view);
    assert_eq!(
        marked.iter().filter(|&&(_, y)| y == 3).collect::<Vec<_>>(),
        [&(3, 3)],
        "right of the bar: {marked:?}"
    );
}

#[test]
fn the_empty_line_of_a_code_block_is_marked_inside_a_selection() {
    let (mut view, _tmp) = selecting("```\nab\n\ncd\n```\n", "c.md", W, H);
    place(&mut view, 2, 1);
    start_rows(&mut view);
    rows(&mut view, "next", 2);
    let marked = lit(&view);
    assert_eq!(
        marked.iter().filter(|&&(_, y)| y == 4).collect::<Vec<_>>(),
        [&(3, 4)],
        "where the code starts: {marked:?}"
    );
}

#[test]
fn the_blank_between_two_items_of_a_loose_list_is_a_row_and_is_marked() {
    let (mut view, _tmp) = selecting("- one\n\n- two\n", "l.md", W, H);
    let shown = screen(&mut view);
    assert_eq!(shown[2], "");
    place(&mut view, 1, 3);
    start_rows(&mut view);
    row(&mut view, "next");
    assert_eq!(index(&mut view), 1, "the blank is a row to stand on");
    row(&mut view, "next");
    let marked = lit(&view);
    assert_eq!(
        marked.iter().filter(|&&(_, y)| y == 3).count(),
        1,
        "{marked:?}"
    );
}

#[test]
fn a_frame_row_and_a_rule_are_stepped_over_and_draw_no_cursor() {
    let (mut view, _tmp) = selecting("x\n\n---\n\n```\nab\n```\n", "f.md", W, H);
    let shown = screen(&mut view);
    let rule = shown.iter().position(|r| r.starts_with('─')).unwrap();
    let frames: Vec<usize> = (0..shown.len())
        .filter(|&i| shown[i].starts_with('┌') || shown[i].starts_with('└'))
        .collect();
    assert_eq!(frames.len(), 2, "{shown:?}");
    place(&mut view, 1, 1);
    let mut stops = Vec::new();
    for _ in 0..12 {
        row(&mut view, "next");
        stops.push(index(&mut view) + 1);
    }
    for stop in &stops {
        assert_ne!(*stop, rule, "{stops:?}");
        assert!(!frames.contains(stop), "{stops:?}");
    }
    assert!(
        stops.windows(2).any(|w| w[1] > w[0] + 1),
        "the rule and a frame were stepped over: {stops:?}"
    );
}
