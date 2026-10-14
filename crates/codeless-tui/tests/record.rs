//! `view.record` on the virtual client: one table row as field and value
//! lines, following the cursor, and back to the table.
//!
//! The viewer is 40 columns by 12 rows: the breadcrumbs bar, 10 rows of
//! document and the status line.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn dir() -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-record-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn viewing(text: &str) -> EventLoop {
    let dir = dir();
    std::fs::write(dir.join("other.md"), "# other\n\ntext\n").unwrap();
    let path = dir.join("start.md");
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

const TEXT: &str = "\
# Title

| name-aaaaaaaa | col-bbbbbbbbbb | col-cccccccccc | col-dddddddddd | col-eeeeeeeeee |
|---|---|---|---|---|
| row1-aaaaaaa | b1-bbbbbbbbbbb | c1-ccccccccccc | d1-ddddddddddd | e1-eeeeeeeeeee |
| row2-aaaaaaa | b2-bbbbbbbbbbb | c2-ccccccccccc | d2-ddddddddddd | e2-eeeeeeeeeee |

after the table
";

fn screen(view: &mut EventLoop) -> Vec<String> {
    ok(view, "view.render", json!({}))["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap().to_owned())
        .collect()
}

fn has(screen: &[String], text: &str) -> bool {
    screen.iter().any(|line| line.contains(text))
}

#[test]
fn record_view_shows_the_cursor_row_as_labelled_fields() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": 6}));
    let result = ok(&mut view, "view.record", json!({"enabled": true}));
    assert_eq!(result, json!({"enabled": true, "row": 2}));
    let shown = screen(&mut view);
    for (label, value) in [
        ("name-aaaaaaaa", "row2-aaaaaaa"),
        ("col-bbbbbbbbbb", "b2-bbbbbbbbbbb"),
        ("col-eeeeeeeeee", "e2-eeeeeeeeeee"),
    ] {
        assert!(
            shown
                .iter()
                .any(|l| l.contains(label) && l.contains('│') && l.contains(value)),
            "{label} {value} in {shown:#?}"
        );
    }
    assert!(!has(&shown, "row1-"), "only the one row");
    assert!(!has(&shown, "after the table"), "instead of the document");
}

#[test]
fn record_view_follows_the_cursor_to_the_next_row() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": 3}));
    ok(&mut view, "view.record", json!({"enabled": true}));
    let header = screen(&mut view);
    assert!(has(&header, "name-aaaaaaaa  │ name-aaaaaaaa"));
    ok(&mut view, "view.cursor", json!({"line": 6}));
    let shown = screen(&mut view);
    assert!(has(&shown, "row2-aaaaaaa"));
    assert!(!has(&shown, "name-aaaaaaaa  │ name-aaaaaaaa"));
}

#[test]
fn record_view_off_restores_the_screen() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": 6}));
    let before = screen(&mut view);
    ok(&mut view, "view.record", json!({"enabled": true}));
    assert_ne!(screen(&mut view), before);
    let result = ok(&mut view, "view.record", json!({"enabled": false}));
    assert_eq!(result["enabled"], false);
    assert_eq!(screen(&mut view), before);
}

#[test]
fn record_view_without_a_value_flips() {
    let mut view = viewing(TEXT);
    ok(&mut view, "view.cursor", json!({"line": 5}));
    assert_eq!(ok(&mut view, "view.record", json!({}))["enabled"], true);
    assert_eq!(ok(&mut view, "view.record", json!({}))["enabled"], false);
}

#[test]
fn record_view_outside_a_table_is_nothing_to_do() {
    let mut view = viewing(TEXT);
    let error = dispatch(&mut view, "view.record", json!({"enabled": true})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
}

#[test]
fn the_record_key_does_what_the_command_does() {
    let mut by_command = viewing(TEXT);
    ok(&mut by_command, "view.cursor", json!({"line": 6}));
    ok(&mut by_command, "view.record", json!({}));
    let mut by_key = viewing(TEXT);
    ok(&mut by_key, "view.cursor", json!({"line": 6}));
    ok(&mut by_key, "keys.feed", json!({"keys": "x"}));
    let shown = screen(&mut by_key);
    assert!(has(&shown, "row2-aaaaaaa"));
    let body = |screen: Vec<String>| screen[..11].to_vec();
    assert_eq!(body(shown), body(screen(&mut by_command)));
}
