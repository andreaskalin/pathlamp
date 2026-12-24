//! The positions of many matches in one long line cost what the line
//! does: about what the same text does in lines of some 100 bytes, which
//! has the same matches. Counted from the start of the line for each
//! match, they cost the square of its length.

use std::time::{Duration, Instant};

use pathlamp_search::{Matcher, Mode, Query};
use pathlamp_text::TextStore;

/// The most the long line may cost, in times the short lines. Measured on
/// positions counted on from the match before it would be about once.
const TIMES: u32 = 10;

/// 600 kB of `words` over and over, with a line end after about every
/// `line` bytes; `usize::MAX` for one line.
fn text(words: &str, line: usize) -> TextStore {
    let mut text = String::new();
    let mut length = 0;
    while text.len() < 600_000 {
        text.push_str(words);
        length += words.len();
        if length >= line {
            text.pop();
            text.push('\n');
            length = 0;
        }
    }
    TextStore::from_bytes(text.as_bytes())
}

/// The fastest of `runs` full lists, and how many matches it has.
fn fastest(matcher: &Matcher, text: &TextStore, runs: usize) -> (Duration, usize) {
    (0..runs)
        .map(|_| {
            let started = Instant::now();
            let found = matcher.find(text).len();
            (started.elapsed(), found)
        })
        .min()
        .expect("a run")
}

#[test]
fn the_matches_of_one_long_line_cost_what_those_of_short_lines_do() {
    // Letters of one byte, and of two, which a column counts as one.
    for (words, pattern) in [("the rest of the line ", "e"), ("räksmörgås är gott ", "ä")] {
        let matcher = Matcher::new(&Query {
            pattern: pattern.into(),
            mode: Mode::Plain,
            ..Query::default()
        })
        .unwrap();
        let (short, in_short) = fastest(&matcher, &text(words, 100), 3);
        let (long, in_long) = fastest(&matcher, &text(words, usize::MAX), 2);

        println!("{pattern}: {in_long} matches, one line {long:?}, short lines {short:?}");
        assert_eq!(in_long, in_short, "the premise");
        assert!(
            long < short * TIMES,
            "{pattern}: one line {long:?}, short lines {short:?}"
        );
    }
}

/// The guard of what costs little today: a match on each of many short
/// lines, against one run of the engine that only collects them.
#[test]
fn the_matches_of_many_lines_cost_little_more_than_finding_them() {
    let text = text("the rest of the line ", 100);
    let matcher = Matcher::new(&Query {
        pattern: "e".into(),
        ..Query::default()
    })
    .unwrap();
    let engine = regex::RegexBuilder::new("e")
        .case_insensitive(true)
        .build()
        .unwrap();
    let (search, found) = fastest(&matcher, &text, 3);
    let run = (0..3)
        .map(|_| {
            let started = Instant::now();
            let spans: Vec<_> = engine.find_iter(text.text()).map(|m| m.range()).collect();
            assert_eq!(spans.len(), found);
            started.elapsed()
        })
        .min()
        .expect("three runs");

    println!("{found} matches: {search:?}, one run {run:?}");
    assert!(search < run * 20, "{search:?}, one run {run:?}");
}
