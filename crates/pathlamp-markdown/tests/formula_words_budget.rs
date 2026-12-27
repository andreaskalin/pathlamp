//! One long word with the start of an address in it many times, none of which
//! is one, is read for formulas in time in proportion to its length (markdown
//! 6, formulas-in-the-model): the end of the word is not looked for again at
//! each.
//!
//! No wall-clock limit: eight times the length takes at most sixteen times as
//! long, and thirty-two were it in proportion to the square, as reading the
//! word is only a part of it. The best of several rounds in turns counts.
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

/// The time one parse of `unit` takes, repeated to `len` bytes before a price.
fn time(unit: &str, len: usize) -> Duration {
    let md = format!("$5 {} $6", unit.repeat(len / unit.len()));
    let store = TextStore::from_bytes(md.as_bytes());
    let (doc, took) = thread_time(|| parse("t.md", store));
    assert!(!doc.blocks.is_empty());
    took
}

#[test]
fn one_word_of_addresses_that_are_none() {
    for unit in ["*www.", "*www.$", "(http://a_b_c"] {
        const LONG: usize = 64 * 1024;
        let fastest = in_turns(
            3,
            || [time(unit, LONG / 8), time(unit, LONG)],
            |&[short, long]| long <= short * 16,
        );
        let (Ok([short, long]) | Err([short, long])) = fastest;
        let took = format!("{unit:?}: an eighth took {short:?}, all of it {long:?}");
        assert!(fastest.is_ok(), "{took} (bound 16 times)");
        println!("{took}");
    }
}
