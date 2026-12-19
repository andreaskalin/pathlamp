//! Formatting a large JSON file stays within the budget (code 6,
//! format-large-job): for an indented file of 24 MiB the turn that
//! starts formatting, each turn while the job runs and the turn that
//! switches the view to the rows; for a one-line file at the cap the
//! turn that formats it; and scrolling a JSON Lines file of 20 MiB,
//! which is formatted with no job at all.
//!
//! The plan of a large file is made by a job, so the turn that starts
//! it only starts it. The layout of a one-line file is not a job: the
//! line is one block, laid out whole on the main thread, and what
//! `format.max_line` caps. It is measured here at the default cap,
//! 64 KiB; the numbers for larger caps are in the story's notes.
//!
//! Nothing is waited for by time: the loop is turned, by commands,
//! until the job is done.

mod mouse_common;

use std::time::{Duration, Instant};

use mouse_common::*;
use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// The bound on one turn, in a debug build on a loaded machine and in a
/// release build. The slowest turn is `view.format` of a one-line file at
/// the cap: here 72 to 77 ms in debug and 20 ms in release, of which the
/// layout of the line as one block is 62 ms and 17 ms. On the hosted
/// runners it took 218 to 427 ms in debug (3 to 6 times here), so the
/// debug bound is 800 ms, not 400; the release bound is 100 ms.
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(800)
} else {
    Duration::from_millis(100)
};

const SIZE: Size = Size {
    width: 100,
    height: 30,
};

const BUILD: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

/// The cap the one-line test sets, in bytes.
/// The default of `format.max_line` (64 KiB): the cap a reader gets.
const CAP: usize = 64 * 1024;

/// One line of JSON, a little over `bytes` long: an array of records.
fn one_line(bytes: usize) -> String {
    let mut text = String::from("[");
    let mut n = 0;
    while text.len() < bytes {
        if n > 0 {
            text.push(',');
        }
        text.push_str(&format!(
            "{{\"id\":{n},\"name\":\"item {n}\",\"tags\":[\"a\",\"b\"],\"ok\":true,\"score\":1.5}}"
        ));
        n += 1;
    }
    text.push_str("]\n");
    text
}

/// An indented JSON file of about `bytes` bytes, a record to eight
/// lines.
fn indented(bytes: usize) -> String {
    let mut text = String::from("[\n");
    let mut n = 0;
    while text.len() < bytes {
        if n > 0 {
            text.push_str(",\n");
        }
        text.push_str(&format!(
            "  {{\n    \"id\": {n},\n    \"name\": \"item {n}\",\n    \"tags\": [\n      \"a\",\n      \"b\"\n    ],\n    \"ok\": true\n  }}"
        ));
        n += 1;
    }
    text.push_str("\n]\n");
    text
}

/// A JSON Lines log of about `bytes` bytes.
fn log(bytes: usize) -> String {
    let mut text = String::new();
    let mut n = 0;
    while text.len() < bytes {
        text.push_str(&format!(
            "{{\"id\":{n},\"level\":\"info\",\"msg\":\"request handled\",\"path\":\"/api/v1/items/{n}\",\"ms\":12.5}}\n"
        ));
        n += 1;
    }
    text
}

/// A viewer on `text` saved as `name`, the options set before it
/// opens.
fn viewing(name: &str, text: &str, options: &[(&str, Value)]) -> (EventLoop, tempfile::TempDir) {
    let (dir, path) = file(name, text);
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    for (option, value) in options {
        session
            .dispatch("config.set", json!({"name": option, "value": value}))
            .unwrap();
    }
    let mut view = EventLoop::new(session, Client::new_virtual(caps(false)), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    view.draw().unwrap();
    (view, dir)
}

fn timed(view: &mut EventLoop, method: &str, params: Value) -> (Value, Duration) {
    let started = Instant::now();
    let result = ok(view, method, params);
    let took = started.elapsed();
    println!("{method}: {} ms, {BUILD}", took.as_millis());
    (result, took)
}

fn never() -> (&'static str, Value) {
    ("format.auto", json!("never"))
}

#[test]
fn the_turns_of_formatting_an_indented_file_of_24_mib_stay_within_the_budget() {
    let text = indented(24 * 1024 * 1024);
    let (mut view, _dir) = viewing("big.json", &text, &[never()]);
    let (result, took) = timed(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(result["reason"], json!("pending"), "{result}");
    assert!(took < BUDGET, "{took:?} to start formatting, {BUILD}");
    let mut slowest = Duration::ZERO;
    let waiting = Instant::now();
    loop {
        let started = Instant::now();
        let info = ok(&mut view, "view.info", json!({}));
        let took = started.elapsed();
        slowest = slowest.max(took);
        if info["format"]["formatted"] == json!(true) {
            break;
        }
        assert!(
            waiting.elapsed() < Duration::from_secs(60),
            "the view never switched: {info}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("slowest turn while the job ran: {slowest:?}, {BUILD}");
    assert!(
        slowest < BUDGET,
        "{slowest:?} for the slowest turn while formatting, {BUILD}"
    );
    let (_, scrolled) = timed(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 40}),
    );
    assert!(scrolled < BUDGET, "{scrolled:?} for a scroll, {BUILD}");
}

#[test]
fn formatting_a_one_line_file_at_the_cap_stays_within_the_budget() {
    let text = one_line(CAP - 1_000);
    assert!(text.len() < CAP);
    let (mut view, _dir) = viewing(
        "big.json",
        &text,
        &[never(), ("format.max_line", json!(CAP))],
    );
    let (result, took) = timed(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(result["formatted"], json!(true), "{result}");
    assert!(
        took < BUDGET,
        "{took:?} to format a line at the cap, {BUILD}"
    );
    let (_, scrolled) = timed(
        &mut view,
        "view.scroll",
        json!({"unit": "line", "count": 40}),
    );
    assert!(scrolled < BUDGET, "{scrolled:?} for a scroll, {BUILD}");
}

#[test]
fn a_json_lines_file_of_20_mib_is_formatted_with_no_job_and_scrolls_within_the_budget() {
    let text = log(20 * 1024 * 1024);
    let (mut view, _dir) = viewing("big.jsonl", &text, &[never()]);
    let (result, took) = timed(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(result["formatted"], json!(true), "{result}");
    assert_eq!(result.get("job"), None, "no job: {result}");
    assert!(took < BUDGET, "{took:?} to format the log, {BUILD}");
    for _ in 0..5 {
        let (_, took) = timed(
            &mut view,
            "view.scroll",
            json!({"unit": "line", "count": 40}),
        );
        assert!(took < BUDGET, "{took:?} for a scroll, {BUILD}");
    }
}
