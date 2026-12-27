//! Parsing and laying out lines of very many marks costs time in proportion to
//! the text, also where the window is narrower than what the blocks around the
//! text would draw (`nesting_room.rs`).
//!
//! No wall-clock limit: a text four times as long as another takes at most
//! eight times as long. In proportion it takes four times, with the square of
//! the length sixteen. And the same line takes at most four times as long as
//! the same number of bytes of words within 6 quotes: a cost that is in proportion
//! but very much larger, a row for every character, shows there.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone in
//! `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

mod common;
#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use common::doc;
use in_turns::in_turns;
use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use thread_time::thread_time;

/// Held by every test, so that the tests of the binary do not load each
/// other's times.
static TIMING: Mutex<()> = Mutex::new(());

const UNITS: [&str; 5] = ["> - ", "- ", "1. ", ">- 1. ", ">"];

/// The time that parsing `md` and laying it out at `width` takes.
fn time(md: &str, width: usize) -> Duration {
    let options = LayoutOptions::default();
    let (laid, took) = thread_time(|| layout(&doc(md), width, &options, Glyphs::Unicode));
    assert!(!laid.lines.is_empty());
    took
}

fn line(unit: &str, bytes: usize) -> String {
    format!("{}a\n", unit.repeat(bytes / unit.len()))
}

/// `long` takes at most `bound` times as long as `short`.
#[track_caller]
fn assert_within(bound: u32, short: &str, long: &str, width: usize, what: &str) {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    let fastest = in_turns(
        3,
        || [time(short, width), time(long, width)],
        |&[short, long]| long <= short * bound,
    );
    let (Ok([took_short, took_long]) | Err([took_short, took_long])) = fastest;
    let said = format!("{what} at {width}: {took_long:?}, bound {bound} times {took_short:?}");
    println!("{said}");
    assert!(fastest.is_ok(), "{said}");
}

#[test]
fn four_times_the_line_takes_no_more_than_eight_times_as_long() {
    for unit in UNITS {
        for width in [20, 80] {
            let (short, long) = (line(unit, 8_000), line(unit, 32_000));
            assert_within(8, &short, &long, width, unit);
        }
    }
}

#[test]
fn a_line_of_marks_takes_little_more_than_words_in_a_few_quotes() {
    for unit in UNITS {
        for width in [20, 30, 80] {
            let words = "> ".repeat(6) + &"abcd ".repeat(16_000 / 5) + "\n";
            assert_within(4, &words, &line(unit, 16_000), width, unit);
        }
    }
}
