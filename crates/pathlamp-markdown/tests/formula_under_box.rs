//! A formula on the line under a task's box is the same in every container
//! (markdown 6, formula-under-a-box-in-a-quote): the paragraph begins with the
//! end of the box's line, and what the containers put before the next line is
//! no part of its text.

#[path = "common/formulas.rs"]
mod formulas;

use std::ops::Range;

use formulas::{doc, found};
use pathlamp_model::{Block, BlockKind, SpanKind};
use proptest::prelude::*;

/// What the first line of a text and the others begin with.
type Place<'t> = (&'t str, &'t str);

/// Tasks whose box is alone on its line, in no quote.
const IN_NO_QUOTE: [Place; 8] = [
    ("- [ ]", "  "),
    ("- [x]", "  "),
    ("- - [ ]", "    "),
    ("- a\n  - [ ]", "    "),
    ("1. [X]", "   "),
    ("- 10) [ ]", "      "),
    ("[^n]: - [ ]", "      "),
    // Lines that go on without the indent.
    ("- - [ ]", ""),
];

/// The same in a quote.
const IN_A_QUOTE: [Place; 18] = [
    ("> - [ ]", ">   "),
    ("> - [x]", ">   "),
    ("> - [X]", ">   "),
    ("> > - [ ]", "> >   "),
    (">> - [ ]", ">>   "),
    ("> - - [ ]", ">     "),
    ("> - a\n>   - [x]", ">     "),
    ("> 1. [ ]", ">    "),
    ("> 10) [x]", ">     "),
    ("> 1. a\n> 2. [ ]", ">    "),
    ("- > - [ ]", "  >   "),
    ("- > 1. [x]", "  >    "),
    ("> [!NOTE]\n> - [ ]", ">   "),
    // Tabs.
    ("> - [ ]", ">\t"),
    (">\t- [ ]", ">\t  "),
    ("> > - [ ]", "> >\t"),
    // Lines that lack the indent, or one of the marks.
    ("> - [ ]", "> "),
    ("> > - [ ]", "> "),
];

/// Lines of a quote that go on without any mark: nothing is before the text.
const WITHOUT_A_MARK: [Place; 2] = [("> - [ ]", ""), ("> > 1. [x]", "  ")];

/// `body` under a box in `place`, and where each line of it starts.
fn under(place: Place<'_>, body: &str, end: &str) -> (String, Vec<usize>) {
    let mut md = place.0.replace('\n', end);
    let mut starts = Vec::new();
    for line in body.lines() {
        md.push_str(end);
        md.push_str(place.1);
        starts.push(md.len());
        md.push_str(line);
    }
    md.push_str(end);
    (md, starts)
}

/// The last block that has no blocks in it.
fn last_leaf(blocks: &[Block]) -> &Block {
    let last = blocks.last().expect("a block");
    if last.children.is_empty() {
        last
    } else {
        last_leaf(&last.children)
    }
}

fn bytes(source: pathlamp_text::Range) -> Range<usize> {
    source.start.offset..source.end.offset
}

/// Checks `formula`, alone under a box in each of `places`: the paragraph is
/// from right behind the box to the end of the formula, a line ending and the
/// formula, which has its TeX and its leaves, each at its place to the byte.
#[track_caller]
fn assert_under(places: &[Place<'_>], formula: &str) {
    for (first, others) in places {
        for end in ["\n", "\r\n"] {
            // One blank after the box is of no span, two are a hard break's.
            for (blanks, of_none) in [("", 0), (" ", 1), ("  ", 0)] {
                let (md, starts) = under((&format!("{first}{blanks}"), others), formula, end);
                let box_end = first.replace('\n', end).len();
                let line_end = box_end + of_none..box_end + blanks.len() + end.len();
                let formula_end = md.len() - end.len();

                let d = doc(&md);
                let paragraph = last_leaf(&d.blocks);
                assert_eq!(paragraph.kind, BlockKind::Paragraph, "{md:?}");
                assert_eq!(bytes(paragraph.source), box_end..formula_end, "{md:?}");
                let spans = paragraph.spans.iter();
                let spans: Vec<_> = spans.map(|s| (s.kind, bytes(s.source))).collect();
                let expected = [
                    (SpanKind::Break, line_end),
                    (SpanKind::Math, starts[0]..formula_end),
                ];
                assert_eq!(spans, expected, "{md:?}");

                let [of] = &found(&d.blocks)[..] else {
                    panic!("one formula in {md:?}");
                };
                assert_eq!(of.tex, formula.trim_matches('$'), "{md:?}");
                let mut leaves = Vec::new();
                for (line, start) in formula.lines().zip(&starts) {
                    if let Some((before, _)) = leaves.last() {
                        let before: &Range<usize> = before;
                        leaves.push((before.end..before.end + end.len(), "\n"));
                    }
                    leaves.push((*start..start + line.len(), line));
                }
                let written = of.leaves.iter().map(|leaf| {
                    let is_break = leaf.kind == SpanKind::Break;
                    let shown = if is_break { "\n" } else { &leaf.text };
                    (bytes(leaf.source), shown)
                });
                assert_eq!(written.collect::<Vec<_>>(), leaves, "{md:?}");
            }
        }
    }
}

const THREE_LINES: &str = "$$\nx\n$$";

/// On one line, and over lines without blanks within the marks.
const WITHOUT_BLANKS: [&str; 3] = ["$$x$$", "$x$", "$$x\n+y$$"];

#[test]
fn a_formula_without_blanks_in_its_marks_is_one_under_a_box_anywhere() {
    for formula in WITHOUT_BLANKS {
        assert_under(&IN_NO_QUOTE, formula);
        assert_under(&IN_A_QUOTE, formula);
        assert_under(&WITHOUT_A_MARK, formula);
    }
}

#[test]
fn a_formula_with_its_marks_on_lines_of_their_own_is_one_under_a_box_in_no_quote() {
    assert_under(&IN_NO_QUOTE, THREE_LINES);
    assert_under(&WITHOUT_A_MARK, THREE_LINES);
}

#[test]
fn a_formula_with_its_marks_on_lines_of_their_own_is_one_under_a_box_in_a_quote() {
    assert_under(&IN_A_QUOTE, THREE_LINES);
}

/// What begins its line is known in a quote too: `$$` with blanks within, a
/// label with a formula in it and the marks of a fence.
#[test]
fn a_line_under_a_box_begins_behind_the_marks_of_its_quote() {
    for (body, formulas) in [
        ("$$ x $$", 1),
        ("$$ x $$\nc", 1),
        ("$$ x $$ c", 0),
        ("$$\nx\n$$\n$$\ny\n$$", 2),
        ("[^[$]$]: $y$", 1),
        ("[$[$]: c $y$", 1),
        ("``` $x`y$ $z$", 1),
    ] {
        for place in IN_NO_QUOTE.into_iter().chain(WITHOUT_A_MARK) {
            let (md, starts) = under(place, body, "\n");
            assert_eq!(places(&md, &starts).len(), formulas, "{md:?}: the premise");
        }
        for place in IN_A_QUOTE {
            let (md, starts) = under(place, body, "\n");
            assert_eq!(places(&md, &starts).len(), formulas, "{md:?}");
        }
    }
}

/// Each formula of `md`: the line of `starts` it starts in and the byte there,
/// the same for its end, and its TeX.
fn places(md: &str, starts: &[usize]) -> Vec<([(usize, usize); 2], String)> {
    let place = |at: usize| {
        let line = starts.partition_point(|start| *start <= at);
        let line = line.checked_sub(1).expect("a formula in the text");
        (line, at - starts[line])
    };
    let formulas = found(&doc(md).blocks).into_iter();
    formulas
        .map(|of| {
            let source = bytes(of.source);
            ([place(source.start), place(source.end)], of.tex)
        })
        .collect()
}

/// `body` in `place`, whose first line it is on, and where its lines start.
fn beside((first, others): Place<'_>, body: &str, end: &str) -> (String, Vec<usize>) {
    let mut md = first.replace('\n', end);
    let mut starts = Vec::new();
    for (n, line) in body.lines().enumerate() {
        if n > 0 {
            md.push_str(end);
            md.push_str(others);
        }
        starts.push(md.len());
        md.push_str(line);
    }
    (md, starts)
}

/// Where the text is on the line of the marks.
const BESIDE: [Place; 9] = [
    ("> ", "> "),
    ("> ", ""),
    (">\t", ">\t"),
    ("> - ", ">   "),
    ("> - [ ] ", ">   "),
    ("> > 1. [x] ", "> >    "),
    ("- > ", "  > "),
    ("- [ ] ", "  "),
    ("[^n]: > ", "    > "),
];

/// Lines of any dollar signs, backticks and backslashes, none of which begins
/// another block.
fn body() -> impl Strategy<Value = String> {
    let first = prop::sample::select(&["z", "$", "$$", "$$\nz", "$x$", "\\", "é"][..]);
    let piece = prop::sample::select(
        &[
            "$", "$", "$", "$$", "$$", "a", "1", "é", "日", " ", " ", "`", "``", "\\", "(", ")",
            "{", "\"", "'", "*", "\nz", "\nz", "\n$$", "\n$$\n$$", "$$\nz", "[", "]",
        ][..],
    );
    (first, prop::collection::vec(piece, 0..20))
        .prop_map(|(first, pieces)| format!("{first}{}", pieces.concat()).trim_end().to_owned())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    /// A text has the formulas in a container that it has by itself.
    #[test]
    fn a_text_beside_its_marks_or_in_no_quote_has_the_formulas_it_has_alone(
        body in body(),
        crlf in any::<bool>(),
    ) {
        let end = if crlf { "\r\n" } else { "\n" };
        let (md, starts) = beside(("", ""), &body, end);
        let alone = places(&md, &starts);
        for place in BESIDE {
            let (md, starts) = beside(place, &body, end);
            prop_assert_eq!(&places(&md, &starts), &alone, "{:?}", md);
        }
        for place in IN_NO_QUOTE.into_iter().chain(WITHOUT_A_MARK) {
            let (md, starts) = under(place, &body, end);
            prop_assert_eq!(&places(&md, &starts), &alone, "{:?}", md);
        }
    }

    #[test]
    fn a_text_under_a_box_in_a_quote_has_the_formulas_it_has_alone(
        body in body(),
        crlf in any::<bool>(),
    ) {
        let end = if crlf { "\r\n" } else { "\n" };
        let (md, starts) = beside(("", ""), &body, end);
        let alone = places(&md, &starts);
        for place in IN_A_QUOTE {
            let (md, starts) = under(place, &body, end);
            prop_assert_eq!(&places(&md, &starts), &alone, "{:?}", md);
        }
    }
}
