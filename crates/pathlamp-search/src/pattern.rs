//! The regular expression that is compiled for a pattern as typed, for
//! every `mode=regex`. It is the syntax of the `regex` crate, but
//!
//! * a `{` that begins no repetition, an operator with nothing to repeat
//!   and an empty pair of parentheses are text, and so is `{0}` or `{1}`
//!   after a character that is typed as itself;
//! * a match stays within its line unless the pattern names a line end:
//!   `\n`, `\r`, the character itself or its code, alone or in a class,
//!   `(?s)` with a dot, or a bracketed class that has every character.
//!
//! The first is done to the pattern as a string, the second to its syntax
//! tree, so that nothing has to be written in the syntax of a class.

use std::convert::Infallible;

use regex_syntax::ast::parse::Parser;
use regex_syntax::ast::{
    self, Ast, ClassBracketed, ClassSet, ClassSetBinaryOp, ClassSetBinaryOpKind, ClassSetItem,
    ClassSetUnion, Literal, LiteralKind, RepetitionKind, RepetitionRange, Visitor,
};
use regex_syntax::hir::translate::{Translator, TranslatorBuilder};
use regex_syntax::hir::{Class, HirKind};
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

/// The regular expression for the pattern `typed`, in which nothing is left
/// to the flags it is compiled with. The offset of an error is one in
/// `typed`.
pub(crate) fn body(typed: &str, ignore_case: bool) -> Result<String, PatternError> {
    let mut text = text_offsets(typed);
    let (mut pattern, mut ast) = parse(typed, &text)?;
    let mut braces = Vec::new();
    find_braces_of_text(&ast, &mut braces);
    if !braces.is_empty() {
        let braces = braces.into_iter().map(|at| typed_offset(at, &text));
        text = text.iter().copied().chain(braces).collect();
        text.sort_unstable();
        (pattern, ast) = parse(typed, &text)?;
    }
    keep_within_line(&mut ast);
    let hir = TranslatorBuilder::new()
        .case_insensitive(ignore_case)
        .multi_line(true)
        .crlf(true)
        .build()
        .translate(&pattern, &ast)
        .map_err(|e| PatternError {
            offset: typed_offset(e.span().start.offset, &text),
            message: e.kind().to_string(),
        })?;
    Ok(format!("(?-i:{hir})"))
}

/// `typed` with a backslash before each character at the offsets `text`, and
/// its syntax tree.
fn parse(typed: &str, text: &[usize]) -> Result<(String, Ast), PatternError> {
    let pattern = with_backslashes(typed, text);
    match Parser::new().parse(&pattern) {
        Ok(ast) => Ok((pattern, ast)),
        Err(e) => Err(PatternError {
            offset: typed_offset(e.span().start.offset, text),
            message: e.kind().to_string(),
        }),
    }
}

/// Adds to `braces` where in `ast` a `{0}` or `{1}` is text: after a
/// character that is typed as itself. Returns whether `ast` ends in such a
/// character, which the `}` of one that is text is.
fn find_braces_of_text(ast: &Ast, braces: &mut Vec<usize>) -> bool {
    let mut find_in = |asts: &[Ast]| {
        for ast in asts {
            find_braces_of_text(ast, braces);
        }
        false
    };
    match ast {
        Ast::Alternation(alternation) => find_in(&alternation.asts),
        Ast::Concat(concat) => find_in(&concat.asts),
        Ast::Group(group) => find_in(std::slice::from_ref(&group.ast)),
        Ast::Literal(literal) => matches!(
            literal.kind,
            LiteralKind::Verbatim | LiteralKind::Meta | LiteralKind::Superfluous
        ),
        Ast::Repetition(repetition) => {
            let is_text = find_braces_of_text(&repetition.ast, braces)
                && matches!(
                    repetition.op.kind,
                    RepetitionKind::Range(RepetitionRange::Exactly(0 | 1))
                );
            if is_text {
                braces.push(repetition.op.span.start.offset);
            }
            // With a `?` after it, that is what the pattern ends in.
            is_text && repetition.greedy
        }
        _ => false,
    }
}

/// Takes the line ends that it does not name out of each class of `ast`.
fn keep_within_line(ast: &mut Ast) {
    let class = match ast {
        Ast::Repetition(repetition) => return keep_within_line(&mut repetition.ast),
        Ast::Group(group) => return keep_within_line(&mut group.ast),
        Ast::Alternation(alternation) => {
            return alternation.asts.iter_mut().for_each(keep_within_line);
        }
        Ast::Concat(concat) => return concat.asts.iter_mut().for_each(keep_within_line),
        Ast::ClassPerl(class) => ClassSetItem::Perl((**class).clone()),
        Ast::ClassUnicode(class) => ClassSetItem::Unicode((**class).clone()),
        Ast::ClassBracketed(class) if has_every_character(class) => return,
        Ast::ClassBracketed(class) => ClassSetItem::Bracketed(class.clone()),
        _ => return,
    };
    let span = *ast.span();
    let Ok(named) = ast::visit(ast, Named::default());
    let line_ends = ['\r', '\n'].into_iter().filter(|c| !named.contains(c));
    let line_ends = ClassSetUnion {
        span,
        items: line_ends
            .map(|c| {
                ClassSetItem::Literal(Literal {
                    span,
                    kind: LiteralKind::Verbatim,
                    c,
                })
            })
            .collect(),
    };
    *ast = Ast::class_bracketed(ClassBracketed {
        span,
        negated: false,
        kind: ClassSet::BinaryOp(ClassSetBinaryOp {
            span,
            kind: ClassSetBinaryOpKind::Difference,
            lhs: Box::new(ClassSet::Item(class)),
            rhs: Box::new(ClassSet::Item(ClassSetItem::Union(line_ends))),
        }),
    });
}

/// Whether `class` is a way to write "any character", as `[\s\S]`.
fn has_every_character(class: &ClassBracketed) -> bool {
    let class = Ast::class_bracketed(class.clone());
    let hir = Translator::new().translate("", &class);
    hir.is_ok_and(|hir| match hir.kind() {
        HirKind::Class(Class::Unicode(class)) => class
            .ranges()
            .iter()
            .any(|range| (range.start(), range.end()) == ('\0', char::MAX)),
        _ => false,
    })
}

/// Collects the characters written in a class, with all that is nested in
/// it. One that is written in a negated class is not in that class, so it
/// does not matter that it counts as named.
#[derive(Default)]
struct Named(Vec<char>);

impl Visitor for Named {
    type Output = Vec<char>;
    type Err = Infallible;

    fn finish(self) -> Result<Vec<char>, Infallible> {
        Ok(self.0)
    }

    fn visit_class_set_item_pre(&mut self, item: &ClassSetItem) -> Result<(), Infallible> {
        match item {
            ClassSetItem::Literal(literal) => self.0.push(literal.c),
            ClassSetItem::Range(range) => self.0.extend([range.start.c, range.end.c]),
            _ => {}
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

    #[test]
    fn a_zero_or_a_one_in_braces_is_text_only_after_a_character_typed_as_itself() {
        for (pattern, text, matches) in [
            (r"\.{1}", "a. .{1}", &[".{1}"][..]),
            (r"\-{0}", "- -{0}", &["-{0}"]),
            ("x{01}{00}", "x x{01}{00}", &["x{01}{00}"]),
            ("a{1}+", "a{1}} a", &["a{1}}"]),
            ("a{1}?{1}", "a{1}", &["a{1}"]),
            ("]{1}", "] ]{1}", &["]{1}"]),
            ("[a-z]{1}", "a{1}", &["a"]),
            (r"\d{1}", "1{1}", &["1", "1"]),
            (r"\pL{1}", "a{1}", &["a"]),
            (r"\x41{1}", "A{1}", &["A"]),
            (r"\t{1}", "\t{1}", &["\t"]),
            (".{1}", "a{", &["a", "{"]),
            ("(ab){1}", "ab{1}", &["ab"]),
            ("b(a){0}", "ba", &["b"]),
            ("a{2}{1}", "aa{1}", &["aa"]),
            (r"(?x) \d {1}", "1 {1}", &["1", "1"]),
        ] {
            assert_eq!(found(text, pattern), matches, "{pattern}");
        }
    }
}
