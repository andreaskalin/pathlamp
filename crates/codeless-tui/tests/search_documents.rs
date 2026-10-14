//! A search belongs to its document on the virtual client: the marks
//! are gone in another document and back with `nav.back`.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn viewing_text(text: &str, name: &str) -> EventLoop {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-search-docs-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    event_loop
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn key(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({"keys": keys}));
}

/// Searches for `pattern` and accepts it, so the marks stay.
fn search(view: &mut EventLoop, pattern: &str) {
    key(view, "/");
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": pattern}),
    );
    key(view, "enter");
}

/// Whether any cell of the screen is drawn reversed.
fn any_marked(view: &mut EventLoop) -> bool {
    (1..11u16)
        .any(|y| (0..40u16).any(|x| view.front_end().style_at(x, y).is_some_and(|s| s.reverse)))
}

fn count(view: &mut EventLoop) -> usize {
    ok(view, "search.matches", json!({}))["matches"]
        .as_array()
        .unwrap()
        .len()
}

#[test]
fn the_marks_stay_with_the_searched_document_through_a_jump_and_back() {
    let mut view = viewing_text("one NEEDLE\ntwo NEEDLE\n", "a.txt");
    search(&mut view, "NEEDLE");
    assert!(any_marked(&mut view));
    ok(&mut view, "help.open", json!({}));
    ok(&mut view, "view.render", json!({}));
    assert_eq!(count(&mut view), 0);
    assert!(!any_marked(&mut view), "no highlight in the help");
    ok(&mut view, "nav.back", json!({}));
    ok(&mut view, "view.render", json!({}));
    assert!(any_marked(&mut view), "the marks return with the document");
}

#[test]
fn filter_lines_shows_no_marks_and_back_restores_them() {
    let mut view = viewing_text("one NEEDLE\ntwo NEEDLE\n", "a.txt");
    search(&mut view, "NEEDLE");
    ok(
        &mut view,
        "search.filter_lines",
        json!({"pattern": "NEEDLE"}),
    );
    ok(&mut view, "view.render", json!({}));
    assert!(!any_marked(&mut view));
    ok(&mut view, "nav.back", json!({}));
    ok(&mut view, "view.render", json!({}));
    assert!(any_marked(&mut view));
}
