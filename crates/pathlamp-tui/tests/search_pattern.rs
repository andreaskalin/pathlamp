//! `/` and `?` take a regular expression, as in `less` and vim (P110):
//! in every key profile, while it is typed, at Enter, and for `n`, `N`
//! and an empty line afterwards. `search_pattern_unfinished.rs` has a
//! pattern that is not valid, `search_pattern_guards.rs` what stays as
//! it was.

mod mouse_common;
mod mouse_select_common;
mod search_pattern_common;

use search_pattern_common::*;
use serde_json::json;

#[test]
fn slash_takes_a_pattern_typed_by_keys_in_every_profile() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer();
        ok(&mut view, "keys.profile", json!({ "name": profile }));

        key(&mut view, "/");
        typed(&mut view, "foo.bar");

        assert_eq!(matched(&mut view), [12, 16], "{profile}: while typing");
        assert_eq!(line(&mut view), 12, "{profile}: while typing");
        assert!(row_is_highlighted(&mut view, "row 12 fooXbar", 7));
        assert!(row_is_highlighted(&mut view, "row 16 foo.bar", 7));

        key(&mut view, "enter");

        assert!(prompt_is_closed(&mut view), "{profile}");
        assert_eq!(line(&mut view), 12, "{profile}");
        assert_eq!(matched(&mut view), [12, 16], "{profile}: accepted");
        assert!(row_is_highlighted(&mut view, "row 12 fooXbar", 7));
        key(&mut view, "n");
        assert_eq!(line(&mut view), 16, "{profile}: n");
        key(&mut view, "N");
        assert_eq!(line(&mut view), 12, "{profile}: N");
    }
}

#[test]
fn question_mark_takes_a_pattern_typed_by_keys_in_every_profile() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer();
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        go(&mut view, 30);

        key(&mut view, "?");
        typed(&mut view, "foo.bar");

        assert_eq!(matched(&mut view), [12, 16], "{profile}: while typing");
        assert_eq!(line(&mut view), 16, "{profile}: while typing");
        key(&mut view, "enter");
        assert_eq!(line(&mut view), 16, "{profile}");
        key(&mut view, "n");
        assert_eq!(line(&mut view), 12, "{profile}: n goes back");
        key(&mut view, "N");
        assert_eq!(line(&mut view), 16, "{profile}: N goes forward");
    }
}

#[test]
fn anchors_classes_and_alternatives_work_at_the_prompt_by_keys() {
    for (pattern, lines) in [
        ("^foo", &[20][..]),
        ("foo$", &[24][..]),
        ("c[au]t", &[28, 29][..]),
        ("cat|cot", &[28, 30][..]),
    ] {
        let (mut view, _dir) = viewer();
        key(&mut view, "/");
        typed(&mut view, pattern);

        assert_eq!(matched(&mut view), lines, "{pattern}: while typing");
        key(&mut view, "enter");
        assert!(prompt_is_closed(&mut view), "{pattern}");
        assert_eq!(line(&mut view), lines[0], "{pattern}");
        assert_eq!(matched(&mut view), lines, "{pattern}: accepted");
    }
}

#[test]
fn prompt_accept_takes_a_pattern_in_both_directions() {
    for (direction, first, next) in [("forward", 28, 29), ("backward", 29, 28)] {
        let (mut view, _dir) = viewer();
        go(&mut view, 39);
        open(&mut view, direction);
        insert(&mut view, "c[au]t");
        let before = history_len(&mut view);

        ok(&mut view, "prompt.accept", json!({}));

        assert_eq!(line(&mut view), first, "{direction}");
        assert_eq!(history_len(&mut view), before + 1, "{direction}");
        ok(&mut view, "search.next", json!({}));
        assert_eq!(line(&mut view), next, "{direction}");
    }
}

#[test]
fn an_empty_line_goes_on_with_the_pattern() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer();
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        key(&mut view, "/");
        typed(&mut view, "foo.bar");
        key(&mut view, "enter");

        go(&mut view, 2);
        key(&mut view, "/");
        key(&mut view, "enter");
        assert_eq!(line(&mut view), 12, "{profile}: /");

        go(&mut view, 14);
        key(&mut view, "?");
        key(&mut view, "enter");
        assert_eq!(line(&mut view), 12, "{profile}: ?");
        assert_eq!(matched(&mut view), [12, 16], "{profile}");
    }
}

#[test]
fn a_pattern_recalled_from_the_prompts_history_is_a_pattern() {
    let (mut view, _dir) = viewer();
    open(&mut view, "forward");
    insert(&mut view, "c[au]t");
    ok(&mut view, "prompt.accept", json!({}));
    go(&mut view, 1);

    open(&mut view, "forward");
    ok(
        &mut view,
        "prompt.edit",
        json!({ "action": "history", "direction": "back" }),
    );

    assert_eq!(matched(&mut view), [28, 29]);
}

#[test]
fn a_backslash_makes_a_special_character_text() {
    for (pattern, lines) in [(r"foo\(", &[35][..]), (r"a\.b", &[9][..])] {
        let (mut view, _dir) = viewer();
        key(&mut view, "/");
        typed(&mut view, pattern);

        assert_eq!(matched(&mut view), lines, "{pattern}");
        key(&mut view, "enter");
        assert_eq!(line(&mut view), lines[0], "{pattern}");
    }
}

#[test]
fn smart_case_does_not_count_the_letter_of_an_escape() {
    for (pattern, lines) in [
        (r"\Seedle", &[37, 38][..]),
        (r"\Wneedle", &[37, 38][..]),
        // An upper-case letter outside an escape still counts.
        (r"\WNEED.E", &[37][..]),
    ] {
        let (mut view, _dir) = viewer();
        open(&mut view, "forward");
        insert(&mut view, pattern);

        assert_eq!(matched(&mut view), lines, "{pattern}");
    }
}

#[test]
fn a_line_that_becomes_a_pattern_and_back_is_read_as_it_is_now() {
    let (mut view, _dir) = viewer();
    open(&mut view, "forward");
    insert(&mut view, "a");
    insert(&mut view, ".");
    insert(&mut view, "b");
    assert_eq!(matched(&mut view), [6, 9]);
    for _ in 0..3 {
        ok(&mut view, "prompt.edit", json!({ "action": "delete_char" }));
    }
    insert(&mut view, "cat");
    assert_eq!(matched(&mut view), [28]);
    insert(&mut view, "|cot");
    assert_eq!(matched(&mut view), [28, 30]);
}

#[test]
fn a_pattern_still_searches_as_one_after_a_reload_while_it_is_typed() {
    let (mut view, dir) = viewer();
    open(&mut view, "forward");
    insert(&mut view, "c[au]t");
    std::fs::write(dir.path().join("a.txt"), format!("new\n{}", text())).unwrap();

    ok(&mut view, "doc.reload", json!({}));

    ok(&mut view, "prompt.accept", json!({}));
    assert_eq!(matched(&mut view), [29, 30]);
    assert_eq!(line(&mut view), 29);
}

#[test]
fn search_start_is_plain_after_a_pattern_typed_at_the_prompt() {
    let (mut view, _dir) = viewer();
    open(&mut view, "forward");
    insert(&mut view, "c[au]t");
    ok(&mut view, "prompt.accept", json!({}));

    ok(&mut view, "search.start", json!({ "pattern": "a.b" }));

    assert_eq!(matched(&mut view), [9]);
}
