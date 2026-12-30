//! Opening a file of 10 MB costs the loop what reading it costs, not what
//! parsing it does (release 5, large-file-parsed-beside-the-loop).
//!
//! The bound is a ratio of two times of the same thread on the CPU, measured
//! in turns, so it holds on a slow or a loaded machine. A timing test, so its
//! file name ends in `_budget` and it runs alone in `cargo xtask ci`.

mod large_file_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use large_file_common::*;
use pathlamp_text::TextStore;
use thread_time::thread_time;

const SIZE: usize = 10_000_000;

/// Times what reading the file and making a `TextStore` of it takes. The
/// story's bound is that of a release build; a debug build has the text
/// crate optimised and not the one that makes the blocks of the lines.
const MOST: u32 = if cfg!(debug_assertions) { 15 } else { 6 };

#[test]
fn opening_10_mb_of_csv_costs_little_more_than_reading_it() {
    let project = Project::new();
    let rows = csv();
    let text = rows.repeat(SIZE.div_ceil(rows.len()));
    let path = project.file("huge.csv", &text);
    drop(text);
    let round = || {
        let (store, reading) = thread_time(|| {
            let bytes = std::fs::read(&path).unwrap();
            TextStore::from_bytes(&bytes)
        });
        drop(store);
        // Held: the worker takes no time of the machine's from the loop.
        let mut reader = Reader::held();
        let (_, opening) = thread_time(|| reader.open(&path));
        println!("read in {reading:?}, opened in {opening:?}");
        [reading, opening]
    };
    in_turns(2, round, |&[reading, opening]| opening <= MOST * reading).unwrap_or_else(
        |[reading, opening]| {
            panic!("opened in {opening:?}, over {MOST} times {reading:?}, what reading takes")
        },
    );
}
