//! What the operators of a regular expression do as before, beside
//! `pattern_nothing_to_repeat.rs`, `pattern_zero_or_one.rs` and
//! `pattern_every_character.rs`.

use pathlamp_search::{Mode, Query, find};
use pathlamp_text::TextStore;

fn regex(pattern: &str) -> Query {
    Query {
        pattern: pattern.into(),
        mode: Mode::Regex,
        ..Query::default()
    }
}

/// What `pattern` matches in `text`, as the text of each match.
fn found<'a>(text: &'a str, pattern: &str) -> Result<Vec<&'a str>, String> {
    let found = find(&TextStore::from_bytes(text.as_bytes()), &regex(pattern))
        .map_err(|error| error.to_string())?;
    Ok(found
        .iter()
        .map(|r| &text[r.start.offset..r.end.offset])
        .collect())
}

/// Checks each `(pattern, text, matches)`, and names all that are wrong.
fn check(rows: &[(&str, &str, &[&str])]) {
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(pattern, text, matches)| {
            let found = found(text, pattern);
            (found.as_deref() != Ok(*matches))
                .then(|| format!("{pattern:?} in {text:?}: {found:?}, not {matches:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_operator_after_something_repeats_it() {
    check(&[
        ("ba*", "b baa ba*", &["b", "baa", "ba"]),
        ("a+?", "aa", &["a", "a"]),
        ("a**", "aa", &["aa"]),
        ("(a)*b", "aab (a)*b", &["aab", "b"]),
        (".*b", "aab", &["aab"]),
        ("[ab]?c", "ac c", &["ac", "c"]),
        ("()+", "()) (", &["())"]),
        ("(?x)b a *", "baa", &["baa"]),
        ("({)*a", "{{a", &["{{a"]),
        // Text by a backslash is something to repeat, a `^` too.
        (r"\^*a", "^^a", &["^^a"]),
        ("[*]", "a*b", &["*"]),
        ("[+?]+", "a+?b", &["+?"]),
        ("[^*]+", "a*b", &["a", "b"]),
        (r"\*", "a*b", &["*"]),
        (r"\+\?", "a+?b", &["+?"]),
    ]);
}

#[test]
fn a_question_mark_that_begins_flags_or_a_name_is_no_text() {
    check(&[
        ("(?i)A", "a", &["a"]),
        ("(?i:A)b", "ab", &["ab"]),
        ("(?:ab)+", "abab", &["abab"]),
        ("(?P<n>a)b", "ab", &["ab"]),
        ("(?<n>a)b", "ab", &["ab"]),
        ("(?s-i:a.)", "ab", &["ab"]),
    ]);
    for (pattern, offset) in [("a(?=b)", 1), ("(?P<n", 5), ("(?z)", 2)] {
        let fault = find(&TextStore::from_bytes(b"ab"), &regex(pattern)).unwrap_err();
        assert_eq!(fault.offset, offset, "{pattern}: {fault}");
    }
}

#[test]
fn every_other_repetition_in_braces_repeats() {
    check(&[
        ("ba{0,}", "b baa", &["b", "baa"]),
        ("ba{0,3}", "b baa", &["b", "baa"]),
        ("ba{0,1}", "b baa", &["b", "ba"]),
        ("a{1,}", "aaa", &["aaa"]),
        ("a{1,2}", "aaa", &["aa", "a"]),
        ("a{2}", "aaa", &["aa"]),
        ("a{10}", "aaaaaaaaaaa", &["aaaaaaaaaa"]),
        // The number of a character.
        (r"\x{41}", "A", &["A"]),
        (r"a\x{1}b", "a\u{1}b", &["a\u{1}b"]),
        (r"\u{0}", "a\0b", &["\0"]),
    ]);
}

const ENDS: [&str; 3] = ["\n", "\r\n", "\r"];

#[test]
fn a_class_that_leaves_out_a_character_stays_within_its_line() {
    for class in [
        "[^x]",
        r"[\s\w]",
        r"[\S ]",
        r"[^\pL]",
        r"[\D&&\W]",
        r"\s",
        ".",
    ] {
        for end in ENDS {
            let text = format!("foo{end}bar");
            let pattern = format!("foo{class}+bar");
            assert_eq!(found(&text, &pattern).as_deref(), Ok(&[][..]), "{pattern}");
        }
    }
}

#[test]
fn a_dot_that_matches_every_character_reaches_over_each_line_end() {
    for end in ENDS {
        let text = format!("foo{end}bar");
        for pattern in ["(?s)foo.*bar", "foo(?s:.+)bar"] {
            assert_eq!(
                found(&text, pattern).as_deref(),
                Ok(&[text.as_str()][..]),
                "{pattern}"
            );
        }
    }
}
