//! Escape from a prompt that gives its place back leaves the session's
//! cursor where it was in its line (release 2,
//! command-prompt-keeps-column), so that `n`, `N`, `g d` and a mark set at
//! once go on from there; and `v` after `n` and `N` is on the match gone to.
//! `prompt_keeps_column_guards.rs` has what is right already.
//!
//! Most tests compare two viewers that had the same done to them, one of
//! which also opened a prompt and gave it up.

mod mouse_common;
mod mouse_select_common;
mod prompt_keeps_column_common;

use mouse_select_common::*;
use prompt_keeps_column_common::*;
use serde_json::{Value, json};

#[test]
fn session_info_after_escape_is_where_the_session_was() {
    both_modes(|column| assert_as_without_a_prompt(|| on_second_match(column), nothing, place));
}

#[test]
fn n_after_escape_goes_to_the_next_match() {
    both_modes(|column| {
        assert_as_without_a_prompt(
            || on_second_match(column),
            nothing,
            |view| stepped(view, &["n", "n"]),
        );
    });
}

#[test]
fn shift_n_after_escape_goes_to_the_match_before() {
    both_modes(|column| {
        assert_as_without_a_prompt(
            || on_second_match(column),
            nothing,
            |view| stepped(view, &["N", "n"]),
        );
    });
}

#[test]
fn a_mark_set_at_once_after_escape_is_where_the_session_was() {
    both_modes(|column| {
        assert_as_without_a_prompt(
            || on_second_match(column),
            nothing,
            |view| {
                ok(view, "mark.set", json!({ "name": "a" }));
                ok(view, "mark.list", json!({}))["marks"][0]["location"]["pos"].clone()
            },
        );
    });
}

#[test]
fn prompt_opened_and_aborted_in_one_request_leaves_the_place() {
    both_modes(|column| {
        let commands = |way: &str| {
            vec![
                ("prompt.open", json!({ "kind": way })),
                ("prompt.abort", json!({})),
                ("session.info", json!({})),
                ("search.next", json!({})),
                ("session.info", json!({})),
            ]
        };
        let mut different = Vec::new();
        for way in ["command", "files", "headings"] {
            let (mut alone, _dir) = on_second_match(column);
            let wanted = vec![place(&mut alone), stepped(&mut alone, &["n"])[0].clone()];
            for together in [true, false] {
                let (mut view, _dir) = on_second_match(column);
                let answers = run(&mut view, &commands(way), together);
                let got = vec![position(&answers[2]), position(&answers[4])];
                if got != wanted {
                    different.push(format!("{way}, one request {together}: {got:?} {wanted:?}"));
                }
            }
        }
        assert!(different.is_empty(), "{}", different.join("\n"));
    });
}

#[test]
fn escape_from_the_command_prompt_opened_over_a_search_prompt_leaves_the_place() {
    both_modes(|column| {
        let mut different = Vec::new();
        let (mut alone, _dir) = on_second_match(column);
        let wanted = json!([place(&mut alone), stepped(&mut alone, &["n"])]);
        for typed in ["", "cc", "nothing"] {
            for way in ["command", "files", "headings"] {
                let (mut view, _dir) = on_second_match(column);
                key(&mut view, "/");
                type_in(&mut view, typed);
                open(&mut view, way);
                key(&mut view, "esc");
                let got = json!([place(&mut view), stepped(&mut view, &["n"])]);
                if got != wanted {
                    different.push(format!("/{typed} {way}: {got} for {wanted}"));
                }
            }
        }
        assert!(different.is_empty(), "{}", different.join("\n"));
    });
}

#[test]
fn a_reload_that_leaves_the_line_alone_keeps_the_column() {
    both_modes(|column| {
        assert_as_without_a_prompt(
            || on_second_match(column),
            |view, dir| reload(view, dir, &format!("new one\n\nnew two\n\n{TEXT}")),
            |view| json!([place(view), stepped(view, &["n"])]),
        );
    });
}

#[test]
fn a_script_that_moves_the_cursor_meanwhile_does_not_change_what_escape_gives_back() {
    let moves: [(&str, Value); 3] = [
        ("nav.update", json!({ "offset": 2 })),
        ("nav.update", json!({ "line": 3 })),
        ("nav.goto", json!({ "line": 7 })),
    ];
    both_modes(|column| {
        let mut different = Vec::new();
        for (method, params) in &moves {
            for way in WAYS {
                let (mut view, dir) = on_second_match(column);
                let wanted = place(&mut view);
                open(&mut view, way);
                let mut params = params.clone();
                if *method == "nav.goto" {
                    params["path"] = json!(dir.path().join("a.md"));
                }
                ok(&mut view, method, params.clone());
                key(&mut view, "esc");
                let got = place(&mut view);
                if got != wanted {
                    different.push(format!("{way}, {method} {params}: {got} for {wanted}"));
                }
            }
        }
        assert!(different.is_empty(), "{}", different.join("\n"));
    });
}

/// The top of the screen is the second row or later of a wrapped line.
#[test]
fn the_screen_after_escape_is_the_one_before_also_under_a_cut_line() {
    let text = format!("{}\nshort\n{}", "zz word ".repeat(30), "row\n".repeat(30));
    both_modes(|column| {
        let mut different = Vec::new();
        for way in WAYS {
            let (mut view, _dir) = selecting(&text, "a.txt", 30, 10);
            if column {
                ok(&mut view, "view.column", json!({ "enabled": true }));
            }
            ok(
                &mut view,
                "view.scroll",
                json!({ "unit": "line", "count": 3 }),
            );
            let before = document_rows(&mut view);
            open(&mut view, way);
            key(&mut view, "esc");
            let after = document_rows(&mut view);
            if after != before {
                different.push(format!("{way}: {after} for {before}"));
            }
        }
        assert!(different.is_empty(), "{}", different.join("\n"));
    });
}

#[test]
fn g_d_after_escape_follows_the_name_the_session_was_on() {
    both_modes(|column| {
        let mut different = Vec::new();
        for way in ["command", "files", "headings"] {
            let (mut view, _dir) = on_a_call(column);
            ok(&mut view, "prompt.open", json!({ "kind": way }));
            ok(&mut view, "prompt.abort", json!({}));
            let found = dispatch(&mut view, "sym.definition", json!({}));
            let at = place(&mut view);
            if found.is_err() || at["line"] != 2 {
                different.push(format!("{way}: {found:?}, at {at}"));
            }
        }
        assert!(different.is_empty(), "{}", different.join("\n"));
    });
}

// ----- `v` after `n` and `N`

/// Steps from the first match, then `v`; the column cursor and the
/// session's place are on the character at `col`.
fn assert_v_is_on(steps: &[&str], col: u64) {
    let (mut view, _dir) = on_first_match();
    for step in steps {
        key(&mut view, step);
    }
    assert_eq!(place(&mut view)["col"], col, "{steps:?}: n went there");
    key(&mut view, "v");
    let cursor = ok(&mut view, "view.cursor", json!({}));
    assert_eq!(cursor["col"], col, "{steps:?}: {cursor}");
}

#[test]
fn v_after_n_is_on_the_match_gone_to() {
    assert_v_is_on(&["n"], 9);
    assert_v_is_on(&["n", "n"], 15);
}

#[test]
fn v_after_shift_n_is_on_the_match_gone_to() {
    assert_v_is_on(&["n", "n", "N"], 9);
}

#[test]
fn view_column_after_search_next_and_search_prev_is_on_the_match_in_one_request_and_in_several() {
    let commands = |method: &'static str| {
        vec![
            ("search.next", json!({})),
            ("search.next", json!({})),
            (method, json!({})),
            ("view.column", json!({ "enabled": true })),
        ]
    };
    for (last, col) in [("search.next", 3), ("search.prev", 9)] {
        for together in [true, false] {
            let (mut view, _dir) = on_first_match();
            let answers = run(&mut view, &commands(last), together);
            // `search.next` from the third match goes on to line 3.
            let line = if last == "search.next" { 3 } else { 1 };
            let col = if line == 3 { 5 } else { col };
            assert_eq!(
                json!([answers[3]["line"], answers[3]["col"]]),
                json!([line, col]),
                "{last}, one request {together}"
            );
        }
    }
}
