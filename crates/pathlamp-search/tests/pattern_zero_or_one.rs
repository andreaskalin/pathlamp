//! `{0}` and `{1}` are text in a regular expression: they repeat nothing
//! of use, and are typed often in source code, in the text of a format.
//! `pattern_operators_guards.rs` has the repetitions that stay.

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
fn a_zero_or_a_one_in_braces_is_text() {
    check(&[
        (r#""{0}""#, r#"say "{0}" and """#, &[r#""{0}""#]),
        (r#""{1}""#, r#"say "{1}" and """#, &[r#""{1}""#]),
        ("{{0}}", "{{0}} }", &["{{0}}"]),
        ("{{1}}", "{{1}} {}", &["{{1}}"]),
        ("x{0}", "x x{0}", &["x{0}"]),
        ("x{1}", "x x{1}", &["x{1}"]),
        (r"\${1}", "$ ${1}", &["${1}"]),
        ("id={0}, n={1}", "id={0}, n={1}", &["id={0}, n={1}"]),
        ("{0}{1}", "{0} {0}{1}", &["{0}{1}"]),
        // The brace after the backslash is text already.
        (r"a\{{0}", "a{ a{{0}", &["a{{0}"]),
    ]);
}

/// The text can be repeated, and what is before it is not.
#[test]
fn what_is_around_a_zero_or_a_one_in_braces_keeps_its_meaning() {
    check(&[
        ("a+b{0}", "aab aab{0}", &["aab{0}"]),
        ("(x{1})+", "x x{1}x{1}", &["x{1}x{1}"]),
        ("a{2}|b{0}", "aa b b{0}", &["aa", "b{0}"]),
        ("(?i)X{1}", "x x{1}", &["x{1}"]),
    ]);
}

#[test]
fn the_offset_of_a_fault_after_a_zero_in_braces_points_into_the_pattern_as_typed() {
    for (pattern, offset) in [("x{0}(", 4), ("{{1}}[a", 5), ("é{0}é(", 7)] {
        let fault = find(&TextStore::from_bytes(b"x"), &regex(pattern)).unwrap_err();
        assert_eq!(fault.offset, offset, "{pattern}: {fault}");
    }
    let found = found("ab{0}c", "b{0}c");
    assert_eq!(found.as_deref(), Ok(&["b{0}c"][..]));
}
