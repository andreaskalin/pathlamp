//! What a results document that is not wrapped costs: the sideways
//! scroll of a list of many entries, and the keys and the drawing with a
//! very long entry on the screen. A timing test, so its file name ends in
//! `_budget` and it runs alone in `cargo xtask ci`.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

use in_turns::in_turns;
use std::time::{Duration, Instant};

use empty_entry_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

/// Prints and returns what `method` and drawing after it cost.
fn took(view: &mut EventLoop, method: &str, params: Value) -> Duration {
    let started = Instant::now();
    ok(view, method, params.clone());
    view.draw().unwrap();
    let took = started.elapsed();
    println!("{method} {params}: {took:?}");
    took
}

/// What a command that is run once may take, and a key pressed again and
/// again.
fn room() -> (Duration, Duration) {
    let (once, key) = if cfg!(debug_assertions) {
        (1500, 1000)
    } else {
        (150, 50)
    };
    (Duration::from_millis(once), Duration::from_millis(key))
}

/// The first sideways scroll measures every entry, without laying them
/// out; the keys after it measure nothing.
#[test]
fn many_entries_are_scrolled_sideways_and_stepped_through() {
    let lines: Vec<String> = (0..100_000)
        .map(|i| format!("src/some/long/path/of/a/file/number_{i}.rs with möre words"))
        .collect();
    let text = lines.join("\n") + "\n";
    let commands = [
        ("view.wrap", json!({ "enabled": false })),
        ("view.hscroll", json!({ "count": 10 })),
        ("view.hscroll", json!({ "count": 1 })),
        ("view.scroll", json!({ "unit": "line", "count": 1 })),
        ("view.goto", json!({ "target": "bottom" })),
        ("view.scroll", json!({ "unit": "line", "count": -1 })),
    ];
    let (once, key) = room();
    // The first two are run once by a reader, the others again and again.
    let bounds = [once, once, key, key, key, key];
    // A busy machine can make any one command slow: the fastest of each
    // over some runs, each from a new viewer, counts.
    let run = || {
        let (mut view, _dir) = filtered(&text, "words", WIDTH, HEIGHT);
        commands
            .each_ref()
            .map(|(method, params)| took(&mut view, method, params.clone()))
    };
    in_turns(1, run, |times| {
        times.iter().zip(bounds).all(|(&took, bound)| took < bound)
    })
    .unwrap_or_else(|times| panic!("{commands:?} took {times:?}, the bounds {bounds:?}"));
}

/// The columns on the screen are drawn, not the whole entry.
#[test]
fn a_key_with_an_entry_of_a_megabyte_on_the_screen_is_cheap() {
    let commands = [
        ("view.hscroll", json!({ "count": 10 })),
        ("view.scroll", json!({ "unit": "line", "count": 1 })),
        ("view.hscroll", json!({ "count": 2_000_000 })),
        ("view.hscroll", json!({ "count": -1 })),
        ("view.scroll", json!({ "unit": "line", "count": 1 })),
        ("hints.show", json!({})),
    ];
    let (_, key) = room();
    for unit in ["words of a very long line ", "ord på en rad, и слова "] {
        let long = unit.repeat(1_000_000 / unit.len());
        let text = format!("first a\n{long}\nlast a\n");
        // As above, the fastest of each over some runs.
        let run = || {
            let (mut view, _dir) = filtered(&text, ".", WIDTH, HEIGHT);
            ok(&mut view, "view.wrap", json!({ "enabled": false }));
            commands
                .each_ref()
                .map(|(method, params)| took(&mut view, method, params.clone()))
        };
        in_turns(1, run, |times| times.iter().all(|&took| took < key))
            .unwrap_or_else(|times| panic!("{commands:?} took {times:?}, over {key:?}"));
    }
}
