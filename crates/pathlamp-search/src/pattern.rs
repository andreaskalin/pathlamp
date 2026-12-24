//! The regular expression that is compiled for a pattern as typed.

#[cfg(test)]
mod tests {
    use crate::{Mode, Query, find};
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
    fn a_group_begins_with_nothing_to_repeat() {
        for pattern in [
            "(?i){2}",
            "(?:{2})",
            "(?P<n>{2})",
            "(?<n>{2})",
            "(?i-s:{2})",
            "a?(?i){2}",
        ] {
            assert_eq!(found("a {2}", pattern).last(), Some(&"{2}"), "{pattern}");
        }
    }

    #[test]
    fn what_looks_like_a_group_in_a_class_does_not_hide_a_brace_after_it() {
        for pattern in ["[(?]{x}", "[(?i)]{x}", "[(|]{x}", "[(?<]{x}"] {
            assert_eq!(found("({x}", pattern), ["({x}"], "{pattern}");
        }
        assert_eq!(found("(( (", "[(?i)]{2}"), ["(("]);
    }

    #[test]
    fn a_word_boundary_keeps_its_brace_only_with_the_name_of_one() {
        assert_eq!(found("ab b{x}", r"\bb\b{x}"), ["b{x}"]);
        for name in ["start", "end", "start-half", "end-half"] {
            assert!(
                found("a {b}", &format!(r"\b{{{name}}}a?"))
                    .iter()
                    .all(|m| *m == "a"),
                "{name}"
            );
        }
    }

    /// As in vim, where a repetition after them is of the last.
    #[test]
    fn a_pair_of_parentheses_is_two_characters() {
        assert_eq!(found("foo foo( foo()", "foo()?"), ["foo(", "foo()"]);
    }

    #[test]
    fn an_error_says_what_is_wrong_and_where_in_the_pattern_as_typed() {
        for (pattern, message, offset) in [
            ("foo(", "unclosed group", 3),
            ("{x}() é(", "unclosed group", 8),
            (r"{}\p{Foo}", "Unicode property not found", 2),
            ("{a{3,2}", "invalid repetition count range", 2),
        ] {
            let error = find(&TextStore::from_bytes(b"x"), &regex(pattern)).unwrap_err();
            assert_eq!(error.offset, offset, "{pattern}: {error}");
            assert!(error.message.starts_with(message), "{pattern}: {error}");
        }
    }
}
