//! `v` after `name.*zzz|v` far into a line of 1 MB does not hold the turn
//! (keys-never-wait-for-a-search, release 2): each match before the one it
//! begins on reads to the end of the line. Nothing is held here; the turn is
//! measured against the same key in a viewer that waits for the search.

mod search_held_common;

use std::time::{Duration, Instant};

use search_held_common::*;
use serde_json::json;

/// The key must take less than this part of the whole search.
const PART: u32 = 4;

#[test]
fn v_far_into_a_line_of_a_megabyte_does_not_hold_the_turn() {
    let piece = "name v ";
    let text = piece.repeat(1_000_000 / piece.len());
    let col = 120 * piece.len() + 6;
    let far = |view: &mut Viewer| {
        let path = view.path.clone();
        view.run("view.column", json!({ "enabled": false }));
        view.run(
            "search.start",
            json!({ "pattern": "name.*zzz|v", "mode": "regex" }),
        );
        view.run("search.accept", json!({}));
        view.run("nav.goto", json!({ "path": path, "line": 1, "col": col }));
        view.settle();
    };
    let turn_of_v = |view: &mut Viewer| {
        let started = Instant::now();
        view.key("v");
        started.elapsed()
    };

    let mut twin = Viewer::instant(&text);
    far(&mut twin);
    let full = turn_of_v(&mut twin);
    assert!(
        full > Duration::from_millis(300),
        "the fixture: the whole search costs {full:?}"
    );

    let mut view = Viewer::held(&text);
    far(&mut view);
    let turn = turn_of_v(&mut view);
    println!("turn {turn:?}, the whole search {full:?}");
    assert!(turn < full / PART, "the key took {turn:?} of {full:?}");
    view.settle();
    assert_eq!(view.at(), twin.at());
}
