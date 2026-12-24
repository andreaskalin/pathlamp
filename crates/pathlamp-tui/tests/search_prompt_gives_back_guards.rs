//! What is right already around search-prompt-gives-back (release 2), and
//! must stay so: an accepted search replaces the last one, Enter leaves
//! the record view and the pane, `n` while a search is in progress, and
//! the find and filter prompts of a pane.

mod mouse_common;
mod mouse_select_common;

use mouse_select_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 12;

/// `zz` on lines 5 and 15, `yy` on lines 8 and 18.
fn text() -> String {
    (1..=30)
        .map(|n| match n {
            5 | 15 => format!("zz here {n}\n"),
            8 | 18 => format!("yy here {n}\n"),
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

fn accept_typed(view: &mut EventLoop, how: &str, pattern: &str) {
    key(view, how);
    type_in(view, pattern);
    key(view, "enter");
}

fn viewer() -> (EventLoop, TempDir) {
    selecting(&text(), "a.txt", WIDTH, HEIGHT)
}

fn line(view: &mut EventLoop) -> u64 {
    ok(view, "session.info", json!({}))["location"]["pos"]["line"]
        .as_u64()
        .unwrap()
}

/// The line `n` goes to from the first one.
fn next_from_the_top(view: &mut EventLoop) -> u64 {
    ok(view, "nav.update", json!({ "line": 1 }));
    key(view, "n");
    line(view)
}

#[test]
fn an_accepted_search_replaces_the_one_before() {
    // `n` goes on in the direction of the search (P108): after `?` from the
    // first line round to the last match.
    for (how, first, second) in [("/", 8, 18), ("?", 18, 8)] {
        let (mut view, _dir) = viewer();
        accept_typed(&mut view, "/", "zz");
        accept_typed(&mut view, how, "yy");
        assert_eq!(next_from_the_top(&mut view), first, "{how}");
        key(&mut view, "n");
        assert_eq!(line(&mut view), second, "{how}");
        key(&mut view, "N");
        assert_eq!(line(&mut view), first, "{how}");
    }
}

#[test]
fn n_while_a_search_by_command_is_in_progress_is_of_that_search() {
    let (mut view, _dir) = viewer();
    accept_typed(&mut view, "/", "zz");
    ok(&mut view, "search.start", json!({ "pattern": "yy" }));
    assert_eq!(next_from_the_top(&mut view), 8);
}

#[test]
fn in_the_prompt_n_is_a_character_of_the_line() {
    let (mut view, _dir) = viewer();
    key(&mut view, "/");
    key(&mut view, "n");
    key(&mut view, "N");
    assert_eq!(status(&mut view).trim(), "/nN");
}

#[test]
fn the_find_and_filter_prompts_leave_the_search_of_the_document() {
    let markdown = "# zz\n\nyy\n\n## two\n\nzz\n";
    for kind in ["find", "filter"] {
        let (mut view, _dir) = selecting(markdown, "a.md", 60, HEIGHT);
        accept_typed(&mut view, "/", "zz");
        let marks = ok(&mut view, "search.matches", json!({}));
        ok(&mut view, "pane.open", json!({ "name": "toc" }));
        ok(&mut view, "prompt.open", json!({ "kind": kind }));
        type_in(&mut view, "two");
        key(&mut view, "esc");
        assert_eq!(ok(&mut view, "search.matches", json!({})), marks, "{kind}");
        let list = ok(&mut view, "pane.list", json!({}));
        assert_eq!(list["focus"], "toc", "{kind}");
    }
}

const TABLE: &str = "\
| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc |
|---|---|---|
| row1-aaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc |

after the table
";

fn document_rows(view: &mut EventLoop) -> Vec<String> {
    let mut rows = screen(view);
    rows.pop();
    rows.remove(0);
    rows
}

#[test]
fn enter_leaves_the_record_view() {
    let (mut view, _dir) = selecting(TABLE, "a.md", WIDTH, HEIGHT);
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    let table = document_rows(&mut view);
    ok(&mut view, "view.record", json!({ "enabled": true }));
    assert_ne!(document_rows(&mut view), table);
    accept_typed(&mut view, "/", "b1");
    assert_eq!(document_rows(&mut view), table);
}

#[test]
fn escape_does_not_open_a_record_view_that_was_off() {
    let (mut view, _dir) = selecting(TABLE, "a.md", WIDTH, HEIGHT);
    ok(&mut view, "view.cursor", json!({ "line": 3 }));
    let table = document_rows(&mut view);
    ok(&mut view, "view.record", json!({ "enabled": true }));
    ok(&mut view, "view.record", json!({ "enabled": false }));
    key(&mut view, "/");
    type_in(&mut view, "b1");
    key(&mut view, "esc");
    assert_eq!(document_rows(&mut view), table);
}

/// The directory pane with the focus over the help.
fn focused() -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting("zz one\n", "a.txt", 100, 14);
    let root = std::fs::canonicalize(dir.path()).unwrap();
    ok(&mut view, "dir.open", json!({ "path": root }));
    ok(&mut view, "pane.open", json!({ "name": "dir" }));
    ok(&mut view, "nav.goto", json!({ "path": root.join("a.txt") }));
    ok(&mut view, "help.open", json!({}));
    ok(&mut view, "pane.focus", json!({ "name": "dir" }));
    (view, dir)
}

fn focus(view: &mut EventLoop) -> Value {
    ok(view, "pane.list", json!({}))["focus"].clone()
}

#[test]
fn enter_leaves_the_focus_on_the_document() {
    let (mut view, _dir) = focused();
    accept_typed(&mut view, "?", "line");
    assert_eq!(focus(&mut view), "document");
}

#[test]
fn slash_in_the_pane_is_its_find_and_escape_keeps_the_focus() {
    let (mut view, _dir) = focused();
    key(&mut view, "/");
    type_in(&mut view, "a");
    key(&mut view, "esc");
    assert_eq!(focus(&mut view), "dir");
}
