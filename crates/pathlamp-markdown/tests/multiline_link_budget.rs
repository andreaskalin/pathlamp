//! Parsing links whose closing part spans lines costs time in proportion
//! to the length (release 2, places-after-multiline-link): four times as
//! much takes at most eight times as long.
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

/// The time one parse of `md` takes, which has links.
fn time(md: &str) -> Duration {
    let store = TextStore::from_bytes(md.as_bytes());
    let started = Instant::now();
    let doc = parse("t.md", store);
    let took = started.elapsed();
    assert!(doc.links().next().is_some());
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
fn many_links_in_one_paragraph() {
    proportional(1_000, |count| "> x [a](\n> u) *b* c\n".repeat(count));
}

#[test]
fn many_links_on_one_long_line_of_content() {
    proportional(1_000, |count| {
        format!("x {}", "[a](\nu) *b* `c` [d](v\n) e ".repeat(count))
    });
}

#[test]
fn many_links_with_long_titles() {
    proportional(100, |count| {
        format!("[a](u \"{}\") *b*\n", "t )\n".repeat(20)).repeat(count)
    });
}

#[test]
fn a_very_long_title_over_many_lines() {
    proportional(5_000, |count| {
        format!("[a](u \"{}\") *b* c\n", "t )\n".repeat(count))
    });
}
