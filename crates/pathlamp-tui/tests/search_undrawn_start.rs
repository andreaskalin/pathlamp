//! A search prompt opened after a match that is drawn nowhere (a comma of a
//! CSV file, the address of a link), and one opened after a command began a
//! search.

mod column_motions_common;
mod mouse_common;
mod mouse_select_common;

use column_motions_common::*;
use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

fn prompt(view: &mut EventLoop, line: &str, end: &str) {
    ok(view, "prompt.open", json!({ "kind": "search" }));
    if !line.is_empty() {
        let line = json!({ "action": "insert", "text": line });
        ok(view, "prompt.edit", line);
    }
    ok(view, end, json!({}));
}

fn offset(view: &mut EventLoop) -> usize {
    num(
        &ok(view, "session.info", json!({}))["location"]["pos"],
        "offset",
    )
}

#[test]
fn an_abort_after_a_match_drawn_nowhere_gives_the_record_view_back() {
    let text = "name,note\n\naa,bb\n\ncc,dd\n\nee,ff\n";
    for typed in ["", "ee"] {
        let (mut view, _tmp) = selecting(text, "doc.csv", 40, 14);
        column_on(&mut view);
        prompt(&mut view, ",dd", "prompt.accept");
        ok(&mut view, "view.record", json!({ "enabled": true }));
        let before = screen(&mut view);
        prompt(&mut view, typed, "prompt.abort");
        assert_eq!(screen(&mut view), before, "{typed:?}");
    }
}

/// `see [a](http://example/qq) mid`, a screen and more below the top, with the
/// match of `http`, in the link's address, the last one gone to.
fn after_a_hidden_match() -> (EventLoop, tempfile::TempDir, String) {
    let paragraphs: String = (0..40).map(|n| format!("para {n}\n\n")).collect();
    let text = format!("{paragraphs}see [a](http://example/qq) mid\n\n{paragraphs}zz end\n");
    let (mut view, tmp) = selecting(&text, "doc.md", 40, 14);
    column_on(&mut view);
    prompt(&mut view, "http", "prompt.accept");
    (view, tmp, text)
}

#[test]
fn an_abort_after_a_match_drawn_nowhere_gives_the_screen_back() {
    let (mut view, _tmp, _) = after_a_hidden_match();
    ok(
        &mut view,
        "view.scroll",
        json!({ "unit": "line", "count": 4 }),
    );
    let before = screen(&mut view);
    prompt(&mut view, "zz", "prompt.abort");
    assert_eq!(screen(&mut view), before);
}

#[test]
fn a_new_search_begins_at_the_last_match_also_one_drawn_nowhere() {
    let (mut view, _tmp, text) = after_a_hidden_match();
    prompt(&mut view, "a", "prompt.accept");
    // The `a` of `example`, behind the match, and not the link's text.
    assert_eq!(offset(&mut view), text.find("ample").unwrap());
}

/// Two matches of `x`, on lines apart.
const TWICE: &str = "x one\n\ntwo\n\nthree x\n\nlast\n";

#[test]
fn a_search_repeated_by_the_prompt_keeps_the_cursor_mode() {
    let (mut view, _tmp) = selecting(TWICE, "doc.txt", 40, 14);
    prompt(&mut view, "x", "prompt.accept");
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    prompt(&mut view, "", "prompt.accept");
    let got: Value = ok(&mut view, "sel.get", json!({}));
    assert_eq!(got["text"], "x one\n\ntwo\n\nthree x\n");
}

#[test]
fn a_prompt_over_a_commands_search_begins_at_the_match_shown() {
    let (mut view, _tmp) = selecting(TWICE, "doc.txt", 40, 14);
    column_on(&mut view);
    ok(&mut view, "search.start", json!({ "pattern": "three" }));
    let shown = offset(&mut view);
    assert_eq!(shown, TWICE.find("three").unwrap(), "the premise");
    prompt(&mut view, "", "prompt.abort");
    assert_eq!(offset(&mut view), shown);
}
