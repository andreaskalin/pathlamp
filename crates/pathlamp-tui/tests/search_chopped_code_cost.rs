//! With wrapping off, a `.` typed into `/` on one line of 1 MB costs a
//! small part of the full list of its matches (release 2,
//! marks-of-a-chopped-long-line). The line of a code block that does not
//! wrap is one row of the layout, however long: what the screen shows of
//! it is highlighted, and no more is made.
//!
//! All times are measured here: what `.` costs more than `~`, which
//! matches nothing, against the full list. The sideways scroll is to
//! column 30,000 and not to the middle of the line: a row is not drawn
//! past column 65,535 today.

#[path = "../../../test-support/whole_file.rs"]
mod whole_file;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use whole_file::read_whole;

const WIDTH: u16 = 60;
const HEIGHT: u16 = 8;

/// The most `.` may cost over `~`: the full list divided by this.
const PART: u32 = 4;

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

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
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
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// A code block with one line of 1 MB: the number of every eight bytes, so
/// that a row says where in the line it is.
fn source() -> String {
    let line: String = (0..131_072).map(|i| format!("{i:07} ")).collect();
    format!("```\n{line}\n```\n")
}

/// Every match of `.` in the file, without their places in the list: the
/// full list.
fn every_match(len: usize) -> Value {
    json!({ "range": { "start": { "offset": 0 }, "end": { "offset": len } }, "index": false })
}

/// The fastest of three times the full list of `.` in `path` is made.
fn full_list(path: &std::path::Path, len: usize) -> Duration {
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    session
        .dispatch("search.start", json!({ "pattern": ".", "mode": "regex" }))
        .unwrap();
    session.dispatch("search.accept", json!({})).unwrap();
    (0..3)
        .map(|_| {
            // Not the list kept from the time before.
            session.dispatch("search.matches", every_match(1)).unwrap();
            let started = Instant::now();
            let found = session
                .dispatch("search.matches", every_match(len))
                .unwrap();
            let elapsed = started.elapsed();
            assert!(found["matches"].as_array().unwrap().len() >= 1 << 20);
            elapsed
        })
        .min()
        .expect("three lists")
}

/// The text of row `y` of the screen and how many of its cells are
/// reversed.
fn shown(view: &mut EventLoop, y: u16) -> (String, usize) {
    view.draw().unwrap();
    let screen = ok(view, "view.render", json!({}));
    let marked = (0..WIDTH)
        .filter(|&x| {
            let style = view.front_end().style_at(x, y);
            style.is_some_and(|style| style.reverse)
        })
        .count();
    let row = screen["lines"][usize::from(y)].as_str().unwrap();
    (row.to_owned(), marked)
}

/// The fastest of three times `key` is typed into an empty `/`, with row `y`
/// of the screen it gave. Escape takes the view back after each.
fn typed(view: &mut EventLoop, key: &str, y: u16) -> (Duration, String, usize) {
    let mut screen = (String::new(), 0);
    let fastest = (0..3)
        .map(|_| {
            ok(view, "keys.feed", json!({ "keys": "/" }));
            let started = Instant::now();
            ok(view, "keys.feed", json!({ "keys": key }));
            view.draw().unwrap();
            let elapsed = started.elapsed();
            screen = shown(view, y);
            ok(view, "keys.feed", json!({ "keys": "esc" }));
            elapsed
        })
        .min()
        .expect("some keys");
    (fastest, screen.0, screen.1)
}

/// Types `~` and `.` where `view` is, whose row of the line starts with
/// `first`, and returns what `.` cost more.
fn a_dot(view: &mut EventLoop, first: &str) -> Duration {
    // Row 1 is the top of the frame.
    let (absent, row, none) = typed(view, "~", 2);
    assert!(row.starts_with(first), "the premise: {row:?}");
    assert!(none <= 1, "the premise: {none} cells reversed");
    let (dot, row, marked) = typed(view, ".", 2);

    println!("`.` {dot:?} ({marked} cells marked), `~` {absent:?}");
    assert!(row.starts_with(first), "the premise: {row:?}");
    // All but the frame's bar and the space after it.
    assert!(marked >= usize::from(WIDTH) - 2, "{marked} cells marked");
    dot.saturating_sub(absent)
}

#[test]
fn a_dot_on_an_unwrapped_line_of_a_code_block_costs_little_of_the_full_list() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-chopped-code-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("long.md");
    std::fs::write(&path, source()).unwrap();
    let full = full_list(&path, source().len());
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    ok(&mut view, "view.cursor", json!({ "line": 2 }));
    let wrap = ok(&mut view, "view.wrap", json!({ "enabled": false }));
    assert_eq!(
        (&wrap["kind"], &wrap["enabled"]),
        (&json!("code"), &json!(false))
    );
    view.draw().unwrap();

    let start = a_dot(&mut view, "│ 0000000 0000001 ");
    ok(&mut view, "view.cursor", json!({ "line": 2, "col": 30001 }));
    let at = ok(&mut view, "view.hscroll", json!({ "offset": 30000 }));
    assert_eq!(at["offset"], 30000, "the premise");
    // The frame's two columns scroll with the line.
    let middle = a_dot(&mut view, "9 0003750 0003751 ");

    println!("the full list {full:?}, `.` more: from the start {start:?}, scrolled {middle:?}");
    assert!(
        start * PART < full && middle * PART < full,
        "the full list {full:?}, `.` more: from the start {start:?}, scrolled {middle:?}"
    );
}
