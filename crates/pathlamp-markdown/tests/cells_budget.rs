//! Parsing tables whose rows start elsewhere than the header costs time
//! in proportion to the length (release 2, cells-without-leading-pipe):
//! four times as much takes at most eight times as long.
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
fn many_rows_that_start_elsewhere_than_the_header() {
    proportional(2_000, |count| {
        format!(
            "h | i\n--|--\n{}",
            "  *a* \\| 日 *b* | [c](u)\n".repeat(count)
        )
    });
}

#[test]
fn many_tables_after_a_byte_order_mark_and_in_quotes() {
    proportional(500, |count| {
        format!(
            "\u{feff}{}",
            "> h | i\n> --|--\n>*a* b | *c*\n\n".repeat(count)
        )
    });
}

#[test]
fn a_long_row_that_starts_elsewhere_than_the_header() {
    // As many cells as the header has: one long line each.
    proportional(2_000, |count| {
        let header = "h|".repeat(count);
        let delimiter = "-|".repeat(count);
        let row = "*a* \\| b|".repeat(count);
        format!("{header}\n{delimiter}\n   {row}\n")
    });
}
