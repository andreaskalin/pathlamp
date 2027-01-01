//! In-document matching: the layer-1 primitive behind `text.search`.
//! [`find`] returns every match of a pattern in a [`TextStore`] as
//! [`Range`]s. Pure: no I/O, no state between calls. Project search,
//! which walks and reads a tree, is [`tree`]; the list of past searches is
//! [`history`]; fuzzy matching of short strings is [`fuzzy`].

use std::borrow::Cow;

use pathlamp_text::{Pos, Range, TextStore};

pub mod fuzzy;
pub mod history;
mod pattern;
mod session;
mod shown;
pub mod tree;

pub use session::{Direction, Found, Session, first_from, newest, overlapping, step};
pub use shown::{Reached, Stopped};

/// How the pattern is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Literal text: metacharacters match themselves.
    #[default]
    Plain,
    /// A regular expression.
    Regex,
}

/// How letter case is treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Case {
    /// Insensitive unless the pattern contains an upper-case letter.
    #[default]
    Smart,
    Sensitive,
    Insensitive,
}

/// What to search for and how.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    pub pattern: String,
    pub mode: Mode,
    pub case: Case,
    /// Match only on word boundaries.
    pub word: bool,
}

/// An invalid regular expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternError {
    /// Byte offset of the fault in the pattern.
    pub offset: usize,
    pub message: String,
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (at byte {})", self.message, self.offset)
    }
}

impl std::error::Error for PatternError {}

/// Every match of `query` in `text`, in order; they do not overlap. A match
/// of no character counts on an empty line only, and is the place where the
/// line starts. An empty pattern matches nothing. In regex mode `^` and `$`
/// match at line boundaries, and a match stays within its line unless the
/// pattern names a line end.
pub fn find(text: &TextStore, query: &Query) -> Result<Vec<Range>, PatternError> {
    Ok(Matcher::for_text(query, text)?.find(text))
}

/// Whether `query` is known not to match in `text` without compiling it:
/// a long literal with no line break in it, of more characters than any
/// line has bytes (in another case a character can have fewer bytes, but
/// is still one). One that may be too large to compile is not judged: that
/// is an error, also when no line is long enough.
fn is_longer_than_every_line(query: &Query, text: &TextStore) -> bool {
    /// Compiling a shorter pattern costs about what the look at every
    /// line does.
    const LONG: usize = 1_024;
    let Some(pattern) = literal(query) else {
        return false;
    };
    pattern.len() >= LONG
        && !pattern.contains(['\n', '\r'])
        && surely_compiles(&pattern)
        && pattern.chars().count() > text.longest_line_len()
}

/// The text that `query` looks for, when it looks for one text: a plain
/// pattern, or a regular expression with no special character in it
/// without a backslash before it.
fn literal(query: &Query) -> Option<Cow<'_, str>> {
    match query.mode {
        Mode::Plain => Some(Cow::Borrowed(&query.pattern)),
        Mode::Regex => pattern::text(&query.pattern).map(Cow::Owned),
    }
}

/// Whether the literal `pattern` is well within what [`regex::Regex`]
/// compiles, 10 MiB. Measured, with case ignored, a byte takes at most
/// 80 bytes, and at most 236 in a `k`, an `s` or a character that is not
/// ASCII, which have other cases outside ASCII.
fn surely_compiles(pattern: &str) -> bool {
    let folding = |b: &u8| !b.is_ascii() || matches!(b, b'k' | b'K' | b's' | b'S');
    let folding = pattern.as_bytes().iter().filter(|b| folding(b)).count();
    80 * pattern.len() + 160 * folding <= 8 << 20
}

/// A line of the text with at least one match in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchedLine {
    /// 1-based line number.
    pub line: usize,
    /// The line without its terminator.
    pub text: String,
    /// The matches that touch the line, whole (one spanning lines is in
    /// each of them), in order.
    pub ranges: Vec<Range>,
}

/// The lines of `text` that `query` matches in, in source order, each
/// once. A match across lines puts every line it touches in the list.
pub fn matching_lines(text: &TextStore, query: &Query) -> Result<Vec<MatchedLine>, PatternError> {
    Ok(Matcher::new(query)?.all_lines(text))
}

/// A query compiled once, for matching many texts: what a project
/// search uses, so that the pattern is not compiled again per file.
#[derive(Debug, Clone)]
pub struct Matcher {
    /// `None` when nothing matches: an empty pattern, or one known not to
    /// match in the text it is for ([`Matcher::for_text`]).
    regex: Option<regex::Regex>,
    /// No match can span a line break; see [`Matcher::is_line_bound`].
    line_bound: bool,
}

impl Matcher {
    /// [`Matcher::new`] for matching `text` alone: a long pattern that is
    /// known not to match in it is not compiled.
    pub fn for_text(query: &Query, text: &TextStore) -> Result<Matcher, PatternError> {
        if is_longer_than_every_line(query, text) {
            return Ok(Matcher::of_nothing());
        }
        Matcher::new(query)
    }

    fn of_nothing() -> Matcher {
        Matcher {
            regex: None,
            line_bound: true,
        }
    }

    /// Compiles `query`; an empty pattern compiles to a matcher that
    /// matches nothing.
    pub fn new(query: &Query) -> Result<Matcher, PatternError> {
        if query.pattern.is_empty() {
            return Ok(Matcher::of_nothing());
        }
        let (regex, body) = compile(query)?;
        let line_bound = regex_syntax::ParserBuilder::new()
            .case_insensitive(is_insensitive(query))
            .build()
            .parse(&body)
            .is_ok_and(|hir| stays_in_line(&hir));
        Ok(Matcher {
            regex: Some(regex),
            line_bound,
        })
    }

    /// Whether the lines of a text can be matched one at a time, each
    /// with its terminator, with the results of matching the whole
    /// text. That holds when the compiled pattern cannot match a line
    /// end (one that names none cannot) and has no assertion about the
    /// start or end of the whole text (`\A`, `\z`, or `^` and `$` with
    /// multi-line mode turned off). This is read from the parsed pattern,
    /// not guessed from its text.
    pub fn is_line_bound(&self) -> bool {
        self.line_bound
    }

    /// What [`find`] gives for this matcher's query.
    pub fn find(&self, text: &TextStore) -> Vec<Range> {
        self.regex
            .as_ref()
            .map_or_else(Vec::new, |regex| ranges(regex, text))
    }

    /// What [`matching_lines`] gives for this matcher's query. `keep_going`
    /// is asked as by [`Matcher::overlapping`].
    pub fn lines(
        &self,
        text: &TextStore,
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<Vec<MatchedLine>, Stopped> {
        let Some(regex) = &self.regex else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        for piece in self.pieces(text, &(0..usize::MAX), Direction::Forward) {
            for span in shown::matches(regex, text, piece, &mut keep_going) {
                found.push(span?);
            }
        }
        let mut lines: Vec<MatchedLine> = Vec::new();
        for range in with_positions(text, found) {
            let last = if range.end.col == 1 && range.end.line > range.start.line {
                range.end.line - 1
            } else {
                range.end.line
            };
            for line in range.start.line..=last {
                match lines.last_mut() {
                    Some(l) if l.line == line => l.ranges.push(range),
                    _ => lines.push(MatchedLine {
                        line,
                        text: text.line_text(line).unwrap_or_default().to_owned(),
                        ranges: vec![range],
                    }),
                }
            }
        }
        Ok(lines)
    }

    /// [`Matcher::lines`] to its end.
    pub(crate) fn all_lines(&self, text: &TextStore) -> Vec<MatchedLine> {
        self.lines(text, || true).expect("it is never told to stop")
    }
}

/// Every match of `regex` in `text`.
fn ranges(regex: &regex::Regex, text: &TextStore) -> Vec<Range> {
    let all = 0..text.text().len();
    let mut never_stop = || true;
    let matches = shown::matches(regex, text, all, &mut never_stop);
    with_positions(text, matches.map_while(Result::ok))
}

/// The ranges of `spans`, byte offsets in `text` in their order. Each
/// position is counted on from the one before, so that many in one long
/// line cost what the line does.
fn with_positions(
    text: &TextStore,
    spans: impl IntoIterator<Item = std::ops::Range<usize>>,
) -> Vec<Range> {
    let mut known = Pos {
        offset: 0,
        line: 1,
        col: 1,
    };
    let to_range = |span: std::ops::Range<usize>| {
        let start = text.offset_to_pos_from(known, span.start).ok()?;
        known = text.offset_to_pos_from(start, span.end).ok()?;
        Some(Range { start, end: known })
    };
    spans.into_iter().filter_map(to_range).collect()
}

/// The most memory each automaton of a pattern may take for its states,
/// in bytes: twice the default of the `regex` crate. A pattern with more
/// states than there is room for is slow, and some have that at any limit.
const AUTOMATON_MEMORY: usize = 4 << 20;

/// `query` compiled, and the regular expression it was compiled from.
fn compile(query: &Query) -> Result<(regex::Regex, String), PatternError> {
    let body = match literal(query) {
        Some(text) => regex::escape(&text),
        None => pattern::body(&query.pattern, is_insensitive(query))?,
    };
    let body = if query.word {
        format!(r"\b(?:{body})\b")
    } else {
        body
    };
    let regex = regex::RegexBuilder::new(&body)
        .case_insensitive(is_insensitive(query))
        .dfa_size_limit(AUTOMATON_MEMORY)
        .build()
        .map_err(|e| PatternError {
            offset: 0,
            message: e.to_string(),
        })?;
    Ok((regex, body))
}

/// Whether no match of `hir` can hold a line end, and it asserts nothing
/// about the start or end of the whole text, or of lines that end at a
/// line feed only.
fn stays_in_line(hir: &regex_syntax::hir::Hir) -> bool {
    use regex_syntax::hir::{Class, HirKind, Look};
    match hir.kind() {
        HirKind::Empty => true,
        HirKind::Literal(literal) => !literal.0.iter().any(|b| matches!(b, b'\n' | b'\r')),
        HirKind::Class(Class::Unicode(class)) => !class.iter().any(|r| {
            (r.start()..=r.end()).contains(&'\n') || (r.start()..=r.end()).contains(&'\r')
        }),
        HirKind::Class(Class::Bytes(class)) => !class.iter().any(|r| {
            (r.start()..=r.end()).contains(&b'\n') || (r.start()..=r.end()).contains(&b'\r')
        }),
        HirKind::Look(look) => {
            !matches!(look, Look::Start | Look::End | Look::StartLF | Look::EndLF)
        }
        HirKind::Repetition(repetition) => stays_in_line(&repetition.sub),
        HirKind::Capture(capture) => stays_in_line(&capture.sub),
        HirKind::Concat(subs) | HirKind::Alternation(subs) => subs.iter().all(stays_in_line),
    }
}

fn is_insensitive(query: &Query) -> bool {
    match query.case {
        Case::Sensitive => false,
        Case::Insensitive => true,
        Case::Smart => !has_upper_case(&query.pattern, query.mode),
    }
}

/// Whether the pattern asks for case sensitivity. In regex mode the
/// character after a backslash is an escape (`\W`, `\S`), not a letter
/// the reader typed.
fn has_upper_case(pattern: &str, mode: Mode) -> bool {
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if mode == Mode::Regex && c == '\\' {
            chars.next();
        } else if c.is_uppercase() {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_matcher_gives_what_matching_lines_gives() {
        let text = store("a Foo foo\nb\nfoo c\n");
        for pattern in ["foo", "Foo", "o+", ""] {
            let query = Query {
                pattern: pattern.into(),
                mode: Mode::Regex,
                ..Query::default()
            };
            let matcher = Matcher::new(&query).unwrap();
            assert_eq!(
                matcher.lines(&text, || true).unwrap(),
                matching_lines(&text, &query).unwrap(),
                "{pattern}"
            );
        }
    }

    #[test]
    fn a_matcher_of_an_invalid_pattern_is_the_pattern_error() {
        let query = Query {
            pattern: "a(".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        assert_eq!(
            Matcher::new(&query).unwrap_err(),
            find(&store("a"), &query).unwrap_err()
        );
    }

    #[test]
    fn matching_lines_lists_each_line_once_in_order_with_its_matches() {
        let s = "a foo foo\nb\nfoo c\n";
        let lines = matching_lines(&store(s), &q("foo")).unwrap();
        let shown: Vec<(usize, &str, usize)> = lines
            .iter()
            .map(|l| (l.line, l.text.as_str(), l.ranges.len()))
            .collect();
        assert_eq!(shown, [(1, "a foo foo", 2), (3, "foo c", 1)]);
    }

    #[test]
    fn matching_lines_of_a_match_across_lines_include_every_line_it_touches() {
        let lines = matching_lines(
            &store("x\na\nb\ny\n"),
            &Query {
                pattern: "a\nb".into(),
                ..Query::default()
            },
        )
        .unwrap();
        let numbers: Vec<usize> = lines.iter().map(|l| l.line).collect();
        assert_eq!(numbers, [2, 3]);
    }

    #[test]
    fn matching_lines_of_no_match_is_empty_and_a_bad_pattern_is_an_error() {
        assert!(matching_lines(&store("a\n"), &q("zzz")).unwrap().is_empty());
        let bad = Query {
            pattern: "(".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        assert!(matching_lines(&store("a\n"), &bad).is_err());
    }

    fn matcher(pattern: &str, mode: Mode) -> Matcher {
        Matcher::new(&Query {
            pattern: pattern.into(),
            mode,
            ..Query::default()
        })
        .unwrap()
    }

    #[test]
    fn patterns_that_stay_within_a_line_are_line_bound() {
        for pattern in ["foo", "a.b", "^a$", r"ab", "[ab]+", r"\S+", "a|b", ""] {
            assert!(matcher(pattern, Mode::Regex).is_line_bound(), "{pattern}");
        }
        assert!(matcher("a.b", Mode::Plain).is_line_bound());
    }

    #[test]
    fn patterns_that_can_match_a_newline_are_not_line_bound() {
        for pattern in [
            r"a
b", r"(?s)a.b", r"a[
 ]", r"
", r"(a|
)b", r"a\z", r"\Aa", r"(?-m)^a",
        ] {
            assert!(!matcher(pattern, Mode::Regex).is_line_bound(), "{pattern}");
        }
        assert!(
            !matcher(
                "a
b",
                Mode::Plain
            )
            .is_line_bound()
        );
    }

    proptest! {
        #[test]
        fn matching_lines_are_exactly_the_lines_containing_a_match(
            text in "[ab\n]{0,40}",
            pattern in "[ab]{1,2}",
        ) {
            let store = store(&text);
            let query = q(&pattern);
            let lines = matching_lines(&store, &query).unwrap();
            let numbers: Vec<usize> = lines.iter().map(|l| l.line).collect();
            let mut sorted = numbers.clone();
            sorted.dedup();
            prop_assert_eq!(&numbers, &sorted);
            prop_assert!(numbers.windows(2).all(|w| w[0] < w[1]));
            let expected: Vec<usize> = (1..=store.line_count())
                .filter(|&n| store.line_text(n).unwrap().contains(pattern.as_str()))
                .collect();
            prop_assert_eq!(numbers, expected);
        }
    }

    /// What a long paste into the search prompt is.
    #[test]
    fn a_long_regular_expression_that_is_only_text_is_not_compiled_in_vain() {
        let regex = |pattern: String| Query {
            pattern,
            mode: Mode::Regex,
            ..Query::default()
        };
        let long = "call\\(a, b\\) \\{ - # ".repeat(80);
        let text = store("a short line\n");
        assert!(is_longer_than_every_line(&regex(long.clone()), &text));
        for more in ["x?", ".", "|a", r"\w", "[a]", "\n", r"\n", "\\"] {
            let query = regex(format!("{long}{more}"));
            assert!(!is_longer_than_every_line(&query, &text), "{more:?}");
        }
        // The backslashes are not characters to match.
        let text = store(&long.replace('\\', ""));
        assert!(!is_longer_than_every_line(&regex(long.clone()), &text));
        assert_eq!(find(&text, &regex(long)).unwrap().len(), 1);
    }

    fn store(s: &str) -> TextStore {
        TextStore::from_bytes(s.as_bytes())
    }

    fn q(pattern: &str) -> Query {
        Query {
            pattern: pattern.into(),
            ..Query::default()
        }
    }

    fn slices<'a>(s: &'a str, ranges: &[Range]) -> Vec<&'a str> {
        ranges
            .iter()
            .map(|r| &s[r.start.offset..r.end.offset])
            .collect()
    }

    #[test]
    fn ranges_carry_offset_line_and_column_at_both_ends() {
        let s = "one\nthe markless idea\n";
        let found = find(&store(s), &q("markless")).unwrap();
        assert_eq!(found.len(), 1);
        let r = found[0];
        assert_eq!((r.start.offset, r.start.line, r.start.col), (8, 2, 5));
        assert_eq!((r.end.offset, r.end.line, r.end.col), (16, 2, 13));
    }

    #[test]
    fn columns_count_scalar_values() {
        let found = find(&store("åäö x\n"), &q("x")).unwrap();
        assert_eq!(found[0].start.col, 5);
        assert_eq!(found[0].start.offset, 7);
    }

    #[test]
    fn smart_case_is_sensitive_only_with_an_upper_case_letter() {
        let s = "doc Doc DOC";
        let t = store(s);
        let with = |p: &str| Query {
            pattern: p.into(),
            case: Case::Smart,
            ..Query::default()
        };
        assert_eq!(slices(s, &find(&t, &with("Doc")).unwrap()), ["Doc"]);
        assert_eq!(
            slices(s, &find(&t, &with("doc")).unwrap()),
            ["doc", "Doc", "DOC"]
        );
    }

    #[test]
    fn regex_escapes_do_not_make_smart_case_sensitive() {
        let s = "a1 A1";
        let query = Query {
            pattern: r"a\D".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        assert!(find(&store(s), &query).unwrap().is_empty());
        let query = Query {
            pattern: r"a\d".into(),
            ..query
        };
        assert_eq!(find(&store(s), &query).unwrap().len(), 2);
    }

    #[test]
    fn explicit_case_modes() {
        let s = "doc Doc";
        let t = store(s);
        let with = |case| Query {
            pattern: "doc".into(),
            case,
            ..Query::default()
        };
        assert_eq!(find(&t, &with(Case::Sensitive)).unwrap().len(), 1);
        assert_eq!(find(&t, &with(Case::Insensitive)).unwrap().len(), 2);
    }

    #[test]
    fn plain_mode_treats_metacharacters_literally() {
        let s = "a.b (c) axb";
        let t = store(s);
        assert_eq!(slices(s, &find(&t, &q("a.b")).unwrap()), ["a.b"]);
        assert_eq!(slices(s, &find(&t, &q("(c)")).unwrap()), ["(c)"]);
    }

    #[test]
    fn regex_mode_compiles_the_pattern() {
        let s = "a.b axb";
        let query = Query {
            pattern: "a.b".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        assert_eq!(slices(s, &find(&store(s), &query).unwrap()), ["a.b", "axb"]);
    }

    #[test]
    fn regex_anchors_match_at_line_boundaries() {
        let s = "ab\nab\n";
        let query = Query {
            pattern: "^ab$".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        assert_eq!(find(&store(s), &query).unwrap().len(), 2);
    }

    #[test]
    fn invalid_regex_reports_the_byte_offset() {
        let query = Query {
            pattern: "ab(".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        let e = find(&store("x"), &query).unwrap_err();
        assert_eq!(e.offset, 2);
        let query = Query {
            pattern: "(".into(),
            ..query
        };
        assert_eq!(find(&store("x"), &query).unwrap_err().offset, 0);
    }

    #[test]
    fn word_does_not_match_inside_a_longer_word() {
        let s = "docs doc, mydoc doc";
        let t = store(s);
        for mode in [Mode::Plain, Mode::Regex] {
            let query = Query {
                pattern: "doc".into(),
                mode,
                word: true,
                ..Query::default()
            };
            let found = find(&t, &query).unwrap();
            let starts: Vec<usize> = found.iter().map(|r| r.start.offset).collect();
            assert_eq!(starts, [5, 16]);
        }
    }

    #[test]
    fn word_applies_to_the_whole_alternation() {
        let s = "cat dog catdog";
        let query = Query {
            pattern: "cat|dog".into(),
            mode: Mode::Regex,
            word: true,
            ..Query::default()
        };
        assert_eq!(slices(s, &find(&store(s), &query).unwrap()), ["cat", "dog"]);
    }

    #[test]
    fn an_empty_pattern_and_empty_matches_yield_nothing() {
        assert!(find(&store("abc"), &q("")).unwrap().is_empty());
        let query = Query {
            pattern: "x*".into(),
            mode: Mode::Regex,
            ..Query::default()
        };
        assert!(find(&store("abc"), &query).unwrap().is_empty());
    }

    /// Whether `matched` satisfies a plain-mode query, judged without the
    /// regex crate.
    fn satisfies_plain(s: &str, r: &Range, query: &Query, insensitive: bool) -> bool {
        let matched = &s[r.start.offset..r.end.offset];
        let equal = if insensitive {
            matched.to_lowercase() == query.pattern.to_lowercase()
        } else {
            matched == query.pattern
        };
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let before = s[..r.start.offset].chars().next_back();
        let after = s[r.end.offset..].chars().next();
        let first = matched.chars().next().unwrap();
        let last = matched.chars().next_back().unwrap();
        let bounded = !query.word
            || (is_word(first) != before.is_some_and(is_word)
                && is_word(last) != after.is_some_and(is_word));
        equal && bounded
    }

    proptest! {
        #[test]
        fn every_plain_match_satisfies_the_query(
            s in "[a-cA-C .(_\n]{0,60}",
            pattern in "[a-cA-C.(_]{1,3}",
            case in prop_oneof![Just(Case::Smart), Just(Case::Sensitive), Just(Case::Insensitive)],
            word in any::<bool>(),
        ) {
            let query = Query { pattern: pattern.clone(), mode: Mode::Plain, case, word };
            let insensitive = match case {
                Case::Sensitive => false,
                Case::Insensitive => true,
                Case::Smart => !pattern.chars().any(char::is_uppercase),
            };
            let found = find(&store(&s), &query).unwrap();
            for r in &found {
                prop_assert!(satisfies_plain(&s, r, &query, insensitive), "{r:?} in {s:?}");
            }
            for pair in found.windows(2) {
                prop_assert!(pair[0].end.offset <= pair[1].start.offset);
            }
        }

        #[test]
        fn every_regex_match_satisfies_the_pattern(
            s in "[a-cA-C .\n]{0,60}",
            pattern in "[a-cA-C.]{1,3}",
            case in prop_oneof![Just(Case::Sensitive), Just(Case::Insensitive)],
            word in any::<bool>(),
        ) {
            let query = Query { pattern: pattern.clone(), mode: Mode::Regex, case, word };
            let anchored = {
                let body = if word { format!(r"\b(?:{pattern})\b") } else { pattern.clone() };
                let flag = if case == Case::Insensitive { "(?i)" } else { "" };
                regex::Regex::new(&format!("{flag}^(?:{body})$")).unwrap()
            };
            for r in find(&store(&s), &query).unwrap() {
                let start = r.start.offset;
                let end = r.end.offset;
                let lone = &s[start..end];
                if word {
                    let flag = if case == Case::Insensitive { "(?i)" } else { "" };
                    let around = regex::Regex::new(&format!(r"{flag}\b(?:{pattern})\b"))
                        .unwrap();
                    let m = around.find_at(&s, start);
                    prop_assert_eq!(m.map(|m| (m.start(), m.end())), Some((start, end)));
                } else {
                    prop_assert!(anchored.is_match(lone), "{lone:?} for {pattern:?}");
                }
            }
        }
    }
}
