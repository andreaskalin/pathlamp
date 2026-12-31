//! A key on a long run of empty lines in one block of rendered markdown
//! costs what the rows on the screen cost, however long the run is (release
//! 2, search-finds-empty-lines): `j` without a search, and `j` and `n` with
//! `/^$`. The reference is the same key on a run of a tenth of the length,
//! measured here.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use tempfile::TempDir;

const WIDTH: u16 = 100;
const HEIGHT: u16 = 60;

/// The empty lines of the shorter run.
const RUN: usize = 4_000;

/// The most a key may cost on ten times the run, in times the shorter one:
/// halfway between the same and ten times as much.
const TIMES: u32 = 4;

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

/// A viewer in the middle of `run` empty lines between `open` and `close`.
fn viewer(open: &str, close: &str, run: usize) -> (EventLoop, TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-blank-run-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join("a.md");
    let blank = "\n".repeat(run);
    std::fs::write(&path, format!("# T\n\n{open}\nx\n{blank}y\n{close}\n")).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    ok(&mut view, "view.cursor", json!({ "line": run / 2 }));
    view.draw().unwrap();
    (view, tmp)
}

/// The time of one press of `key` and the drawing of the screen.
fn pressed(view: &mut EventLoop, key: &str) -> Duration {
    let started = Instant::now();
    ok(view, "keys.feed", json!({ "keys": key }));
    view.draw().unwrap();
    started.elapsed()
}

/// How many rows have a cell reversed: the marks.
fn marked(view: &EventLoop) -> usize {
    let reversed = |x, y| {
        let style = view.front_end().style_at(x, y);
        style.is_some_and(|style| style.reverse)
    };
    let rows = 1..HEIGHT - 1;
    rows.filter(|&y| (0..WIDTH).any(|x| reversed(x, y))).count()
}

/// Two viewers on a run of `run` empty lines: one without a search, and
/// one that has marked them.
fn viewers(open: &str, close: &str, run: usize) -> [(EventLoop, TempDir); 2] {
    let plain = viewer(open, close, run);
    // The cursor is on an empty row, which has one reversed cell.
    assert_eq!(marked(&plain.0), 1, "the premise");
    let (mut view, tmp) = viewer(open, close, run);
    ok(
        &mut view,
        "search.start",
        json!({ "pattern": "^$", "mode": "regex" }),
    );
    ok(&mut view, "search.accept", json!({}));
    view.draw().unwrap();
    let rows = marked(&view);
    assert!(rows > 50, "the premise: {rows} rows marked");
    [plain, (view, tmp)]
}

const KEYS: [&str; 3] = ["`j`", "`j` with marks", "`n`"];

fn assert_bounded(open: &str, close: &str) {
    let [mut short, mut short_marked] = viewers(open, close, RUN);
    let [mut long, mut long_marked] = viewers(open, close, 10 * RUN);
    // Of each key, the short run and then the long one.
    let round = || {
        [
            pressed(&mut short.0, "j"),
            pressed(&mut long.0, "j"),
            pressed(&mut short_marked.0, "j"),
            pressed(&mut long_marked.0, "j"),
            pressed(&mut short_marked.0, "n"),
            pressed(&mut long_marked.0, "n"),
        ]
    };
    let fastest = in_turns(9, round, |times: &[Duration; 6]| {
        times.chunks(2).all(|pair| pair[1] < pair[0] * TIMES)
    });
    let (Ok(times) | Err(times)) = &fastest;
    let lines: Vec<String> = KEYS
        .iter()
        .zip(times.chunks(2))
        .map(|(key, pair)| {
            format!(
                "{open} {key}: {:?}, ten times the run {:?}",
                pair[0], pair[1]
            )
        })
        .collect();
    println!("{lines:#?}");
    assert!(fastest.is_ok(), "{lines:#?}");
}

#[test]
fn a_key_on_a_long_run_of_empty_lines_in_a_code_block_costs_what_the_screen_does() {
    assert_bounded("```", "```");
}

#[test]
fn a_key_on_a_long_run_of_empty_lines_in_an_html_block_costs_what_the_screen_does() {
    assert_bounded("<pre>", "</pre>");
}
