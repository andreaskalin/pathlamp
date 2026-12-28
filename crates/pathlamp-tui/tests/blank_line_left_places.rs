//! What goes by the session's place after the cursor was left on another
//! row than that of a blank line without one: marks, the way back, `n`,
//! the next reload (blank-last-line-after-reload, release 5).

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::column_on;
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
    for typed in ["nothing", "word2"] {
        let (mut view, _tmp) = viewer(&paragraphs(15), "doc.md");
        goto(&mut view, 21);
        ok(&mut view, "prompt.open", json!({ "kind": "search" }));
        ok(
            &mut view,
            "prompt.edit",
            json!({ "action": "insert", "text": typed }),
        );
        reload(&mut view, &paragraphs(5));
        ok(&mut view, "prompt.abort", json!({}));
        assert_eq!(line(&mut view), 9, "{typed}");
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
        let now = usize::try_from(session_line(&mut view).as_u64().unwrap()).unwrap();
        if new.lines().nth(now - 1).unwrap_or("").is_empty() {
            line(&mut view);
        }
        std::fs::write(&path, &old).unwrap();
        ok(&mut view, "doc.reload", json!({ "path": path }));
        let _ = dispatch(&mut view, "nav.back", json!({}));
        let now = usize::try_from(session_line(&mut view).as_u64().unwrap()).unwrap();
        if old.lines().nth(now - 1).unwrap_or("").is_empty() {
            line(&mut view);
        }
    }
}
