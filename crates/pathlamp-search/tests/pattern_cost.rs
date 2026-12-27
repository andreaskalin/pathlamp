//! Keeping a match within its line costs little: an ordinary pattern on
//! a large text takes no more than about twice what compiling it and
//! running it over the whole text takes, which is what the search did
//! before. The reference is that, by the `regex` crate itself, so the
//! bound holds on any machine and in any build. Both are measured by the
//! time of this thread on the CPU, which does all of the work, so that other
//! programs do not count.

#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

use std::time::Duration;

use pathlamp_search::{Mode, Query, find};
use pathlamp_text::TextStore;
use thread_time::thread_time;

/// The most the search may cost, in halves of the reference: twice, and
/// a half for the noise.
const HALVES: u32 = 5;

/// 100 000 lines, about 4 MB, a match on every thousandth.
fn text() -> TextStore {
    let mut text = String::new();
    for i in 0..100_000 {
        if i % 1000 == 0 {
            text.push_str("    let needle_id = \"value\";\n");
        } else {
            text.push_str("    let other = call(a, b, c) + 1;\n");
        }
    }
    TextStore::from_bytes(text.as_bytes())
}

/// The fastest of three runs, each finding `matches` matches.
fn fastest(matches: usize, mut run: impl FnMut() -> usize) -> Duration {
    (0..3)
        .map(|_| {
            let (found, took) = thread_time(&mut run);
            assert_eq!(found, matches);
            took
        })
        .min()
        .expect("three runs")
}

#[test]
fn an_ordinary_pattern_costs_at_most_about_twice_one_run_over_the_text() {
    let text = text();
    // A literal, a word, and classes that could reach over a line.
    for pattern in [
        "needle",
        r"needle_\w+",
        r"\s+needle",
        r#"needle[^"]*"[^"]*""#,
    ] {
        let reference = fastest(100, || {
            regex::RegexBuilder::new(pattern)
                .case_insensitive(true)
                .multi_line(true)
                .build()
                .unwrap()
                .find_iter(text.text())
                // Every match with its start, as a search needs it: the
                // iterator's own `count` looks only for the ends.
                .filter(|found| !found.is_empty())
                .count()
        });
        let query = Query {
            pattern: pattern.into(),
            mode: Mode::Regex,
            ..Query::default()
        };

        let search = fastest(100, || find(&text, &query).unwrap().len());

        println!("{pattern}: {search:?}, one run {reference:?}");
        assert!(
            search * 2 < reference * HALVES,
            "{pattern}: {search:?}, one run {reference:?}"
        );
    }
}
