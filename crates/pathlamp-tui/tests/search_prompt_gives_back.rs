//! Escape from the search prompt gives back all it took (release 2,
//! search-prompt-gives-back): the last accepted search, for `n`, `N` and
//! the highlights, the record view, and the focus of the directory pane.
//! `search_prompt_gives_back_guards.rs` has what is right already.
//!
//! Most tests compare two viewers that had the same done to them, one of
//! which also opened a search prompt and gave it up.

#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
#[cfg(unix)]
mod git_support;
mod mouse_common;
mod mouse_select_common;

use std::path::PathBuf;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 12;

/// `zz` on lines 5, 15, 25 and 45 (and within `zzz` on line 22), `ZZ` on
/// line 12, `yy` on lines 8 and 38.
fn text() -> String {
    (1..=60)
        .map(|n| match n {
            5 | 15 | 25 | 45 => format!("zz here {n}\n"),
            8 | 38 => format!("yy here {n}\n"),
            12 => "ZZ caps\n".to_owned(),
            22 => "azzz inside\n".to_owned(),
            _ => format!("row {n}\n"),
        })
        .collect()
}

fn type_in(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": text }),
    );
}

/// Each way to open the search prompt: the keys, and by command.
const OPENERS: [&str; 4] = ["/", "?", "forward", "backward"];

fn open(view: &mut EventLoop, how: &str) {
    match how {
        "/" | "?" => key(view, how),
        direction => drop(ok(
            view,
            "prompt.open",
            json!({ "kind": "search", "direction": direction }),
        )),
    }
}

/// Escape, or `prompt.abort` for a prompt opened by command.
fn give_up(view: &mut EventLoop, how: &str) {
    match how {
        "/" | "?" => key(view, "esc"),
        _ => drop(ok(view, "prompt.abort", json!({}))),
    }
}

/// Nothing, a pattern with matches, and one without.
const TYPED: [&str; 3] = ["", "yy", "nothing"];

fn position(view: &mut EventLoop) -> Value {
    let location = &ok(view, "session.info", json!({}))["location"];
    json!([location["pos"]["line"], location["pos"]["col"]])
}

fn highlights(view: &mut EventLoop) -> Value {
    ok(view, "search.matches", json!({}))
}

/// Where `n` or `N` goes from where the cursor is; the reason when there
/// is nothing to go to.
fn stepped(view: &mut EventLoop, notation: &str) -> Value {
    let method = if notation == "n" {
        "search.next"
    } else {
        "search.prev"
    };
    let from = position(view);
    key(view, notation);
    let to = position(view);
    if to != from {
        return to;
    }
    match dispatch(view, method, json!({})) {
        Ok(_) => to,
        Err(error) => error["data"]["kind"].clone(),
    }
}

/// `n`, `n`, `N` from the first line, and the highlights they leave.
fn steps(view: &mut EventLoop) -> Value {
    ok(view, "nav.update", json!({ "line": 1 }));
    let steps = [stepped(view, "n"), stepped(view, "n"), stepped(view, "N")];
    json!({ "steps": steps, "after": highlights(view) })
}

/// The highlights as they are, then [`steps`].
fn memory(view: &mut EventLoop) -> Value {
    let highlights = highlights(view);
    json!({ "highlights": highlights, "then": steps(view) })
}

#[derive(Debug, Clone, Copy)]
enum Before {
    Nothing,
    /// `/zz` or `?zz`, then Enter.
    Accepted(&'static str),
    /// A search by command, accepted.
    Command(&'static str),
    /// `/zz` Enter, then Escape in the document (`search.clear`).
    Cleared,
}

const COMMANDS: [&str; 3] = [
    r#"{"pattern":"ZZ","case":"sensitive","direction":"backward"}"#,
    r#"{"pattern":"zz","word":true}"#,
    r#"{"pattern":"^z+ ","mode":"regex"}"#,
];

fn accept_typed(view: &mut EventLoop, how: &str, pattern: &str) {
    key(view, how);
    type_in(view, pattern);
    key(view, "enter");
}

fn viewer(before: Before) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(&text(), "a.txt", WIDTH, HEIGHT);
    match before {
        Before::Nothing => {}
        Before::Accepted(how) => accept_typed(&mut view, how, "zz"),
        Before::Command(params) => {
            ok(
                &mut view,
                "search.start",
                serde_json::from_str(params).unwrap(),
            );
            ok(&mut view, "search.accept", json!({}));
        }
        Before::Cleared => {
            accept_typed(&mut view, "/", "zz");
            key(&mut view, "esc");
            assert_eq!(highlights(&mut view)["matches"], json!([]));
        }
    }
    ok(&mut view, "nav.update", json!({ "line": 1 }));
    (view, dir)
}

fn assert_given_back(before: Before) {
    let (mut alone, _dir) = viewer(before);
    let wanted = memory(&mut alone);
    for how in OPENERS {
        for typed in TYPED {
            let (mut view, _dir) = viewer(before);
            open(&mut view, how);
            type_in(&mut view, typed);
            give_up(&mut view, how);
            assert_eq!(memory(&mut view), wanted, "{before:?}, {how} {typed:?}");
        }
    }
}

// ----- the last accepted search

#[test]
fn after_escape_n_and_the_highlights_are_of_the_search_accepted_with_slash() {
    assert_given_back(Before::Accepted("/"));
}

#[test]
fn after_escape_n_and_the_highlights_are_of_the_search_accepted_with_question_mark() {
    assert_given_back(Before::Accepted("?"));
}

#[test]
fn after_escape_the_case_word_and_mode_of_the_accepted_search_still_hold() {
    for params in COMMANDS {
        assert_given_back(Before::Command(params));
    }
}

#[test]
fn after_search_clear_and_escape_the_highlights_stay_cleared_and_n_still_works() {
    assert_given_back(Before::Cleared);
}

#[test]
fn with_no_earlier_search_n_has_no_pattern_after_escape() {
    assert_given_back(Before::Nothing);
}

#[test]
fn escape_from_a_prompt_opened_again_over_itself_gives_back_the_accepted_search() {
    let before = Before::Accepted("/");
    let (mut alone, _dir) = viewer(before);
    let wanted = memory(&mut alone);
    for first in ["forward", "backward"] {
        for again in ["forward", "backward"] {
            let (mut view, _dir) = viewer(before);
            open(&mut view, first);
            type_in(&mut view, "yy");
            open(&mut view, again);
            type_in(&mut view, "row");
            give_up(&mut view, again);
            assert_eq!(memory(&mut view), wanted, "{first}, then {again}");
        }
    }
}

#[test]
fn escape_after_an_enter_that_found_nothing_gives_back_the_accepted_search() {
    let before = Before::Accepted("/");
    let (mut alone, _dir) = viewer(before);
    let (mut view, _dir2) = viewer(before);
    key(&mut view, "/");
    type_in(&mut view, "nothing");
    key(&mut view, "enter");
    key(&mut view, "esc");
    assert_eq!(memory(&mut view), memory(&mut alone));
}

#[test]
fn escape_draws_the_marks_of_the_accepted_search_again() {
    // Which cells of the document rows are drawn reversed.
    let marked = |view: &mut EventLoop| -> Vec<(u16, u16)> {
        ok(view, "view.render", json!({}));
        (1..HEIGHT - 1)
            .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
            .filter(|&(x, y)| view.front_end().style_at(x, y).unwrap().reverse)
            .collect()
    };
    let (mut view, _dir) = viewer(Before::Accepted("/"));
    let before = marked(&mut view);
    assert!(!before.is_empty());
    for typed in TYPED {
        key(&mut view, "/");
        type_in(&mut view, typed);
        key(&mut view, "esc");
        assert_eq!(marked(&mut view), before, "/{typed}");
    }
}

#[test]
fn a_resize_while_the_prompt_is_open_leaves_the_accepted_search() {
    let narrow = json!({ "width": 25, "height": 9 });
    let before = Before::Accepted("/");
    let (mut alone, _dir) = viewer(before);
    ok(&mut alone, "view.resize", narrow.clone());
    let wanted = memory(&mut alone);
    for typed in TYPED {
        let (mut view, _dir) = viewer(before);
        key(&mut view, "/");
        type_in(&mut view, typed);
        ok(&mut view, "view.resize", narrow.clone());
        key(&mut view, "esc");
        assert_eq!(memory(&mut view), wanted, "/{typed}");
    }
}

/// A reload makes the highlights those of no search or of the accepted
/// one in the new text, never of what was typed.
#[test]
fn a_reload_while_the_prompt_is_open_leaves_the_accepted_search() {
    let reload = |view: &mut EventLoop, dir: &TempDir| {
        let new = format!("zz new\nyy new\n{}", text());
        std::fs::write(dir.path().join("a.txt"), new).unwrap();
        ok(view, "doc.reload", json!({}));
    };
    let before = Before::Accepted("/");
    let (mut alone, dir) = viewer(before);
    reload(&mut alone, &dir);
    let wanted = steps(&mut alone);
    for typed in TYPED {
        let (mut view, dir) = viewer(before);
        key(&mut view, "/");
        type_in(&mut view, typed);
        reload(&mut view, &dir);
        key(&mut view, "esc");
        let marks = highlights(&mut view);
        if marks["matches"] != json!([]) {
            assert_eq!(marks, wanted["after"], "/{typed}");
        }
        assert_eq!(steps(&mut view), wanted, "/{typed}");
    }
}

/// `a.txt` with `zz` accepted, and `b.txt` beside it with its own
/// accepted `yy`; `a.txt` is shown.
fn two_documents() -> (EventLoop, TempDir, PathBuf) {
    let (mut view, dir) = viewer(Before::Nothing);
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let b = root.join("b.txt");
    std::fs::write(&b, text()).unwrap();
    ok(&mut view, "nav.goto", json!({ "path": b }));
    accept_typed(&mut view, "/", "yy");
    ok(&mut view, "nav.goto", json!({ "path": root.join("a.txt") }));
    accept_typed(&mut view, "/", "zz");
    ok(&mut view, "nav.update", json!({ "line": 1 }));
    assert_eq!(current(&mut view), "a.txt");
    (view, dir, b)
}

#[test]
fn another_document_and_back_while_the_prompt_is_open_leaves_both_searches() {
    for typed in TYPED {
        let both = |given_up: bool| {
            let (mut view, _dir, b) = two_documents();
            if given_up {
                key(&mut view, "/");
                type_in(&mut view, typed);
            }
            ok(&mut view, "nav.goto", json!({ "path": b }));
            ok(&mut view, "nav.back", json!({}));
            if given_up {
                key(&mut view, "esc");
            }
            let of_a = memory(&mut view);
            ok(&mut view, "nav.goto", json!({ "path": b }));
            [of_a, memory(&mut view)]
        };
        assert_eq!(both(true), both(false), "/{typed}");
    }
}

#[test]
fn escape_in_another_document_leaves_both_searches() {
    for typed in TYPED {
        let both = |given_up: bool| {
            let (mut view, _dir, b) = two_documents();
            if given_up {
                key(&mut view, "/");
                type_in(&mut view, typed);
            }
            ok(&mut view, "nav.goto", json!({ "path": b }));
            if given_up {
                key(&mut view, "esc");
            }
            let of_b = memory(&mut view);
            ok(&mut view, "nav.back", json!({}));
            [of_b, memory(&mut view)]
        };
        assert_eq!(both(true), both(false), "/{typed}");
    }
}

// ----- the record view

const TABLE: &str = "\
# Title

| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc |
|---|---|---|
| row1-aaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc |

after the table

more

zz at the end
";

/// The record view of the first row; with `column`, the column cursor on
/// its second value.
fn record(column: bool) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(TABLE, "a.md", WIDTH, HEIGHT);
    ok(&mut view, "view.cursor", json!({ "line": 5 }));
    ok(&mut view, "view.record", json!({ "enabled": true }));
    if column {
        ok(&mut view, "view.column", json!({ "enabled": true }));
        ok(
            &mut view,
            "view.goto",
            json!({ "target": "line", "direction": "next" }),
        );
    }
    (view, dir)
}

/// The rows of the document and the cursor.
fn shown(view: &mut EventLoop) -> Value {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    json!([rows, ok(view, "view.cursor", json!({}))])
}

/// Nothing, a match in the record's row, in the next, further on, and
/// none.
const IN_TABLE: [&str; 5] = ["", "b1", "row2", "zz", "nothing"];

#[test]
fn escape_opens_the_record_view_again() {
    for column in [false, true] {
        for how in OPENERS {
            for typed in IN_TABLE {
                let (mut view, _dir) = record(column);
                let before = shown(&mut view);
                open(&mut view, how);
                type_in(&mut view, typed);
                give_up(&mut view, how);
                assert_eq!(shown(&mut view), before, "{column} {how} {typed:?}");
            }
        }
    }
}

#[test]
fn search_abort_by_command_opens_the_record_view_again() {
    for column in [false, true] {
        for typed in IN_TABLE {
            let (mut view, _dir) = record(column);
            let before = shown(&mut view);
            ok(&mut view, "search.start", json!({ "pattern": typed }));
            ok(&mut view, "search.abort", json!({}));
            assert_eq!(shown(&mut view), before, "{column} {typed:?}");
        }
    }
}

#[test]
fn escape_after_a_new_size_while_typing_still_shows_the_record_view() {
    let narrow = json!({ "width": 30, "height": 10 });
    let (mut alone, _dir) = record(false);
    ok(&mut alone, "view.resize", narrow.clone());
    let wanted = shown(&mut alone);
    for typed in IN_TABLE {
        let (mut view, _dir) = record(false);
        key(&mut view, "/");
        type_in(&mut view, typed);
        ok(&mut view, "view.resize", narrow.clone());
        key(&mut view, "esc");
        assert_eq!(shown(&mut view), wanted, "/{typed}");
    }
}

// ----- the focus of the directory pane

/// The documents that are neither a file nor a directory, over which the
/// pane can have the focus.
#[derive(Debug, Clone, Copy)]
enum Over {
    Help,
    Results,
    #[cfg(unix)]
    Diff,
}

const OVER: &[Over] = &[
    Over::Help,
    Over::Results,
    #[cfg(unix)]
    Over::Diff,
];

#[cfg(unix)]
fn diff_of_a_change(view: &mut EventLoop) -> git_support::Repo {
    let mut repo = git_support::Repo::new("tui-gives-back");
    repo.write("notes.txt", b"one\nzz two\n");
    repo.commit("Add notes");
    repo.write("notes.txt", b"one\nzz two\nzz three\n");
    let file = repo.path("notes.txt");
    ok(view, "nav.goto", json!({ "path": file }));
    let job = ok(view, "git.diff", json!({ "path": file }))["job"].clone();
    for _ in 0..4000 {
        if ok(view, "job.status", json!({ "job": job }))["state"] != "running" {
            return repo;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("git.diff did not end");
}

/// The directory pane with the focus over `over`. What is returned keeps
/// the files.
fn focused(over: Over) -> (EventLoop, Vec<Box<dyn std::any::Any>>) {
    let (mut view, dir) = selecting("zz one\nzz two\n", "a.txt", 100, 14);
    let root = std::fs::canonicalize(dir.path()).unwrap();
    // Only the case that needs a Unix adds to it.
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut kept: Vec<Box<dyn std::any::Any>> = vec![Box::new(dir)];
    ok(&mut view, "dir.open", json!({ "path": root }));
    ok(&mut view, "pane.open", json!({ "name": "dir" }));
    ok(&mut view, "nav.goto", json!({ "path": root.join("a.txt") }));
    match over {
        Over::Help => drop(ok(&mut view, "help.open", json!({}))),
        Over::Results => drop(ok(
            &mut view,
            "search.filter_lines",
            json!({ "pattern": "zz" }),
        )),
        #[cfg(unix)]
        Over::Diff => kept.push(Box::new(diff_of_a_change(&mut view))),
    }
    ok(&mut view, "pane.focus", json!({ "name": "dir" }));
    assert_eq!(focus(&mut view), "dir", "{over:?}");
    (view, kept)
}

fn focus(view: &mut EventLoop) -> Value {
    ok(view, "pane.list", json!({}))["focus"].clone()
}

/// `/` in the pane is its own find, so the search prompt is opened by `?`
/// and by command.
#[test]
fn escape_gives_the_focus_back_to_the_directory_pane() {
    for &over in OVER {
        for how in ["?", "forward", "backward"] {
            for typed in ["", "zz", "nothing"] {
                let (mut view, _kept) = focused(over);
                open(&mut view, how);
                type_in(&mut view, typed);
                give_up(&mut view, how);
                assert_eq!(focus(&mut view), "dir", "{over:?} {how} {typed:?}");
            }
        }
    }
}

#[test]
fn search_abort_by_command_gives_the_focus_back_to_the_directory_pane() {
    for &over in OVER {
        for typed in ["", "zz", "nothing"] {
            let (mut view, _kept) = focused(over);
            ok(&mut view, "search.start", json!({ "pattern": typed }));
            ok(&mut view, "search.abort", json!({}));
            assert_eq!(focus(&mut view), "dir", "{over:?} {typed:?}");
        }
    }
}
