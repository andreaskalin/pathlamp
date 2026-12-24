//! A request of 1 000 cheap commands does not become slow (release 2,
//! reload-then-command, the cost of catching up between the commands of
//! a request), on a markdown document of 5 000 lines.
//!
//! The measure is a ratio, so it is the same on a slow machine: the time
//! of the loop's turn with the request, over the time of as many
//! `config.get` handled by a session with no view, in the same process,
//! which nothing the view does can change. Each time is the best of
//! nine, the two timed in turn.

mod one_request_common;

use std::time::{Duration, Instant};

use one_request_common::*;
use pathlamp_core::Session;
use pathlamp_core::wire;
use serde_json::{Value, json};

const COMMANDS: usize = 1_000;
const RUNS: usize = 9;

/// The bounds of the three batches, in the order of the test: about three
/// times the 1.8, 2.0 and 4.1 of a debug build, and the 1.6, 1.9 and 7.3 of
/// a release build, that they measured while the view caught up once per
/// request. It does so between the commands now, when something happened,
/// and the third batch, where the view moves, is 9.4 in a debug build, and
/// 10.5 to 11.9 on GitHub's Macs (2026-12-24). A full catch-up after each
/// command makes the three 11.6, 11.9 and 19.3, so the third bound is 16.
const BOUNDS: [f64; 3] = if cfg!(debug_assertions) {
    [5.5, 6.0, 16.0]
} else {
    [5.0, 6.0, 22.0]
};

fn large() -> String {
    (0..5_000)
        .map(|n| match n % 100 {
            0 => format!("## Section {n}\n\n"),
            _ => format!("line {n} of the document with some words in it\n"),
        })
        .collect()
}

fn batch(commands: &[Command]) -> String {
    let requests: Vec<Value> = (0..COMMANDS)
        .map(|id| {
            let (method, params) = &commands[id % commands.len()];
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
        })
        .collect();
    json!(requests).to_string()
}

fn timed(run: impl FnOnce()) -> Duration {
    let started = Instant::now();
    run();
    started.elapsed()
}

/// The time of the request of `commands` in a viewer, over the
/// reference; the two are timed in turn, so that both see the same
/// machine.
fn ratio(commands: &[Command]) -> f64 {
    let config = ("config.get", json!({"name": "view.title"}));
    let mut plain = Session::new();
    let line = batch(&[config]);
    let mut viewer = Viewer::new(&documents(), &large());
    let request: Value = serde_json::from_str(&batch(commands)).unwrap();
    let (mut reference, mut took) = (Duration::MAX, Duration::MAX);
    for _ in 0..RUNS {
        reference = reference.min(timed(|| {
            wire::handle_line(&mut plain, &line).unwrap();
        }));
        took = took.min(timed(|| {
            let answers = viewer.line(&request);
            assert!(answers[COMMANDS - 1].get("error").is_none(), "{answers}");
        }));
    }
    let ratio = took.as_secs_f64() / reference.as_secs_f64();
    println!("RATIO {ratio:.1}: {took:?} over {reference:?}, {commands:?}");
    ratio
}

fn assert_within(commands: &[Command], bound: f64) {
    let measured = ratio(commands);
    assert!(
        measured <= bound,
        "{COMMANDS} of {commands:?} in one request: {measured:.1} times the \
         reference, over {bound}"
    );
}

#[test]
fn a_thousand_cheap_commands_in_one_request_stay_cheap() {
    // Nothing moves.
    assert_within(&[("config.get", json!({"name": "view.title"}))], BOUNDS[0]);
    assert_within(&[("view.cursor", json!({}))], BOUNDS[1]);
    // The view moves at each, and the session is asked in between.
    assert_within(
        &[
            ("view.scroll", json!({"unit": "line", "count": 1})),
            ("session.info", json!({})),
            ("view.scroll", json!({"unit": "line", "count": -1})),
            ("session.info", json!({})),
        ],
        BOUNDS[2],
    );
}
