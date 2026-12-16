//! `view.goto target=heading` from a cursor on a line without an entry
//! (core-mutants second part): `count` entries to the next or the
//! previous, clamped at the ends, and not moving where there is none.

mod token_colours_common;

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use token_colours_common::{Viewer, viewing};

const TEXT: &str = "// head\n\nfn one() {}\n\n// gap\n\nfn two() {}\n\nfn three() {}\n\n// tail\n";

fn viewer() -> Viewer {
    let mut viewer = viewing(&[("gaps.rs", TEXT)]);
    viewer.ok("pane.open", json!({"name": "toc"}));
    let deadline = Instant::now() + Duration::from_secs(60);
    while viewer.ok("doc.outline", json!({}))["complete"] != true {
        assert!(Instant::now() < deadline, "the outline never completed");
        std::thread::sleep(Duration::from_millis(5));
    }
    viewer
}

fn line(viewer: &mut Viewer) -> Value {
    viewer.ok("view.cursor", json!({}))["line"].clone()
}

/// From source line `from`, one step `direction` by `count`: the line.
fn step(from: u64, direction: &str, count: u64) -> Value {
    let mut viewer = viewer();
    viewer.ok("view.cursor", json!({"line": from}));
    assert_eq!(line(&mut viewer), from);
    viewer.ok(
        "view.goto",
        json!({"target": "heading", "direction": direction, "count": count}),
    );
    line(&mut viewer)
}

// Entries are on lines 3, 7 and 9; lines 1, 2, 4, 5, 6, 8, 10 and 11
// have none.

#[test]
fn from_a_line_without_an_entry_next_goes_to_the_count_th_entry_after_it() {
    assert_eq!(step(5, "next", 1), 7);
    assert_eq!(step(5, "next", 2), 9);
    assert_eq!(step(1, "next", 1), 3);
    assert_eq!(step(1, "next", 3), 9);
}

#[test]
fn from_a_line_without_an_entry_prev_goes_to_the_count_th_entry_before_it() {
    assert_eq!(step(5, "prev", 1), 3);
    assert_eq!(step(8, "prev", 1), 7);
    assert_eq!(step(8, "prev", 2), 3);
    assert_eq!(step(11, "prev", 3), 3);
}

#[test]
fn the_count_stops_at_the_last_and_the_first_entry() {
    assert_eq!(step(5, "next", 9), 9);
    assert_eq!(step(8, "prev", 9), 3);
}

#[test]
fn where_there_is_no_entry_that_way_the_cursor_stays() {
    assert_eq!(step(10, "next", 1), 10);
    assert_eq!(step(2, "prev", 1), 2);
}
