//! Reading a file of 10 MB again costs the loop what reading it costs, not
//! what parsing it does (release 5, large-file-read-again), as opening it
//! does (`large_file_budget.rs`).
//!
//! The bound is a ratio of two times of the same thread on the CPU, measured
//! in turns, so it holds on a slow or a loaded machine. A timing test, so its
//! file name ends in `_budget` and it runs alone in `cargo xtask ci`.

mod large_again_common;

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use large_again_common::*;
use pathlamp_text::TextStore;
use serde_json::json;
use thread_time::thread_time;

const SIZE: usize = 10_000_000;

/// Times what reading the file and making a `TextStore` of it takes: the
/// bound of the opening, whose first document is made there as well.
const MOST: u32 = if cfg!(debug_assertions) { 15 } else { 6 };

#[test]
fn reloading_10_mb_of_csv_costs_little_more_than_reading_it() {
    let rows = csv();
    let text = rows.repeat(SIZE.div_ceil(rows.len()));
    let (project, path, mut reader) = reading_again("huge.csv", &text);
    project.file("huge.csv", &format!("{text}last,row,x,1,y\n"));
    drop(text);
    let round = || {
        let (store, reading) = thread_time(|| {
            let bytes = std::fs::read(&path).unwrap();
            TextStore::from_bytes(&bytes)
        });
        drop(store);
        let reload = json!({ "path": path });
        // Held: the worker takes no time of the machine's from the loop.
        let (answer, reloading) = thread_time(|| reader.call("doc.reload", reload));
        println!("read in {reading:?}, reloaded in {reloading:?}");
        // The next round's is the first of its job again.
        if let Some(job) = answer["job"].as_str() {
            reader.call("job.cancel", json!({ "job": job }));
        }
        [reading, reloading]
    };
    in_turns(2, round, |&[reading, reloading]| {
        reloading <= MOST * reading
    })
    .unwrap_or_else(|[reading, reloading]| {
        panic!("reloaded in {reloading:?}, over {MOST} times {reading:?}, what reading takes")
    });
}
