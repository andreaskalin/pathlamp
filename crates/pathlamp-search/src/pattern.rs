//! The regular expression that is compiled for a pattern as typed, for
//! every `mode=regex`. It is the syntax of the `regex` crate, but a `{`
//! that begins no repetition, an operator with nothing to repeat and an
//! empty pair of parentheses are text, and a match stays within its line unless the pattern names a line end:
//! `\n`, `\r`, the character itself or its code, alone or in a class, or
//! `(?s)` with a dot. `^`, `$` and the dot are the `regex` crate's in its
//! CRLF mode, in which the result is to be compiled.

use std::convert::Infallible;

use regex_syntax::ast::parse::Parser;
use regex_syntax::ast::{self, Ast, ClassSetItem, Span, Visitor};
use regex_syntax::hir::translate::Translator;
use regex_syntax::is_meta_character;

use crate::PatternError;

/// The text that `typed` matches, when there is no special character in it
/// without a backslash before it.
pub(crate) fn text(typed: &str) -> Option<String> {
    let mut text = String::with_capacity(typed.len());
    let mut chars = typed.chars();
    while let Some(c) = chars.next() {
        text.push(match c {
            '\\' => chars.next().filter(|&c| is_meta_character(c))?,
            '.' | '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$' => {
                return None;
            }
            _ => c,
        });
    }
    Some(text)
}

/// The regular expression for the pattern `typed`. The offset of an error
/// is one in `typed`.
pub(crate) fn body(typed: &str) -> Result<String, PatternError> {
    let text = text_offsets(typed);
    let pattern = with_backslashes(typed, &text);
    let error = |offset: usize, message: String| PatternError {
        offset: typed_offset(offset, &text),
        message,
    };
    let ast = Parser::new()
        .parse(&pattern)
        .map_err(|e| error(e.span().start.offset, e.kind().to_string()))?;
    Translator::new()
        .translate(&pattern, &ast)
        .map_err(|e| error(e.span().start.offset, e.kind().to_string()))?;
    Ok(within_lines(&pattern, &ast))
}

/// `pattern`, whose syntax tree is `ast`, with the line ends taken out of
/// each class that does not name them.
fn within_lines(pattern: &str, ast: &Ast) -> String {
    let classes = match ast::visit(ast, Classes::default()) {
        Ok(classes) => classes,
        Err(never) => match never {},
    };
    let mut body = String::with_capacity(pattern.len());
    let mut copied = 0;
    for class in classes {
        let unnamed = match (class.names_lf, class.names_cr) {
            (false, false) => r"\r\n",
            (true, false) => r"\r",
            (false, true) => r"\n",
            (true, true) => continue,
        };
        let (start, end) = (class.span.start.offset, class.span.end.offset);
        body.push_str(&pattern[copied..start]);
        body.push_str(&format!("[{}--[{unnamed}]]", class.printed));
        copied = end;
    }
    body.push_str(&pattern[copied..]);
    body
}

/// A class of a pattern, with all that is nested in it, and the line ends
/// written in it. One that is written in a negated class is not in that
/// class, so it does not matter that it counts.
struct Class {
    span: Span,
    /// The class as the syntax tree has it: a comment after it, which can
    /// be in its span, is not in this.
    printed: String,
    names_lf: bool,
    names_cr: bool,
}

/// Collects the classes of a pattern, in order.
#[derive(Default)]
struct Classes(Vec<Class>);

impl Visitor for Classes {
    type Output = Vec<Class>;
    type Err = Infallible;

    fn finish(self) -> Result<Vec<Class>, Infallible> {
        Ok(self.0)
    }

    fn visit_pre(&mut self, ast: &Ast) -> Result<(), Infallible> {
        if let Ast::ClassUnicode(_) | Ast::ClassPerl(_) | Ast::ClassBracketed(_) = ast {
            self.0.push(Class {
                span: *ast.span(),
                printed: ast.to_string(),
                names_lf: false,
                names_cr: false,
            });
        }
        Ok(())
    }

    fn visit_class_set_item_pre(&mut self, item: &ClassSetItem) -> Result<(), Infallible> {
        let written = match item {
            ClassSetItem::Literal(literal) => [literal.c; 2],
            ClassSetItem::Range(range) => [range.start.c, range.end.c],
            _ => return Ok(()),
        };
        if let Some(class) = self.0.last_mut() {
            class.names_lf |= written.contains(&'\n');
            class.names_cr |= written.contains(&'\r');
        }
        Ok(())
    }
}

/// `typed` with a backslash before the character at each offset of `text`.
fn with_backslashes(typed: &str, text: &[usize]) -> String {
    let mut pattern = String::with_capacity(typed.len() + text.len());
    let mut copied = 0;
    for &at in text {
        pattern.push_str(&typed[copied..at]);
        pattern.push('\\');
        copied = at;
    }
    pattern.push_str(&typed[copied..]);
    pattern
}

/// The offset in the pattern as typed of `offset` in what
/// [`with_backslashes`] made of it.
fn typed_offset(offset: usize, text: &[usize]) -> usize {
    let added = text
        .iter()
        .enumerate()
        .take_while(|(before, at)| *at + before < offset);
    offset - added.count()
}

/// Where the special characters of `typed` are that are text: a `{` that
/// begins no repetition, both of an empty pair of parentheses, and each of
/// a run of `*`, `+` and `?` with nothing before it to repeat. In a class
/// these are text with a backslash or without one, so it does not matter
/// what is in a class.
fn text_offsets(typed: &str) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut at = 0;
    // Whether what is before `at` can be repeated.
    let mut repeatable = false;
    while let Some(first) = typed[at..].chars().next() {
        let rest = &typed[at..];
        let (len, is_text) = match first {
            '\\' => (escape_len(rest), false),
            '(' if rest.starts_with("()") => (2, true),
            '(' => (group_start_len(rest), false),
            '{' => (1, !(repeatable && is_repetition(rest))),
            '*' | '+' | '?' if !repeatable => {
                let after = rest.trim_start_matches(['*', '+', '?']);
                (rest.len() - after.len(), true)
            }
            _ => (first.len_utf8(), false),
        };
        if is_text {
            offsets.extend(at..at + len);
        }
        repeatable = is_text || !matches!(first, '(' | '|' | '^');
        at += len;
    }
    offsets
}

/// The length of the escape `rest` begins with, with its braces if it is
/// one that has them: `\p{L}`, `\x{41}`, `\b{start}`.
fn escape_len(rest: &str) -> usize {
    const BOUNDARIES: [&str; 4] = ["{start}", "{end}", "{start-half}", "{end-half}"];
    let mut chars = rest.chars().skip(1);
    let Some(kind) = chars.next() else {
        return rest.len();
    };
    let len = 1 + kind.len_utf8();
    let after = &rest[len..];
    let braces = match kind {
        'p' | 'P' | 'x' | 'u' | 'U' if after.starts_with('{') => {
            after.find('}').map_or(after.len(), |end| end + 1)
        }
        'b' => BOUNDARIES
            .iter()
            .find(|name| after.starts_with(**name))
            .map_or(0, |name| name.len()),
        _ => 0,
    };
    len + braces
}

/// The length of what begins the group at the start of `rest`: `(`, or
/// with its name or flags, `(?P<name>`, `(?i:`, and all of `(?i)`. Of what
/// begins no group it is that of `(?`, which is never text.
fn group_start_len(rest: &str) -> usize {
    let Some(inner) = rest.strip_prefix("(?") else {
        return 1;
    };
    let name = inner.strip_prefix("P<").or_else(|| inner.strip_prefix('<'));
    let after = match name {
        Some(name) => name.trim_start_matches(|c: char| c.is_alphanumeric() || "_.[]".contains(c)),
        None => inner.trim_start_matches(|c| "imsRUux-".contains(c)),
    };
    if after.starts_with([':', ')', '>']) {
        rest.len() - after.len() + 1
    } else {
        2
    }
}

/// Whether `rest` begins with `{n}`, `{n,}` or `{n,m}`.
fn is_repetition(rest: &str) -> bool {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let low = digits(&rest[1..]);
    let after = &rest[1 + low..];
    low > 0
        && (after.starts_with('}')
            || after
                .strip_prefix(',')
                .is_some_and(|high| high[digits(high)..].starts_with('}')))
}

#[cfg(test)]
mod tests {
    use crate::{Matcher, Mode, Query, find};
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

    #[test]
    fn only_the_line_end_that_is_named_is_matched() {
        let text = "a\n b\r\n c\r d";
        for (pattern, matches) in [
            (r"\w[\n]", &["a\n"][..]),
            (r"\w[\r]", &["b\r", "c\r"]),
            (r"\w[\s\n]+", &["a\n "]),
            (r"\w[\s\r]+", &["b\r", "c\r "]),
            (r"\w[\s\r\n]+", &["a\n ", "b\r\n ", "c\r "]),
            (r"\w[\s\x0A]", &["a\n"]),
            (r"\w[\s\x{d}]", &["b\r", "c\r"]),
            ("\\w[\\s\n]", &["a\n"]),
            (r"\w[ [\n]]", &["a\n"]),
            (r"\w[\n-\r]+", &["a\n", "b\r\n", "c\r"]),
            (r"\w\n\s", &["a\n "]),
            (r"\w\r\s*", &["b\r", "c\r "]),
        ] {
            assert_eq!(found(text, pattern), matches, "{pattern:?}");
        }
    }

    #[test]
    fn a_range_or_a_negated_class_names_no_line_end() {
        for pattern in [
            r"a[\x00-\x20]+",
            r"a[^\n]+",
            r"a[^\r]+",
            r"a[^b\r\n]+",
            r"a[\s&&[^\n]]+",
            r"a[[:cntrl:] ]+",
            r"(?x) a [ \s ]+ # the \n",
            r"(?-u:a[\s]+)",
            r"(?i)a\s+",
        ] {
            for end in ["\n", "\r\n", "\r"] {
                assert_eq!(
                    found(&format!("a {end}b"), pattern),
                    ["a "],
                    "{pattern} {end:?}"
                );
            }
        }
    }

    #[test]
    fn the_anchors_are_at_every_end_of_a_line() {
        assert_eq!(found("a \nb \r\nc \rd ", r"\s+$"), [" "; 4]);
        assert_eq!(found("a\nb\r\nc\rd", r"^\w$"), ["a", "b", "c", "d"]);
    }

    /// Read line by line, `foo` and `bar` would never meet.
    #[test]
    fn a_pattern_that_names_a_cr_is_not_line_bound() {
        for (pattern, line_bound) in [
            (r"foo\rbar", false),
            (r"foo[\s\r]bar", false),
            (r"(?s)foo.bar", false),
            (r"(?-R)^bar", false),
            (r"foo\sbar", true),
            (r"^foo[^x]$", true),
        ] {
            let matcher = Matcher::new(&regex(pattern)).unwrap();
            assert_eq!(matcher.is_line_bound(), line_bound, "{pattern}");
        }
    }

    /// The syntax tree has the comment as a part of the class.
    #[test]
    fn a_comment_after_a_class_stays_one() {
        for pattern in ["(?x)\\PL # none", "(?x)[^a] # none", "(?x)\\W # none"] {
            assert_eq!(found("a-\nb", pattern).first(), Some(&"-"), "{pattern}");
        }
    }

    #[test]
    fn a_whole_run_of_operators_with_nothing_to_repeat_is_text() {
        for (pattern, text, matches) in [
            ("**bold**", "bold **bold**", &["**bold"][..]),
            ("**bold**", "**bol **boldd", &["**bol", "**boldd"]),
            ("*?", "a* a*? ?", &["*?"]),
            ("++i", "+i ++i", &["++i"]),
            ("^+?x", "+x\n+?x", &["+?x"]),
            ("a|?*+b", "a ?*+b", &["a", "?*+b"]),
            // The last of the run is what is repeated.
            ("**{2}", "*** **", &["***"]),
        ] {
            assert_eq!(found(text, pattern), matches, "{pattern}");
        }
        let error = find(&TextStore::from_bytes(b"x"), &regex("(?*a)")).unwrap_err();
        assert_eq!(error.offset, 2, "{error}");
    }
}
