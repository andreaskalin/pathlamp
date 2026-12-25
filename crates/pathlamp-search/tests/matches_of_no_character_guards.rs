//! Guard (release 2, search-finds-empty-lines): plain search and an empty
//! pattern find what they did, a match of no character on a line with text
//! is none, and an empty text has no line.

use pathlamp_search::{Matcher, Mode, Query, find, matching_lines};
use pathlamp_text::TextStore;

fn query(pattern: &str, mode: Mode) -> Query {
    Query {
        pattern: pattern.into(),
        mode,
        ..Query::default()
    }
}

/// The byte offsets of what `pattern` matches in `text`.
fn found(text: &str, pattern: &str, mode: Mode) -> Vec<(usize, usize)> {
    find(
        &TextStore::from_bytes(text.as_bytes()),
        &query(pattern, mode),
    )
    .unwrap()
    .iter()
    .map(|r| (r.start.offset, r.end.offset))
    .collect()
}

#[test]
fn an_empty_pattern_finds_nothing() {
    for mode in [Mode::Plain, Mode::Regex] {
        assert_eq!(found("a\n\nb\n", "", mode), []);
        let text = TextStore::from_bytes(b"\n\n");
        assert_eq!(matching_lines(&text, &query("", mode)).unwrap(), []);
    }
}

#[test]
fn plain_search_reads_the_pattern_as_text() {
    for pattern in ["^$", "x*", "^", "$"] {
        assert_eq!(found("a\n\nb\n\n", pattern, Mode::Plain), [], "{pattern}");
    }
    assert_eq!(found("a ^$\n\n", "^$", Mode::Plain), [(2, 4)]);
}

#[test]
fn a_match_of_no_character_on_a_line_with_text_is_none() {
    for pattern in ["^", "$", "^$", "z*"] {
        assert_eq!(found("ab\ncd\r\nef\rgh", pattern, Mode::Regex), []);
        // Not after the last line end, and not between a CR and its LF.
        assert_eq!(found("ab\r\ncd\r\n", pattern, Mode::Regex), []);
    }
}

#[test]
fn an_empty_text_has_no_line() {
    let text = TextStore::from_bytes(b"");
    for pattern in ["^$", "^", "$", "x*", r"^\s*$"] {
        assert_eq!(found("", pattern, Mode::Regex), [], "{pattern}");
        let matcher = Matcher::new(&query(pattern, Mode::Regex)).unwrap();
        assert_eq!(
            matcher.first(&text, 0, pathlamp_search::Direction::Forward, || true),
            Ok(None)
        );
        assert_eq!(matcher.overlapping(&text, 0, 0, || true), Ok(Vec::new()));
    }
}
