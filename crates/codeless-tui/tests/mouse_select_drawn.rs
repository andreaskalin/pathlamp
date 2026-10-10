//! Selecting with the mouse, as drawn and as charged: the highlight on
//! the document rows, a drag across the frozen column of a table
//! scrolled sideways, the source a drag over a link's text covers, and
//! that a motion which leaves the selection as it is draws nothing.
//!
//! Pins, written with the code: they hold what `mouse_select.rs` means
//! by its highlight, sideways and link tests where those cannot say it
//! (the chrome rows are drawn reversed too; `c2-c` is scrolled off the
//! screen; the source between two cells of a link includes its target).

mod mouse_common;
mod mouse_select_common;

use codeless_tui::EventLoop;
use mouse_select_common::*;
use serde_json::json;

const WORDS: &str = "alpha beta gamma delta\nsecond line here\nthird line ends\n";

/// The highlighted cells of the document rows of a `width` by `height`
/// screen: all but the breadcrumbs and the status row, which are drawn
/// reversed whatever is selected.
fn document_highlight(view: &EventLoop, width: u16, height: u16) -> Vec<Cell> {
    highlight(view, width, height)
        .into_iter()
        .filter(|&(_, row)| row > 1 && row < height)
        .collect()
}

#[test]
fn the_highlight_on_the_document_rows_is_exactly_the_cells_of_the_selected_text() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "beta", 0);
    let to = cell_of(&mut view, "line", 0);

    motion(&mut view, from, to);

    let mut wanted: Vec<Cell> = (from.0..=22).map(|col| (col, from.1)).collect();
    wanted.extend((1..=8).map(|col| (col, from.1 + 1)));
    assert_eq!(document_highlight(&view, 40, 12), wanted);
}

#[test]
fn the_highlight_follows_the_pointer_back_past_the_press_cell() {
    let mut view = selecting(WORDS, "doc.txt", 40, 12);
    let from = cell_of(&mut view, "beta", 0);
    let gamma = cell_of(&mut view, "gamma", 0);
    let alpha = cell_of(&mut view, "alpha", 0);

    motion(&mut view, from, gamma);
    assert_eq!(document_highlight(&view, 40, 12).len(), 6);
    motion(&mut view, from, alpha);
    assert_eq!(
        document_highlight(&view, 40, 12),
        (alpha.0..=from.0)
            .map(|col| (col, from.1))
            .collect::<Vec<_>>()
    );
}

#[test]
fn both_cells_of_a_wide_character_at_either_end_are_highlighted() {
    let mut view = selecting("日本 x\nsecond\n", "doc.txt", 40, 12);
    let (col, row) = cell_of(&mut view, "日", 0);
    motion(&mut view, (col + 1, row), (col + 2, row));
    assert_eq!(selected(&mut view).as_deref(), Some("日本"));
    assert_eq!(
        document_highlight(&view, 40, 12),
        (col..col + 4).map(|c| (c, row)).collect::<Vec<_>>()
    );
}

#[test]
fn scrolled_sideways_a_drag_from_the_frozen_column_selects_to_the_cell_drawn_under_the_pointer() {
    let wide = "\
short words

| name-aaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| row1-aaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |

tail
";
    let mut view = selecting(wide, "wide.md", 40, 12);
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    assert_eq!(info(&mut view)["hscroll"], 20);
    let from = cell_of(&mut view, "row1-aaaa", 0);
    let to = cell_of(&mut view, "d2-d", 0);

    motion(&mut view, from, to);

    let (start, end) = (wide.find("row1-aaaa").unwrap(), wide.find("d2-d").unwrap());
    assert_eq!(selected(&mut view).as_deref(), Some(&wide[start..=end]));

    let scrolled_from = cell_of(&mut view, "d1-d", 0);
    motion(&mut view, scrolled_from, to);
    let start = wide.find("d1-d").unwrap();
    assert_eq!(selected(&mut view).as_deref(), Some(&wide[start..=end]));
}

#[test]
fn a_drag_from_a_links_text_copies_the_source_between_the_two_cells_and_follows_nothing() {
    let text = "[go](other.md) and words here\n";
    let mut view = selecting(text, "start.md", 40, 12);
    let from = cell_of(&mut view, "go", 0);
    let to = cell_of(&mut view, "words", 0);

    drag(&mut view, from, to);

    assert_eq!(current(&mut view), "start.md");
    let (start, end) = (text.find("go").unwrap(), text.find("words").unwrap());
    assert_eq!(copied(), [&text[start..=end]]);
}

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
