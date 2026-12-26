//! `prompt.open kind=lines` where the plain way of `less_filter_key.rs`
//! does not go: over another search, with a paste, after the document
//! moved under the prompt, and beside the directory pane.
//!
//! The viewer is 40 columns by 7 rows.

use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

const TEXT: &str = "Alpha\nalpha\nx.y\nxzy\n5\n6\n7\n8\n9\n10\n11\n12\n";

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn viewing(text: &str) -> (EventLoop, TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-lines-prompt-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("lines.txt");
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, tmp)
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

/// Opens the prompt and types `line`.
fn typed(view: &mut EventLoop, line: &str) {
    ok(view, "prompt.open", json!({"kind": "lines"}));
    let insert = json!({"action": "insert", "text": line});
    ok(view, "prompt.edit", insert);
}

/// The lines of the current document, a list of results.
fn listed(view: &mut EventLoop) -> Vec<String> {
    let info = ok(view, "session.info", json!({}));
    let path = info["location"]["path"].as_str().unwrap();
    assert!(path.starts_with("results:"), "no list of results: {path}");
    let text = ok(view, "doc.text", json!({}));
    let lines = text["text"].as_str().unwrap().lines();
    lines.map(str::to_owned).collect()
}

#[test]
fn case_is_judged_by_the_pattern_whatever_a_search_in_progress_has() {
    let (mut view, _tmp) = viewing(TEXT);
    let search = json!({"pattern": "x", "case": "sensitive", "word": true});
    ok(&mut view, "search.start", search);
    typed(&mut view, "alph");
    ok(&mut view, "prompt.accept", json!({}));
    assert_eq!(listed(&mut view), ["Alpha", "alpha"]);
    ok(&mut view, "nav.back", json!({}));
    typed(&mut view, "Alph");
    ok(&mut view, "prompt.accept", json!({}));
    assert_eq!(listed(&mut view), ["Alpha"]);
}

#[test]
fn a_line_of_more_than_1024_bytes_is_text() {
    let long = "x.y".repeat(400);
    let other = "xzy".repeat(400);
    let (mut view, _tmp) = viewing(&format!("{long}\n{other}\n"));
    typed(&mut view, &long);
    ok(&mut view, "prompt.accept", json!({}));
    assert_eq!(listed(&mut view), [long]);
}

#[test]
fn escape_puts_back_a_document_that_was_scrolled_under_the_prompt() {
    let (mut view, _tmp) = viewing(TEXT);
    let before = ok(&mut view, "view.info", json!({}))["top"].clone();
    typed(&mut view, "alph");
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    assert_ne!(ok(&mut view, "view.info", json!({}))["top"], before);
    ok(&mut view, "prompt.abort", json!({}));
    assert_eq!(ok(&mut view, "view.info", json!({}))["top"], before);
}

#[test]
fn a_list_of_results_beside_the_directory_pane_is_filtered() {
    let (mut view, tmp) = viewing(TEXT);
    let pattern = json!({"pattern": "x"});
    ok(&mut view, "search.filter_lines", pattern);
    ok(&mut view, "pane.open", json!({"name": "dir"}));
    let dir = json!({"path": tmp.path()});
    ok(&mut view, "dir.open", dir);
    typed(&mut view, "z");
    ok(&mut view, "prompt.accept", json!({}));
    assert_eq!(listed(&mut view), ["xzy"]);
}

/// A pattern that is valid and too big when compiled.
const TOO_BIG: &str = r"(?:\pL{200}){200}";

/// All that a refusal leaves as it was: where the session and the view
/// are, the focus, and the history with its forward entries.
fn whole(view: &mut EventLoop) -> Value {
    json!({
        "location": ok(view, "session.info", json!({}))["location"],
        "view": ok(view, "view.info", json!({})),
        "panes": ok(view, "pane.list", json!({})),
        "history": ok(view, "nav.history", json!({})),
    })
}

/// Has `&` refuse `pattern`, and asserts that nothing is changed by it, nor
/// by Escape after it. Returns the error.
fn refused(view: &mut EventLoop, pattern: &str) -> Value {
    // Escape tells the session the rows shown, which it may not know yet.
    typed(view, "");
    ok(view, "prompt.abort", json!({}));
    let before = whole(view);
    typed(view, pattern);
    let error = dispatch(view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(whole(view), before, "after the refusal of {pattern}");
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": "x"}),
    );
    ok(view, "prompt.abort", json!({}));
    assert_eq!(whole(view), before, "after Escape");
    error
}

/// The file with the directory pane open and focused beside it.
fn beside_the_pane() -> (EventLoop, TempDir) {
    let (mut view, tmp) = viewing(TEXT);
    ok(&mut view, "pane.open", json!({"name": "dir"}));
    ok(&mut view, "pane.focus", json!({"name": "dir"}));
    (view, tmp)
}

#[test]
fn a_refused_pattern_leaves_the_directory_pane_and_the_history() {
    for pattern in ["(", TOO_BIG] {
        let (mut view, _tmp) = beside_the_pane();
        let error = refused(&mut view, pattern);
        assert_eq!(error["data"]["kind"], "search.invalid_pattern", "{error}");
    }
}

#[test]
fn a_refused_pattern_leaves_the_forward_entries_of_the_history() {
    let (mut view, tmp) = viewing(TEXT);
    let file = |name: &str| {
        let path = tmp.path().join(name);
        std::fs::write(&path, "line\n".repeat(40)).unwrap();
        json!({ "path": path })
    };
    let (g, m) = (file("g.txt"), file("m.txt"));
    ok(&mut view, "pane.open", json!({"name": "dir"}));
    ok(&mut view, "nav.goto", g);
    ok(&mut view, "view.scroll", json!({"unit": "page"}));
    ok(&mut view, "nav.goto", m);
    ok(&mut view, "nav.back", json!({}));
    ok(&mut view, "nav.back", json!({}));
    let history = ok(&mut view, "nav.history", json!({}));
    assert_eq!(history["index"], 1, "{history}");
    assert_eq!(history["entries"].as_array().unwrap().len(), 4);
    for pattern in ["(", TOO_BIG] {
        refused(&mut view, pattern);
    }
}

/// The file cannot be opened again once it is closed and gone.
#[test]
fn a_file_that_is_gone_is_refused_and_leaves_the_pane_and_the_history() {
    let (mut view, tmp) = beside_the_pane();
    let path = tmp.path().join("lines.txt");
    ok(&mut view, "doc.close", json!({ "path": path }));
    std::fs::remove_file(&path).unwrap();
    let error = refused(&mut view, "alph");
    assert_eq!(error["code"], 1001, "{error}");
}

#[test]
fn a_file_still_open_that_is_gone_from_the_disk_is_filtered() {
    let (mut view, tmp) = beside_the_pane();
    std::fs::remove_file(tmp.path().join("lines.txt")).unwrap();
    typed(&mut view, "alph");
    let done = dispatch(&mut view, "prompt.accept", json!({}));
    assert!(done.is_ok(), "{done:?}");
    assert_eq!(listed(&mut view), ["Alpha", "alpha"]);
}
