//! A match of no character counts on an empty line, and there only, as in
//! `less` and vim (release 2, search-finds-empty-lines): `^$` finds the
//! empty lines. The match is the place where the line starts. An empty
//! line has nothing before its LF, CRLF or lone CR; what follows the last
//! line end of a text is no line.
//!
//! The answers are held against a model of its own, which splits the text
//! into lines itself.

use pathlamp_search::{
    Case, Direction, Matcher, Mode, Query, Reached, first_from, matching_lines, overlapping, step,
};
use pathlamp_text::{Range, TextStore};
use proptest::prelude::*;

const DIRECTIONS: [Direction; 2] = [Direction::Forward, Direction::Backward];

/// Patterns that can match no character, each with what the model knows.
#[derive(Debug, Clone, Copy)]
enum Pattern {
    /// `^$`, `^` and `$`: nothing but the empty lines.
    Bare(&'static str),
    /// `x*`: the runs of `x` too.
    Run,
    /// `^\s*$`: the lines of blanks too.
    Blank,
    /// `^$|foo`: every `foo` too.
    OrFoo,
    /// `foo\n|^$`: every `foo` that a LF follows too, with that LF.
    FooEndOrEmpty,
}

const PATTERNS: [Pattern; 7] = [
    Pattern::Bare("^$"),
    Pattern::Bare("^"),
    Pattern::Bare("$"),
    Pattern::Run,
    Pattern::Blank,
    Pattern::OrFoo,
    Pattern::FooEndOrEmpty,
];

impl Pattern {
    fn typed(self) -> &'static str {
        match self {
            Pattern::Bare(typed) => typed,
            Pattern::Run => "x*",
            Pattern::Blank => r"^\s*$",
            Pattern::OrFoo => "^$|foo",
            Pattern::FooEndOrEmpty => r"foo\n|^$",
        }
    }

    fn query(self) -> Query {
        regex(self.typed())
    }

    /// The matches in the line `content`, which ends with `end`, as byte
    /// offsets within the line. The line has text.
    fn in_line(self, content: &str, end: &str) -> Vec<(usize, usize)> {
        // All three have no upper-case letter, so case is ignored.
        let folded = content.to_ascii_lowercase();
        let foos = || folded.match_indices("foo").map(|(at, _)| (at, at + 3));
        match self {
            Pattern::Bare(_) => Vec::new(),
            Pattern::Run => {
                let mut runs: Vec<(usize, usize)> = Vec::new();
                for (at, _) in folded.match_indices('x') {
                    match runs.last_mut() {
                        Some(run) if run.1 == at => run.1 += 1,
                        _ => runs.push((at, at + 1)),
                    }
                }
                runs
            }
            Pattern::Blank => {
                let blank = content.chars().all(char::is_whitespace);
                blank.then_some((0, content.len())).into_iter().collect()
            }
            Pattern::OrFoo => foos().collect(),
            Pattern::FooEndOrEmpty => {
                let at_end = folded.ends_with("foo") && end == "\n";
                let found = (content.len().saturating_sub(3), content.len() + 1);
                at_end.then_some(found).into_iter().collect()
            }
        }
    }

    /// Every match in `text`, as byte offsets, in order.
    fn model(self, text: &str) -> Vec<(usize, usize)> {
        lines(text)
            .into_iter()
            .flat_map(|(start, content, end)| {
                if content.is_empty() {
                    vec![(start, start)]
                } else {
                    let found = self.in_line(content, end).into_iter();
                    found.map(|(a, b)| (start + a, start + b)).collect()
                }
            })
            .collect()
    }
}

/// The lines of `text`: where each starts, what it holds and its end.
fn lines(text: &str) -> Vec<(usize, &str, &str)> {
    let mut lines = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let rest = &text[start..];
        let len = rest.find(['\n', '\r']).unwrap_or(rest.len());
        let after = &rest[len..];
        let end = if after.starts_with("\r\n") {
            2
        } else {
            usize::from(!after.is_empty())
        };
        lines.push((start, &rest[..len], &after[..end]));
        start += len + end;
    }
    lines
}

/// Byte offsets of matches.
type Offsets = Vec<(usize, usize)>;

fn regex(pattern: &str) -> Query {
    Query {
        pattern: pattern.into(),
        mode: Mode::Regex,
        case: Case::Smart,
        word: false,
    }
}

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

fn matcher(pattern: Pattern) -> Matcher {
    Matcher::new(&pattern.query()).unwrap()
}

fn offsets(matches: &[Range]) -> Vec<(usize, usize)> {
    matches
        .iter()
        .map(|r| (r.start.offset, r.end.offset))
        .collect()
}

/// The model's matches with their positions.
fn ranges(text: &TextStore, matches: &[(usize, usize)]) -> Vec<Range> {
    let pos = |offset| text.offset_to_pos(offset).unwrap();
    matches
        .iter()
        .map(|&(start, end)| Range {
            start: pos(start),
            end: pos(end),
        })
        .collect()
}

fn model(text: &TextStore, pattern: Pattern) -> Vec<Range> {
    ranges(text, &pattern.model(text.text()))
}

/// Whether the match `found` has to do with the bytes `start..end`: it
/// has a byte of them; one of no character is where the range holds the
/// line's end, or the range is that place.
fn has_to_do(found: &Range, start: usize, end: usize) -> bool {
    let (a, b) = (found.start.offset, found.end.offset);
    if a == b {
        (start <= a && a < end) || (start == a && end == a)
    } else {
        a < end && b > start
    }
}

/// A range that begins between the CR and the LF of an empty line's end:
/// whether that holds the line's end is not settled, so none is asked.
fn off_a_crlf(text: &str, at: usize) -> usize {
    let bytes = text.as_bytes();
    let between = at > 0 && bytes.get(at - 1) == Some(&b'\r') && bytes.get(at) == Some(&b'\n');
    if between { at - 1 } else { at }
}

fn reached(matches: &[Range], picked: Option<(usize, bool)>) -> Option<Reached> {
    picked.map(|(index, wrapped)| Reached {
        range: matches[index],
        wrapped,
    })
}

fn assert_first_and_step(
    matcher: &Matcher,
    text: &TextStore,
    wanted: &[Range],
    origin: usize,
    count: usize,
) {
    for direction in DIRECTIONS {
        assert_eq!(
            matcher.first(text, origin, direction, || true),
            Ok(reached(wanted, first_from(wanted, origin, direction))),
            "first {direction:?} from {origin}"
        );
        assert_eq!(
            matcher.step(text, origin, direction, count, || true),
            Ok(reached(wanted, step(wanted, origin, direction, count))),
            "step {count} {direction:?} from {origin}"
        );
    }
}

/// `overlapping_any`, the matcher's `overlapping` and the `overlapping` of
/// the full list, for `asked`, which are in order and share no byte.
fn assert_overlapping(
    matcher: &Matcher,
    text: &TextStore,
    wanted: &[Range],
    asked: &[std::ops::Range<usize>],
) {
    let of = |one: &std::ops::Range<usize>| -> Vec<Range> {
        let has = |m: &&Range| has_to_do(m, one.start, one.end);
        wanted.iter().filter(has).copied().collect()
    };
    for one in asked {
        assert_eq!(
            matcher.overlapping(text, one.start, one.end, || true),
            Ok(of(one)),
            "overlapping {one:?}"
        );
        assert_eq!(
            overlapping(wanted, one.start, one.end).1,
            of(one),
            "overlapping of the list {one:?}"
        );
    }
    let mut any: Vec<Range> = asked.iter().flat_map(of).collect();
    any.dedup();
    assert_eq!(
        matcher.overlapping_any(text, asked, || true),
        Ok(any),
        "overlapping_any {asked:?}"
    );
}

fn assert_first_starting_in(
    matcher: &Matcher,
    text: &TextStore,
    wanted: &[Range],
    range: std::ops::Range<usize>,
) {
    assert_eq!(
        matcher.first_starting_in(text, range.clone(), || true),
        Ok(wanted
            .iter()
            .find(|m| range.contains(&m.start.offset))
            .copied()),
        "first_starting_in {range:?}"
    );
}

const TEXTS: [&str; 16] = [
    "",
    "\n",
    "\r\n",
    "\r",
    "\n\n\n",
    "\r\n\r\n\r\n",
    "\r\r\r",
    "a",
    "a\n",
    "a\n\n",
    "\n\na",
    "a\r\n\r\nb",
    "a\r\rb\r",
    "\n\n\nfoo\n\n\nbar\n\n",
    "foo\n\nfoo\n\n",
    "x\r\n\r\n  \r\n\r\nfoo\r\n",
];

#[test]
fn an_empty_line_is_a_match_of_no_character() {
    let cases: [(&str, &[usize]); 8] = [
        ("a\n\nb\n", &[2]),
        ("a\r\n\r\nb\r\n", &[3]),
        ("a\r\rb\r", &[2]),
        ("\n", &[0]),
        ("\n\n", &[0, 1]),
        ("\r\n\r\nx", &[0, 2]),
        ("a\n\n", &[2]),
        ("a\n \nb", &[]),
    ];
    for (text, places) in cases {
        let found = pathlamp_search::find(&store(text), &regex("^$")).unwrap();
        let wanted: Vec<(usize, usize)> = places.iter().map(|&p| (p, p)).collect();
        assert_eq!(offsets(&found), wanted, "{text:?}");
        for range in found {
            assert_eq!(range.start, range.end, "{text:?}");
            assert_eq!(range.start.col, 1, "{text:?}");
        }
    }
}

#[test]
fn every_pattern_that_can_match_no_character_finds_the_empty_lines() {
    for text in TEXTS {
        for pattern in PATTERNS {
            let store = store(text);
            let found = pathlamp_search::find(&store, &pattern.query()).unwrap();
            assert_eq!(
                found,
                model(&store, pattern),
                "{} in {text:?}",
                pattern.typed()
            );
        }
    }
}

#[test]
fn matching_lines_has_the_empty_lines() {
    let text = store("one\r\n\r\nxx\n\n");

    let lines = matching_lines(&text, &regex("x*")).unwrap();

    let shown: Vec<(usize, &str, Offsets)> = lines
        .iter()
        .map(|l| (l.line, l.text.as_str(), offsets(&l.ranges)))
        .collect();
    assert_eq!(
        shown,
        [
            (2, "", vec![(5, 5)]),
            (3, "xx", vec![(7, 9)]),
            (4, "", vec![(10, 10)]),
        ]
    );
}

/// Empty lines first, last and in runs, every kind of line end, with and
/// without an end of the last line, the empty text among them.
fn texts() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "x", "X", "a", "é", "foo", "foo", " ", "\t", "\n", "\n", "\n", "\r\n", "\r\n", "\r",
    ]);
    prop::collection::vec(piece, 0..30).prop_map(|pieces| pieces.concat())
}

fn patterns() -> impl Strategy<Value = Pattern> {
    prop::sample::select(PATTERNS.to_vec())
}

fn counts() -> impl Strategy<Value = usize> {
    prop_oneof![0_usize..4, 4_usize..40, Just(1000)]
}

proptest! {
    #[test]
    fn the_full_list_is_that_of_the_model(text in texts(), pattern in patterns()) {
        let store = store(&text);
        let found = matcher(pattern).find(&store);
        prop_assert_eq!(found, model(&store, pattern));
    }

    #[test]
    fn the_matching_lines_are_those_of_the_model(text in texts(), pattern in patterns()) {
        let store = store(&text);
        let found = matching_lines(&store, &pattern.query()).unwrap();
        let found: Vec<usize> = found.iter().map(|l| l.line).collect();
        let mut wanted: Vec<usize> = model(&store, pattern).iter().map(|m| m.start.line).collect();
        wanted.dedup();
        prop_assert_eq!(found, wanted);
    }

    /// Any origin, in a character, at the end of the text and past it.
    #[test]
    fn first_and_step_answer_as_the_model(
        text in texts(),
        pattern in patterns(),
        origin in any::<prop::sample::Index>(),
        count in counts(),
    ) {
        let store = store(&text);
        let origin = origin.index(text.len() + 3);
        assert_first_and_step(&matcher(pattern), &store, &model(&store, pattern), origin, count);
    }

    /// Any ranges, empty ones and ones past the end too.
    #[test]
    fn what_is_looked_for_in_ranges_answers_as_the_model(
        text in texts(),
        pattern in patterns(),
        places in prop::collection::vec(any::<prop::sample::Index>(), 2..9),
    ) {
        let store = store(&text);
        let mut places: Vec<usize> = places
            .iter()
            .map(|place| off_a_crlf(&text, place.index(text.len() + 3)))
            .collect();
        places.sort_unstable();
        let (pairs, _) = places.as_chunks::<2>();
        let asked: Vec<std::ops::Range<usize>> = pairs.iter().map(|&[a, b]| a..b).collect();
        let (matcher, wanted) = (matcher(pattern), model(&store, pattern));
        assert_overlapping(&matcher, &store, &wanted, &asked);
        for range in asked {
            assert_first_starting_in(&matcher, &store, &wanted, range);
        }
    }
}

/// Far more than one piece of 16 KiB, with empty lines where the pieces
/// meet, forward and backward.
fn large() -> Vec<(&'static str, String)> {
    let mixed = [
        "\n",
        "foo\n",
        "\r\n",
        "\n",
        "xx\r\n",
        "  \n",
        "\r",
        "a\r",
        "\r",
        "the foo\n",
        "\n",
    ];
    let mixed: String = mixed.iter().cycle().take(20_000).copied().collect();
    vec![
        ("LF", "\n".repeat(40_000)),
        ("CRLF", "\r\n".repeat(20_000)),
        ("CR", "\r".repeat(40_000)),
        ("mixed", mixed),
        // A line with text before and after a run of empty ones, so that
        // a piece ends with a line that has text.
        ("edge", format!("{}ab\n\nab\n", "ab\n\n".repeat(9_000))),
    ]
}

/// The starts of lines near where a piece may begin, from the start of the
/// text and from its end.
fn places(text: &str) -> Vec<usize> {
    let len = text.len();
    let mut places = vec![0, 1, len - 1, len];
    for piece in 1..=len / 16_384 {
        let at = piece * 16_384;
        for near in [at, len - at] {
            places.extend(
                [-3_i8, -2, -1, 0, 1, 2, 3]
                    .map(|by| near.saturating_add_signed(isize::from(by)).min(len)),
            );
        }
    }
    places
}

#[test]
fn a_place_at_the_edge_of_a_piece_is_neither_lost_nor_given_twice() {
    for (name, source) in large() {
        let text = store(&source);
        for pattern in [PATTERNS[0], Pattern::Run, Pattern::OrFoo] {
            let matcher = matcher(pattern);
            let wanted = model(&text, pattern);
            let typed = pattern.typed();
            // Not `assert_eq!`: the lists are tens of thousands long.
            let found = matcher.find(&text);
            assert!(
                found == wanted,
                "{name} {typed}: {} matches, not {}",
                found.len(),
                wanted.len()
            );
            let all = matcher.overlapping(&text, 0, source.len(), || true);
            assert!(all.as_deref() == Ok(&wanted), "{name} {typed}: overlapping");
            for (i, place) in places(&source).into_iter().enumerate() {
                let place = off_a_crlf(&source, place);
                assert_first_and_step(&matcher, &text, &wanted, place, 1 + i % 5);
                let end = off_a_crlf(&source, (place + 6).min(source.len()));
                let asked = std::slice::from_ref(&(place..end)).to_vec();
                assert_overlapping(&matcher, &text, &wanted, &asked);
                assert_first_starting_in(&matcher, &text, &wanted, place..end);
            }
            // Across the pieces of the whole text.
            assert_first_and_step(&matcher, &text, &wanted, 20_000, wanted.len() + 3);
        }
    }
}
