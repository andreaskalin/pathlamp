//! A search begun by command that lands on a match exactly where it
//! began costs what one that lands beside it does (release 2,
//! format-and-abort-place): the view asks the session whether the search
//! is back, and does not read its matches to find out. On 200 000 matches
//! reading them took more than ten times as long as the rest of the
//! command.
//!
//! The bound is a ratio of two times on the same machine, each the fastest
//! of some runs, so it holds for any build and a loaded machine.

mod mouse_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::time::{Duration, Instant};

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The lines of the document, each with four matches of `x`.
const LINES: usize = 50_000;

/// How many times as long the command may take on the match it began at.
const RATIO: u32 = 4;

const SIZE: Size = Size {
    width: 40,
    height: 12,
};

/// A viewer on the document, whose first line starts with `first`, with
/// a search begun at its start.
fn searching(first: &str) -> (EventLoop, TempDir) {
    let text = format!("{first}\n{}", "x x x x\n".repeat(LINES));
    let (mut view, tmp) = viewing_file("a.txt", &text, SIZE, false);
    ok(&mut view, "search.start", json!({"pattern": "x"}));
    (view, tmp)
}

/// The time of `command` after `before`.
fn once(view: &mut EventLoop, before: &(&str, Value), command: &(&str, Value)) -> Duration {
    ok(view, before.0, before.1.clone());
    let started = Instant::now();
    ok(view, command.0, command.1.clone());
    started.elapsed()
}

fn assert_costs_the_same(before: (&str, Value), command: (&str, Value)) {
    let (mut on, _on) = searching("x");
    let (mut beside, _beside) = searching("y x");
    let round = || {
        let at_start = once(&mut on, &before, &command);
        let elsewhere = once(&mut beside, &before, &command);
        [at_start, elsewhere]
    };
    let fastest = in_turns(5, round, |&[at_start, elsewhere]| {
        at_start < elsewhere * RATIO
    });
    let line = ok(&mut on, "view.cursor", json!({}))["line"].clone();
    assert_eq!(line, 1, "the premise: on the match it began at");
    let (Ok([at_start, elsewhere]) | Err([at_start, elsewhere])) = fastest;
    println!("{}: {at_start:?} against {elsewhere:?}", command.0);
    assert!(
        fastest.is_ok(),
        "{}: {at_start:?} at the start, {elsewhere:?} beside it",
        command.0
    );
}

#[test]
fn an_update_that_finds_the_match_it_began_at_costs_no_more() {
    let to = |pattern: &str| ("search.update", json!({"pattern": pattern}));
    assert_costs_the_same(to("nothing"), to("x"));
}

#[test]
fn a_step_back_to_the_match_it_began_at_costs_no_more() {
    assert_costs_the_same(("search.next", json!({})), ("search.prev", json!({})));
}

/// Guard: right already.
#[test]
fn accepting_the_match_it_began_at_costs_no_more() {
    let start = ("search.start", json!({"pattern": "x"}));
    assert_costs_the_same(start, ("search.accept", json!({})));
}
