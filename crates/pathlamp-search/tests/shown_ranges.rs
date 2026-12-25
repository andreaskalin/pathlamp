//! `Matcher::overlapping_any`: the matches in several byte ranges of a
//! text, as the full list has them, with each line gone through once. And
//! `Matcher::first_starting_in`: the first match that starts in one.

use std::ops::Range;

use pathlamp_search::{Matcher, Mode, Query};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn regex(pattern: &str) -> Matcher {
    Matcher::new(&Query {
        pattern: pattern.into(),
        mode: Mode::Regex,
        ..Query::default()
    })
    .unwrap_or_else(|e| panic!("{pattern}: {e}"))
}

/// The offsets of the matches of `pattern` in `ranges` of `source`, and how
/// often the search asked whether to go on.
fn found(source: &str, pattern: &str, ranges: &[Range<usize>]) -> (Vec<Range<usize>>, usize) {
    let text = TextStore::from_bytes(source.as_bytes());
    let mut asked = 0;
    let found = regex(pattern).overlapping_any(&text, ranges, || {
        asked += 1;
        true
    });
    let offsets = found.unwrap().into_iter();
    let offsets = offsets.map(|r| r.start.offset..r.end.offset);
    (offsets.collect(), asked)
}

#[test]
fn a_match_in_two_ranges_is_given_once() {
    let (matches, _) = found("xx abcdef yy", "[a-f]+|y", &[4..5, 6..7, 8..11]);
    assert_eq!(matches, [3..9, 10..11]);
}

#[test]
fn a_line_is_gone_through_once_for_all_its_ranges() {
    let source = format!("{}\nb\n", "a".repeat(10_000));
    let ranges: Vec<_> = (0..10).map(|i| i * 900..i * 900 + 2).collect();

    let (matches, asked) = found(&source, ".", &ranges);

    assert_eq!(matches.len(), 20);
    // Up to the first match after the last range, and not on from there.
    assert_eq!(asked, 8_103);
}

#[test]
fn the_lines_between_two_ranges_are_not_looked_in() {
    let source = "aaaa\n".repeat(10_000);

    let (matches, asked) = found(&source, "a", &[1..2, 49_990..49_992]);

    assert_eq!(matches, [1..2, 49_990..49_991, 49_991..49_992]);
    assert!(asked < 10, "asked {asked} times");
}

/// Where the first match of `pattern` that starts in `range` of `source` is,
/// and how often the search asked whether to go on.
fn first(source: &str, pattern: &str, range: Range<usize>) -> (Option<Range<usize>>, usize) {
    let text = TextStore::from_bytes(source.as_bytes());
    let mut asked = 0;
    let found = regex(pattern).first_starting_in(&text, range, || {
        asked += 1;
        true
    });
    let offsets = found.unwrap().map(|r| r.start.offset..r.end.offset);
    (offsets, asked)
}

#[test]
fn the_first_match_that_starts_in_a_range_ends_the_search() {
    let source = format!("aab {}\nb\n", "a".repeat(10_000));

    assert_eq!(first(&source, "a", 1..9_000), (Some(1..2), 2));
    assert_eq!(
        first(&source, "b", 3..9_000),
        (None, 2),
        "the rest of the line"
    );
    // It holds the start of the range, and the next match ends the search.
    assert_eq!(first(&source, "aab|a", 1..4), (None, 2));
}

/// Texts of every line end, with letters of one, two and four bytes.
fn texts() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "a", "a", "b", "ab", " ", "é", "😀", "\n", "\r\n", "\r",
    ]);
    prop::collection::vec(piece, 0..40).prop_map(|pieces| pieces.concat())
}

const PATTERNS: [&str; 14] = [
    "", "a+", ".", "^a", "b$", "^.*$", r"\s+", "[^a]+", r"\bab\b", "zzz", r"a\nb", r"\n", "(?s).+",
    r"ab|b\n",
];

proptest! {
    /// Ranges in order that share no byte: empty ones, ones that touch and
    /// ones past the end too.
    #[test]
    fn the_matches_are_those_of_the_full_list_that_have_to_do_with_a_range(
        source in texts(),
        pattern in prop::sample::select(PATTERNS.to_vec()),
        ends in prop::collection::vec(0..130_usize, 0..10),
    ) {
        let mut ends = ends;
        ends.sort_unstable();
        let ranges: Vec<_> = ends.as_chunks().0.iter().map(|&[start, end]| start..end).collect();
        let text = TextStore::from_bytes(source.as_bytes());
        let shown = |m: &Range<usize>| {
            ranges.iter().any(|range| {
                if m.is_empty() {
                    range.contains(&m.start) || range == m
                } else {
                    m.start < range.end && m.end > range.start
                }
            })
        };
        let all = regex(pattern).find(&text).into_iter();
        let expected: Vec<_> = all
            .map(|r| r.start.offset..r.end.offset)
            .filter(shown)
            .collect();

        prop_assert_eq!(found(&source, pattern, &ranges).0, expected);
    }

    #[test]
    fn the_first_match_that_starts_in_a_range_is_that_of_the_full_list(
        source in texts(),
        pattern in prop::sample::select(PATTERNS.to_vec()),
        a in 0..130_usize,
        b in 0..130_usize,
    ) {
        let range = a.min(b)..a.max(b);
        let text = TextStore::from_bytes(source.as_bytes());
        let mut all = regex(pattern).find(&text).into_iter();
        let expected = all
            .find(|r| range.contains(&r.start.offset))
            .map(|r| r.start.offset..r.end.offset);

        prop_assert_eq!(first(&source, pattern, range).0, expected);
    }
}
