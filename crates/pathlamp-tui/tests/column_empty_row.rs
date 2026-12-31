//! The column cursor on an empty line (P48): one cell is drawn as the
//! cursor, where the line's text would start, so that the cursor is
//! seen wherever `view.goto target=row` puts it, on the blank line the
//! layout puts between two blocks as well (P53). A frame row and a rule
//! draw none: the motion by rows steps over them.
//!
//! Cells are 1-based `(column, row)`; document rows are 2 to height - 1.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

const W: u16 = 30;
const H: u16 = 16;

fn lit(view: &EventLoop) -> Vec<(u16, u16)> {
    highlight(view, W, H)
}

fn row(view: &mut EventLoop, dir: &str) -> Pos {
    go(view, "row", dir, 1)
}

#[test]
fn on_an_empty_line_of_text_the_first_cell_of_the_row_is_the_cursor() {
    let (mut view, _tmp) = selecting("abc\n\ndef\n", "t.txt", W, H);
    place(&mut view, 1, 3);
    assert_eq!(lit(&view), vec![(3, 2)]);
    assert_eq!(row(&mut view, "next"), (2, 1));
    assert_eq!(lit(&view), vec![(1, 3)]);
    assert_eq!(row(&mut view, "next"), (3, 3));
    assert_eq!(lit(&view), vec![(3, 4)]);
}

#[test]
fn turned_on_and_placed_on_an_empty_line_the_cursor_shows_too() {
    let (mut view, _tmp) = selecting("abc\n\ndef\n", "t.txt", W, H);
    ok(&mut view, "view.cursor", json!({"line": 2}));
    column_on(&mut view);
    assert_eq!(here(&mut view), (2, 1));
    assert_eq!(lit(&view), vec![(1, 3)]);
    column_off(&mut view);
    // The cursor line, on a row that draws nothing, has the same cell.
    assert_eq!(lit(&view), vec![(1, 3)]);
    place(&mut view, 2, 4);
    assert_eq!(lit(&view), vec![(1, 3)]);
}

#[test]
fn in_a_source_file_with_line_numbers_the_cell_is_right_of_the_gutter() {
    let (mut view, _tmp) = selecting("fn a() {\n\n}\n", "a.rs", W, H);
    toggle(&mut view, "view.line_numbers");
    let rows = screen(&mut view);
    assert_eq!(rows[1], "1 fn a() {");
    assert_eq!(rows[2], "2");
    place(&mut view, 1, 1);
    assert_eq!(lit(&view), vec![(3, 2)]);
    row(&mut view, "next");
    assert_eq!(lit(&view), vec![(3, 3)]);
}

#[test]
fn in_a_code_block_the_cell_is_where_the_code_starts() {
    let (mut view, _tmp) = selecting("```\nab\n\ncd\n```\n", "c.md", W, H);
    let rows = screen(&mut view);
    assert!(rows[2].starts_with("│ ab"), "{rows:?}");
    place(&mut view, 2, 2);
    assert_eq!(lit(&view), vec![(4, 3)]);
    assert_eq!(row(&mut view, "next"), (3, 1));
    assert_eq!(lit(&view), vec![(3, 4)], "under the a");
    // With the code's line numbers the code starts further right.
    toggle(&mut view, "view.code_line_numbers");
    let rows = screen(&mut view);
    assert!(rows[2].starts_with("│ 1 ab"), "{rows:?}");
    assert_eq!(here(&mut view), (3, 1));
    assert_eq!(lit(&view), vec![(5, 4)]);
}

#[test]
fn in_a_code_block_of_empty_lines_only_the_cell_is_inside_the_frame() {
    let (mut view, _tmp) = selecting("above\n\n```\n\n```\n", "e.md", W, H);
    let rows = screen(&mut view);
    assert!(rows[3].starts_with('┌'), "{rows:?}");
    assert!(rows[4].starts_with('│'), "{rows:?}");
    place(&mut view, 1, 1);
    row(&mut view, "next");
    assert_eq!(row(&mut view, "next"), (4, 1));
    assert_eq!(lit(&view), vec![(2, 5)], "right of the frame's bar");
}

#[test]
fn on_the_empty_line_of_a_quote_the_cell_is_right_of_the_bar() {
    let (mut view, _tmp) = selecting("> quote\n>\n> more\n", "q.md", W, H);
    let rows = screen(&mut view);
    assert_eq!(rows[1], "│ quote");
    assert_eq!(rows[2], "│");
    place(&mut view, 1, 3);
    assert_eq!(lit(&view), vec![(3, 2)]);
    assert_eq!(row(&mut view, "next"), (2, 1));
    assert_eq!(lit(&view), vec![(3, 3)]);
}

#[test]
fn a_frame_row_and_a_rule_draw_no_cursor_and_the_layout_s_own_blank_line_draws_one() {
    let (mut view, _tmp) = selecting("# Head\ntext\n\n---\n\n```\nab\n```\n", "f.md", W, H);
    let rows = screen(&mut view);
    assert_eq!(rows[2], "", "the blank line under the heading");
    assert!(rows[5].starts_with('─'), "{rows:?}");
    assert!(rows[7].starts_with('┌'), "{rows:?}");
    place(&mut view, 1, 3);
    // The pager's scroll takes the cursor line to every row.
    let lit_on: Vec<Vec<(u16, u16)>> = (0..8)
        .map(|_| {
            down(&mut view);
            lit(&view)
        })
        .collect();
    assert_eq!(
        lit_on,
        [
            vec![(1, 3)],
            vec![(3, 4)],
            vec![(1, 5)],
            vec![],
            vec![(1, 7)],
            vec![],
            vec![(3, 9)],
            vec![],
        ],
        "the blank under the heading, text, an empty line, the rule, \
         an empty line, the frame, code, the frame"
    );
}

#[test]
fn the_cell_of_the_cursor_shows_inside_a_selection_that_spans_the_empty_line() {
    let (mut view, _tmp) = selecting("abc\n\ndef\n", "t.txt", W, H);
    place(&mut view, 1, 2);
    ok(&mut view, "sel.start", json!({"mode": "char"}));
    row(&mut view, "next");
    assert_eq!(lit(&view), vec![(2, 2), (3, 2), (1, 3)]);
    row(&mut view, "next");
    assert_eq!(lit(&view), vec![(2, 2), (3, 2), (1, 3), (1, 4), (2, 4)]);
}

#[test]
fn the_cell_follows_the_cursor_line_when_the_pager_scrolls() {
    let text: String = (1..=40).map(|n| format!("line {n}\n\n")).collect();
    let (mut view, _tmp) = selecting(&text, "long.txt", W, 8);
    ok(&mut view, "view.cursor", json!({"line": 2}));
    column_on(&mut view);
    assert_eq!(highlight(&view, W, 8), vec![(1, 3)]);
    // The cursor line rides along with a page; the cell is on its row.
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    assert_eq!(here(&mut view).1, 1);
    let index = num(&report(&mut view), "index") as u64;
    let on_screen = u16::try_from(index - top(&mut view)).unwrap() + 2;
    assert_eq!(highlight(&view, W, 8), vec![(1, on_screen)]);
}
