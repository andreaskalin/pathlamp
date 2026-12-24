//! A match near where the search starts, and the matches of the first
//! rows, cost little beside the full list of a large text: the rest of it
//! is not searched.

use std::time::{Duration, Instant};

use pathlamp_search::{Direction, Matcher, Mode, Query};
use pathlamp_text::TextStore;

/// The fastest of three runs.
fn fastest(mut run: impl FnMut()) -> Duration {
    (0..3)
        .map(|_| {
            let started = Instant::now();
            run();
            started.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
fn what_is_near_the_start_is_found_without_the_full_list() {
    let text = TextStore::from_bytes(
        "    let other = call(a, b, c) + 1;\n"
            .repeat(100_000)
            .as_bytes(),
    );
    // Within a line, and across lines.
    for pattern in ["call", r"1;\n\s+let"] {
        let matcher = Matcher::new(&Query {
            pattern: pattern.into(),
            mode: Mode::Regex,
            ..Query::default()
        })
        .unwrap();
        let full = fastest(|| assert!(matcher.find(&text).len() > 99_000));
        let step = fastest(|| {
            let reached = matcher.step(&text, 0, Direction::Forward, 3, || true);
            assert!(reached.is_ok_and(|found| found.is_some()));
        });
        let shown = fastest(|| {
            let found = matcher.overlapping(&text, 0, 2_000, || true);
            assert!(found.is_ok_and(|found| found.len() > 50));
        });

        println!("{pattern}: step {step:?}, shown {shown:?}, all {full:?}");
        assert!(step * 10 < full, "{pattern}: step {step:?}, all {full:?}");
        assert!(
            shown * 10 < full,
            "{pattern}: shown {shown:?}, all {full:?}"
        );
    }
}
