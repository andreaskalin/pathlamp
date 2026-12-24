//! With wrapping off, a `.` typed into `/` on one line of 1 MB costs a
//! small part of the full list of its matches (release 2,
//! marks-of-a-chopped-long-line). A plain file's line is laid out in
//! pieces of 16 KiB, a row each, and this screen has one row of 60
//! columns: what `.` costs is what those cells cost, not their 16 KiB.
//! (`search_chopped_memory` has a screen of ten rows.)
//!
//! All times are measured here: what `.` costs more than `~`, which
//! matches nothing, against the full list.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const WIDTH: u16 = 60;
const HEIGHT: u16 = 3;

/// The most `.` may cost over `~`: the full list divided by this. In a debug
/// build 7 ms of the 33 it allows in the middle, once 20 on a busy machine;
/// 48 and 95 ms before, when the 16 KiB of the row were looked through.
const PART: u32 = 50;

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

/// One line of 1 MB: the number of every eight bytes, so that a row says
/// where in the line it is.
fn line() -> String {
    (0..131_072).map(|i| format!("{i:07} ")).collect()
}

/// Every match of `.` in the line, without their places in the list: the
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

/// The fastest of seven times `key` is typed into an empty `/`, with row `y`
/// of the screen it gave. Escape takes the view back after each.
fn typed(view: &mut EventLoop, key: &str, y: u16) -> (Duration, String, usize) {
    let mut screen = (String::new(), 0);
    let fastest = (0..7)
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

/// Types `~` and `.` where `view` is, whose row starts with `first`, and
/// returns what `.` cost more.
fn a_dot(view: &mut EventLoop, first: &str) -> Duration {
    let (absent, row, none) = typed(view, "~", 1);
    assert!(row.starts_with(first), "the premise: {row:?}");
    // The column cursor, where it is on, is one cell reversed.
    assert!(none <= 1, "the premise: {none} cells reversed");
    let (dot, row, marked) = typed(view, ".", 1);

    println!("`.` {dot:?} ({marked} cells marked), `~` {absent:?}");
    assert!(row.starts_with(first), "the premise: {row:?}");
    assert_eq!(marked, usize::from(WIDTH));
    dot.saturating_sub(absent)
}

#[test]
fn a_dot_on_a_chopped_long_line_costs_little_of_the_full_list() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-chopped-key-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("long.txt");
    std::fs::write(&path, line()).unwrap();
    let full = full_list(&path, line().len());
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.wrap", "value": false }),
    );
    view.draw().unwrap();

    let start = a_dot(&mut view, "0000000 0000001 ");
    // A row is 16 KiB wide: half of that, with the column cursor there, so
    // that the search begins on the screen.
    ok(&mut view, "view.cursor", json!({ "line": 1, "col": 8193 }));
    let at = ok(&mut view, "view.hscroll", json!({ "offset": 8192 }));
    assert_eq!(at["offset"], 8192, "the premise");
    // Eight bytes a number: column 8192 is where number 1024 starts.
    let middle = a_dot(&mut view, "0001024 0001025 ");

    println!(
        "the full list {full:?}, `.` more: from the start {start:?}, in the middle {middle:?}"
    );
    assert!(
        start * PART < full && middle * PART < full,
        "the full list {full:?}, `.` more: from the start {start:?}, in the middle {middle:?}"
    );
}
