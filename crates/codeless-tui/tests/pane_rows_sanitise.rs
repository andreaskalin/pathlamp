//! The toc and the history pane show file content as `sanitise` shows
//! it (tui 12, pane-rows): a heading and a history entry's name holding a
//! bidi override (U+202E), a tag character (U+E0041) and an ESC reach the
//! screen in their sanitised form, never as the raw characters.
//!
//! The viewer is 80 columns by 15 rows; a pane takes the first 32
//! columns, 31 of them for its rows, below its title row (itself below
//! the breadcrumbs bar). What `sanitise` makes of a text is asked of the
//! session: `doc.text` returns a file's text sanitised.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The characters a viewed file must never get onto the screen.
const RAW: [char; 3] = ['\u{202e}', '\u{e0041}', '\u{1b}'];

/// A text holding each of them between plain letters.
const HOSTILE: &str = "a\u{202e}b\u{e0041}c\u{1b}d";

fn caps() -> Caps {
    detect(&|_| None, &Overrides::default()).caps
}

fn temp_dir() -> PathBuf {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "codeless-tui-pane-rows-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn viewing(path: &Path) -> EventLoop {
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 80,
        height: 15,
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

fn screen(event_loop: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(event_loop, "view.render", json!({}))["lines"].clone()).unwrap()
}

/// The pane's rows: the first 31 columns of each row below its title,
/// trailing blanks trimmed, no empty rows.
fn pane_rows(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .skip(2)
        .take(12)
        .map(|row| {
            row.chars()
                .take(31)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

/// `text` as `sanitise` shows it: the session's `doc.text` of a file
/// holding just `text`.
fn sanitised(event_loop: &mut EventLoop, dir: &Path, text: &str) -> String {
    let path = dir.join("sanitised.txt");
    std::fs::write(&path, text).unwrap();
    let result = ok(event_loop, "doc.text", json!({ "path": path }));
    result["text"].as_str().unwrap().to_owned()
}

/// Fails on any raw character of [`RAW`] anywhere in the pane: its 32
/// columns (the divider too) of every row from its title to the row
/// above the status line. The breadcrumbs bar and the status line are
/// not the pane's, and are left to their own tests.
fn assert_no_raw(lines: &[String]) {
    for (y, line) in lines.iter().enumerate().take(14).skip(1) {
        let pane: String = line.chars().take(32).collect();
        for raw in RAW {
            assert!(
                !pane.contains(raw),
                "pane row {y} holds the raw character U+{:04X}: {pane:?}",
                u32::from(raw)
            );
        }
    }
}

#[test]
fn a_hostile_heading_shows_in_the_toc_as_sanitise_shows_it() {
    let dir = temp_dir();
    let path = dir.join("doc.md");
    std::fs::write(&path, format!("# {HOSTILE}\n\ntext\n")).unwrap();
    let mut view = viewing(&path);
    let expected = sanitised(&mut view, &dir, HOSTILE);
    assert_ne!(expected, HOSTILE, "sanitise replaces the characters");
    ok(&mut view, "pane.toggle", json!({"name": "toc"}));
    let lines = screen(&mut view);
    assert_no_raw(&lines);
    let rows = pane_rows(&lines);
    assert_eq!(rows.len(), 1, "one heading, one row: {rows:?}");
    // The marker column and the two columns of the fold glyph (a
    // heading without children has none) come before the text.
    let text: String = rows[0].chars().skip(3).collect();
    assert_eq!(text, expected, "the row is {:?}", rows[0]);
}

#[test]
fn a_hostile_file_name_shows_in_the_history_pane_as_sanitise_shows_it() {
    let dir = temp_dir();
    let plain = dir.join("plain.txt");
    std::fs::write(&plain, "one\ntwo\nthree\n").unwrap();
    let name = format!("{HOSTILE}.txt");
    let hostile = dir.join(&name);
    std::fs::write(&hostile, "one\ntwo\nthree\n").unwrap();
    let mut view = viewing(&plain);
    ok(&mut view, "nav.goto", json!({"path": hostile, "line": 2}));
    let expected = sanitised(&mut view, &dir, &name);
    assert_ne!(expected, name, "sanitise replaces the characters");
    ok(&mut view, "pane.toggle", json!({"name": "history"}));
    let lines = screen(&mut view);
    assert_no_raw(&lines);
    let rows = pane_rows(&lines);
    assert_eq!(rows.len(), 2, "two entries, two rows: {rows:?}");
    // The current entry: its marker, its name, and its line.
    assert_eq!(rows[1], format!("*{expected}:2"));
}
