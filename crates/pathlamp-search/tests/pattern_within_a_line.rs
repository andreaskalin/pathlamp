//! A match of a regular expression stays within its line, as in `less`
//! and vim, unless the pattern names a line feed itself. A line ends at
//! LF, CRLF or a lone CR. `pattern_guards.rs` has what stays as it was.

use pathlamp_fs::WalkOptions;
use pathlamp_search::tree::{Limits, search};
use pathlamp_search::{Matcher, Mode, Query, find, matching_lines};
use pathlamp_text::TextStore;

fn regex(pattern: &str) -> Query {
    Query {
        pattern: pattern.into(),
        mode: Mode::Regex,
        ..Query::default()
    }
}

/// What `pattern` matches in `text`, as the text of each match.
fn found<'a>(text: &'a str, pattern: &str) -> Vec<&'a str> {
    find(&TextStore::from_bytes(text.as_bytes()), &regex(pattern))
        .unwrap_or_else(|e| panic!("{pattern}: {e}"))
        .iter()
        .map(|r| &text[r.start.offset..r.end.offset])
        .collect()
}

const ENDS: [&str; 3] = ["\n", "\r\n", "\r"];

#[test]
fn what_stands_for_any_character_does_not_stand_for_the_end_of_a_line() {
    for pattern in [
        "foo.bar",
        "foo[^x]bar",
        r"foo\sbar",
        r"foo\s+bar",
        r"foo\W+bar",
        r"foo\Dbar",
        "foo[^a]*bar",
        "foo[[:space:]]+bar",
        "foo[[:^alpha:]]+bar",
        r"foo\p{Any}{1,2}bar",
        r"foo(x|\s)+bar",
    ] {
        for end in ENDS {
            let text = format!("foo{end}bar\nfoo bar\n");
            // `\r\n` is two characters, so two of them would do.
            assert_eq!(found(&text, pattern), ["foo bar"], "{pattern} {end:?}");
        }
    }
}

#[test]
fn a_repeated_class_stops_at_each_end_of_a_line() {
    let text = "xx\nyy\r\nzz\rww";
    for pattern in ["[^a]*", "[^a]+"] {
        assert_eq!(found(text, pattern), ["xx", "yy", "zz", "ww"], "{pattern}");
    }
    assert_eq!(found("a. \r\n .b\r, c", r"\W+"), [". ", " .", ", "]);
}

#[test]
fn space_at_the_end_of_a_line_stops_there() {
    // The empty line is a match too, of no character.
    assert_eq!(found("a  \nb \n\nc", r"\s*$"), ["  ", " ", ""]);
    assert_eq!(found("a  \nfoo \nbar", r"foo\s+"), ["foo "]);
    for end in ["\r\n", "\r"] {
        let text = format!("a  {end}{end}b");
        for range in found(&text, r"\s*$") {
            assert!(!range.contains(['\r', '\n']), "{end:?}: {range:?}");
        }
        assert_eq!(found(&text, r"a\s+"), ["a  "], "{end:?}");
    }
}

#[test]
fn matching_lines_and_a_matcher_stay_within_the_line_too() {
    let text = TextStore::from_bytes(b"foo\nbar\nfoo bar\n");
    let query = regex(r"foo\s+bar");
    let lines = matching_lines(&text, &query).unwrap();
    assert_eq!(lines.iter().map(|l| l.line).collect::<Vec<_>>(), [3]);
    let matcher = Matcher::new(&query).unwrap();
    assert_eq!(matcher.lines(&text, || true).unwrap(), lines);
    assert_eq!(matcher.find(&text), find(&text, &query).unwrap());
}

#[test]
fn the_tree_search_stays_within_the_line() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "foo\nbar\nfoo\r\nbar\nfoo bar\n").unwrap();
    let matcher = Matcher::new(&regex(r"foo\s+bar")).unwrap();
    let mut lines = Vec::new();

    search(
        dir.path(),
        WalkOptions::default(),
        None,
        &matcher,
        Limits::new(usize::MAX, 0),
        || true,
        |_, found| lines.extend(found.iter().map(|l| l.line)),
    );

    assert_eq!(lines, [5]);
}
