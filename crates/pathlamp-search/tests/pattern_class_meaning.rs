//! Keeping a match within its line changes nothing else in the meaning of
//! a class: on a text of one line a class matches what it does in the
//! `regex` crate alone. `[:space:]`, with one pair of brackets, is a set
//! of characters there, as in `less` and vim, and no POSIX class.

use pathlamp_search::{Case, Mode, Query, find};
use pathlamp_text::TextStore;
use proptest::prelude::*;

/// Where `pattern` matches in `text`, in the `regex` crate alone.
fn alone(text: &str, pattern: &str, ignore_case: bool) -> Option<Vec<(usize, usize)>> {
    let regex = regex::RegexBuilder::new(pattern)
        .case_insensitive(ignore_case)
        .multi_line(true)
        .crlf(true)
        .build()
        .ok()?;
    Some(
        regex
            .find_iter(text)
            .map(|found| (found.start(), found.end()))
            .filter(|(start, end)| start < end)
            .collect(),
    )
}

fn searched(text: &str, pattern: &str, ignore_case: bool) -> Option<Vec<(usize, usize)>> {
    let query = Query {
        pattern: pattern.into(),
        mode: Mode::Regex,
        case: if ignore_case {
            Case::Insensitive
        } else {
            Case::Sensitive
        },
        ..Query::default()
    };
    let found = find(&TextStore::from_bytes(text.as_bytes()), &query).ok()?;
    Some(
        found
            .iter()
            .map(|r| (r.start.offset, r.end.offset))
            .collect(),
    )
}

/// What the `regex` crate alone finds in each line of `lines`, which are
/// joined with `end`.
fn alone_in_each_line(lines: &[&str], end: &str, pattern: &str) -> Vec<(usize, usize)> {
    let mut from = 0;
    let mut all = Vec::new();
    for line in lines {
        let found = alone(line, pattern, false).expect("a valid pattern");
        all.extend(found.iter().map(|(start, end)| (from + start, from + end)));
        from += line.len() + end.len();
    }
    all
}

#[test]
fn a_set_of_characters_that_looks_like_a_posix_class_stays_a_set() {
    let lines = ["got 12: it", "space:", "a^lph [x]", ""];
    for pattern in [
        "[:space:]",
        "[:digit:]+",
        "[:^alpha:]",
        "[:alpha:]x?",
        "(?i)[:Upper:]+",
        "x|[:word:]",
    ] {
        for end in ["\n", "\r\n", "\r"] {
            let text = lines.join(end);
            assert_eq!(
                searched(&text, pattern, false).expect("a valid pattern"),
                alone_in_each_line(&lines, end, pattern),
                "{pattern} {end:?}"
            );
        }
    }
}

/// One thing in a class. None names a line end.
fn item() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => prop::sample::select(vec![
            "a", "k", "K", "s", "é", "\u{17f}", " ", ":", "^", "[^b]", "[a-f]", "a-f", "\\]",
            "\\-", "\\^", "\\x20", "\\x00- ", "[k&&\\w]",
        ]),
        2 => prop::sample::select(vec!["\\d", "\\D", "\\s", "\\S", "\\w", "\\W", "\\pL", "\\P{Lu}"]),
        3 => prop::sample::select(vec![
            ":space:", ":alpha:", ":digit:", ":^alpha:", ":^space:", ":nosuch:",
            "[:space:]", "[:digit:]", "[:^alpha:]", "[^:space:]",
        ]),
    ]
    .prop_map(str::to_owned)
}

/// A class, perhaps negated, of items that a set operation may join.
fn class() -> impl Strategy<Value = String> {
    let items = || prop::collection::vec(item(), 1..4).prop_map(|items| items.concat());
    let operation = prop::sample::select(vec!["&&", "--", "~~"]);
    (
        any::<bool>(),
        items(),
        prop::option::of((operation, items())),
    )
        .prop_map(|(negated, first, more)| {
            let not = if negated { "^" } else { "" };
            let more = more.map_or(String::new(), |(operation, items)| {
                operation.to_owned() + &items
            });
            format!("[{not}{first}{more}]")
        })
}

/// Whether `class` has every character: it names the line ends.
fn has_every_character(class: &str) -> bool {
    use regex_syntax::hir::{Class, HirKind};
    let hir = regex_syntax::parse(class).expect("a valid class");
    matches!(hir.kind(), HirKind::Class(Class::Unicode(class))
        if matches!(class.ranges(), [all] if all.start() == '\0' && all.end() == char::MAX))
}

fn line() -> impl Strategy<Value = String> {
    let characters = vec![
        "a", "b", "k", "K", "\u{212a}", "s", "\u{17f}", "é", "p", "l", "1", " ", "\t", ":", "^",
        "-", "[", "]", "\u{2028}",
    ];
    prop::collection::vec(prop::sample::select(characters), 0..12)
        .prop_map(|characters| characters.concat())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, ..ProptestConfig::default() })]

    /// The line ends, and nothing else, are taken from what a class
    /// matches.
    #[test]
    fn a_class_is_what_the_regex_crate_says_but_for_the_line_ends(
        class in class(),
        after in prop::sample::select(vec!["", "+", "*a", "$", "\\b"]),
        ignore_case in any::<bool>(),
        lines in prop::collection::vec(line(), 1..4),
        end in prop::sample::select(vec!["\n", "\r\n", "\r"]),
    ) {
        let pattern = format!("{class}{after}");
        for line in &lines {
            prop_assert_eq!(
                searched(line, &pattern, ignore_case),
                alone(line, &pattern, ignore_case),
                "{} in {:?}", pattern, line
            );
        }
        if alone("", &pattern, false).is_some() && !has_every_character(&class) {
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            let text = lines.join(end);
            prop_assert_eq!(
                searched(&text, &pattern, false),
                Some(alone_in_each_line(&lines, end, &pattern)),
                "{} in {:?}", pattern, text
            );
        }
    }
}
