//! The command prompt on the virtual client: `prompt.open`,
//! `prompt.accept` and `prompt.abort`, by command and by key.
//!
//! The viewer is 40 columns by 7 rows: the breadcrumbs bar, 5 rows of
//! document and the status line.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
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

/// A directory with `start.md` holding `text`, and `a.md` and `b.md`;
/// returns the path of `start.md`.
fn files(text: &str) -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-prompt-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["a", "b"] {
        std::fs::write(dir.join(format!("{name}.md")), long(name)).unwrap();
    }
    let start = dir.join("start.md");
    std::fs::write(&start, text).unwrap();
    start
}

/// A document of 30 paragraphs under the heading `name`.
fn long(name: &str) -> String {
    let mut text = format!("# {name}\n\n");
    for n in 1..=30 {
        text.push_str(&format!("{name} paragraph {n}\n\n"));
    }
    text
}

/// `start.md`, which links to `a.md`, with the first document of the
/// history behind it once the link is followed.
fn viewing() -> EventLoop {
    let mut text = String::from("[a](a.md)\n\n");
    for n in 1..=30 {
        text.push_str(&format!("paragraph {n}\n\n"));
    }
    let path = files(&text);
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 7,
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
    event_loop.turn().unwrap();
    answer
        .try_recv()
        .unwrap()
        .map_err(|error| serde_json::to_value(error).unwrap())
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn current(view: &mut EventLoop) -> String {
    let info = ok(view, "doc.info", json!({}));
    let path = info["path"].as_str().unwrap();
    path.rsplit('/').next().unwrap().to_owned()
}

fn insert(view: &mut EventLoop, text: &str) -> Value {
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    )
}

fn key(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({"keys": keys}));
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    let lines = ok(view, "view.render", json!({}))["lines"].clone();
    serde_json::from_value(lines).unwrap()
}

/// The viewer after following the link, so `nav.back` has somewhere to go.
fn followed() -> EventLoop {
    let mut view = viewing();
    ok(
        &mut view,
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    ok(&mut view, "view.follow", json!({}));
    assert_eq!(current(&mut view), "a.md");
    view
}

#[test]
fn accepting_a_typed_command_runs_it() {
    let mut view = followed();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    insert(&mut view, "nav.back");
    ok(&mut view, "prompt.accept", json!({}));
    assert_eq!(current(&mut view), "start.md");
}

#[test]
fn an_unknown_method_is_a_message_and_the_prompt_stays_open_with_its_text() {
    let mut view = followed();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    insert(&mut view, "no.such");
    let error = dispatch(&mut view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["code"], -32601);
    // Still open: the line goes on from where it was.
    let line = insert(&mut view, "x");
    assert_eq!(line["text"], "no.suchx");
    assert_eq!(current(&mut view), "a.md");
}

#[test]
fn a_parse_error_keeps_the_prompt_open_with_its_text() {
    let mut view = followed();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    insert(&mut view, "nav.back count=\"");
    assert!(dispatch(&mut view, "prompt.accept", json!({})).is_err());
    let line = insert(&mut view, "x");
    assert_eq!(line["text"], "nav.back count=\"x");
    assert_eq!(current(&mut view), "a.md");
}

#[test]
fn accepting_closes_the_prompt() {
    let mut view = followed();
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    insert(&mut view, "view.info");
    ok(&mut view, "prompt.accept", json!({}));
    assert!(dispatch(&mut view, "prompt.accept", json!({})).is_err());
}

#[test]
fn accepting_when_no_prompt_is_open_is_nothing_to_do() {
    let mut view = viewing();
    let error = dispatch(&mut view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002);
    let error = dispatch(&mut view, "prompt.abort", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002);
}

#[test]
fn abort_restores_the_view_recorded_when_the_prompt_opened() {
    let mut view = viewing();
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 6, "unit": "line"}),
    );
    let before = ok(&mut view, "view.info", json!({}));
    assert!(before["top"].as_u64().unwrap() > 0);
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 9, "unit": "line"}),
    );
    assert_ne!(ok(&mut view, "view.info", json!({})), before);
    ok(&mut view, "prompt.abort", json!({}));
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
}

#[test]
fn abort_restores_the_location_when_the_document_changed() {
    let mut view = viewing();
    ok(
        &mut view,
        "view.scroll",
        json!({"count": 4, "unit": "line"}),
    );
    let before = ok(&mut view, "view.info", json!({}));
    ok(&mut view, "prompt.open", json!({"kind": "command"}));
    let b = view_dir(&mut view).join("b.md");
    ok(&mut view, "nav.goto", json!({ "path": b }));
    assert_eq!(current(&mut view), "b.md");
    ok(&mut view, "prompt.abort", json!({}));
    assert_eq!(current(&mut view), "start.md");
    assert_eq!(ok(&mut view, "view.info", json!({})), before);
}

/// The directory of the current document.
fn view_dir(view: &mut EventLoop) -> PathBuf {
    let info = ok(view, "doc.info", json!({}));
    PathBuf::from(info["path"].as_str().unwrap())
        .parent()
        .unwrap()
        .to_owned()
}

#[test]
fn only_the_command_kind_is_open_so_far() {
    let mut view = viewing();
    let error = dispatch(&mut view, "prompt.open", json!({"kind": "search"})).unwrap_err();
    assert_eq!(error["code"], 1004);
}
