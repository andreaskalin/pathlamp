//! What goes by the row that holds a line stays as it is
//! (one-row-for-a-blank-line, release 5): every line that is not blank,
//! also one without a row, a percent, a click and a switch to the
//! rendered document.

mod blank_line_typed_common;
mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use blank_line_typed_common::*;
use column_motions_common::{column_off, column_on, report};
use mouse_select_common::{click, ok};
use serde_json::json;

/// 33 lines: paragraphs, one of two lines, a list, a fence with a blank
/// line, a table, a quote, a link definition and a comment.
const DOC: &str = "# T\n\n\nalpha\nbeta\n\n\n\n- one\n\n- two\n\n```\ncode\n\ncode\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n> q\n>\n> r\n\n[l]: x.md\n\n<!-- c -->\n\nend\n\n\n";

const TALL: (u16, u16) = (40, 60);

/// Each line of [`DOC`] that is not blank and the row that `10G` and
/// `view.cursor` give it.
const ROWS: [(usize, usize); 21] = [
    (1, 0),
    (4, 2),
    (5, 2),
    (9, 4),
    (11, 6),
    (13, 8),
    (14, 9),
    (16, 11),
    (17, 12),
    (19, 14),
    (20, 15),
    (21, 16),
    (23, 18),
    (24, 19),
    (25, 20),
    // The link definition has no row: the row before it.
    (27, 21),
    (29, 22),
    (31, 24),
    // And what a column says of the ends of the file.
    (1, 0),
    (31, 24),
    (4, 2),
];

#[test]
fn a_line_that_is_not_blank_has_the_row_it_had() {
    let (mut view, _tmp) = viewer(DOC, "doc.md", TALL);
    for mode in [false, true] {
        for (line, row) in ROWS {
            for way in [Way::Typed, Way::Cursor, Way::CursorCol(1)] {
                brought(&mut view, mode, 1, way, line);
                assert_eq!(at(&mut view).row, row, "line {line} {way:?} mode {mode}");
            }
        }
    }
}

/// A link definition is not blank: a jump to it and a typed number stay
/// a row apart.
#[test]
fn a_jump_to_a_link_definition_is_as_before() {
    let (mut view, _tmp) = viewer(DOC, "doc.md", TALL);
    for mode in [false, true] {
        brought(&mut view, mode, 1, Way::Jump, 27);
        let at = at(&mut view);
        assert_eq!((at.row, at.line, at.session), (22, 29, 27), "mode {mode}");
    }
}

#[test]
fn a_percent_of_a_line_with_text_is_on_its_row() {
    let (mut view, _tmp) = viewer(DOC, "doc.md", TALL);
    for (percent, row) in [
        (0, 0),
        (10, 2),
        (25, 4),
        (40, 8),
        (50, 12),
        (60, 15),
        (75, 20),
        (90, 22),
        (95, 24),
    ] {
        ok(
            &mut view,
            "view.goto",
            json!({ "target": "percent", "value": percent }),
        );
        assert_eq!(report(&mut view)["index"], row, "{percent} %");
    }
}

/// A click goes by the row it is on, also on a blank one.
#[test]
fn a_click_leaves_the_cursor_on_the_row_it_is_on() {
    let (mut view, _tmp) = viewer(DOC, "doc.md", TALL);
    for mode in [false, true] {
        for clicked in 0..25u16 {
            column_off(&mut view);
            jump(&mut view, 1);
            if mode {
                column_on(&mut view);
            }
            // The screen's rows are from 1, the first is the breadcrumbs.
            click(&mut view, 1, clicked + 2);
            // The rule under the table's header has no character, so there the
            // column cursor is on the header.
            let row = if mode && clicked == 15 { 14 } else { clicked };
            assert_eq!(at(&mut view).row, usize::from(row), "row {clicked} {mode}");
        }
    }
}

/// From the document as it is written to the rendered one, the cursor on
/// a blank line of the source is on the row before it.
#[test]
fn a_switch_to_the_rendered_document_is_as_before() {
    let (mut view, _tmp) = viewer(DOC, "doc.md", TALL);
    for (line, row) in [
        (2, 1),
        (3, 1),
        (6, 3),
        (7, 3),
        (8, 3),
        (10, 5),
        (12, 7),
        (18, 13),
        (22, 17),
        (26, 21),
        (28, 21),
        (30, 23),
        (32, 24),
    ] {
        ok(&mut view, "view.format", json!({ "enabled": false }));
        jump(&mut view, line);
        ok(&mut view, "view.format", json!({ "enabled": true }));
        assert_eq!(report(&mut view)["index"], row, "line {line}");
    }
}

/// A blank line inside a quoted field has the record's row.
#[test]
fn a_blank_line_of_a_field_has_the_records_row() {
    let (mut view, _tmp) = viewer("a,b\n1,2\n3,\"x\n\ny\"\n4,5\n", "doc.csv", SCREENS[0]);
    for mode in [false, true] {
        for way in [Way::Jump].into_iter().chain(TYPED) {
            brought(&mut view, mode, 1, way, 4);
            assert_eq!(at(&mut view).row, 3, "{way:?} mode {mode}");
        }
    }
}

/// A line past the end is the last one.
#[test]
fn a_line_past_the_end_is_on_the_last_row() {
    let (mut view, _tmp) = viewer(DOC, "doc.md", SCREENS[0]);
    for mode in [false, true] {
        for way in [Way::Typed, Way::Cursor, Way::CursorCol(1)] {
            brought(&mut view, mode, 1, way, 500);
            assert_eq!(at(&mut view).row, 24, "{way:?} mode {mode}");
        }
    }
}

/// Blank lines before the first text have its row already.
#[test]
fn a_blank_line_before_the_first_text_gives_its_row() {
    let (mut view, _tmp) = viewer("\n\n\nalpha\n", "doc.md", SCREENS[0]);
    for mode in [false, true] {
        for line in 1..=3 {
            for way in [Way::Jump].into_iter().chain(TYPED) {
                brought(&mut view, mode, 1, way, line);
                assert_eq!(at(&mut view).row, 0, "line {line} {way:?} mode {mode}");
            }
        }
    }
}
