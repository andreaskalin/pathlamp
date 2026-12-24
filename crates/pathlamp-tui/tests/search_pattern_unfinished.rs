//! A pattern that is not valid (P110): while it is typed the last valid
//! one stays shown and nothing moves; Enter says what is wrong, leaves
//! the prompt open with the line as typed, and Escape goes back to where
//! the search began.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use search_pattern_common::*;
use serde_json::{Value, json};

const FOO: [u64; 6] = [12, 16, 20, 24, 33, 35];

/// `prompt.accept`, which refuses the line as no regular expression.
fn refused(view: &mut pathlamp_tui::EventLoop) -> Value {
    let error = dispatch(view, "prompt.accept", json!({})).expect_err("the pattern is refused");
    assert_eq!(error["code"], -32602, "{error}");
    assert!(
        error.to_string().contains("search.invalid_pattern"),
        "{error}"
    );
    error
}

fn says(view: &mut pathlamp_tui::EventLoop, what: &str) -> bool {
    screen(view).iter().any(|row| row.contains(what))
}

#[test]
fn an_unfinished_pattern_keeps_the_last_valid_one_shown_and_moves_nothing() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer();
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        key(&mut view, "/");
        typed(&mut view, "foo");
        assert_eq!(line(&mut view), 12, "{profile}");
        let at = top(&mut view);

        for more in ["(", "b"] {
            key(&mut view, more);
            assert_eq!(matched(&mut view), FOO, "{profile}: after {more}");
            assert_eq!(line(&mut view), 12, "{profile}: after {more}");
            assert_eq!(top(&mut view), at, "{profile}: after {more}");
            assert!(!says(&mut view, "unclosed"), "{profile}: not yet");
        }
        assert!(status(&mut view).contains("/foo(b"), "{profile}");

        key(&mut view, ")");

        assert_eq!(matched(&mut view), [33], "{profile}: valid again");
        assert_eq!(line(&mut view), 33, "{profile}");
    }
}

#[test]
fn enter_on_an_unfinished_pattern_says_what_is_wrong_and_keeps_the_prompt() {
    for (direction, from, to) in [("forward", 1, 12), ("backward", 30, 24)] {
        let (mut view, _dir) = viewer();
        go(&mut view, from);
        let before = history_len(&mut view);
        open(&mut view, direction);
        insert(&mut view, "foo");
        insert(&mut view, "(");

        refused(&mut view);

        assert!(says(&mut view, "unclosed group"), "{direction}");
        assert!(status(&mut view).contains("foo("), "{direction}");
        // Open still: the line is there to be refused again.
        refused(&mut view);
        assert_eq!(line(&mut view), to, "{direction}");
        assert_eq!(history_len(&mut view), before, "{direction}");
    }
}

#[test]
fn escape_after_a_refused_enter_goes_back_to_where_the_search_began() {
    for (how, from) in [("/", 2), ("?", 30)] {
        let (mut view, _dir) = viewer();
        go(&mut view, from);
        let at = top(&mut view);
        let before = history_len(&mut view);
        key(&mut view, how);
        typed(&mut view, "foo(");
        key(&mut view, "enter");
        assert!(status(&mut view).contains("foo("), "{how}");
        assert!(says(&mut view, "unclosed group"), "{how}");

        key(&mut view, "esc");

        assert!(prompt_is_closed(&mut view), "{how}");
        assert_eq!(line(&mut view), from as u64, "{how}");
        assert_eq!(top(&mut view), at, "{how}");
        assert_eq!(history_len(&mut view), before, "{how}");
        assert_eq!(matched(&mut view), [0_u64; 0], "{how}");
    }
}

#[test]
fn a_refused_pattern_is_not_the_one_n_and_an_empty_line_go_on_with() {
    let (mut view, _dir) = viewer();
    key(&mut view, "/");
    typed(&mut view, "c[au]t");
    key(&mut view, "enter");

    key(&mut view, "/");
    typed(&mut view, "foo(");
    refused(&mut view);
    key(&mut view, "esc");

    key(&mut view, "n");
    assert_eq!(line(&mut view), 29);
    go(&mut view, 1);
    key(&mut view, "/");
    key(&mut view, "enter");
    assert_eq!(line(&mut view), 28);
}

#[test]
fn a_refused_pattern_can_be_finished_and_accepted() {
    let (mut view, _dir) = viewer();
    let before = history_len(&mut view);
    open(&mut view, "forward");
    insert(&mut view, "foo(");
    refused(&mut view);

    insert(&mut view, "b)");
    ok(&mut view, "prompt.accept", json!({}));

    assert!(prompt_is_closed(&mut view));
    assert_eq!(line(&mut view), 33);
    assert_eq!(history_len(&mut view), before + 1);
}

/// The error is of the line, not of the last valid one, which may have
/// no match or there may be none.
#[test]
fn a_line_with_no_valid_pattern_before_it_is_refused_as_no_pattern() {
    for (pattern, wrong) in [
        ("*foo", "repetition operator"),
        ("[a", "unclosed character class"),
        ("\\", "incomplete escape"),
        ("zzz(", "unclosed group"),
    ] {
        let (mut view, _dir) = viewer();
        open(&mut view, "forward");
        for c in pattern.chars() {
            insert(&mut view, &c.to_string());
        }

        refused(&mut view);

        assert!(says(&mut view, wrong), "{pattern}: {:?}", status(&mut view));
        refused(&mut view);
        assert_eq!(line(&mut view), 1, "{pattern}");
    }
}
