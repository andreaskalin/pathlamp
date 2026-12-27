//! Parsing lines of very many container marks, and lines behind them, costs
//! time in proportion to the length of the text. The limit that sees to it
//! is in `nesting_limit.rs`.
//!
//! No wall-clock limit: a ratio of two times. A text four times as long as
//! another takes at most eight times as long: in proportion it takes four
//! times, with the square of the length sixteen. Where the depth grows with
//! the root of the length only, a text of sixteen times the length takes at
//! most 32 times as long.
//!
//! `took_more` is what took more than that before there was a limit: comrak
//! looks from each `>` over all the `>` after it for an alert, and goes over
//! everything in a list once for each list around it. `took_no_more` did not,
//! and is not to.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone in
//! `cargo xtask ci` (`docs/execution-guide.md`, "Budgets").

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use in_turns::in_turns;
use pathlamp_markdown::parse;
use pathlamp_text::TextStore;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use thread_time::thread_time;

/// Held by every test, so that the tests of the binary do not load each
/// other's times.
static TIMING: Mutex<()> = Mutex::new(());

/// The time one parse of `md` takes.
fn time(md: &str) -> Duration {
    let store = TextStore::from_bytes(md.as_bytes());
    let (doc, took) = thread_time(|| parse("t.md", store));
    assert!(!doc.blocks.is_empty());
    took
}

/// `document(factor * bytes)` takes at most `2 * factor` times as long as
/// `document(bytes)`, the fastest of each measured in turns.
#[track_caller]
fn in_proportion(factor: usize, bytes: usize, document: impl Fn(usize) -> String) {
    let _timing = TIMING.lock().unwrap_or_else(PoisonError::into_inner);
    let (short, long) = (document(bytes), document(factor * bytes));
    let bound = u32::try_from(2 * factor).unwrap();
    let fastest = in_turns(
        3,
        || [time(&short), time(&long)],
        |&[short, long]| long <= short * bound,
    );
    let ([took_short, took_long], holds) = match fastest {
        Ok(times) => (times, true),
        Err(times) => (times, false),
    };
    let measured = format!(
        "{} bytes took {took_short:?}, {} bytes took {took_long:?} (bound {bound} times)",
        short.len(),
        long.len()
    );
    println!("{measured}");
    assert!(holds, "{measured}");
}

/// One line of about `bytes` bytes: `unit` over and over, and a word.
fn line_of(unit: &str) -> impl Fn(usize) -> String {
    move |bytes| format!("{}a\n", unit.repeat(bytes / unit.len()))
}

/// Half a line of `unit`, and half lines that are `line`.
fn before_lines(unit: &str, line: &str) -> impl Fn(usize) -> String {
    let first = line_of(unit);
    move |bytes| first(bytes / 2) + &line.repeat(bytes / 2 / line.len())
}

/// A list that has `levels` levels more on each line, indented by `step` more,
/// until half of `bytes`; and lazy lines after it.
fn steps_before_lazy_lines(levels: usize, step: &str) -> impl Fn(usize) -> String {
    move |bytes| {
        let mut md = String::new();
        let mut indent = String::new();
        while md.len() < bytes / 2 {
            md += &format!("{indent}{}a\n", "- ".repeat(levels));
            indent += step;
        }
        md + &"b\n".repeat(bytes / 4)
    }
}

mod took_more {
    use super::*;

    #[test]
    fn a_line_of_quote_marks() {
        in_proportion(4, 3_000, line_of(">"));
    }

    #[test]
    fn a_line_of_quote_marks_alone() {
        in_proportion(4, 3_000, |bytes| ">".repeat(bytes));
    }

    #[test]
    fn a_line_of_quote_marks_in_an_item() {
        in_proportion(4, 3_000, |bytes| format!("- {}a\n", ">".repeat(bytes)));
    }

    #[test]
    fn a_line_of_quote_marks_before_an_alert() {
        in_proportion(4, 3_000, |bytes| format!("{} [!NOTE]\n", ">".repeat(bytes)));
    }

    /// The same number of lines, each four times as long.
    #[test]
    fn many_items_with_a_line_of_quote_marks() {
        in_proportion(4, 30_000, |bytes| {
            format!("- {}a\n", ">".repeat(bytes / 10)).repeat(10)
        });
    }

    #[test]
    fn lazy_lines_in_a_list_of_many_levels() {
        in_proportion(16, 8_000, steps_before_lazy_lines(49, &" ".repeat(98)));
    }

    #[test]
    fn lazy_lines_in_a_list_indented_with_tabs() {
        in_proportion(16, 8_000, steps_before_lazy_lines(2, "\t"));
    }
}

mod took_no_more {
    use super::*;

    #[test]
    fn a_line_of_marks_with_blanks() {
        for unit in ["> ", ">\t", "- ", "-\t", "+ ", "1. ", "[^a]: "] {
            in_proportion(4, 16_000, line_of(unit));
        }
    }

    #[test]
    fn a_line_of_mixed_marks() {
        for unit in ["> - ", "- > ", "> - 1. ", "* - + ", "> [^a]: "] {
            in_proportion(4, 16_000, line_of(unit));
        }
    }

    #[test]
    fn a_long_thematic_break() {
        in_proportion(4, 64_000, |bytes| "- ".repeat(bytes / 2));
    }

    /// Paragraphs, each behind the same marks.
    #[test]
    fn marks_on_every_line_of_a_long_file() {
        for marks in [1, 10, 100, 1_000, 5_000] {
            let line = format!("{}a\n\n", "> ".repeat(marks));
            in_proportion(4, 50_000, |bytes| line.repeat(bytes / line.len()));
        }
    }

    #[test]
    fn lazy_lines_after_a_deep_quote() {
        in_proportion(4, 16_000, before_lines("> ", "b\n"));
    }

    #[test]
    fn blank_lines_after_a_deep_list() {
        in_proportion(4, 16_000, before_lines("- ", "\n"));
        in_proportion(4, 16_000, before_lines("> - ", "\n"));
    }

    #[test]
    fn a_list_with_a_level_more_on_each_line() {
        in_proportion(16, 8_000, |bytes| {
            let mut md = String::new();
            let mut indent = 0;
            while md.len() < bytes {
                md += &format!("{:indent$}- a\n", "");
                indent += 2;
            }
            md
        });
    }
}
