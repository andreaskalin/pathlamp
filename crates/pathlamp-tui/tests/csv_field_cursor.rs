//! The cursor in a record of a CSV file that is several source lines long:
//! it is on the row and the source line of its character, also over a new
//! layout, and not on the line the record starts or ends on.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;
use tempfile::TempDir;

/// Forty words a source line, the thirty-first of the field empty.
fn text() -> String {
    let line = |i: usize| match i {
        30 => "\n".to_owned(),
        _ => {
            (0..40)
                .map(|j| format!("w{i:02}{j:02} "))
                .collect::<String>()
                + "\n"
        }
    };
    let field: String = (0..60).map(line).collect();
    format!("k,wide\nb,\"{field}\"\n{}", "x,y\n".repeat(300))
}

fn view(text: &str) -> (EventLoop, TempDir) {
    let size = Size {
        width: 100,
        height: 12,
    };
    viewing_file("t.csv", text, size, false)
}

/// The source line of the field's line `i`: it starts on the second.
fn source_line(i: usize) -> usize {
    2 + i
}

fn index(view: &mut EventLoop) -> u64 {
    ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap()
}

#[test]
fn the_view_says_the_line_of_the_column_cursors_character() {
    let text = text();
    let (mut view, _dir) = view(&text);
    for i in [0, 20, 59] {
        let line = source_line(i);
        ok(&mut view, "view.cursor", json!({"line": line, "col": 7}));
        assert_eq!(cursor(&mut view), line as u64);
    }
}

#[test]
fn a_new_layout_keeps_the_row_of_a_place_in_the_record() {
    let text = text();
    let (mut view, _dir) = view(&text);
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
    let at = text.find("w2000").unwrap();
    ok(&mut view, "nav.goto", json!({"path": path, "offset": at}));
    let row = index(&mut view);
    assert!(row > 5, "{row}");
    // Scrolled sideways the lines are chopped, and at 0 wrapped again.
    for hscroll in [80, 0, 80, 0] {
        ok(&mut view, "view.hscroll", json!({ "offset": hscroll }));
        assert_eq!(index(&mut view), row, "at {hscroll}");
        assert_eq!(cursor(&mut view), source_line(20) as u64, "at {hscroll}");
    }
}

#[test]
fn an_empty_line_of_the_field_is_on_the_row_that_draws_its_break() {
    let text = text();
    let (mut view, _dir) = view(&text);
    // The last word before it, and the first after it.
    let mut row_of = |i: usize, col: usize| {
        let line = source_line(i);
        ok(&mut view, "view.cursor", json!({"line": line, "col": col}));
        index(&mut view)
    };
    let (before, empty, after) = (row_of(29, 235), row_of(30, 1), row_of(31, 1));
    assert!(before > 3, "{before}");
    assert!(
        (before..=after).contains(&empty),
        "{before} {empty} {after}"
    );
}
