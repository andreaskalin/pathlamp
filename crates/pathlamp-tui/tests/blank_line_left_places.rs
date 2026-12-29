//! What goes by the session's place after the cursor was left on another
//! row than that of a blank line without one: marks, the way back, `n`,
//! the next reload (blank-last-line-after-reload, release 5).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::{column_off, column_on};
use mouse_select_common::{dispatch, info, ok, selecting};
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Paragraphs of one line, `count` of them, with a blank line after each.
fn paragraphs(count: usize) -> String {
    (1..=count).map(|n| format!("word{n}\n\n")).collect()
}

fn viewer(text: &str, name: &str) -> (EventLoop, TempDir) {
    selecting(text, name, 40, 12)
}

fn path_of(view: &mut EventLoop) -> String {
    let info = ok(view, "doc.info", json!({}));
    info["path"].as_str().unwrap().to_owned()
}

fn goto(view: &mut EventLoop, line: usize) -> Value {
    let path = path_of(view);
    ok(view, "nav.goto", json!({ "path": path, "line": line }))
}

fn reload(view: &mut EventLoop, text: &str) {
    let path = path_of(view);
    std::fs::write(&path, text).unwrap();
    ok(view, "doc.reload", json!({ "path": path }));
}

fn session_line(view: &mut EventLoop) -> Value {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"].clone()
}

fn number(line: &Value) -> usize {
    usize::try_from(line.as_u64().unwrap()).unwrap()
}

/// The line that the session and the view name.
fn line(view: &mut EventLoop) -> Value {
    let line = session_line(view);
    assert_eq!(info(view)["cursor"], line, "the view beside the session");
    line
}

#[test]
fn a_mark_is_set_on_the_line_the_cursor_is_on() {
    let (mut view, _tmp) = viewer(&paragraphs(9), "doc.md");
    goto(&mut view, 18);
    ok(&mut view, "mark.set", json!({ "name": "a" }));
    goto(&mut view, 1);
    ok(&mut view, "mark.jump", json!({ "name": "a" }));
    assert_eq!(line(&mut view), 17);
}

#[test]
fn the_way_back_and_forward_shows_the_screen_left() {
    let (mut view, _tmp) = viewer(&paragraphs(30), "doc.md");
    let entries = |view: &mut EventLoop| {
        let list = ok(view, "nav.history", json!({}));
        list["entries"].as_array().unwrap().len()
    };
    let generation = |view: &mut EventLoop| {
        ok(view, "session.info", json!({}))["generation"]
            .as_u64()
            .unwrap()
    };
    let (had, was) = (entries(&mut view), generation(&mut view));
    let answer = goto(&mut view, 60);
    assert_eq!(answer["pos"]["line"], 60, "{answer}");
    let after = (entries(&mut view), generation(&mut view));
    assert_eq!(after, (had + 1, was + 1), "one entry, one move");
    assert_eq!(line(&mut view), 59);
    let left = info(&mut view)["top"].clone();
    goto(&mut view, 1);
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(
        (line(&mut view), &info(&mut view)["top"]),
        (59.into(), &left)
    );
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(line(&mut view), 1);
    ok(&mut view, "nav.forward", json!({}));
    assert_eq!(
        (line(&mut view), &info(&mut view)["top"]),
        (59.into(), &left)
    );
}

/// The place is the row the cursor is on, not the blank line it came from.
#[test]
fn a_text_that_comes_where_the_blank_line_was_leaves_the_cursor() {
    for mode in [false, true] {
        let text = paragraphs(5);
        let (mut view, _tmp) = viewer(&text, "doc.md");
        if mode {
            column_on(&mut view);
        }
        goto(&mut view, 10);
        reload(&mut view, &text);
        reload(&mut view, &format!("{}new\n", text));
        assert_eq!(line(&mut view), 9, "mode {mode}");
    }
}

/// Matches on blank lines, of which the last two have no row: the search
/// goes on from the match, not from the row shown for it.
#[test]
fn a_search_steps_over_the_blank_lines_without_a_row() {
    let (mut view, _tmp) = viewer("one\n\ntwo\n\n\n\nthree\n\n\n", "doc.md");
    ok(
        &mut view,
        "search.start",
        json!({ "pattern": "^$", "mode": "regex" }),
    );
    ok(&mut view, "search.accept", json!({}));
    let mut seen = vec![session_line(&mut view)];
    for _ in 0..5 {
        ok(&mut view, "search.next", json!({}));
        seen.push(session_line(&mut view));
    }
    assert_eq!(seen, [2, 4, 5, 6, 8, 9]);
}

#[test]
fn a_blank_line_of_a_table_gives_a_row_with_text() {
    // The header, the record after the rule, the record with the line in a
    // field, and the last line of all.
    for (text, blank, shown) in [
        ("a,b\n\n\n", 3, 1),
        ("a,b\n\n1,2\n", 2, 3),
        ("a,b\n1,\"x\n\ny\"\n\n", 3, 3),
        ("a,b\n1,\"x\n\ny\"\n\n", 5, 2),
    ] {
        let (mut view, _tmp) = viewer(text, "doc.csv");
        goto(&mut view, blank);
        assert_eq!(line(&mut view), shown, "{text:?} line {blank}");
        assert_ne!(info(&mut view)["document"]["rows"], 0);
        let row = ok(&mut view, "view.cursor", json!({}))["index"].clone();
        assert_ne!(row, 1, "{text:?} line {blank}: the rule");
    }
}

#[test]
fn a_file_of_blank_lines_only_names_one_line() {
    for name in ["doc.md", "doc.csv", "doc.txt"] {
        let (mut view, _tmp) = viewer("\n\n\n", name);
        goto(&mut view, 3);
        let line = line(&mut view);
        assert_eq!(line, if name == "doc.txt" { 3 } else { 1 }, "{name}");
    }
}

/// The cursor on the third row of a paragraph that is then made blank.
#[test]
fn the_row_after_a_wrapped_line_that_became_blank_is_the_first() {
    let long = format!("{}\n", "long ".repeat(40));
    let old = format!("one\n\n\n{long}\n{long}\nend\n");
    let new = format!("one\n\n\n\n\n{long}\nend\n");
    let (mut view, _tmp) = viewer(&old, "doc.md");
    goto(&mut view, 4);
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": 2 }),
    );
    reload(&mut view, &new);
    assert_eq!(line(&mut view), 6);
    let index = ok(&mut view, "view.cursor", json!({}))["index"].clone();
    let first = ok(&mut view, "view.cursor", json!({ "line": 6 }))["index"].clone();
    assert_eq!(index, first);
}

#[test]
fn a_reload_while_a_search_is_typed_ends_on_one_line() {
    for (typed, mode) in [
        ("nothing", false),
        ("word2", false),
        ("nothing", true),
        ("word2", true),
    ] {
        let (mut view, _tmp) = viewer(&paragraphs(15), "doc.md");
        goto(&mut view, 21);
        if mode {
            column_on(&mut view);
        }
        ok(&mut view, "prompt.open", json!({ "kind": "search" }));
        ok(
            &mut view,
            "prompt.edit",
            json!({ "action": "insert", "text": typed }),
        );
        reload(&mut view, &paragraphs(5));
        ok(&mut view, "prompt.abort", json!({}));
        assert_eq!(line(&mut view), 9, "{typed} mode {mode}");
    }
}

/// In the cursor mode, for every blank line without a row: a goto to it,
/// from beside it, twice and after `j`, is where one without the mode is.
#[test]
fn the_cursor_mode_changes_no_place_of_a_blank_line() {
    for (name, text, blank) in [
        ("doc.csv", "h1,h2\n\na,b\nc,d\n", 2),
        ("doc.tsv", "h1\th2\n\na\tb\nc\td\n", 2),
        ("doc.csv", "h1,h2\na,b\n\nc,d\n", 3),
        ("doc.csv", "h1,h2\na,b\n\n\n", 4),
        ("doc.md", "one\n\n\n\ntwo\n", 4),
        ("doc.md", "\n\n\none\n", 2),
        ("doc.md", "one\n\ntwo\n\n\n", 5),
    ] {
        let place = |view: &mut EventLoop| {
            let row = ok(view, "view.cursor", json!({}))["index"].clone();
            (line(view), row)
        };
        let (mut view, _tmp) = viewer(text, name);
        goto(&mut view, blank);
        let without = place(&mut view);
        for from in 1..=text.lines().count() {
            let (mut view, _tmp) = viewer(text, name);
            let what = format!("{name} {text:?} from {from}");
            goto(&mut view, from);
            goto(&mut view, blank);
            column_on(&mut view);
            goto(&mut view, blank);
            assert_eq!(place(&mut view), without, "{what}: the mode turned on");
            ok(
                &mut view,
                "view.scroll",
                json!({ "unit": "line", "count": 1 }),
            );
            column_on(&mut view);
            goto(&mut view, blank);
            assert_eq!(place(&mut view), without, "{what}: after a step");
        }
    }
}

/// The rule under a header is of the header's last line in a file without a
/// delimiter line, in the cursor mode too, blank line below it or not.
#[test]
fn the_rule_of_a_delimited_file_is_of_the_header() {
    for (text, header) in [
        ("h1,h2\na,b\n", 1),
        ("h1,h2\n\na,b\n", 1),
        ("h1,\"x\ny\nz\"\n\na,b\n", 3),
    ] {
        let (mut view, _tmp) = viewer(text, "doc.csv");
        ok(
            &mut view,
            "view.scroll",
            json!({ "unit": "line", "count": 1 }),
        );
        column_on(&mut view);
        assert_eq!(line(&mut view), header, "{text:?}");
        reload(&mut view, &format!("{text}c,d\n"));
        assert_eq!(line(&mut view), header, "{text:?} reloaded");
    }
}

/// The cursor mode on each row of a table, the rule too, with the line below
/// the header blank, and a line added at the end.
#[test]
fn a_reload_in_the_cursor_mode_beside_a_blank_line_names_one_line() {
    for (name, text) in [
        ("doc.tsv", "h1\th2\n\na\tb\nc\td\n"),
        ("doc.csv", "h1,h2\n\na,b\nc,d\n"),
        ("doc.csv", "h1,h2\n\n\na,b\n\nc,d\n"),
    ] {
        for down in 0..4 {
            let (mut view, _tmp) = viewer(text, name);
            column_on(&mut view);
            for _ in 0..down {
                ok(
                    &mut view,
                    "view.scroll",
                    json!({ "unit": "line", "count": 1 }),
                );
            }
            reload(&mut view, &format!("{text}e\n"));
            let at = (session_line(&mut view), info(&mut view)["cursor"].clone());
            assert_eq!(at.0, at.1, "{name} {text:?} {down} rows down");
        }
    }
}

fn step(view: &mut EventLoop, count: i64) {
    ok(
        view,
        "view.scroll",
        json!({ "unit": "line", "count": count }),
    );
}

/// The match last gone to is on the blank line below the rule, or in the
/// header above it.
#[test]
fn the_cursor_mode_turned_on_on_the_rule_stays_there() {
    for (name, text, patterns) in [
        ("doc.csv", "h1,h2\n\na,b\nc,d\n", ["^$", "h2", "h1"]),
        ("doc.md", "|h1|h2|\n|-|-|\n|a|b|\n", ["-", "h2", "h1"]),
    ] {
        for pattern in patterns {
            for height in [12, 3] {
                let (mut view, _tmp) = selecting(text, name, 40, height);
                let search = json!({ "pattern": pattern, "mode": "regex" });
                ok(&mut view, "search.start", search);
                ok(&mut view, "search.accept", json!({}));
                goto(&mut view, 1);
                step(&mut view, 1);
                let what = format!("{name} {pattern} height {height}");
                let row = |view: &mut EventLoop| {
                    let index = ok(view, "view.cursor", json!({}))["index"].clone();
                    (index, info(view)["top"].clone())
                };
                let rule = row(&mut view);
                assert_eq!(rule.0, 1, "{what}: the premise");
                column_on(&mut view);
                assert_eq!(row(&mut view), rule, "{what}");
                column_off(&mut view);
                assert_eq!(row(&mut view), rule, "{what}: off again");
            }
        }
    }
}

/// The session is on a match, on a blank line without a row: a search given
/// up leaves it there, and the next one goes on from it.
#[test]
fn a_search_given_up_gives_back_the_match_on_a_blank_line() {
    for mode in [false, true] {
        for typed in ["", "e", "nothing"] {
            let text = "h1,h2\n\na,b\n\n\nc,d\n\ne,f\n";
            let (mut view, _tmp) = viewer(text, "doc.csv");
            if mode {
                column_on(&mut view);
            }
            let search = json!({ "pattern": "^$", "mode": "regex" });
            ok(&mut view, "search.start", search);
            ok(&mut view, "search.accept", json!({}));
            ok(&mut view, "search.next", json!({}));
            assert_eq!(session_line(&mut view), 4, "the premise");
            let what = format!("mode {mode} {typed:?}");
            let row = ok(&mut view, "view.cursor", json!({}))["index"].clone();
            ok(&mut view, "prompt.open", json!({ "kind": "search" }));
            if !typed.is_empty() {
                let typed = json!({ "action": "insert", "text": typed });
                ok(&mut view, "prompt.edit", typed);
            }
            ok(&mut view, "prompt.abort", json!({}));
            assert_eq!(session_line(&mut view), 4, "{what}");
            let now = ok(&mut view, "view.cursor", json!({}))["index"].clone();
            assert_eq!(now, row, "{what}");
        }
    }
}

/// As [`a_search_given_up_gives_back_the_match_on_a_blank_line`], the search
/// accepted in the prompt: the cursor mode is on beside the match, which has no
/// row, and the reader has not moved. `n` goes on from the match.
#[test]
fn a_search_prompt_given_up_beside_a_match_without_a_row_gives_back_the_match() {
    for typed in ["", "e", "nothing"] {
        let text = "h1,h2\n\na,b\n\n\nc,d\n\ne,f\n";
        let (mut view, _tmp) = viewer(text, "doc.csv");
        column_on(&mut view);
        let insert = |view: &mut EventLoop, text: &str| {
            let text = json!({ "action": "insert", "text": text });
            ok(view, "prompt.edit", text);
        };
        ok(&mut view, "prompt.open", json!({ "kind": "search" }));
        insert(&mut view, "^$");
        ok(&mut view, "prompt.accept", json!({}));
        ok(&mut view, "search.next", json!({}));
        assert_eq!(session_line(&mut view), 4, "the premise");
        let row = ok(&mut view, "view.cursor", json!({}))["index"].clone();
        ok(&mut view, "prompt.open", json!({ "kind": "search" }));
        if !typed.is_empty() {
            insert(&mut view, typed);
        }
        ok(&mut view, "prompt.abort", json!({}));
        assert_eq!(session_line(&mut view), 4, "{typed:?}");
        let now = ok(&mut view, "view.cursor", json!({}))["index"].clone();
        assert_eq!(now, row, "{typed:?}");
        ok(&mut view, "search.next", json!({}));
        assert_eq!(session_line(&mut view), 5, "{typed:?}");
    }
}

/// Text of paragraphs that wrap, code, tables and blank lines.
fn blocks() -> impl Strategy<Value = String> {
    let block = prop_oneof![
        4 => Just("\n".to_owned()),
        2 => (0..90usize).prop_map(|n| format!("p{n} {}\n", "ab ".repeat(n))),
        1 => Just("```\ncode\n\nmore\n```\n".to_owned()),
        1 => Just("|a|b|\n|-|-|\n|1|2|\n".to_owned()),
        1 => Just("|a|b|\n|-|-|\n".to_owned()),
        1 => Just("- item\n\n  more\n".to_owned()),
        1 => Just("> quote\n>\n".to_owned()),
        1 => Just("a,\"x\n\ny\",b\n".to_owned()),
        1 => Just(",\n".to_owned()),
    ];
    prop::collection::vec(block, 0..14).prop_map(|blocks| blocks.concat())
}

/// A delimited table with blank lines, as often below the header as elsewhere.
fn records() -> impl Strategy<Value = String> {
    let line = prop_oneof![
        3 => Just("\n"),
        3 => Just("a,b\n"),
        1 => Just(",\n"),
        1 => Just("a,\"x\n\ny\"\n"),
    ];
    prop::collection::vec(line, 0..8).prop_map(|lines| format!("h1,h2\n{}", lines.concat()))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// After each way to a line that is blank then.
    #[test]
    fn the_session_and_the_view_name_one_line_for_a_blank_one(
        old in blocks(), new in blocks(), at: [prop::sample::Index; 3],
        csv: bool, mode: bool, small: bool,
    ) {
        let name = if csv { "doc.csv" } else { "doc.md" };
        let (width, height) = if small { (20, 4) } else { (40, 12) };
        let (mut view, _tmp) = selecting(&old, name, width, height);
        if mode {
            column_on(&mut view);
        }
        let path = path_of(&mut view);
        let lines: Vec<&str> = old.lines().collect();
        for at in at {
            if lines.is_empty() {
                break;
            }
            let to = at.index(lines.len());
            goto(&mut view, to + 1);
            if lines[to].is_empty() {
                line(&mut view);
            }
        }
        for back in ["nav.back", "nav.back", "nav.forward"] {
            let _ = dispatch(&mut view, back, json!({}));
        }
        reload(&mut view, &new);
        let now = number(&session_line(&mut view));
        if new.lines().nth(now - 1).unwrap_or("").is_empty() {
            line(&mut view);
        }
        std::fs::write(&path, &old).unwrap();
        ok(&mut view, "doc.reload", json!({ "path": path }));
        let _ = dispatch(&mut view, "nav.back", json!({}));
        let now = number(&session_line(&mut view));
        if old.lines().nth(now - 1).unwrap_or("").is_empty() {
            line(&mut view);
        }
    }

    /// The cursor mode turned on and off between the jumps, a goto to the
    /// same line again, steps and reloads. A goto to a blank line without
    /// a row is on the row that one from a fresh start is on.
    #[test]
    fn the_cursor_mode_between_the_ways_leaves_one_line(
        text in prop_oneof![blocks(), records()],
        name in prop::sample::select(vec!["doc.csv", "doc.tsv", "doc.md"]),
        // Most often a goto, the mode turned on and the same goto.
        steps in prop::collection::vec(
            (prop::sample::select(vec![0u8, 0, 0, 1, 2, 3, 4, 4, 5, 5, 5]), any::<prop::sample::Index>()),
            1..16,
        ),
        small: bool,
    ) {
        let (width, height) = if small { (20, 4) } else { (40, 12) };
        let mut text = if name == "doc.tsv" { text.replace(',', "\t") } else { text };
        let (mut view, _tmp) = selecting(&text, name, width, height);
        let mut last = 1;
        for (step, at) in steps {
            let lines = text.lines().count();
            match step {
                0 => column_on(&mut view),
                1 => column_off(&mut view),
                2 => {
                    ok(&mut view, "view.scroll", json!({ "unit": "line", "count": 1 }));
                }
                3 => {
                    text.push_str("end\n");
                    reload(&mut view, &text);
                    // Markdown has lines with markup alone that have no row.
                    let now = number(&session_line(&mut view));
                    if name != "doc.md" || text.lines().nth(now - 1) == Some("") {
                        line(&mut view);
                    }
                }
                _ if lines == 0 => {}
                _ => {
                    if step == 4 {
                        last = at.index(lines) + 1;
                    }
                    goto(&mut view, last);
                    if text.lines().nth(last - 1) == Some("") {
                        let at = line(&mut view);
                        let (mut fresh, _tmp) = selecting(&text, name, width, height);
                        goto(&mut fresh, last);
                        prop_assert_eq!(at, line(&mut fresh), "line {}", last);
                    }
                }
            }
        }
    }
}
