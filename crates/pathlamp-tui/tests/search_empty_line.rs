//! Enter on an empty `/` or `?` line repeats the last accepted search
//! of the document from the cursor, in the direction of the prompt,
//! which is then the direction of `n` (P108).
//! `search_empty_line_guards.rs` has what is right already.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::{here, place};
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const PROFILES: [&str; 3] = ["vi", "less", "emacs"];
const NO_PATTERN: &str = "no pattern has been searched for";

/// Forty lines, `needle` on lines 5, 15, 25 and 35, `NEEDLE` on line 10
/// and `needles` on line 30.
fn text() -> String {
    (1..=40)
        .map(|n| match n {
            5 | 15 | 25 | 35 => format!("row {n} needle\n"),
            10 => "row 10 NEEDLE\n".to_owned(),
            30 => "row 30 needles\n".to_owned(),
            _ => format!("row {n}\n"),
        })
        .collect()
}

fn viewer() -> (EventLoop, TempDir) {
    selecting_wide(&text(), "a.txt")
}

fn go(view: &mut EventLoop, line: usize) {
    ok(view, "view.cursor", json!({ "line": line }));
}

fn line(view: &mut EventLoop) -> u64 {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

fn insert(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

/// Types `pattern` at the prompt `how` opens and accepts it.
fn search(view: &mut EventLoop, how: &str, pattern: &str) {
    key(view, how);
    insert(view, pattern);
    key(view, "enter");
}

/// Enter on the empty line of the prompt `how` opens.
fn repeat(view: &mut EventLoop, how: &str) {
    key(view, how);
    key(view, "enter");
}

/// A search command, accepted.
fn search_by_command(view: &mut EventLoop, params: Value) {
    ok(view, "search.start", params);
    ok(view, "search.accept", json!({}));
}

fn prompt_is_closed(view: &mut EventLoop) -> bool {
    dispatch(view, "prompt.abort", json!({})).is_err()
}

fn history_len(view: &mut EventLoop) -> usize {
    ok(view, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .len()
}

fn matches(view: &mut EventLoop) -> usize {
    ok(view, "search.matches", json!({}))["matches"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn enter_on_an_empty_slash_line_repeats_the_search_forward_in_every_profile() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer();
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        search(&mut view, "/", "needle");
        go(&mut view, 22);

        repeat(&mut view, "/");

        assert_eq!(line(&mut view), 25, "{profile}");
        assert!(prompt_is_closed(&mut view), "{profile}");
        key(&mut view, "n");
        assert_eq!(line(&mut view), 30, "{profile}");
    }
}

#[test]
fn enter_on_an_empty_question_mark_line_repeats_the_search_backward_in_every_profile() {
    for profile in PROFILES {
        let (mut view, _dir) = viewer();
        ok(&mut view, "keys.profile", json!({ "name": profile }));
        search(&mut view, "/", "needle");
        go(&mut view, 22);

        repeat(&mut view, "?");

        assert_eq!(line(&mut view), 15, "{profile}");
        key(&mut view, "n");
        // `NEEDLE`: a pattern in lower case matches both.
        assert_eq!(line(&mut view), 10, "{profile}: n goes back too");
        key(&mut view, "N");
        assert_eq!(line(&mut view), 15, "{profile}: N goes forward");
    }
}

#[test]
fn an_empty_slash_line_after_a_backward_search_turns_n_forward() {
    let (mut view, _dir) = viewer();
    search(&mut view, "?", "needle");
    go(&mut view, 22);

    repeat(&mut view, "/");

    assert_eq!(line(&mut view), 25);
    key(&mut view, "n");
    assert_eq!(line(&mut view), 30);
}

#[test]
fn an_empty_line_goes_round_the_end() {
    let (mut view, _dir) = viewer();
    search(&mut view, "/", "needle");
    go(&mut view, 38);

    repeat(&mut view, "/");

    assert_eq!(line(&mut view), 5);
}

#[test]
fn the_repeated_search_is_a_jump_that_nav_back_returns_from() {
    for how in ["/", "?"] {
        let (mut view, _dir) = viewer();
        search(&mut view, "/", "needle");
        go(&mut view, 22);
        let before = history_len(&mut view);

        repeat(&mut view, how);

        assert_ne!(line(&mut view), 22, "{how}");
        assert_eq!(history_len(&mut view), before + 1, "{how}");
        ok(&mut view, "nav.back", json!({}));
        assert_eq!(line(&mut view), 22, "{how}");
    }
}

#[test]
fn the_repeated_search_highlights_its_matches_again() {
    let (mut view, _dir) = viewer();
    search(&mut view, "/", "needle");
    key(&mut view, "esc");
    assert_eq!(matches(&mut view), 0);
    go(&mut view, 22);

    repeat(&mut view, "/");

    // Four `needle`, `NEEDLE` and the one in `needles`.
    assert_eq!(matches(&mut view), 6);
    let (col, row) = cell_of(&mut view, "row 25 needle", 7);
    assert!(highlighted(&view, (col, row)));
}

#[test]
fn the_repeated_search_keeps_its_case_word_and_mode() {
    for (params, from, to) in [
        (json!({ "pattern": "NEEDLE", "case": "sensitive" }), 22, 10),
        (json!({ "pattern": "needle", "word": true }), 27, 35),
        (json!({ "pattern": "needle$", "mode": "regex" }), 27, 35),
    ] {
        let (mut view, _dir) = viewer();
        search_by_command(&mut view, params.clone());
        go(&mut view, from);

        repeat(&mut view, "/");

        assert_eq!(line(&mut view), to, "{params}");
    }
}

#[test]
fn a_search_given_up_is_not_the_one_repeated() {
    let (mut view, _dir) = viewer();
    search(&mut view, "/", "needle");
    key(&mut view, "/");
    insert(&mut view, "row 3");
    key(&mut view, "esc");
    go(&mut view, 22);

    repeat(&mut view, "/");

    assert_eq!(line(&mut view), 25);
}

#[test]
fn a_line_emptied_with_backspace_repeats_the_search() {
    let (mut view, _dir) = viewer();
    search(&mut view, "/", "needle");
    go(&mut view, 22);

    key(&mut view, "/");
    key(&mut view, "x");
    key(&mut view, "backspace");
    key(&mut view, "enter");

    assert_eq!(line(&mut view), 25);
    assert!(prompt_is_closed(&mut view));
}

#[test]
fn prompt_accept_on_an_empty_line_repeats_the_search_in_the_prompts_direction() {
    for (direction, first, after_n) in [("forward", 25, 30), ("backward", 15, 10)] {
        let (mut view, _dir) = viewer();
        search_by_command(&mut view, json!({ "pattern": "needle" }));
        go(&mut view, 22);
        let before = history_len(&mut view);
        ok(
            &mut view,
            "prompt.open",
            json!({ "kind": "search", "direction": direction }),
        );

        ok(&mut view, "prompt.accept", json!({}));

        assert_eq!(line(&mut view), first, "{direction}");
        assert_eq!(history_len(&mut view), before + 1, "{direction}");
        assert!(prompt_is_closed(&mut view), "{direction}");
        ok(&mut view, "search.next", json!({}));
        // Backward from 15 the next match is `NEEDLE` on line 10.
        assert_eq!(line(&mut view), after_n, "{direction}");
    }
}

#[test]
fn an_empty_line_in_the_cursor_mode_puts_the_cursor_on_the_match_and_keeps_the_mode() {
    let (mut view, _dir) = viewer();
    search(&mut view, "/", "needle");
    place(&mut view, 22, 1);

    repeat(&mut view, "/");
    assert_eq!(here(&mut view), (25, 8));

    repeat(&mut view, "?");
    assert_eq!(here(&mut view), (15, 8));
    key(&mut view, "n");
    assert_eq!(here(&mut view), (10, 8));
}

#[test]
fn an_empty_line_after_a_reload_searches_the_new_text() {
    let (mut view, dir) = viewer();
    search(&mut view, "/", "needle");
    std::fs::write(dir.path().join("a.txt"), format!("new\nnew\n{}", text())).unwrap();
    ok(&mut view, "doc.reload", json!({}));
    go(&mut view, 22);

    repeat(&mut view, "/");

    // Line 25 is now line 27.
    assert_eq!(line(&mut view), 27);
}

#[test]
fn with_no_search_before_an_empty_line_says_what_n_says_and_closes_the_prompt() {
    for how in ["/", "?"] {
        let (mut view, _dir) = viewer();
        go(&mut view, 22);

        repeat(&mut view, how);

        let said = screen(&mut view).pop().unwrap();
        assert!(said.contains(NO_PATTERN), "{how}: {said:?}");
        assert!(prompt_is_closed(&mut view), "{how}");
        assert_eq!(line(&mut view), 22, "{how}");
    }
}

#[test]
fn the_search_of_another_document_is_not_repeated() {
    let (mut view, dir) = viewer();
    search(&mut view, "/", "needle");
    let other = dir.path().join("b.txt");
    std::fs::write(&other, text()).unwrap();
    ok(&mut view, "nav.goto", json!({ "path": other }));

    repeat(&mut view, "/");

    let said = screen(&mut view).pop().unwrap();
    assert!(said.contains(NO_PATTERN), "{said:?}");
    assert!(prompt_is_closed(&mut view));
    assert_eq!(line(&mut view), 1);
}
