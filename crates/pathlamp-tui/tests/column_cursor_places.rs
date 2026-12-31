//! The column cursor where `column_cursor.rs` does not look: a thematic
//! break, a column cursor that is on already, a `col` without a `line`,
//! a paragraph whose source lines are joined, and another document.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

fn at(value: &Value) -> (u64, u64, u64) {
    let num = |key: &str| {
        value[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{key} in {value}"))
    };
    (num("line"), num("col"), num("offset"))
}

fn place(view: &mut EventLoop, line: usize, col: usize) -> Value {
    ok(view, "view.cursor", json!({ "line": line, "col": col }))
}

#[test]
fn a_thematic_break_is_no_place_for_the_cursor() {
    // Lines: 1 `above`, 2 blank, 3 `---`, 4 blank, 5 `below`.
    let (mut view, _tmp) = selecting("above\n\n---\n\nbelow\n", "doc.md", 40, 12);
    assert!(screen(&mut view)[3].starts_with('─'));
    assert_eq!(at(&place(&mut view, 3, 2)), (3, 1, 7));
    assert_eq!(highlight(&view, 40, 12), vec![], "no dash is reversed");
    place(&mut view, 1, 4);
    let moved = ok(&mut view, "view.cursor", json!({"line": 3}));
    assert_eq!(at(&moved), (3, 1, 7));
    assert_eq!(highlight(&view, 40, 12), vec![]);
    let below = ok(&mut view, "view.cursor", json!({"line": 5}));
    assert_eq!(at(&below), (5, 4, 15), "the column is kept over the break");
}

#[test]
fn turning_on_a_column_that_is_on_leaves_the_cursor_where_it_is() {
    let (mut view, _tmp) = selecting("alpha beta\n", "doc.md", 40, 12);
    assert_eq!(at(&place(&mut view, 1, 7)), (1, 7, 6));
    let again = ok(&mut view, "view.column", json!({"enabled": true}));
    assert_eq!(again["enabled"], true);
    assert_eq!(at(&again), (1, 7, 6));
    assert_eq!(highlight(&view, 40, 12), vec![(7, 2)]);
}

#[test]
fn a_col_without_a_line_is_a_column_of_the_cursor_s_line() {
    let (mut view, _tmp) = selecting("alpha\n\nbeta gamma\n", "doc.md", 40, 12);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    let got = ok(&mut view, "view.cursor", json!({"col": 6}));
    assert_eq!(at(&got), (3, 6, 12));
    assert_eq!(doc_text(&mut view, 12, 13), "g");
    let got = ok(&mut view, "view.cursor", json!({"col": 2}));
    assert_eq!(at(&got), (3, 2, 8));
}

#[test]
fn the_column_is_counted_on_the_source_line_of_a_joined_paragraph() {
    // Two source lines drawn as one layout line, `one two`.
    let (mut view, _tmp) = selecting("one\ntwo\n", "doc.md", 40, 12);
    assert_eq!(screen(&mut view)[1], "one two");
    let got = place(&mut view, 2, 2);
    assert_eq!(at(&got), (2, 2, 5));
    assert_eq!(got["index"], 0);
    assert_eq!(highlight(&view, 40, 12), vec![(6, 2)]);
    assert_eq!(at(&place(&mut view, 1, 3)), (1, 3, 2));
    // Past the end of the first line is its last character, not the
    // second line's first.
    assert_eq!(at(&place(&mut view, 1, 99)), (1, 3, 2));
}

#[test]
fn the_column_cursor_is_off_in_another_document() {
    let (mut view, _tmp) = selecting("alpha beta\n", "doc.md", 40, 12);
    place(&mut view, 1, 7);
    let (_tmp, other) = file("other.md", "gamma delta\n");
    ok(
        &mut view,
        "doc.open",
        json!({"path": other.to_str().unwrap()}),
    );
    let got = ok(&mut view, "view.cursor", json!({}));
    assert!(got.get("col").is_none(), "{got}");
    assert_eq!(highlight(&view, 40, 12), vec![]);
    assert_eq!(ok(&mut view, "view.column", json!({}))["enabled"], true);
}

/// What `column_cursor.rs` asks of a column that is off, on the rows a
/// viewer's own file name is not on: each viewer has a file in a
/// directory of its own, and the status line names it.
#[test]
fn a_column_that_went_off_leaves_the_document_rows_and_the_cursor_as_they_were() {
    const DOC: &str = "see **bold** end\n\n日本 é\n\n- item one\n\n# Head\n\n```\nab\ncd\n```\n\n| a | b |\n|---|---|\n| 日 | c |\n";
    let look = |view: &mut EventLoop| {
        for line in [3, 5, 10, 16, 7] {
            ok(view, "view.cursor", json!({"line": line}));
        }
        ok(view, "view.goto", json!({"target": "line", "value": 7}));
        ok(view, "view.scroll", json!({"unit": "line", "count": 1}));
        let mut rows = screen(view);
        rows.pop();
        let cursor = ok(view, "view.cursor", json!({}));
        (rows, cursor, highlight(view, 40, 24))
    };
    let (mut plain, _tmp) = selecting(DOC, "doc.md", 40, 24);
    let baseline = look(&mut plain);
    // The moves end on an empty line, whose cursor line is one reversed cell.
    assert_eq!(baseline.2, vec![(1, 10)]);

    let (mut used, _tmp) = selecting(DOC, "doc.md", 40, 24);
    place(&mut used, 3, 2);
    ok(&mut used, "view.column", json!({"enabled": true}));
    ok(&mut used, "view.column", json!({"enabled": false}));
    assert_eq!(look(&mut used), baseline);

    let (mut late, _tmp) = selecting(DOC, "doc.md", 40, 24);
    look(&mut late);
    place(&mut late, 5, 2);
    ok(&mut late, "view.column", json!({"enabled": false}));
    assert_eq!(look(&mut late), baseline);
}

#[test]
fn a_character_that_takes_no_cell_is_no_place_for_the_cursor() {
    // A combining accent with nothing to stand on is drawn in no cell.
    let (mut view, _tmp) = selecting("\u{301}x y\n", "doc.md", 40, 12);
    let on = ok(&mut view, "view.column", json!({"enabled": true}));
    assert_eq!(at(&on), (1, 2, 2), "the x, the first character with a cell");
    assert_eq!(highlight(&view, 40, 12), vec![(1, 2)]);
    assert_eq!(at(&place(&mut view, 1, 1)), (1, 2, 2));
    assert_eq!(highlight(&view, 40, 12), vec![(1, 2)]);
    // A zero-width space after the last letter: the letter is the last
    // place of the line.
    let (mut view, _tmp) = selecting("ab\u{200b}\n\nabcdef\n", "doc.md", 40, 12);
    assert_eq!(at(&place(&mut view, 1, 99)), (1, 2, 1));
    assert_eq!(highlight(&view, 40, 12), vec![(2, 2)]);
    place(&mut view, 3, 6);
    let back = ok(&mut view, "view.cursor", json!({"line": 1}));
    assert_eq!(at(&back), (1, 2, 1), "the sticky column finds the letter");
    assert_eq!(highlight(&view, 40, 12), vec![(2, 2)]);
}

#[test]
fn markup_as_near_to_the_character_before_as_to_the_one_after_is_the_one_after() {
    // `x *b* y`: the stars are characters 3 and 5, one character from
    // the drawn character on either side.
    let (mut view, _tmp) = selecting("x *b* y\n", "doc.md", 40, 12);
    assert_eq!(screen(&mut view)[1], "x b y");
    assert_eq!(
        at(&place(&mut view, 1, 3)),
        (1, 4, 3),
        "the b, not the space"
    );
    assert_eq!(at(&place(&mut view, 1, 5)), (1, 6, 5), "the space after");
    // On a drawn character next to markup the cursor is on that one.
    assert_eq!(at(&place(&mut view, 1, 2)), (1, 2, 1));
    assert_eq!(at(&place(&mut view, 1, 4)), (1, 4, 3));
    assert_eq!(at(&place(&mut view, 1, 6)), (1, 6, 5));
}

#[test]
fn the_cursor_on_a_search_mark_stays_reversed_and_is_not_bold_on_the_bold_cursor_line() {
    let (mut view, _tmp) = selecting("alpha beta gamma\n", "doc.md", 40, 12);
    ok(&mut view, "search.start", json!({"pattern": "beta"}));
    place(&mut view, 1, 8);
    let style = |view: &EventLoop, x: u16| view.front_end().style_at(x - 1, 1).unwrap();
    let mark = style(&view, 7);
    assert!(mark.bold && mark.reverse, "the mark on the cursor line");
    let cursor = style(&view, 8);
    assert!(cursor.reverse && !cursor.bold, "the cursor on it");
    // Off the mark the cursor is the overlay alone: reversed, bold kept.
    place(&mut view, 1, 2);
    let cursor = style(&view, 2);
    assert!(cursor.reverse && cursor.bold);
}
