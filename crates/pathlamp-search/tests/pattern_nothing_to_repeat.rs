//! A `*`, `+` or `?` with nothing before it to repeat is text in a regular
//! expression, as in vim: at the start, after `(`, a group's name or
//! flags, `|`, and after `^`, which is a place and no character.
//! `pattern_operators_guards.rs` has what stays as it was.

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
fn an_operator_at_the_start_is_text() {
    check(&[
        ("*", "a * b", &["*"]),
        ("+", "a + b", &["+"]),
        ("?", "what?", &["?"]),
        ("*p", "p *p", &["*p"]),
        ("+x", "xx +x", &["+x"]),
        ("?x", "x ?x", &["?x"]),
        ("* item", "* item", &["* item"]),
        // After text, it repeats that.
        ("*a+", "a *aa", &["*aa"]),
    ]);
}

#[test]
fn an_operator_at_the_start_of_a_group_or_a_branch_is_text() {
    check(&[
        // The parentheses are a group, as around any other text.
        ("(*p)", "p *p", &["*p"]),
        ("(+x)y", "xy +xy", &["+xy"]),
        ("(?:*p)", "p *p", &["*p"]),
        ("(?:?p)", "p ?p", &["?p"]),
        ("(?i)*P", "p *p", &["*p"]),
        ("(?i:+P)", "p +p", &["+p"]),
        ("(?P<n>*p)", "p *p", &["*p"]),
        ("(?<n>*p)", "p *p", &["*p"]),
        ("a|*b", "b a *b", &["a", "*b"]),
        ("a|+", "a + b", &["a", "+"]),
        ("(a|?)b", "b ab ?b", &["ab", "?b"]),
    ]);
}

/// vim does so too. The `regex` crate repeats the `^`, which is of no use:
/// `^*` would match nothing, and `^+add` every line that begins with `add`.
#[test]
fn an_operator_after_the_start_of_a_line_is_text() {
    check(&[
        ("^*", "* a\nb *\n* c", &["*", "*"]),
        ("^* item", "item\n* item\n- * item", &["* item"]),
        ("^+add", "add\n+add\n +add", &["+add"]),
        ("^?x", "x\n?x", &["?x"]),
        ("a|^*b", "b\n*b a", &["*b", "a"]),
        ("(^+x)", "x\n+x", &["+x"]),
    ]);
}

/// Bold text in markdown, and an increment. What the second of two does
/// is not said here: only that what was typed is found, from its start.
#[test]
fn two_operators_in_a_row_find_what_was_typed_from_its_start() {
    for (pattern, text, starts) in [
        ("**bold**", "say **bold** now", "**bold"),
        ("++i", "do ++i", "++i"),
        ("*?", "a*?", "*"),
        ("**", "a ** b", "**"),
    ] {
        let found = found(text, pattern);
        let first = found.as_ref().ok().and_then(|found| found.first());
        assert!(
            first.is_some_and(|first| first.starts_with(starts)),
            "{pattern}: {found:?}"
        );
    }
}

/// The offset is one of the pattern as typed, whatever is done to the
/// operators before the fault.
#[test]
fn the_offset_of_a_fault_after_an_operator_points_into_the_pattern_as_typed() {
    for (pattern, offset) in [
        ("*(", 1),
        ("a|*b(", 4),
        ("+é(", 3),
        ("^*[a", 2),
        ("(?i)*{x}()[a", 10),
    ] {
        let fault = find(&TextStore::from_bytes(b"x"), &regex(pattern)).unwrap_err();
        assert_eq!(fault.offset, offset, "{pattern}: {fault}");
    }
}
