//! `config.toggle name=view.code_line_numbers` on the virtual client:
//! the numbered gutter inside the frame of a fenced code block in a
//! markdown document, and its place when the block scrolls sideways.
//!
//! The viewer is 40 columns by 40 rows, so a whole document is on screen.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use codeless_core::Session;
use codeless_layout::Glyphs;
use codeless_term::{Caps, Overrides, detect};
use codeless_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const NAME: &str = "view.code_line_numbers";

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
        "codeless-tui-code-numbers-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn viewing(text: &str) -> EventLoop {
    let path = dir().join("start.md");
    std::fs::write(&path, text).unwrap();
    let session = Session::with_extensions(&[codeless_tui::register]);
    let size = Size {
        width: 40,
        height: 40,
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

fn screen(view: &mut EventLoop) -> Vec<String> {
    ok(view, "view.render", json!({}))["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap().to_owned())
        .collect()
}

/// `n` code lines `l1` .. `ln` in a fence, between two paragraphs.
fn fixture(n: usize) -> String {
    let body: String = (1..=n).map(|i| format!("l{i}\n")).collect();
    format!("before\n\n```\n{body}```\n\nafter\n")
}

/// The screen rows from the frame's top border to its bottom border.
fn block(view: &mut EventLoop) -> Vec<String> {
    let rows = screen(view);
    let top = rows.iter().position(|r| r.starts_with('┌')).unwrap();
    let bottom = rows.iter().position(|r| r.starts_with('└')).unwrap();
    rows[top..=bottom].to_vec()
}

/// The two code rows of the scrolled block's fixture, below the
/// breadcrumbs, `before` and a blank row and the top border.
fn body(view: &mut EventLoop) -> Vec<String> {
    screen(view)[4..6].to_vec()
}

#[test]
fn the_toggle_numbers_the_block_from_one_and_leaves_the_prose_alone() {
    let mut view = viewing(&fixture(3));
    assert!(block(&mut view)[1].starts_with("│ l1"));
    assert_eq!(ok(&mut view, "config.toggle", json!({"name": NAME})), true);
    let shown = block(&mut view);
    assert_eq!(shown.len(), 5);
    assert!(shown[1].starts_with("│ 1 l1 "), "{shown:?}");
    assert!(shown[2].starts_with("│ 2 l2 "), "{shown:?}");
    assert!(shown[3].starts_with("│ 3 l3 "), "{shown:?}");
    let rows = screen(&mut view);
    assert!(rows.iter().any(|r| r == "before"));
    assert!(rows.iter().any(|r| r == "after"));
}

#[test]
fn the_option_is_off_by_default_and_toggles_there_and_back() {
    let mut view = viewing(&fixture(3));
    let get = |view: &mut EventLoop| ok(view, "config.get", json!({ "name": NAME }));
    assert_eq!(get(&mut view), json!(false));
    assert_eq!(ok(&mut view, "config.toggle", json!({"name": NAME})), true);
    assert_eq!(get(&mut view), json!(true));
    assert_eq!(ok(&mut view, "config.toggle", json!({"name": NAME})), false);
    assert_eq!(get(&mut view), json!(false));
}

#[test]
fn a_second_toggle_removes_the_gutter() {
    let mut view = viewing(&fixture(3));
    let before = screen(&mut view);
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    assert_ne!(screen(&mut view), before);
    assert_eq!(ok(&mut view, "config.toggle", json!({"name": NAME})), false);
    assert_eq!(screen(&mut view), before);
}

#[test]
fn nine_lines_show_a_one_digit_gutter_and_a_hundred_and_twenty_a_three_digit_one() {
    let mut view = viewing(&fixture(9));
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    let shown = block(&mut view);
    assert!(shown[1].starts_with("│ 1 l1 "), "{}", shown[1]);
    assert!(shown[9].starts_with("│ 9 l9 "), "{}", shown[9]);

    let mut view = viewing(&fixture(120));
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    let rows = screen(&mut view);
    assert!(rows.iter().any(|r| r.starts_with("│   1 l1 ")), "{rows:?}");
    assert!(rows.iter().any(|r| r.starts_with("│  10 l10 ")), "{rows:?}");
}

#[test]
fn the_gutter_stays_in_its_columns_while_a_scrolled_block_moves_sideways() {
    let line = format!("{}END", "abcdefghijklmnopqrstuvwxyz".repeat(3));
    let mut view = viewing(&format!("before\n\n```\n{line}\nshort\n```\n\nafter\n"));
    ok(&mut view, "config.toggle", json!({"name": NAME}));
    ok(&mut view, "view.cursor", json!({"line": 3}));
    let wrapped = ok(&mut view, "view.wrap", json!({"enabled": false}));
    assert_eq!(wrapped["kind"], "code");
    let before = body(&mut view);
    assert!(before[0].starts_with("│ 1 abcdef"), "{before:?}");
    assert!(before[1].starts_with("│ 2 short"), "{before:?}");
    ok(&mut view, "view.hscroll", json!({"count": 20}));
    let after = body(&mut view);
    assert!(after[0].starts_with("│ 1 "), "{after:?}");
    assert!(!after[0].starts_with("│ 1 abc"), "{after:?}");
    // The row's code is scrolled away, and view.render trims trailing blanks.
    assert!(after[1].starts_with("│ 2"), "{after:?}");
    assert_ne!(before[0], after[0], "the code moved");
    assert!(!after[1].contains("short"), "{after:?}");
    ok(&mut view, "view.hscroll", json!({"count": 100_000}));
    let end = body(&mut view);
    assert!(end[0].starts_with("│ 1 "), "{end:?}");
    assert!(end[0].contains("END"), "{end:?}");
}
