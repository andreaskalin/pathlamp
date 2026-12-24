//! A pattern longer than every line of the text (a long paste into the
//! search prompt): found not to match without being compiled, which is
//! what costs, and with the answer that compiling it gives.

use std::time::{Duration, Instant};

use pathlamp_search::{Case, Matcher, Mode, Query, find};
use pathlamp_text::TextStore;

/// The most a paste puts into the prompt.
const PASTE: usize = 65_536;

fn text() -> TextStore {
    TextStore::from_bytes("a line with some words in it\n".repeat(5_000).as_bytes())
}

/// `bytes` bytes of prose that the text does not have.
fn prose(bytes: usize) -> String {
    "lorem ipsum dolor sit amet, "
        .chars()
        .cycle()
        .take(bytes)
        .collect()
}

fn plain(pattern: String) -> Query {
    Query {
        pattern,
        ..Query::default()
    }
}

/// The fastest of three searches that find nothing.
fn timed(text: &TextStore, pattern: String) -> Duration {
    let query = plain(pattern);
    (0..3)
        .map(|_| {
            let started = Instant::now();
            assert_eq!(find(text, &query), Ok(Vec::new()));
            started.elapsed()
        })
        .min()
        .expect("three runs")
}

/// The reference is a pattern as long with a line feed in it, which can
/// match across lines and so is compiled: the ratio is the same on a slow
/// machine. Compiled too, the pattern takes as long as the reference; not
/// compiled, about a fiftieth of it in a debug build, less in a release build.
#[test]
fn a_pattern_longer_than_every_line_costs_a_fifth_of_one_that_is_compiled_at_most() {
    let text = text();
    let compiled = timed(&text, format!("{}\n", prose(PASTE - 1)));
    let longer = timed(&text, prose(PASTE));
    println!("64 KiB of pattern: {longer:?}, compiled {compiled:?}");
    assert!(longer * 5 < compiled, "{longer:?}, compiled {compiled:?}");
}

/// Asserts that `find` answers as a matcher, which always compiles, and
/// returns whether that found something, nothing, or an error.
fn answer(text: &TextStore, query: &Query) -> Result<bool, ()> {
    let wanted = Matcher::new(query).map(|matcher| matcher.find(text));
    let start: String = query.pattern.chars().take(3).collect();
    assert!(
        find(text, query) == wanted,
        "{start:?}... of {} bytes, {:?} {:?}",
        query.pattern.len(),
        query.mode,
        query.case
    );
    wanted.map(|found| !found.is_empty()).map_err(|_| ())
}

/// The patterns are as long as a line, longer in bytes only, longer in
/// characters, or longer and matching all the same.
#[test]
fn a_long_pattern_finds_what_compiling_it_finds() {
    let line = "k".repeat(1_100);
    // The Kelvin sign, three bytes, is a `k` in another case.
    let kelvin = "\u{212a}".repeat(1_100);
    let texts = [
        kelvin.clone(),
        format!("{line}\n{line}\r\n{line}\r{line}"),
        "a short line\n".repeat(3),
    ];
    let patterns = [
        (line.clone(), 2),
        (kelvin.clone(), 2),
        (format!("{line}k"), 0),
        (format!("{line}\n"), 1),
        (format!("{line}\r"), 1),
        (format!("{line}\n{line}"), 1),
        (format!("{line}\r\n{line}"), 1),
        (format!("{line}\r{line}"), 1),
    ];
    let texts = texts.map(|text| TextStore::from_bytes(text.as_bytes()));
    for (pattern, matched) in patterns {
        let query = Query {
            pattern,
            case: Case::Insensitive,
            ..Query::default()
        };
        let found = texts.iter().filter(|text| answer(text, &query) == Ok(true));
        assert_eq!(found.count(), matched, "the premise");
    }
}

/// A regular expression can match less than its own length, or be no
/// regular expression.
#[test]
fn a_long_regular_expression_finds_what_compiling_it_finds() {
    let text = TextStore::from_bytes(b"a short line\n");
    let regex = |pattern: String| Query {
        pattern,
        mode: Mode::Regex,
        ..Query::default()
    };
    let choice = regex(format!("line{}", "|other".repeat(300)));
    assert_eq!(answer(&text, &choice), Ok(true));
    let unclosed = regex(format!("({}", "a".repeat(1_100)));
    assert_eq!(answer(&text, &unclosed), Err(()));
}

/// Letters that fold to one outside ASCII take the most room compiled (a
/// `k` and the Greek iota, per byte), and with many of them a pattern of a
/// paste's length is too large to compile: an error, however short the
/// lines are.
#[test]
fn a_long_pattern_too_large_to_compile_is_still_an_error() {
    let text = TextStore::from_bytes(b"a short line\n");
    for (letter, folding, bytes, wanted) in [
        ("k", PASTE / 4, PASTE, Ok(false)),
        ("\u{3b9}", PASTE / 4, PASTE, Ok(false)),
        ("k", PASTE, PASTE, Err(())),
        ("k", 0, 100_000, Ok(false)),
        ("k", 0, 150_000, Err(())),
    ] {
        let letters = letter.repeat(folding / letter.len());
        let query = plain(format!("{letters}{}", "a".repeat(bytes - folding)));
        assert_eq!(answer(&text, &query), wanted, "{letter} {folding} {bytes}");
    }
}
