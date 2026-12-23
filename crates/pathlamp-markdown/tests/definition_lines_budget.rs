//! Parsing a paragraph of many link reference definitions followed by many
//! lines costs time in proportion to its length (release 2,
//! places-after-definition): four times of both take at most eight times
//! as long.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! in `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

use pathlamp_markdown::parse;
use pathlamp_text::TextStore;
use std::fmt::Write;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Held by every test, so that the tests of the binary do not load each
/// other's times.
static TIMING: Mutex<()> = Mutex::new(());

/// `count` definitions and as many lines, each line behind `prefix`.
fn paragraph(prefix: &str, count: usize) -> String {
    let mut md = String::new();
    for i in 0..count {
        writeln!(md, "{prefix}[r{i}]: /u").unwrap();
    }
    for _ in 0..count {
        writeln!(md, "{prefix}*a* [r0] b").unwrap();
    }
    md
}

/// The time one parse of `md` takes.
fn time(md: &str) -> Duration {
    let store = TextStore::from_bytes(md.as_bytes());
    let started = Instant::now();
    let doc = parse("t.md", store);
    let took = started.elapsed();
    assert_eq!(doc.blocks.len(), 1);
    took
}

fn proportional(prefix: &str) {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    let short = paragraph(prefix, 1_000);
    let long = paragraph(prefix, 4_000);
    let best = (0..5).map(|_| time(&short)).min().unwrap();
    let bound = best * 8;
    let mut tries = Vec::new();
    for _ in 0..3 {
        let took = time(&long);
        tries.push(took);
        if took <= bound {
            return;
        }
    }
    panic!("1000 took {best:?}, 4000 took {tries:?} (bound {bound:?})");
}

#[test]
fn definitions_and_lines_of_a_paragraph() {
    proportional("");
}

#[test]
fn definitions_and_lines_of_a_quote() {
    proportional("> ");
}
