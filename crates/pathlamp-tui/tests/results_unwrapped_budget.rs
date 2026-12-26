//! What a results document that is not wrapped costs: the sideways
//! scroll of a list of many entries, and the keys and the drawing with a
//! very long entry on the screen. A timing test, so its file name ends in
//! `_budget` and it runs alone in `cargo xtask ci`.

mod empty_entry_common;
mod mouse_common;
mod mouse_select_common;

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
    let (mut view, _dir) = filtered(&(lines.join("\n") + "\n"), "words", WIDTH, HEIGHT);
    let (once, key) = room();
    let cut = took(&mut view, "view.wrap", json!({ "enabled": false }));
    let first = took(&mut view, "view.hscroll", json!({ "count": 10 }));
    assert!(cut < once && first < once, "{cut:?}, {first:?}");
    for (method, params) in [
        ("view.hscroll", json!({ "count": 1 })),
        ("view.scroll", json!({ "unit": "line", "count": 1 })),
        ("view.goto", json!({ "target": "bottom" })),
        ("view.scroll", json!({ "unit": "line", "count": -1 })),
    ] {
        let took = took(&mut view, method, params);
        assert!(took < key, "{method}: {took:?}");
    }
}

/// The columns on the screen are drawn, not the whole entry.
#[test]
fn a_key_with_an_entry_of_a_megabyte_on_the_screen_is_cheap() {
    for unit in ["words of a very long line ", "ord på en rad, и слова "] {
        let long = unit.repeat(1_000_000 / unit.len());
        let text = format!("first a\n{long}\nlast a\n");
        let (mut view, _dir) = filtered(&text, ".", WIDTH, HEIGHT);
        let (_, key) = room();
        ok(&mut view, "view.wrap", json!({ "enabled": false }));
        for (method, params) in [
            ("view.hscroll", json!({ "count": 10 })),
            ("view.scroll", json!({ "unit": "line", "count": 1 })),
            ("view.hscroll", json!({ "count": 2_000_000 })),
            ("view.hscroll", json!({ "count": -1 })),
            ("view.scroll", json!({ "unit": "line", "count": 1 })),
            ("hints.show", json!({})),
        ] {
            let took = took(&mut view, method, params);
            assert!(took < key, "{method}: {took:?}");
        }
    }
}
