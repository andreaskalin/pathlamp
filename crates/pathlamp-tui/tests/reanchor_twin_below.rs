//! A function added right below the one the reader is at the end of, with
//! the same last lines (release 2, reanchor-twin-below): after the reload
//! the cursor, the top line and every row of the document are as before.
//! Through the dispatcher, on a viewer that watches nothing.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 60,
    height: 20,
};

/// A function of 20 lines: the head, 15 lines of its own, a common end of
/// three lines, and a blank line.
fn function(name: &str) -> String {
    let body: String = (0..15)
        .map(|i| format!("    let {name}{i} = read({i})?;\n"))
        .collect();
    format!("fn {name}() -> Result<()> {{\n{body}    file.sync()?;\n    Ok(())\n}}\n\n")
}

fn functions(names: &[&str]) -> String {
    names.iter().map(|name| function(name)).collect()
}

/// The cursor's line, the top line, and the rows of the document on the
/// screen down to the cursor's row (not the title row, nor the status
/// line, which a reload changes; the rows below the cursor are another
/// function after the reload).
fn state(view: &mut EventLoop) -> (u64, u64, Vec<String>) {
    let index = ok(view, "view.cursor", json!({}))["index"]
        .as_u64()
        .unwrap();
    let row = (index - top(view)) as usize;
    let rows = screen(view);
    (cursor(view), top(view), rows[1..=row + 1].to_vec())
}

/// The cursor on `line` of function c, which is lines 41 to 60: line 58
/// is `Ok(())`, 59 the `}`, 60 the blank line. A function `x` with the
/// same end is added below c.
fn stays_when_a_function_is_added_below(line: u64) {
    let old = functions(&["a", "b", "c", "d", "e", "g"]);
    let new = functions(&["a", "b", "c", "x", "d", "e", "g"]);
    assert_eq!(new.lines().count() - old.lines().count(), 20, "premise");
    let text = |line: usize| old.lines().nth(line - 1).unwrap().trim();
    assert_eq!(
        (text(58), text(59), text(60)),
        ("Ok(())", "}", ""),
        "premise"
    );
    let (_dir, path) = file("a.rs", &old);
    let mut view = viewing_path(&path, SIZE, false);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 47}),
    );
    ok(&mut view, "view.cursor", json!({"line": line}));
    let (cursor_before, top_before, rows_before) = state(&mut view);
    assert_eq!(cursor_before, line, "premise: the cursor is on line {line}");
    assert!(
        rows_before.iter().any(|row| row.contains("let c")),
        "premise: the end of c is on the screen: {rows_before:#?}"
    );
    std::fs::write(&path, &new).unwrap();
    ok(
        &mut view,
        "doc.reload",
        json!({"path": path.to_str().unwrap()}),
    );
    let (cursor_after, top_after, rows_after) = state(&mut view);
    assert_eq!(cursor_after, line, "the cursor on line {line} stays on it");
    assert_eq!(top_after, top_before, "the top line stays");
    assert_eq!(rows_after, rows_before, "the rows down to the cursor stay");
}

#[test]
fn the_cursor_on_the_line_before_the_closing_brace_stays_when_a_function_is_added_below() {
    stays_when_a_function_is_added_below(58);
}

#[test]
fn the_cursor_on_the_closing_brace_stays_when_a_function_is_added_below() {
    stays_when_a_function_is_added_below(59);
}

#[test]
fn the_cursor_on_the_blank_line_after_a_function_stays_when_a_function_is_added_below() {
    stays_when_a_function_is_added_below(60);
}
