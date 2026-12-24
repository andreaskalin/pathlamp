//! A paste of 64 KiB with special characters in it into the `/` prompt
//! (search-takes-a-pattern): the line is a regular expression then, and
//! compiling and running it is the cost. The reference is that same work
//! done once, `search.start mode=regex` with the same text on the same
//! document, so the bound holds on any machine and in any build. The
//! paste may cost three times as much: the pattern run once, checked
//! once more, and the screen drawn. Each is the best of two; in a debug build one run takes seconds.
//!
//! What it does not bound is what one such run costs: a long line of
//! many alternatives can take far longer than this one, by command too.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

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

fn viewer(path: &std::path::Path) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    view
}

/// A document of 5 000 lines (about 350 KiB), headings among them.
fn big_document(dir: &std::path::Path) -> std::path::PathBuf {
    let mut text = String::new();
    for i in 0..5_000 {
        if i % 500 == 0 {
            text.push_str(&format!("## Section {i}\n\n"));
        }
        text.push_str(&format!(
            "line {i} of the large document with some words in it, alpha beta gamma\n"
        ));
    }
    let path = dir.join("big.md");
    std::fs::write(&path, text).unwrap();
    path
}

/// Times the reference the paste may cost.
const TIMES: u32 = 3;

/// The best of two runs of `run`.
fn best_of_two(mut run: impl FnMut() -> Duration) -> Duration {
    (0..2).map(|_| run()).min().expect("two runs")
}

#[test]
fn a_64_kib_paste_of_a_pattern_costs_little_more_than_running_it_once() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-paste-pattern-budget-")
        .tempdir()
        .unwrap();
    let mut view = viewer(&big_document(tmp.path()));
    // Valid as a regular expression, and matching nothing.
    let text: String = "lorem ipsum (dolor) sit amet. "
        .chars()
        .cycle()
        .take(65_520)
        .collect();

    let reference = best_of_two(|| {
        let started = Instant::now();
        ok(
            &mut view,
            "search.start",
            json!({"pattern": text, "mode": "regex"}),
        );
        let elapsed = started.elapsed();
        ok(&mut view, "search.abort", json!({}));
        elapsed
    });
    let paste = best_of_two(|| {
        ok(&mut view, "keys.feed", json!({"keys": "/"}));
        let started = Instant::now();
        ok(
            &mut view,
            "prompt.edit",
            json!({"action": "insert", "text": text}),
        );
        let elapsed = started.elapsed();
        ok(&mut view, "prompt.abort", json!({}));
        elapsed
    });

    println!("/ paste: {paste:?}, the pattern run once: {reference:?}");
    assert!(
        paste < reference * TIMES,
        "{paste:?} for the paste, {reference:?} for the pattern run once"
    );
}
