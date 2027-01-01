//! A class that has every character, as `[\s\S]`, is the usual way to say
//! "across lines": it names the line ends. One that leaves a character
//! out does not, whatever it is.

use pathlamp_fs::WalkOptions;
use pathlamp_search::tree::{Limits, search};
use pathlamp_search::{Matcher, matching_lines};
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

const ENDS: [&str; 3] = ["\n", "\r\n", "\r"];

/// Classes that have every character.
const EVERY: [&str; 8] = [
    r"[\s\S]",
    r"[\S\s]",
    r"[\w\W]",
    r"[\d\D]",
    r"[a\s\S]",
    r"[\pL\PL]",
    r"[[:space:][:^space:]]",
    r"[\x00-\x{10FFFF}]",
];

#[test]
fn a_class_of_every_character_reaches_over_each_line_end() {
    for class in EVERY {
        for end in ENDS {
            let text = format!("foo{end}{end}x{end}bar bar");
            let expected = &text[..text.len() - 4];
            let pattern = format!("foo(?:{class})*?bar");
            assert_eq!(
                found(&text, &pattern).as_deref(),
                Ok(&[expected][..]),
                "{pattern} {end:?}"
            );
        }
    }
}

#[test]
fn beside_a_class_of_every_character_the_others_stay_within_the_line() {
    for end in ENDS {
        let text = format!("a {end} b");
        assert_eq!(
            found(&text, r"a\s+[\s\S]").as_deref(),
            Ok(&[&text[..3]][..]),
            "{end:?}"
        );
        let text = format!("foo{end}{end}bar");
        assert_eq!(
            found(&text, r"foo[\s\S]\s*bar").as_deref(),
            Ok(&[][..]),
            "{end:?}"
        );
    }
}

#[test]
fn every_way_of_matching_reaches_over_the_line_end() {
    for end in ENDS {
        let text = format!("x{end}foo{end}bar{end}y{end}");
        let matcher = Matcher::new(&regex(r"foo[\s\S]*?bar")).unwrap();
        let store = TextStore::from_bytes(text.as_bytes());
        let lines = matching_lines(&store, &regex(r"foo[\s\S]*?bar")).unwrap();
        assert_eq!(matcher.lines(&store, || true).unwrap(), lines);
        let numbers: Vec<usize> = lines.iter().map(|l| l.line).collect();
        assert_eq!(numbers, [2, 3], "{end:?}");

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), &text).unwrap();
        let mut numbers = Vec::new();
        search(
            dir.path(),
            WalkOptions::default(),
            None,
            &matcher,
            Limits::new(usize::MAX, 0),
            || true,
            |_, found| numbers.extend(found.iter().map(|l| l.line)),
        );
        assert_eq!(numbers, [2, 3], "the tree search, {end:?}");
    }
}
