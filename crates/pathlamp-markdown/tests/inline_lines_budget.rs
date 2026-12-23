//! Parsing a paragraph of many lines full of markup costs time in
//! proportion to its length (release 2, inline-markup-quadratic): four
//! times the lines take at most eight times as long.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! in `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

use pathlamp_markdown::parse;
use pathlamp_text::TextStore;
use std::time::{Duration, Instant};

/// The time one parse of a paragraph of `lines` short lines takes.
fn time(lines: usize) -> Duration {
    let md = "*a* b\n".repeat(lines);
    let store = TextStore::from_bytes(md.as_bytes());
    let started = Instant::now();
    let doc = parse("t.md", store);
    let took = started.elapsed();
    assert_eq!(doc.blocks.len(), 1);
    took
}

#[test]
fn a_paragraph_of_many_lines() {
    let best = (0..5).map(|_| time(4_000)).min().unwrap();
    let bound = best * 8;
    let mut tries = Vec::new();
    for _ in 0..3 {
        let took = time(16_000);
        tries.push(took);
        if took <= bound {
            return;
        }
    }
    panic!("4000 lines took {best:?}, 16000 lines took {tries:?} (bound {bound:?})");
}
