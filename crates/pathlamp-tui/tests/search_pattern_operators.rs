//! At `/`: a `*` with nothing to repeat and a `{0}` are text, and a class
//! of every character reaches over the end of a line. The rules are tested
//! whole in `pathlamp-search`.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use search_pattern_common::*;
use serde_json::json;

const TEXT: &str = "row one\nfoo\nbar\n* item\nsay \"{0}\" now\n\"\" item\n";

/// Types `pattern` at `/` and accepts it: its one match is on `at`.
fn finds(pattern: &str, at: u64) {
    let (mut view, _dir) = selecting_wide(TEXT, "a.txt");
    key(&mut view, "/");
    typed(&mut view, pattern);
    assert_eq!(matched(&mut view), [at], "{pattern}");

    key(&mut view, "enter");

    assert!(prompt_is_closed(&mut view), "{pattern}");
    assert_eq!(line(&mut view), at, "{pattern}");
}

#[test]
fn an_operator_with_nothing_to_repeat_is_text_at_the_prompt() {
    finds("* item", 4);
}

#[test]
fn a_zero_in_braces_is_text_at_the_prompt() {
    finds("\"{0}\"", 5);
}

#[test]
fn a_class_of_every_character_reaches_over_the_line_at_the_prompt() {
    finds(r"foo[\s\S]*?bar", 2);
}

#[test]
fn the_filter_shows_every_line_that_a_match_over_lines_touches() {
    let (mut view, _dir) = selecting_wide(TEXT, "a.txt");

    ok(
        &mut view,
        "search.filter_lines",
        json!({ "pattern": r"foo[\s\S]*?bar", "mode": "regex" }),
    );

    let shown = ok(&mut view, "doc.text", json!({}));
    assert_eq!(shown["text"], "foo\nbar");
}
