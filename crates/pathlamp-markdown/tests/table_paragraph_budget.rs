//! Parsing paragraphs above tables, and tags written over two lines,
//! costs time in proportion to the length (release 2,
//! places-above-crlf-table): four times as much takes at most eight
//! times as long.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! in `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

use pathlamp_markdown::parse;
use pathlamp_text::TextStore;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Held by every test, so that the tests of the binary do not load each
/// other's times.
static TIMING: Mutex<()> = Mutex::new(());

/// The time one parse of `md` takes.
fn time(md: &str) -> Duration {
    let store = TextStore::from_bytes(md.as_bytes());
    let started = Instant::now();
    let doc = parse("t.md", store);
    let took = started.elapsed();
    assert!(!doc.blocks.is_empty());
    took
}

/// `document(4 * count)` takes at most eight times `document(count)`.
fn proportional(count: usize, document: impl Fn(usize) -> String) {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    let short = document(count);
    let long = document(4 * count);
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
    panic!("{count} took {best:?}, four times {tries:?} (bound {bound:?})");
}

#[test]
fn many_paragraphs_above_tables() {
    proportional(500, |count| {
        "> *a* b\r\n> | c |\r\n> |---|\r\n\r\n".repeat(count)
    });
}

#[test]
fn a_long_paragraph_above_a_table() {
    proportional(2_000, |count| {
        format!("{}| c |\r\n|---|\r\n", "*a* b\r\n".repeat(count))
    });
}

#[test]
fn many_tags_over_two_lines() {
    proportional(1_000, |count| {
        format!("> x\r\n{}", "> y <a\r\nb> *c*\r\n".repeat(count))
    });
}

#[test]
fn many_escaped_pipes_on_one_line_above_a_table() {
    proportional(2_000, |count| {
        format!("{}\n| c |\n|---|\n", r"a \| *b* `c\|d` ".repeat(count))
    });
}

#[test]
fn many_lines_with_escaped_pipes_above_a_table() {
    proportional(2_000, |count| {
        format!("{}| c |\n|---|\n", "a \\| *b*\n".repeat(count))
    });
}
