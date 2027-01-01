//! `Matcher::first`, `Matcher::step`, `Matcher::overlapping` and
//! `Matcher::lines` answer as
//! the full list of `Matcher::find` does, over every kind of line end,
//! with patterns within a line and across lines.

use pathlamp_search::{
    Case, Direction, MatchedLine, Matcher, Mode, Query, Reached, first_from, overlapping, step,
};
use pathlamp_text::{Range, TextStore};
use proptest::prelude::*;

const DIRECTIONS: [Direction; 2] = [Direction::Forward, Direction::Backward];

fn matcher(pattern: &str, mode: Mode, case: Case, word: bool) -> Matcher {
    Matcher::new(&Query {
        pattern: pattern.into(),
        mode,
        case,
        word,
    })
    .unwrap_or_else(|e| panic!("{pattern}: {e}"))
}

fn regex(pattern: &str) -> Matcher {
    matcher(pattern, Mode::Regex, Case::Smart, false)
}

/// What `picked`, an index of `matches` and whether it wrapped, is as an
/// answer.
fn reached(matches: &[Range], picked: Option<(usize, bool)>) -> Option<Reached> {
    picked.map(|(index, wrapped)| Reached {
        range: matches[index],
        wrapped,
    })
}

fn assert_first_and_step(
    matcher: &Matcher,
    text: &TextStore,
    matches: &[Range],
    origin: usize,
    count: usize,
) {
    for direction in DIRECTIONS {
        assert_eq!(
            matcher.first(text, origin, direction, || true),
            Ok(reached(matches, first_from(matches, origin, direction))),
            "first {direction:?} from {origin}"
        );
        assert_eq!(
            matcher.step(text, origin, direction, count, || true),
            Ok(reached(matches, step(matches, origin, direction, count))),
            "step {count} {direction:?} from {origin}"
        );
    }
}

fn assert_overlapping(
    matcher: &Matcher,
    text: &TextStore,
    matches: &[Range],
    start: usize,
    end: usize,
) {
    assert_eq!(
        matcher.overlapping(text, start, end, || true),
        Ok(overlapping(matches, start, end).1.to_vec()),
        "overlapping {start}..{end}"
    );
}

/// Texts of every line end, with letters of one, two and four bytes; with
/// or without an end of the last line; the empty one among them.
fn texts() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "a", "a", "b", "ab", "A", " ", "_", ".", "é", "É", "😀", "\n", "\n", "\r\n", "\r",
    ]);
    prop::collection::vec(piece, 0..40).prop_map(|pieces| pieces.concat())
}

const PLAIN: [&str; 12] = [
    "", "a", "aa", "ab", "A", "é", "a b", ".", "\n", "a\nb", "b\r\n", "zzz",
];

const REGEX: [&str; 27] = [
    "a+", "a|b", ".", "^a", "b$", "^.*$", "a*", "$", r"\s+", r"\s*$", r"\W+", "[^a]+", "é+",
    r"\bab\b", "zzz", r"a\sb", r"a\nb", r"a\r\nb", r"\n", r"\r", r"$\n", r"(?s)a.b", r"(?s).+",
    r"ab|b\n", r"\Aa", r"b\z", r"(?-m)^a",
];

fn matchers() -> impl Strategy<Value = Matcher> {
    let pattern = prop_oneof![
        prop::sample::select(PLAIN.to_vec()).prop_map(|p| (p, Mode::Plain)),
        prop::sample::select(REGEX.to_vec()).prop_map(|p| (p, Mode::Regex)),
    ];
    let case = prop::sample::select(vec![Case::Smart, Case::Sensitive, Case::Insensitive]);
    (pattern, case, prop::bool::weighted(0.2))
        .prop_map(|((pattern, mode), case, word)| matcher(pattern, mode, case, word))
}

/// Few, and more than there are matches.
fn counts() -> impl Strategy<Value = usize> {
    prop_oneof![0_usize..4, 4_usize..50, Just(1000)]
}

proptest! {
    /// Any origin: in a character, at the end of the text and past it.
    #[test]
    fn first_and_step_answer_as_the_full_list(
        text in texts(),
        matcher in matchers(),
        origin in any::<prop::sample::Index>(),
        count in counts(),
    ) {
        let text = TextStore::from_bytes(text.as_bytes());
        let matches = matcher.find(&text);
        let origin = origin.index(text.text().len() + 3);
        assert_first_and_step(&matcher, &text, &matches, origin, count);
    }

    /// Any range of bytes, empty ones and ones past the end too.
    #[test]
    fn overlapping_answers_as_the_full_list(
        text in texts(),
        matcher in matchers(),
        a in any::<prop::sample::Index>(),
        b in any::<prop::sample::Index>(),
    ) {
        let text = TextStore::from_bytes(text.as_bytes());
        let matches = matcher.find(&text);
        let bound = text.text().len() + 3;
        let (a, b) = (a.index(bound), b.index(bound));
        assert_overlapping(&matcher, &text, &matches, a.min(b), a.max(b));
    }

    /// Each line that a match of the list touches, once, with its matches.
    #[test]
    fn lines_answers_as_the_full_list(text in texts(), matcher in matchers()) {
        let text = TextStore::from_bytes(text.as_bytes());
        let matches = matcher.find(&text);
        let touches = |range: &Range, line: usize| {
            let past = range.end.col == 1 && range.end.line > range.start.line;
            (range.start.line..range.end.line + usize::from(!past)).contains(&line)
        };
        let wanted: Vec<MatchedLine> = (1..=text.line_count())
            .map(|line| MatchedLine {
                line,
                text: text.line_text(line).unwrap().to_owned(),
                ranges: matches.iter().copied().filter(|m| touches(m, line)).collect(),
            })
            .filter(|line| !line.ranges.is_empty())
            .collect();
        prop_assert_eq!(matcher.lines(&text, || true), Ok(wanted));
    }

    /// The positions of the list itself, against a count of its own: the
    /// line and the column of each end of each match.
    #[test]
    fn every_position_is_the_line_and_column_of_its_offset(
        text in texts(),
        matcher in matchers(),
    ) {
        let store = TextStore::from_bytes(text.as_bytes());
        for range in matcher.find(&store) {
            for pos in [range.start, range.end] {
                prop_assert_eq!((pos.line, pos.col), counted(&text, pos.offset), "{:?}", pos);
            }
        }
    }
}

/// The 1-based line and column of the byte `offset` of `text`. A CRLF is
/// one end of a line; between its two bytes is still the line it ends.
fn counted(text: &str, offset: usize) -> (usize, usize) {
    let (mut line, mut col) = (1, 1);
    let mut chars = text[..offset].chars();
    while let Some(c) = chars.next() {
        let next = text[offset - chars.as_str().len()..].chars().next();
        if c == '\n' || (c == '\r' && next != Some('\n')) {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// About 200 kB: many short lines of every end, and between them lines of
/// 20 and 70 kB, with matches and without. Far more than one piece.
fn large() -> String {
    let words = ["foo", "bar", "a", "é", "Foo", "  ", "food", " "];
    let ends = ["\n", "\r\n", "\r", "\n"];
    let mut text = String::new();
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut pick = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % bound as u64).expect("below the bound")
    };
    for line in 0..3_000 {
        for _ in 0..pick(12) {
            text.push_str(words[pick(words.len())]);
        }
        if line == 700 {
            text.push_str(&"x".repeat(70_000));
        }
        if line == 1_900 {
            text.push_str(&"a foo é ".repeat(2_000));
        }
        text.push_str(ends[pick(ends.len())]);
    }
    text.push_str("the last foo");
    text
}

/// Where pieces of some kilobytes may begin, and places between.
fn places(text: &str) -> Vec<usize> {
    let mut places = vec![0, 1, text.len() - 1, text.len()];
    for multiple in 1..text.len() / 16_384 {
        let at = multiple * 16_384;
        places.extend([at - 1, at, at + 1, at + 8_000]);
    }
    places
}

#[test]
fn a_large_text_is_answered_as_the_full_list() {
    let source = large();
    let text = TextStore::from_bytes(source.as_bytes());
    for pattern in [
        "foo",
        "^foo",
        "foo$",
        r"\bfoo\b",
        r"\s+$",
        "x+",
        r"a\r\nfoo",
        r"(?s)bar.{0,3}foo",
        "zzz",
    ] {
        let matcher = regex(pattern);
        let matches = matcher.find(&text);
        for (i, &place) in places(&source).iter().enumerate() {
            assert_first_and_step(&matcher, &text, &matches, place, 1 + i % 7);
            assert_overlapping(&matcher, &text, &matches, place, place + 2_000);
        }
        assert_first_and_step(&matcher, &text, &matches, 100_000, matches.len() + 3);
        assert_overlapping(&matcher, &text, &matches, 0, source.len());
    }
}

/// A count is any number a script can write. Counting it off match by
/// match would not end.
#[test]
fn the_largest_count_is_answered() {
    let text = TextStore::from_bytes(b"a a a\na\n");
    let matcher = regex("a");
    let matches = matcher.find(&text);
    for direction in DIRECTIONS {
        let same = (usize::MAX - 1) % matches.len() + 1;
        let picked = step(&matches, 3, direction, same).map(|(index, _)| (index, true));
        assert_eq!(
            matcher.step(&text, 3, direction, usize::MAX, || true),
            Ok(reached(&matches, picked)),
            "{direction:?}"
        );
    }
}
