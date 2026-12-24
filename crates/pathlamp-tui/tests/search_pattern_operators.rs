//! At `/`: a `*` with nothing to repeat and a `{0}` are text, and a class
//! of every character reaches over the end of a line. The rules are tested
//! whole in `pathlamp-search`.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use search_pattern_common::*;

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
