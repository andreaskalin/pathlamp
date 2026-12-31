//! The turn that takes in the parsed document of a file of 10 MB costs the
//! loop little beside reading the file (release 5,
//! large-file-parsed-beside-the-loop): the text is the one that is open, so
//! nothing looks through it for the places in it, and nothing goes through
//! all of the document.
//!
//! The bound is a ratio of two times of the same thread on the CPU, measured
//! in turns, so it holds on a slow or a loaded machine. A timing test, so its
//! file name ends in `_budget` and it runs alone in `cargo xtask ci`.

mod large_file_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::time::Duration;

use in_turns::in_turns;
use large_file_common::*;
use pathlamp_core::jobs::State;
use pathlamp_layout::Glyphs;
use pathlamp_text::TextStore;
use thread_time::thread_time;

const SIZE: usize = 10_000_000;

/// Times what reading the file and making a `TextStore` of it takes. The
/// slowest is markdown, a heading to 90 bytes: 2.5 to 7 times it in a release
/// build and 16 to 21 in a debug build, whose reading is optimised and whose
/// walks over the blocks are not. It was 58, and JSON 17, in a release build
/// while the outline was made on the loop and the text's document freed there
/// (2026-12-29).
const MOST: u32 = if cfg!(debug_assertions) { 40 } else { 12 };

/// The slowest turn from the opening of the gate until the document is
/// there.
///
/// A turn waits for the job too, which is no cost of the loop. Where the
/// system does not say what a thread had of the CPU (macOS, Windows), the
/// two cannot be told apart, and nothing is measured.
fn slowest_turn(name: &str, text: &str) {
    if !std::path::Path::new("/proc/thread-self/schedstat").exists() {
        println!("{name}: not measured, no clock of a thread's CPU time here");
        return;
    }
    let (_tmp, path) = project(name, text);
    let round = || {
        let (store, reading) = thread_time(|| {
            let bytes = std::fs::read(&path).unwrap();
            TextStore::from_bytes(&bytes)
        });
        drop(store);
        let (mut view, held) = held(&path, WIDE, Glyphs::Unicode);
        assert_eq!(jobs(&mut view, READ).len(), 1);
        held.reading.open();
        let mut slowest = Duration::ZERO;
        while jobs(&mut view, READ)
            .iter()
            .any(|(_, state)| *state == State::Running)
        {
            let (_, turn) = thread_time(|| view.turn().unwrap());
            slowest = slowest.max(turn);
        }
        assert_eq!(current(&mut view).1, 2);
        println!("{name}: read in {reading:?}, the slowest turn {slowest:?}");
        [reading, slowest]
    };
    in_turns(2, round, |&[reading, slowest]| slowest <= MOST * reading).unwrap_or_else(
        |[reading, slowest]| {
            panic!(
                "{name}: a turn of {slowest:?}, over {MOST} times {reading:?}, what reading takes"
            )
        },
    );
}

fn sized(text: &str) -> String {
    text.repeat(SIZE.div_ceil(text.len()))
}

#[test]
fn a_table_is_taken_in_within_the_budget() {
    slowest_turn("huge.csv", &sized(&csv()));
}

#[test]
fn markdown_is_taken_in_within_the_budget() {
    slowest_turn("huge.md", &sized(&markdown()));
}

#[test]
fn json_lines_are_taken_in_within_the_budget() {
    let line = format!(
        "{{\"id\":12345,\"label\":\"{}\",\"ok\":true}}\n",
        "some words ".repeat(20)
    );
    slowest_turn("huge.jsonl", &sized(&line));
}

#[test]
fn json_is_taken_in_within_the_budget() {
    let record = "  {\n    \"id\": 12345,\n    \"name\": \"some item\",\n    \"ok\": true\n  },\n";
    slowest_turn("huge.json", &format!("[\n{}  0\n]\n", sized(record)));
}
