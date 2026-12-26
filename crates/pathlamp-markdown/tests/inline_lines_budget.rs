//! Parsing a paragraph of many lines full of markup costs time in
//! proportion to its length (release 2, inline-markup-quadratic): four
//! times the lines take at most eight times as long.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! in `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use pathlamp_markdown::parse;
use pathlamp_text::TextStore;
use std::time::Duration;
use thread_time::thread_time;

/// The time one parse of a paragraph of `lines` short lines takes.
fn time(lines: usize) -> Duration {
    let md = "*a* b\n".repeat(lines);
    let store = TextStore::from_bytes(md.as_bytes());
    let (doc, took) = thread_time(|| parse("t.md", store));
    assert_eq!(doc.blocks.len(), 1);
    took
}

#[test]
fn a_paragraph_of_many_lines() {
    in_turns(
        3,
        || [time(4_000), time(16_000)],
        |&[short, long]| long <= short * 8,
    )
    .unwrap_or_else(|[short, long]| panic!("4000 lines took {short:?}, 16000 lines took {long:?}"));
}
