//! A `{` that begins no repetition, and an empty pair of parentheses, are
//! text in a regular expression, as in vim. A repetition is `{n}`, `{n,}` or `{n,m}` after something to
//! repeat. `pattern_guards.rs` has what stays as it was.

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

#[test]
fn a_brace_that_begins_no_repetition_is_text() {
    for (pattern, text, matches) in [
        ("{", "a { b {", &["{", "{"][..]),
        ("{x}", "say {x} now", &["{x}"]),
        ("a{", "a{ b", &["a{"]),
        ("a{2", "aa a{2", &["a{2"]),
        ("a{2,x}", "aa a{2,x}", &["a{2,x}"]),
        // vim reads this as text; `less` 668 as `a{0,3}`.
        ("a{,3}", "aaa a{,3}", &["a{,3}"]),
        ("{{name}}", "hi {{name}}!", &["{{name}}"]),
        ("[ab]{x}", "b{x} c{x}", &["b{x}"]),
        ("^{x}", "{x} {x}", &["{x}"]),
        ("cat|{x}", "{x} cat", &["{x}", "cat"]),
        ("({)+", "{{ a", &["{{"]),
        // The backslash before the brace is escaped, not the brace.
        (r"\\{x}", r"\{x} {x}", &[r"\{x}"]),
        // Braces beside a repetition.
        ("a{2}{", "aa{ a{", &["aa{"]),
    ] {
        assert_eq!(found(text, pattern), matches, "{pattern}");
    }
}

/// `()` is text: an empty group matches nothing by itself, and a call is
/// typed often. Parentheses around something are a group.
#[test]
fn an_empty_pair_of_parentheses_is_text() {
    let text = "fn main() {\nfn main {\n";
    for pattern in ["fn main() {", r"fn main\(\) {"] {
        assert_eq!(found(text, pattern), ["fn main() {"], "{pattern}");
    }
    for (pattern, text, matches) in [
        ("()", "a () b", &["()"][..]),
        ("foo()", "foo foo()", &["foo()"]),
        ("a.b().c", "axb().c axb.c", &["axb().c"]),
        ("(())+", "()() a", &["()()"]),
        ("(a)()", "a a()", &["a()"]),
        ("[()]", "a(b)", &["(", ")"]),
    ] {
        assert_eq!(found(text, pattern), matches, "{pattern}");
    }
    // Only the first is text: the other closes no group.
    let text = TextStore::from_bytes(b"a()");
    assert!(find(&text, &regex(r"\()")).is_err());
}

/// With nothing before it to repeat.
#[test]
fn a_repetition_of_nothing_is_text() {
    for (pattern, text) in [("{2}", "a {2}"), ("cat|{2}", "a {2}"), ("({2})", "a {2}")] {
        assert_eq!(found(text, pattern), ["{2}"], "{pattern}");
    }
}

#[test]
fn every_way_of_matching_reads_the_brace_as_text() {
    let text = TextStore::from_bytes(b"x\n{x}\n");
    let query = regex("{x}");
    let lines = matching_lines(&text, &query).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(lines.iter().map(|l| l.line).collect::<Vec<_>>(), [2]);
    let matcher = Matcher::new(&query).unwrap();
    assert_eq!(matcher.lines(&text, || true).unwrap(), lines);
    assert_eq!(matcher.find(&text), find(&text, &query).unwrap());
}

#[test]
fn a_brace_keeps_smart_case_and_word() {
    assert_eq!(found("{X} {x}", "{x}"), ["{X}", "{x}"]);
    let query = Query {
        word: true,
        ..regex("a{x}b")
    };
    let text = TextStore::from_bytes(b"a{x}b aa{x}b");
    let starts: Vec<usize> = find(&text, &query)
        .unwrap_or_else(|e| panic!("{e}"))
        .iter()
        .map(|r| r.start.offset)
        .collect();
    assert_eq!(starts, [0]);
}

/// The offset is one of the pattern as typed, whatever is done to the
/// braces before the fault.
#[test]
fn the_offset_of_a_fault_after_a_brace_points_into_the_pattern_as_typed() {
    for (pattern, offset) in [
        ("{x}(", 3),
        ("a{(", 2),
        ("{{name}}[a", 8),
        ("{é}(", 4),
        ("{ab)", 3),
    ] {
        let fault = find(&TextStore::from_bytes(b"x"), &regex(pattern)).unwrap_err();
        assert_eq!(fault.offset, offset, "{pattern}: {fault}");
    }
}
