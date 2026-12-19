//! A blank or repeated line keeps the place across a reload with lines
//! inserted above (release 2, reanchor-repeated-line): through the
//! dispatcher, on a viewer that watches nothing, with the file rewritten
//! and `doc.reload` called explicitly. The cursor stays on the same text
//! and on the same row of the screen, in code (on a lone `}` and on a
//! blank line) and in `blocks.md` (on a line that is a lone `>`).

mod mouse_common;

use std::path::Path;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 60,
    height: 16,
};

/// Rust with `}` and blank lines many times over, each place with lines
/// of its own around it.
const CODE: &str = "\
fn alpha(x: u32) -> u32 {
    if x > 1 {
        return x + 11;
    }
    x
}

fn beta(x: u32) -> u32 {
    if x > 2 {
        return x + 22;
    }
    x
}

fn gamma(x: u32) -> u32 {
    if x > 3 {
        return x + 33;
    }
    x
}

fn delta(x: u32) -> u32 {
    if x > 4 {
        return x + 44;
    }
    x
}

fn omega(x: u32) -> u32 {
    if x > 5 {
        return x + 55;
    }
    x
}
";

const INSERTED: &str = "// inserted 1\n// inserted 2\n// inserted 3\n";

fn reload(view: &mut EventLoop, path: &Path) {
    ok(view, "doc.reload", json!({"path": path.to_str().unwrap()}));
}

/// The row of the screen the cursor is on, and the rows from `before`
/// above it to `after` below it, as far as the document's rows go (the
/// last row is the status line, which a reload changes): their text.
fn rows_around(view: &mut EventLoop, before: usize, after: usize) -> (usize, Vec<String>) {
    let index = ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    let row = (index - top(view) + 1) as usize;
    let rows = screen(view);
    let last = (row + after).min(rows.len() - 2);
    (row, rows[row - before..=last].to_vec())
}

/// Puts the cursor on `line` of `text`, writes `inserted` above the text,
/// reloads, and asserts that the cursor is on the same text, on the same
/// row, with the rows around it unchanged. `is_there` is the premise about
/// the cursor's row before the reload.
fn keeps_row_and_text(
    name: &str,
    text: &str,
    line: u64,
    inserted: &str,
    is_there: fn(&str) -> bool,
) {
    let (_dir, path) = file(name, text);
    let mut view = viewing_path(&path, SIZE, false);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": line}),
    );
    let at = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(
        at["line"],
        json!(line),
        "the cursor is on line {line}: {at}"
    );
    let (row, rows) = rows_around(&mut view, 1, 1);
    assert!(
        is_there(&rows[1]),
        "the premise: the cursor's row, {:?}, in {rows:#?}",
        rows[1]
    );
    let shifted = inserted.lines().count() as u64;
    std::fs::write(&path, format!("{inserted}{text}")).unwrap();
    reload(&mut view, &path);
    let after = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(
        after["line"],
        json!(line + shifted),
        "the cursor stays on its text: {after} on {:#?}",
        screen(&mut view)
    );
    let (row_after, rows_after) = rows_around(&mut view, 1, 1);
    assert_eq!(row_after, row, "the same row of the screen");
    assert_eq!(rows_after, rows, "the same text around the cursor");
}

fn is_brace(row: &str) -> bool {
    row.trim().ends_with('}')
}

fn is_blank(row: &str) -> bool {
    row.trim().is_empty()
}

#[test]
fn the_cursor_on_a_lone_brace_stays_on_it_when_lines_are_inserted_above() {
    // Line 18: the `}` closing `if x > 3` in gamma, one of many.
    keeps_row_and_text("lib.rs", CODE, 18, INSERTED, is_brace);
}

#[test]
fn the_cursor_on_the_last_lone_brace_stays_on_it_when_lines_are_inserted_above() {
    let last = CODE.lines().count() as u64;
    keeps_row_and_text("lib.rs", CODE, last, INSERTED, is_brace);
}

#[test]
fn the_cursor_on_a_blank_line_between_functions_stays_on_it_when_lines_are_inserted_above() {
    // Line 21: the blank line between gamma and delta.
    keeps_row_and_text("lib.rs", CODE, 21, INSERTED, is_blank);
}

#[test]
fn the_cursor_on_a_repeated_quote_line_in_blocks_stays_on_it_when_lines_are_inserted_above() {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/markdown/blocks.md"),
    )
    .unwrap();
    // Line 30: the `>` between the list in the quote and the nested quote;
    // line 28 is the same text.
    assert_eq!(text.lines().nth(29), Some(">"));
    assert_eq!(text.lines().nth(27), Some(">"));
    keeps_row_and_text(
        "blocks.md",
        &text,
        30,
        "inserted one\ninserted two\n",
        |_| true,
    );
}
