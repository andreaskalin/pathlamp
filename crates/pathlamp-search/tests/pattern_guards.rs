//! What a regular expression does as before: the braces that are
//! repetitions, escapes or in a class, the patterns that name a line
//! feed and so reach over one, the anchors at the ends of lines, and the
//! plain search.

use pathlamp_search::{Mode, Query, find};
use pathlamp_text::TextStore;

fn query(pattern: &str, mode: Mode) -> Query {
    Query {
        pattern: pattern.into(),
        mode,
        ..Query::default()
    }
}

/// What `pattern` matches in `text`, as the text of each match.
fn found<'a>(text: &'a str, pattern: &str) -> Vec<&'a str> {
    find(
        &TextStore::from_bytes(text.as_bytes()),
        &query(pattern, Mode::Regex),
    )
    .unwrap_or_else(|e| panic!("{pattern}: {e}"))
    .iter()
    .map(|r| &text[r.start.offset..r.end.offset])
    .collect()
}

#[test]
fn a_brace_that_is_a_repetition_an_escape_or_in_a_class_is_what_it_was() {
    for (pattern, text, matches) in [
        ("a{2}", "a aa a{2}", &["aa"][..]),
        ("a{2,}", "a aaaa", &["aaaa"]),
        ("a{0,}b", "aab", &["aab"]),
        ("a{2,3}?", "aaaa", &["aa", "aa"]),
        (r"\{", "a{b", &["{"]),
        (r"a\{2}", "aa a{2}", &["a{2}"]),
        ("[{]", "a{b", &["{"]),
        ("[a{]+", "xa{a", &["a{a"]),
        ("[]{]+", "x]{", &["]{"]),
        ("[^{]+", "{ab{", &["ab"]),
        (r"\p{L}+", "1ab{2", &["ab"]),
        (r"\P{L}+", "ab12cd", &["12"]),
        (r"\x{41}", "xAx", &["A"]),
        (r"\u{e9}", "café", &["é"]),
        (r"\U{e9}", "café", &["é"]),
        ("(?P<n>x){2}", "x xx", &["xx"]),
        (r"\b{start}a", "ba ab", &["a"]),
        (r"\\{2}", r"a\\b\c", &[r"\\"]),
    ] {
        assert_eq!(found(text, pattern), matches, "{pattern}");
    }
}

#[test]
fn a_repetition_that_counts_backwards_is_still_an_error() {
    let text = TextStore::from_bytes(b"a");
    assert!(find(&text, &query("a{3,2}", Mode::Regex)).is_err());
}

#[test]
fn a_pattern_that_names_a_line_feed_reaches_over_it() {
    for (pattern, text) in [
        (r"a\nb", "a\nb"),
        ("a\nb", "a\nb"),
        (r"a[\n]b", "a\nb"),
        (r"a[^x\s]*\n\s*b", "a\nb"),
        (r"a\r\nb", "a\r\nb"),
        (r"a\r?\nb", "a\r\nb"),
        (r"a\r?\nb", "a\nb"),
        ("(?s)a.b", "a\nb"),
        ("a(?s:.)b", "a\nb"),
    ] {
        let all = format!("x {text} x");
        assert_eq!(found(&all, pattern), [text], "{pattern:?}");
    }
}

#[test]
fn the_anchors_are_at_the_ends_of_lines_as_before() {
    assert_eq!(found("ab\nab\n", "^ab$"), ["ab", "ab"]);
    assert_eq!(found("x\r\nbar", "^bar"), ["bar"]);
}

#[test]
fn a_dot_does_not_reach_over_a_line_feed() {
    assert!(found("a\nb", "a.b").is_empty());
}

#[test]
fn a_plain_pattern_with_a_line_feed_in_it_reaches_over_it() {
    let text = TextStore::from_bytes(b"a\nb");
    let found = find(&text, &query("a\nb", Mode::Plain)).unwrap();
    assert_eq!(found.len(), 1);
}
