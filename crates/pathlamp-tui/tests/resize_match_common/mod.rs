//! Shared by the tests of a resize after a search (resize-keeps-match,
//! release 2): the fixture, the events and what a test compares.
//!
//! The session hears where the view is after a command, a key or a job
//! that finished, not at the resize itself. So each case says what comes
//! after the resize ([`Then`]) and does not wait for a job of its own.
#![allow(dead_code)]

use crate::mouse_select_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The screen every case starts on: ten rows of the document.
pub const WIDTH: u16 = 40;
pub const HEIGHT: u16 = 12;

/// Thirty lines with `word` six times: match 0 on line 5, 1 to 3 on line
/// 27, which takes three rows at 40 columns, 4 and 5 on line 28. The last
/// page holds lines 23 to 30, so a match there is below the top row, and
/// another size of the screen puts another line at the top.
pub fn text() -> String {
    (1..=30)
        .map(|n| match n {
            5 => "here is a word in line five\n".to_owned(),
            20..=26 => format!("filler {n} with some more of the text\n"),
            27 => "alpha word beta gamma delta epsilon zeta eta theta word iota kappa \
                   lambda mu nu word omicron pi rho\n"
                .to_owned(),
            28 => "one word and two word and three\n".to_owned(),
            _ => format!("filler {n}\n"),
        })
        .collect()
}

/// The offset of match `n` of `word` in `text`, from 0.
pub fn match_at(text: &str, n: usize) -> usize {
    text.match_indices("word").nth(n).expect("a match").0
}

/// A viewer of `text` saved as `name`, on match `n`: `/word`, Enter and
/// `n` as often as it takes. The session has it.
pub fn on_match(text: &str, name: &str, cursor_mode: bool, n: usize) -> (EventLoop, TempDir) {
    let (mut view, dir) = selecting(text, name, WIDTH, HEIGHT);
    if cursor_mode {
        ok(&mut view, "view.column", json!({ "enabled": true }));
    }
    search(&mut view, "word");
    for _ in 0..n {
        key(&mut view, "n");
    }
    assert_eq!(
        offset(&mut view),
        match_at(text, n),
        "the fixture: match {n}"
    );
    (view, dir)
}

/// `/pattern` and Enter.
pub fn search(view: &mut EventLoop, pattern: &str) {
    key(view, "/");
    for c in pattern.chars() {
        let name = if c == ' ' {
            "space".to_owned()
        } else {
            c.to_string()
        };
        key(view, &name);
    }
    key(view, "enter");
}

/// Where the session has the cursor.
pub fn offset(view: &mut EventLoop) -> usize {
    let info = ok(view, "session.info", json!({}));
    usize::try_from(info["location"]["pos"]["offset"].as_u64().unwrap()).unwrap()
}

/// The line the session has at the top of the screen.
pub fn told_top(view: &mut EventLoop) -> Value {
    ok(view, "session.info", json!({}))["location"]["view"]["top_line"].clone()
}

/// What the loop handles after the resize, before the test asks.
#[derive(Clone, Copy, Debug)]
pub enum Then {
    /// A job that finished: the outline, the colours, the links.
    Job,
    /// A command that moves nothing.
    Command,
}

pub fn send(view: &mut EventLoop, event: Event) {
    view.sender().send(event).unwrap();
}

/// The terminal has another size, and in a later turn `then` comes.
pub fn resize(view: &mut EventLoop, (width, height): (u16, u16), then: Then) {
    send(view, Event::Resize(Size { width, height }));
    view.turn().unwrap();
    match then {
        Then::Job => {
            send(view, Event::JobFinished);
            view.turn().unwrap();
        }
        Then::Command => drop(ok(view, "session.info", json!({}))),
    }
}

/// Higher, wider, narrower, and both: each puts another line at the top.
pub const SIZES: [(u16, u16); 4] = [(40, 16), (80, 12), (30, 12), (70, 18)];
