//! A key typed into `/` on a large document within its budget (release
//! 2, search-keystroke-cost): each key runs `search.update` on the main
//! loop, and the view catches up with where it moved the cursor (the
//! breadcrumbs, the layout, the marks) before the frame. On a document
//! of 50 000 lines (about 3.5 MiB) a key took 1.3 s in a debug build and
//! 200 ms in a release build, nearly all of it outside the search.
//!
//! The keys are timed one by one through the loop, the first one
//! matching every line. The bound is the build's: three frames in a
//! release build, loose enough for a loaded machine, and a debug build's
//! multiple of that, which is still well below what a key cost before.
//! The bound holds for the median key; the slowest, usually the first,
//! which matches every line on cold caches, may take twice as long. A
//! GitHub runner (release 2, search-budget-on-runners) takes 2-4 times
//! as long as the development machine, the first key most.

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;

#[path = "../../../test-support/whole_file.rs"]
mod whole_file;

use in_turns::in_turns;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};
use whole_file::read_whole;

/// The bound on the median key typed into `/`, with all the view does
/// for it. The slowest key may take twice as long.
const BUDGET: Duration = if cfg!(debug_assertions) {
    Duration::from_millis(400)
} else {
    Duration::from_millis(50)
};

/// The lines of the document.
const LINES: usize = 50_000;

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

/// A markdown document of [`LINES`] lines (about 3.5 MiB): a heading
/// every 500 lines, and the lines between it a paragraph.
fn big_document(dir: &std::path::Path) -> std::path::PathBuf {
    let mut text = String::new();
    for i in 0..LINES {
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

#[test]
fn a_key_typed_into_the_search_prompt_of_a_large_document_stays_within_the_budget() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-keystroke-budget-")
        .tempdir()
        .unwrap();
    let path = big_document(tmp.path());
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    // A busy machine can make any one key slow: each round types the keys
    // into a new viewer, and the fastest of each key counts. Wall time: the
    // search runs on a thread of its own.
    let round = || typed(&path, build);
    let median_and_slowest = |times: &[Duration; 5]| {
        let mut times = *times;
        times.sort();
        (times[times.len() / 2], times[times.len() - 1])
    };
    let fastest = in_turns(1, round, |times| {
        let (median, slowest) = median_and_slowest(times);
        median < BUDGET && slowest < 2 * BUDGET
    });
    let (Ok(times) | Err(times)) = &fastest;
    let (median, slowest) = median_and_slowest(times);
    assert!(median < BUDGET, "{median:?} for the median key, {build}");
    assert!(
        slowest < 2 * BUDGET,
        "{slowest:?} for the slowest key, {build}"
    );
}

/// The time of each key of `linez` typed into the search prompt of a new
/// viewer on the document at `path`.
fn typed(path: &std::path::Path, build: &str) -> [Duration; 5] {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), SIZE);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    ok(&mut view, "keys.feed", json!({"keys": "/"}));
    // `l` matches every line, `line` too, `linez` none.
    ["l", "i", "n", "e", "z"].map(|key| {
        let started = Instant::now();
        ok(&mut view, "keys.feed", json!({"keys": key}));
        let elapsed = started.elapsed();
        println!(
            "/ key `{key}`: {} ms on {LINES} lines, {build}",
            elapsed.as_millis()
        );
        // The keys went into the search: `line` is on every line once.
        let wanted = match key {
            "e" => Some(LINES),
            "z" => Some(0),
            _ => None,
        };
        if let Some(wanted) = wanted {
            let found = ok(&mut view, "search.matches", json!({}));
            let matches = found["matches"].as_array().map_or(0, Vec::len);
            assert_eq!(matches, wanted, "after `{key}`");
        }
        elapsed
    })
}
