//! True formulas put at random among prices, shell variables and ordinary
//! markdown are all found, with their places, and nothing else changes
//! (markdown 6, formulas-in-the-model).
//!
//! The rule is written down twice more here: `test-support/formulas.rs`
//! writes documents of which it knows the formulas, in all places a formula
//! can be; [`formulas_of`] reads a paragraph of any dollar signs, backticks
//! and backslashes and says what the formulas are.

#[path = "common/formulas.rs"]
mod formulas;
#[path = "../../../test-support/formulas.rs"]
mod written;

use std::ops::Range;

use formulas::{Found, change_texts, doc, found, without_formulas};
use pathlamp_text::{WidthOptions, graphemes, width_of};
use proptest::prelude::*;
use written::{Form, documents, restored};

/// What the tests compare of a formula: its bytes, and its TeX, where one
/// blank is as good as another.
fn place_and_tex(formula: &Found) -> (Range<usize>, String) {
    let source = formula.source.start.offset..formula.source.end.offset;
    (source, one_blank(&formula.tex))
}

fn one_blank(tex: &str) -> String {
    tex.split_whitespace().collect::<Vec<_>>().join(" ")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    #[test]
    fn formulas_among_prices_are_all_found_with_their_places(written in documents()) {
        let found: Vec<_> = found(&doc(&written.md).blocks)
            .iter()
            .map(|formula| {
                let form = match (formula.block, &formula.fence) {
                    (false, _) => Form::Inline,
                    (true, None) => Form::Alone,
                    (true, Some(_)) => Form::Fenced,
                };
                (form, place_and_tex(formula))
            })
            .collect();
        let expected: Vec<_> = written
            .formulas
            .iter()
            .map(|f| (f.form, (f.source.clone(), one_blank(&f.tex))))
            .collect();
        prop_assert_eq!(found, expected, "{:?}", written.md);
    }

    /// The document without formulas is that of the same text with nothing
    /// that is markup in a formula.
    #[test]
    fn all_but_the_formulas_is_what_it_was(written in documents()) {
        let with = doc(&written.md);
        prop_assert_eq!(found(&with.blocks).len(), written.formulas.len());
        let mut before = doc(&written.plain).blocks;
        change_texts(&mut before, &restored);
        prop_assert_eq!(without_formulas(with.blocks), before, "{:?}", written.md);
    }

    #[test]
    fn the_formulas_of_a_paragraph_are_those_of_the_rule(
        pieces in prop::collection::vec(piece(), 0..24),
    ) {
        // It starts with a mark, so that no line of it is a list or code.
        let md = format!(".{}", pieces.concat());
        let md = md.trim_end();
        let (expected, read) = formulas_of(md);
        let found: Vec<_> = found(&doc(md).blocks)
            .iter()
            .map(place_and_tex)
            .filter(|(source, _)| source.start < read)
            .collect();
        prop_assert_eq!(found, expected, "{:?}", md);
    }
}

fn piece() -> impl Strategy<Value = &'static str> {
    prop::sample::select(
        &[
            "$",
            "$",
            "$",
            "$",
            "$",
            "$$",
            "$$",
            "a",
            "b",
            "1",
            "é",
            " ",
            " ",
            "`",
            "`",
            "``",
            "\\",
            "-",
            "(",
            ")",
            "{",
            "}",
            "\"",
            "'",
            "日",
            "１",
            "ｱ",
            "e\u{301}",
            "か\u{3099}",
            "\u{1100}\u{1161}\u{11b9}",
            "값",
            "😀",
            "\nz",
            "\r\nz",
            "\n$$",
            "$$\nz",
        ][..],
    )
}

/// The formulas of the paragraph `md`, in which nothing but dollar signs,
/// backticks and backslashes is markdown; and how far that is said: up to the
/// first backticks that no others close. After those comrak 1.4 takes only one
/// more code span for one, which is not a matter of formulas.
///
/// Read from the left: a backslash escapes the mark after it. Backticks are
/// code up to the next as many. A dollar sign with backticks after it is a
/// formula if one ends that code. Else one or two dollar signs are one with
/// the first after them that are as many and not escaped. They have no blank
/// just within the marks, but for two that begin a line and end one. More are
/// no mark at all. In no form is a letter or a digit right outside the marks,
/// unless it is two cells wide with its marks, nor a `{` or a `(` right after
/// them; what is within does not begin with a `)`, a `}` or a quote, nor end
/// with a `(`, a `{` or a double quote that is not escaped, or with a `'` after
/// a blank. What is no mark is text, and reading goes on after it.
fn formulas_of(md: &str) -> (Vec<(Range<usize>, String)>, usize) {
    let run = |at: usize, of: char| md[at..].len() - md[at..].trim_start_matches(of).len();
    let blank = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let of_a_word = |grapheme: &str| {
        let cells = width_of(grapheme, WidthOptions::default());
        grapheme.starts_with(char::is_alphanumeric) && cells < 2
    };
    let alone = |marks: Range<usize>| {
        let before = graphemes(&md[..marks.start]).last();
        let after = graphemes(&md[marks.end..]).next();
        !before.is_some_and(of_a_word)
            && !after.is_some_and(|c| of_a_word(c) || matches!(c, "{" | "("))
    };
    let whole_lines = |marks: Range<usize>| {
        let rest = md[marks.end..].split('\n').next().unwrap_or("");
        (marks.start == 0 || md[..marks.start].ends_with('\n')) && rest.trim().is_empty()
    };
    // The end of the code whose text starts at `from`.
    let code_end = |from: usize, ticks: usize| {
        let mut at = from;
        while let Some(next) = md[at..].find('`') {
            let count = run(at + next, '`');
            at += next + count;
            if count == ticks {
                return Some(at);
            }
        }
        None
    };
    let dollars_end = |from: usize, dollars: usize| {
        let mut at = from;
        while let Some(c) = md[at..].chars().next() {
            if c == '\\' {
                at += 1;
                at += md[at..].chars().next().map_or(0, char::len_utf8);
            } else if md[at..].starts_with(&"$$"[..dollars]) {
                return Some(at + dollars);
            } else {
                at += c.len_utf8();
            }
        }
        None
    };
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(c) = md[at..].chars().next() {
        let start = at;
        match c {
            '\\' => {
                let mark = |c: char| c.is_ascii_punctuation();
                at += if md[at + 1..].starts_with(mark) { 2 } else { 1 };
            }
            '`' => {
                let ticks = run(at, '`');
                let Some(end) = code_end(at + ticks, ticks) else {
                    return (out, start);
                };
                at = end;
            }
            '$' => {
                let dollars = run(at, '$');
                at += dollars;
                let ticks = run(at, '`');
                let in_code = dollars == 1 && ticks > 0;
                let (from, end, marks) = if in_code {
                    let end = code_end(at + ticks, ticks).filter(|&end| md[end..].starts_with('$'));
                    (at + ticks, end.map(|end| end + 1), ticks + 1)
                } else if dollars <= 2 {
                    (at, dollars_end(at, dollars), dollars)
                } else {
                    (at, None, 0)
                };
                let Some(end) = end else { continue };
                let within = &md[from..end - marks];
                let blank_ends = blank(within.chars().next()) || blank(within.chars().next_back());
                let last = within.chars().next_back();
                let but_last = &within[..within.len() - last.map_or(0, char::len_utf8)];
                let backslashes = but_last.len() - but_last.trim_end_matches('\\').len();
                let quote_end = match last {
                    Some('(' | '{' | '"') => backslashes.is_multiple_of(2),
                    Some('\'') => but_last.ends_with(char::is_whitespace),
                    _ => false,
                };
                let may_have_blanks = in_code || dollars == 2 && whole_lines(start..end);
                if within.is_empty()
                    || blank_ends && !may_have_blanks
                    || !alone(start..end)
                    || within.starts_with([')', '}', '"', '\''])
                    || quote_end
                {
                    continue;
                }
                out.push((start..end, one_blank(within)));
                at = end;
            }
            _ => at += c.len_utf8(),
        }
    }
    (out, md.len())
}
