//! Back and forward on the virtual client: `nav.back` and `nav.forward`,
//! by command and by key, restoring the view the location recorded.
//!
//! The viewer is 40 columns by 7 rows: the breadcrumbs bar, 5 rows of document and the status
//! line. Every document links to files that exist in a directory of its
//! own.

mod no_watch;

use std::path::PathBuf;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            italic: Some(true),
            underline: Some(UnderlineStyle::Single),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// A directory with `start.md` holding `text`, and `a.md`, `b.md`,
/// `c.md`; returns the path of `start.md`.
fn files(text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-links-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    for name in ["a", "b", "c"] {
        std::fs::write(dir.join(format!("{name}.md")), long(name)).unwrap();
    }
    let start = dir.join("start.md");
    std::fs::write(&start, text).unwrap();
    (tmp, start)
}

fn viewing(text: &str) -> (EventLoop, tempfile::TempDir) {
    let (tmp, path) = files(text);
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    no_watch::unwatched(&mut session);
    let size = Size {
        width: 40,
        height: 7,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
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

/// A document of 30 paragraphs under the heading `name`.
fn long(name: &str) -> String {
    let mut text = format!("# {name}\n\n");
    for n in 1..=30 {
        text.push_str(&format!("{name} paragraph {n}\n\n"));
    }
    text
}

fn top(view: &mut EventLoop) -> u64 {
    ok(view, "view.info", json!({}))["top"].as_u64().unwrap()
}

fn current(view: &mut EventLoop) -> String {
    let info = ok(view, "doc.info", json!({}));
    let path = info["path"].as_str().unwrap();
    path.rsplit('/').next().unwrap().to_owned()
}

fn scroll(view: &mut EventLoop, count: i64) {
    ok(view, "view.scroll", json!({"count": count, "unit": "line"}));
}

fn key(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({"keys": keys}));
}

/// `start.md`: 30 paragraphs, a link and two more paragraphs, scrolled
/// to the end: the link is visible above the cursor's line, so the top
/// line is not where the cursor puts it.
fn scrolled_start() -> (EventLoop, tempfile::TempDir) {
    let mut text = String::new();
    for n in 1..=30 {
        text.push_str(&format!("paragraph {n}\n\n"));
    }
    text.push_str("[a](a.md)\n\nafter 1\n\nafter 2\n");
    let (mut view, tmp) = viewing(&text);
    scroll(&mut view, 1000);
    (view, tmp)
}

/// Follows the link of `scrolled_start` and scrolls the new document.
fn followed_and_scrolled() -> (EventLoop, u64, tempfile::TempDir) {
    let (mut view, tmp) = scrolled_start();
    let left = top(&mut view);
    assert!(left > 0);
    ok(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(current(&mut view), "a.md");
    scroll(&mut view, 12);
    (view, left, tmp)
}

#[test]
fn back_restores_the_document_and_the_top_line_left() {
    let (mut view, left, _tmp) = followed_and_scrolled();
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(current(&mut view), "start.md");
    assert_eq!(top(&mut view), left);
}

#[test]
fn forward_returns_to_the_view_that_was_left() {
    let (mut view, left, _tmp) = followed_and_scrolled();
    let away = top(&mut view);
    let cursor = ok(&mut view, "view.info", json!({}))["cursor"].clone();
    assert!(away > 0);
    ok(&mut view, "nav.back", json!({}));
    ok(&mut view, "nav.forward", json!({}));
    assert_eq!(current(&mut view), "a.md");
    assert_eq!(top(&mut view), away);
    assert_eq!(ok(&mut view, "view.info", json!({}))["cursor"], cursor);
    ok(&mut view, "nav.back", json!({}));
    assert_eq!(top(&mut view), left);
}

#[test]
fn h_and_ctrl_o_both_go_back_to_the_same_location() {
    let mut results = Vec::new();
    for keys in ["H", "ctrl-o"] {
        let (mut view, left, _tmp) = followed_and_scrolled();
        key(&mut view, keys);
        assert_eq!(current(&mut view), "start.md", "{keys}");
        assert_eq!(top(&mut view), left, "{keys}");
        let mut history = ok(&mut view, "nav.history", json!({}));
        for entry in history["entries"].as_array_mut().unwrap() {
            let path = entry["location"]["path"].as_str().unwrap();
            entry["location"]["path"] = json!(path.rsplit('/').next().unwrap());
        }
        results.push(history);
    }
    assert_eq!(results[0], results[1]);
}

#[test]
fn l_goes_forward_again() {
    let (mut view, _, _tmp) = followed_and_scrolled();
    let away = top(&mut view);
    key(&mut view, "H");
    key(&mut view, "L");
    assert_eq!(current(&mut view), "a.md");
    assert_eq!(top(&mut view), away);
}

#[test]
fn back_with_empty_history_is_error_1002_nav_no_history() {
    let (mut view, _tmp) = viewing("hello\n");
    let error = dispatch(&mut view, "nav.back", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
    assert_eq!(error["data"]["kind"], "nav.no_history", "{error}");
}

#[test]
fn hints_follow_then_back_leave_the_same_place_on_screen() {
    let (mut view, _tmp) = scrolled_start();
    let before = ok(&mut view, "view.render", json!({}));
    let labels = ok(&mut view, "hints.show", json!({}));
    let label = labels["labels"][0]["label"].as_str().unwrap().to_owned();
    for letter in label.chars() {
        ok(&mut view, "hints.type", json!({"key": letter.to_string()}));
    }
    assert_eq!(current(&mut view), "a.md");
    key(&mut view, "H");
    assert_eq!(current(&mut view), "start.md");
    assert_eq!(ok(&mut view, "view.render", json!({})), before);
}

#[test]
fn a_jump_that_is_not_a_follow_leaves_the_scrolled_view_too() {
    let (mut view, _tmp) = scrolled_start();
    let left = top(&mut view);
    assert!(left > 0);
    let path = ok(&mut view, "doc.info", json!({}))["path"].clone();
    ok(&mut view, "nav.goto", json!({"path": path, "line": 1}));
    assert_eq!(top(&mut view), 0);
    key(&mut view, "H");
    assert_eq!(top(&mut view), left);
}
