//! The jumps in the large document land on the right source line,
//! shown with its text and line number, and the frame after each shows
//! a window that holds it: `G`, `50 %` and `120 G` by key, `view.goto`,
//! `search.start`, `mark.jump`, `nav.goto` and `nav.back` by command.

use serde_json::json;

use super::{
    EventLoop, LINES, SIZE, cursor_line, feed, large, ok, rows, text_of, viewing, window_bound,
};
use crate::front_end::Viewing;

/// Asserts that the frame shows source line `line` under the cursor,
/// with its line number in the gutter and its text after it, and that
/// the view's window holds the line's block and is no larger than the
/// bound.
fn assert_shown(event_loop: &mut EventLoop, line: usize, what: &str) {
    assert_eq!(
        cursor_line(event_loop),
        Some(line as u64),
        "{what}: the cursor's source line"
    );
    let shown = rows(event_loop);
    let document = &shown[1..shown.len() - 1];
    let number = line.to_string();
    let text = text_of(line);
    assert!(
        document.iter().any(|row| {
            row.trim_start()
                .strip_prefix(number.as_str())
                .is_some_and(|rest| rest.trim_start().starts_with(&text))
        }),
        "{what}: line {line} is shown with its number and text: {document:#?}"
    );
    let window = event_loop.view_mut().area().window();
    assert!(
        window.contains(&(line - 1)),
        "{what}: the window {window:?} holds the block of line {line}"
    );
    assert!(
        window.len() <= window_bound(SIZE.height),
        "{what}: the window {window:?} holds at most {} blocks",
        window_bound(SIZE.height)
    );
}

#[test]
fn g_goes_to_the_last_line_with_a_window_around_it() {
    let (_tmp, large_path) = large();
    let (mut view, _) = viewing(&large_path, SIZE, true);
    feed(&mut view, "G");
    assert_shown(&mut view, LINES, "G");
}

#[test]
fn fifty_percent_goes_to_the_middle_line_with_a_window_around_it() {
    let (_tmp, large_path) = large();
    let (mut view, _) = viewing(&large_path, SIZE, true);
    feed(&mut view, "5 0 %");
    // Source line `1 + (lines - 1) * P / 100`.
    assert_shown(&mut view, 1 + (LINES - 1) * 50 / 100, "50 %");
}

#[test]
fn a_count_and_g_go_to_that_line_from_far_away() {
    let (_tmp, large_path) = large();
    let (mut view, _) = viewing(&large_path, SIZE, true);
    feed(&mut view, "G");
    feed(&mut view, "1 2 0 G");
    assert_shown(&mut view, 120, "120 G after G");
}

#[test]
fn view_goto_line_99999_lands_on_it() {
    let (_tmp, large_path) = large();
    let (mut view, _) = viewing(&large_path, SIZE, true);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 99_999}),
    );
    assert_shown(&mut view, 99_999, "view.goto target=line value=99999");
}

#[test]
fn a_search_for_a_pattern_on_the_last_line_lands_on_it() {
    let (_tmp, large_path) = large();
    let (mut view, _) = viewing(&large_path, SIZE, true);
    ok(
        &mut view,
        "search.start",
        json!({"pattern": format!("L{LINES}x")}),
    );
    assert_shown(&mut view, LINES, "search.start");
}

#[test]
fn a_mark_far_away_is_jumped_to() {
    let (_tmp, large_path) = large();
    let (mut view, _) = viewing(&large_path, SIZE, true);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 90_000}),
    );
    ok(&mut view, "mark.set", json!({"name": "a"}));
    ok(
        &mut view,
        "view.goto",
        json!({"target": "line", "value": 1}),
    );
    assert_shown(&mut view, 1, "back at the top");
    ok(&mut view, "mark.jump", json!({"name": "a"}));
    assert_shown(&mut view, 90_000, "mark.jump");
}

#[test]
fn nav_back_returns_to_the_line_far_away() {
    let (_tmp, path) = large();
    let (mut view, _) = viewing(&path, SIZE, true);
    ok(&mut view, "nav.goto", json!({"path": path, "line": 60_000}));
    assert_shown(&mut view, 60_000, "nav.goto line=60000");
    ok(&mut view, "nav.goto", json!({"path": path, "line": 5}));
    assert_shown(&mut view, 5, "nav.goto line=5");
    ok(&mut view, "nav.back", json!({}));
    assert_shown(&mut view, 60_000, "nav.back");
}

/// Criterion 7: `view.info`'s `top` is the whole document's layout line,
/// not the window's: after `G` it is the whole layout's line count (one
/// line per source line here, none wraps) less the document rows.
#[test]
fn after_g_view_info_top_counts_the_whole_layout() {
    let (_tmp, large_path) = large();
    let (mut view, _) = viewing(&large_path, SIZE, true);
    feed(&mut view, "G");
    let info = ok(&mut view, "view.info", json!({}));
    let rows = usize::from(SIZE.height) - 2;
    assert_eq!(info["top"], json!(LINES - rows), "{info}");
    assert_eq!(info["percent"], json!(100), "{info}");
    assert_shown(&mut view, LINES, "G");
}

/// `mark.jump` back to a place on the second row of a wrapped line, with
/// the column cursor on, puts `view.cursor` where the view that lays out
/// the whole document puts it (the oracle).
#[test]
fn mark_jump_to_a_wrapped_lines_second_row_leaves_the_cursor_index_as_before() {
    use super::property::{oracle_dispatch, oracle_viewing};
    let mut text = "\n".repeat(517);
    text.push_str("L518x lorem ipsum dol\n");
    text.push_str(&"\n".repeat(200));
    let (_tmp, path) = super::temp_file("mark-wrapped.txt", &text);
    let size = super::Size {
        width: 20,
        height: 8,
    };
    let (mut view, _) = viewing(&path, size, false);
    let mut whole = oracle_viewing(&path, size);
    for (method, params) in [
        ("view.column", json!({"enabled": true})),
        ("view.cursor", json!({"line": 518, "col": 21})),
        ("mark.set", json!({"name": "a"})),
        ("view.scroll", json!({"unit": "line", "count": 3})),
        ("mark.jump", json!({"name": "a"})),
    ] {
        ok(&mut view, method, params.clone());
        oracle_dispatch(&mut whole, method, params).unwrap();
    }
    assert_eq!(
        ok(&mut view, "view.cursor", json!({})),
        oracle_dispatch(&mut whole, "view.cursor", json!({})).unwrap(),
    );
}
