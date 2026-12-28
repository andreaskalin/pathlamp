//! Any selection in any text with drawings among it, diagrams and pictures of
//! formulas, blocks, in paragraphs and within lines (markdown 6, mermaid-copy,
//! room-for-pictures, formula-in-a-paragraph and room-in-a-line): it has the text of its range,
//! takes each drawing whole or not at all, and paints all the rows of its frame
//! or none. By lines a formula within a line is a word of its row: the range is
//! that of the same text with letters in the place of each.

mod draw_common;
mod drawn_copy_common;
mod inline_common;
mod mouse_select_common;

use std::ops::Range;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use inline_common::Twins;
use mouse_select_common::{sel_range, set};
use proptest::prelude::*;
use serde_json::json;

/// A part of a document, ended by a line end.
#[derive(Debug, Clone, Copy)]
enum Part {
    Paragraph,
    Heading,
    Item,
    Code,
    /// A diagram: which one, its fence, what each line begins with, and
    /// what the first does.
    Diagram(&'static str, &'static str, &'static str, &'static str),
    /// A formula: which one of [`TEX`], the marks it is written between, and
    /// what its first line and the others begin with.
    Formula(
        usize,
        (&'static str, &'static str),
        &'static str,
        &'static str,
    ),
    /// A paragraph with one formula or two on lines of their own, the marks
    /// they are written between, whether there is text before the first,
    /// between them and after the last, and what its first line and the others
    /// begin with.
    Among(
        (usize, Option<usize>),
        (&'static str, &'static str),
        [bool; 3],
        &'static str,
        &'static str,
    ),
    /// A text with formulas within its lines, which ones, and what its first
    /// line and the others begin with: a paragraph, a table or a heading.
    Within(Text, (usize, usize), &'static str, &'static str),
}

#[derive(Debug, Clone, Copy)]
enum Text {
    Paragraph,
    Table,
    Heading,
}

/// The formulas within a line, which are written on one.
const IN_LINE: [&str; 2] = ["x^2", "y"];

const TEX: [&str; 3] = ["x^2", "a = b\n= c", "y"];

/// `lines` with `first` before the first and `others` before the others.
fn prefixed(lines: &str, first: &str, others: &str) -> String {
    let lines = lines.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
        .collect()
}

impl Part {
    fn text(self) -> String {
        match self {
            Part::Paragraph => "some words and\n**more** of them\n".into(),
            Part::Heading => "## Part\n".into(),
            Part::Item => "- one\n- two\n".into(),
            Part::Code => "```text\ncode here\n```\n".into(),
            Part::Diagram(source, fence, first, prefix) => {
                prefixed(&format!("{fence}mermaid\n{source}{fence}"), first, prefix)
            }
            Part::Formula(tex, (before, after), first, prefix) => {
                prefixed(&format!("{before}{}{after}", TEX[tex]), first, prefix)
            }
            Part::Among((one, two), (before, after), texts, first, prefix) => {
                let mut lines = String::new();
                let words = ["over it and\n**over** it\n", "between\n", "under it\n"];
                for n in 0..3 {
                    if texts[n] {
                        lines.push_str(words[n]);
                    }
                    if let Some(tex) = [Some(one), two, None][n] {
                        lines.push_str(&format!("{before}{}{after}\n", TEX[tex]));
                    }
                }
                prefixed(&lines, first, prefix)
            }
            Part::Within(text, (one, two), first, prefix) => {
                let (one, two) = (IN_LINE[one], IN_LINE[two]);
                let lines = match text {
                    Text::Paragraph => {
                        format!("so ${one}$ is (${two}$), and\n*more ${one}$* of ${two}$ ${one}$\n")
                    }
                    Text::Table => {
                        format!("| a ${one}$ | b |\n|---|---|\n| ${two}$ | c |\n| d | e |\n")
                    }
                    Text::Heading => format!("## Of ${one}$ and **${two}$**\n"),
                };
                prefixed(&lines, first, prefix)
            }
        }
    }
}

fn part() -> impl Strategy<Value = Part> {
    let within =
        || prop::sample::select(vec![("", ""), ("> ", "> "), ("- ", "  "), ("> - ", ">   ")]);
    let marks = vec![
        ("$$", "$$"),
        ("$$\n", "\n$$"),
        ("```math\n", "\n```"),
        ("~~~math\n", "\n~~~"),
    ];
    let formula = (0..TEX.len(), prop::sample::select(marks), within());
    let among = (
        (0..TEX.len(), prop::option::of(0..TEX.len())),
        prop::sample::select(vec![("$$", "$$"), ("$$\n", "\n$$")]),
        any::<[bool; 3]>(),
        prop_oneof![4 => within(), 1 => Just(("> ", ""))],
    );
    let texts = prop::sample::select(vec![Text::Paragraph, Text::Table, Text::Heading]);
    let diagram = (
        prop::sample::select(vec![AB, CD, GANTT]),
        prop::sample::select(vec!["```", "~~~"]),
        within(),
    );
    prop_oneof![
        1 => Just(Part::Paragraph),
        1 => Just(Part::Heading),
        1 => Just(Part::Item),
        1 => Just(Part::Code),
        4 => diagram.prop_map(|(source, fence, (first, prefix))| {
            Part::Diagram(source, fence, first, prefix)
        }),
        4 => formula.prop_map(|(tex, marks, (first, prefix))| {
            Part::Formula(tex, marks, first, prefix)
        }),
        4 => (texts, (0..2usize, 0..2usize), within()).prop_map(|(text, which, (first, prefix))| {
            Part::Within(text, which, first, prefix)
        }),
        4 => among.prop_map(|(tex, marks, texts, (first, prefix))| {
            Part::Among(tex, marks, texts, first, prefix)
        }),
    ]
}

/// Parts with an empty line between them, with either line end, the last
/// one there or not, the last fence there or not.
fn text() -> impl Strategy<Value = String> {
    let parts = prop::collection::vec(part(), 1..5);
    (parts, any::<bool>(), 0..3).prop_map(|(parts, crlf, cut)| {
        let parts: Vec<String> = parts.into_iter().map(Part::text).collect();
        let mut text = parts.join("\n");
        if cut > 0 {
            text.pop();
        }
        if cut > 1 && text.ends_with(['`', '~']) && !text.ends_with("here\n```") {
            text.truncate(text.rfind('\n').unwrap());
        }
        if crlf {
            text.replace('\n', "\r\n")
        } else {
            text
        }
    })
}

/// `range` of `text`, which is ASCII, out to whole characters: a `\r\n` is
/// one.
fn characters(text: &str, range: Range<usize>) -> Range<usize> {
    let splits = |at: usize| at > 0 && text[at - 1..].starts_with("\r\n");
    let start = range.start - usize::from(splits(range.start));
    start..range.end + usize::from(splits(range.end))
}

/// `range` with every block of `text` it has a part of.
fn widened(text: &str, range: Range<usize>) -> Range<usize> {
    let touched = |block: &Range<usize>| block.start < range.end && range.start < block.end;
    let touched = blocks(text).into_iter().filter(touched);
    touched.fold(range.clone(), |all, block| {
        all.start.min(block.start)..all.end.max(block.end)
    })
}

/// Checks that the rows selected are those selected in the twin.
fn assert_rows_of_twin(twins: &mut Twins, what: &str) {
    let got = sel_range(&mut twins.v.view);
    let like = sel_range(&mut twins.twin.view);
    let like = like.map(|(start, end)| (twins.back(start), twins.back(end)));
    assert_eq!(got, like, "{what}: the rows");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn a_selection_takes_each_drawing_whole_or_not_at_all(
        text in text(),
        sizes in prop::array::uniform3((1u16..30, 1u16..7)),
        cols in prop::array::uniform2(1u16..20),
        width in 34u16..90,
        ends in prop::collection::vec((0usize..1000, 0usize..1000, any::<bool>()), 4),
    ) {
        let pictures = Pictures::of(TEX.into_iter().zip(sizes));
        let within: Vec<_> = IN_LINE.into_iter().zip(cols).collect();
        let mut twins = Twins::beside(&text, &within, &pictures, (width, 70));
        for (a, b, by_line) in ends {
            let (a, b) = (a % text.len(), b % text.len());
            let range = characters(&text, a.min(b)..a.max(b) + 1);
            let what = format!("{width} wide, {a} to {b}, by line {by_line}, {sizes:?}, {cols:?}: {text:?}");
            twins.ok("sel.clear", &json!({}));
            twins.ok("view.column", &json!({"enabled": false}));
            let v = &mut twins.v;

            // Set at once, and by its free end.
            set(&mut v.view, range.start, range.end);
            assert_selected(v, &text, widened(&text, range.clone()), &what);
            set(&mut v.view, a, a + 1);
            ok(&mut v.view, "sel.extend", json!({"to": {"offset": b}}));
            assert_selected(v, &text, widened(&text, range.clone()), &what);

            // With the cursor, which goes where it can stand.
            let mode = if by_line { "line" } else { "char" };
            ok(&mut v.view, "sel.start", json!({"mode": mode}));
            assert_agrees(v, &text, &what);
            if by_line {
                let (from, to) = (twins.there(a), twins.there(b));
                let twin = &mut twins.twin.view;
                set(twin, from, from + 1);
                ok(twin, "sel.extend", json!({"to": {"offset": to}}));
                ok(twin, "sel.start", json!({"mode": mode}));
                assert_rows_of_twin(&mut twins, &what);
                down(&mut twins.twin);
            }
            down(&mut twins.v);
            assert_agrees(&mut twins.v, &text, &what);
            if by_line {
                assert_rows_of_twin(&mut twins, &format!("{what}, a row down"));
            }
            assert_copies_it(&mut twins.v, &what);
        }
    }
}
