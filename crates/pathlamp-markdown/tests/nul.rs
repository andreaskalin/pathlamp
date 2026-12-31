//! A NUL is an ordinary character, as the U+FFFD that CommonMark reads it
//! as: no white space and no markup. It is one byte of the source, and
//! every range is that of the text as it is written.

use pathlamp_markdown::{outline, parse};
use pathlamp_model::{Block, BlockKind, Document, Span};
use pathlamp_text::TextStore;
use proptest::prelude::*;
use std::fmt::Write;

fn parse_str(md: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert!(!doc.parse_failed, "{md:?}");
    doc
}

fn dump_spans(spans: &[Span], depth: usize, out: &mut String) {
    for s in spans {
        let (a, b) = (s.source.start.offset, s.source.end.offset);
        write!(out, "{:depth$}{:?} {a}..{b} {:?}", "", s.kind, s.text).unwrap();
        if let Some(link) = &s.link {
            write!(out, " -> {:?}", link.target).unwrap();
            if let Some(title) = &link.title {
                write!(out, " {title:?}").unwrap();
            }
        }
        out.push('\n');
        dump_spans(&s.children, depth + 1, out);
    }
}

/// One line per block and span, depth first, indented by depth: the kind,
/// the bytes of the source, and for a span its text. A list is `List`; a
/// table's cells are each after a `Cell`.
fn dump_blocks(blocks: &[Block], depth: usize, out: &mut String) {
    for b in blocks {
        let kind = match &b.kind {
            BlockKind::List { .. } => "List".to_string(),
            BlockKind::Table { .. } => "Table".to_string(),
            BlockKind::Item { task: None } => "Item".to_string(),
            BlockKind::Code { lang, .. } => format!("Code {lang:?}"),
            kind => format!("{kind:?}"),
        };
        let (a, z) = (b.source.start.offset, b.source.end.offset);
        writeln!(out, "{:depth$}{kind} {a}..{z}", "").unwrap();
        dump_spans(&b.spans, depth + 1, out);
        for cell in b.rows.iter().flatten() {
            writeln!(out, "{:1$}Cell", "", depth + 1).unwrap();
            dump_spans(cell, depth + 2, out);
        }
        dump_blocks(&b.children, depth + 1, out);
    }
}

fn dumped(md: &str) -> String {
    let mut out = String::new();
    dump_blocks(&parse_str(md).blocks, 0, &mut out);
    out
}

/// Each of `cases` is the blocks written beside it. All that differ are
/// reported together.
#[track_caller]
fn check(cases: &[(&str, &str)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter(|&&(md, expected)| dumped(md) != expected)
        .map(|&(md, expected)| {
            let got = dumped(md);
            format!("{md:?}\nexpected:\n{expected}got:\n{got}")
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Each of `lines` is one paragraph of one text, all of it as written.
#[track_caller]
fn plain_paragraphs(lines: &[&str]) {
    let cases: Vec<(&str, String)> = lines
        .iter()
        .map(|&md| {
            let n = md.len();
            (md, format!("Paragraph 0..{n}\n Text 0..{n} {md:?}\n"))
        })
        .collect();
    let cases: Vec<(&str, &str)> = cases.iter().map(|(md, e)| (*md, e.as_str())).collect();
    check(&cases);
}

#[test]
fn a_nul_after_what_would_be_a_marker_leaves_a_paragraph() {
    plain_paragraphs(&[
        "#\0a", "##\0a", "#\0", "-\0a", "+\0a", "*\0a", "1.\0a", "1)\0a", "-\0",
    ]);
}

#[test]
fn a_nul_before_a_marker_makes_it_text() {
    plain_paragraphs(&["\0# a", "\0- a", "\x001. a", "\0> a", "\0```", "\0\0\0\0a"]);
}

#[test]
fn a_nul_beside_the_marks_of_a_rule_makes_it_text() {
    plain_paragraphs(&["---\0", "***\0", "___\0", "===\0"]);
}

/// A quote needs no space after its `>`, so the NUL is the first of its
/// text.
#[test]
fn a_nul_after_the_mark_of_a_quote_is_text_of_the_quote() {
    check(&[
        (
            ">\0a",
            "Quote 0..3\n Paragraph 1..3\n  Text 1..3 \"\\0a\"\n",
        ),
        ("> \0", "Quote 0..3\n Paragraph 2..3\n  Text 2..3 \"\\0\"\n"),
    ]);
}

#[test]
fn a_line_of_one_nul_parts_no_paragraph() {
    check(&[(
        "a\n\0\nb",
        "Paragraph 0..5\n Text 0..1 \"a\"\n Break 1..2 \"\\n\"\n Text 2..3 \"\\0\"\n \
         Break 3..4 \"\\n\"\n Text 4..5 \"b\"\n",
    )]);
}

#[test]
fn two_nuls_at_the_end_of_a_line_are_no_hard_break() {
    check(&[
        (
            "a\0\0\nb",
            "Paragraph 0..5\n Text 0..3 \"a\\0\\0\"\n Break 3..4 \"\\n\"\n Text 4..5 \"b\"\n",
        ),
        (
            "a  \0\nb",
            "Paragraph 0..6\n Text 0..4 \"a  \\0\"\n Break 4..5 \"\\n\"\n Text 5..6 \"b\"\n",
        ),
    ]);
}

#[test]
fn a_nul_is_no_underline_of_a_heading() {
    check(&[
        (
            "a\n=\0",
            "Paragraph 0..4\n Text 0..1 \"a\"\n Break 1..2 \"\\n\"\n Text 2..4 \"=\\0\"\n",
        ),
        (
            "a\n-\0",
            "Paragraph 0..4\n Text 0..1 \"a\"\n Break 1..2 \"\\n\"\n Text 2..4 \"-\\0\"\n",
        ),
        ("\0\n===", "Heading { level: 1 } 0..5\n Text 0..1 \"\\0\"\n"),
    ]);
}

#[test]
fn a_nul_is_no_mark_of_a_task() {
    check(&[
        (
            "- [\0] x",
            "List 0..7\n Item 0..7\n  Paragraph 2..7\n   Text 2..7 \"[\\0] x\"\n",
        ),
        (
            "- [ ]\0x",
            "List 0..7\n Item 0..7\n  Paragraph 2..7\n   Text 2..7 \"[ ]\\0x\"\n",
        ),
    ]);
}

#[test]
fn a_nul_beside_emphasis_is_no_white_space() {
    check(&[
        (
            "*\0a*",
            "Paragraph 0..4\n Emphasis 0..4 \"\"\n  Text 1..3 \"\\0a\"\n",
        ),
        (
            "*a\0*",
            "Paragraph 0..4\n Emphasis 0..4 \"\"\n  Text 1..3 \"a\\0\"\n",
        ),
        (
            "**\0a**",
            "Paragraph 0..6\n Strong 0..6 \"\"\n  Text 2..4 \"\\0a\"\n",
        ),
        (
            "_a\0_",
            "Paragraph 0..4\n Emphasis 0..4 \"\"\n  Text 1..3 \"a\\0\"\n",
        ),
        (
            "~~a\0~~",
            "Paragraph 0..6\n Strike 0..6 \"\"\n  Text 2..4 \"a\\0\"\n",
        ),
        (
            "a\0*b*\0c",
            "Paragraph 0..7\n Text 0..2 \"a\\0\"\n Emphasis 2..5 \"\"\n  Text 3..4 \"b\"\n \
             Text 5..7 \"\\0c\"\n",
        ),
    ]);
}

/// Between a letter and `*` or `_`, a NUL is not a letter: CommonMark
/// counts U+FFFD, a symbol, as punctuation.
#[test]
fn a_nul_beside_emphasis_within_a_word_is_punctuation_as_u_fffd_is() {
    check(&[
        (
            "x\0_a_",
            "Paragraph 0..5\n Text 0..2 \"x\\0\"\n Emphasis 2..5 \"\"\n  Text 3..4 \"a\"\n",
        ),
        ("x**\0a**", "Paragraph 0..7\n Text 0..7 \"x**\\0a**\"\n"),
        ("**a\0**b", "Paragraph 0..7\n Text 0..7 \"**a\\0**b\"\n"),
    ]);
}

#[test]
fn a_nul_in_a_code_span_is_one_of_its_characters() {
    check(&[
        ("`a\0b`", "Paragraph 0..5\n Code 0..5 \"a\\0b\"\n"),
        // Something else than blanks is in it: one is stripped at each end.
        ("` \0 `", "Paragraph 0..5\n Code 0..5 \"\\0\"\n"),
        ("`\0 a `", "Paragraph 0..6\n Code 0..6 \"\\0 a \"\n"),
    ]);
}

/// What a fence is written in and what its language is: the block's source
/// and kind.
fn fence(md: &str) -> (usize, usize, Option<String>) {
    let doc = parse_str(md);
    let block = &doc.blocks[0];
    let BlockKind::Code { lang, .. } = &block.kind else {
        panic!("{md:?}: {:?}", block.kind);
    };
    let source = (block.source.start.offset, block.source.end.offset);
    (source.0, source.1, lang.clone())
}

#[test]
fn a_nul_after_the_marks_that_close_a_fence_leaves_them_code() {
    assert_eq!(fence("```\nx\n```\0\ny"), (0, 12, None));
}

#[test]
fn a_nul_is_part_of_the_language_of_a_fence() {
    assert_eq!(fence("```a\0b\n\0x\0\n```\n"), (0, 14, Some("a\0b".into())));
    assert_eq!(fence("```\0\nx\n```\n"), (0, 10, Some("\0".into())));
}

#[test]
fn a_nul_in_a_link_is_part_of_what_it_is_in() {
    check(&[
        (
            "[a\0b](c\0d \"e\0f\")",
            "Paragraph 0..16\n Link 0..16 \"\" -> \"c\\0d\" \"e\\0f\"\n  Text 1..4 \"a\\0b\"\n",
        ),
        (
            "[a](b\0\"t\")",
            "Paragraph 0..10\n Link 0..10 \"\" -> \"b\\0\\\"t\\\"\"\n  Text 1..2 \"a\"\n",
        ),
        (
            "![a\0](u)",
            "Paragraph 0..8\n Image 0..8 \"\" -> \"u\" \"a\\0\"\n  Text 2..4 \"a\\0\"\n",
        ),
        (
            "<http://a\0b>",
            "Paragraph 0..12\n Link 0..12 \"\" -> \"http://a\\0b\"\n  Text 1..11 \"http://a\\0b\"\n",
        ),
    ]);
}

#[test]
fn a_nul_in_the_definition_of_a_link_is_part_of_its_target() {
    let doc = parse_str("[a]: /u\0\n\n[a] b\n");
    let targets: Vec<_> = doc.links().map(|l| l.target.as_str()).collect();
    assert_eq!(targets, ["/u\0"]);
}

#[test]
fn a_nul_beside_the_bars_of_a_table_is_text_of_a_cell() {
    check(&[
        (
            "|a\0|\0b|\n|-|-|",
            "Table 0..13\n Cell\n  Text 1..3 \"a\\0\"\n Cell\n  Text 4..6 \"\\0b\"\n",
        ),
        // The row of dashes has a NUL, so it is none and there is no table.
        (
            "|a|\n|\0-|",
            "Paragraph 0..8\n Text 0..3 \"|a|\"\n Break 3..4 \"\\n\"\n Text 4..8 \"|\\0-|\"\n",
        ),
    ]);
}

#[test]
fn a_nul_is_part_of_a_heading_and_left_out_of_its_anchor() {
    check(&[
        (
            "# a\0b",
            "Heading { level: 1 } 0..5\n Text 2..5 \"a\\0b\"\n",
        ),
        // No closing marks: a NUL is after them.
        (
            "# a #\0",
            "Heading { level: 1 } 0..6\n Text 2..6 \"a #\\0\"\n",
        ),
    ]);
    let headings = outline(&parse_str("# a\0b\n"));
    assert_eq!(headings[0].text, "a\0b");
    assert_eq!(headings[0].slug, "ab");
}

#[test]
fn a_nul_is_no_blank_at_the_end_of_a_formula() {
    let doc = parse_str("$\0a$");
    let spans = &doc.blocks[0].spans;
    let tex: Vec<_> = spans.iter().filter_map(|s| s.tex.as_deref()).collect();
    assert_eq!(tex, ["\0a"], "{spans:?}");
}

#[test]
fn a_nul_in_front_matter_and_after_it() {
    let doc = parse_str("---\nt: \0\n---\n\0\n");
    let matter = doc.front_matter.expect("front matter");
    assert_eq!((matter.start.offset, matter.end.offset), (0, 12));
    let block = doc.blocks.last().expect("a block");
    assert_eq!(
        (block.source.start.offset, block.source.end.offset),
        (13, 14)
    );
    assert_eq!(block.spans[0].text, "\0");
}

/// The blocks as `Debug` prints them, without the widths of a table's
/// columns: a NUL is shown two columns wide.
fn printed(md: &str) -> String {
    fn without_widths(blocks: &mut [Block]) {
        for block in blocks {
            if let BlockKind::Table { widths, .. } = &mut block.kind {
                widths.clear();
            }
            without_widths(&mut block.children);
        }
    }
    let mut blocks = parse_str(md).blocks;
    without_widths(&mut blocks);
    format!("{blocks:#?}")
}

/// What a document is made of: `q` is where the property puts a NUL.
///
/// A letter can do what a NUL may not, so no `q` is beside `*`, `_` or `~`
/// (there a NUL is punctuation, as U+FFFD is), in the name of an entity or a
/// tag, or in an address that is found without angle brackets.
const PIECES: &[&str] = &[
    "q",
    "a q b",
    "qq",
    "#q",
    "# q",
    "## a q",
    "-q",
    "- q",
    "+q",
    "1.q",
    "1. q",
    ">q",
    "> q",
    "qqqq a",
    "    q",
    "aqq",
    "a  q",
    "---q",
    "===q",
    "a q\nb",
    "`q`",
    "`a q`",
    "```q\nq\n```",
    "~~~\nq\n~~~",
    "[q](u)",
    "[a](q)",
    "[a](u \"q\")",
    "![q](u)",
    "[q]: /u",
    "[a]: /q",
    "[q]",
    "[^q]",
    "[^q]: q",
    "<http://a.q>",
    "| q | a |\n|---|---|\n| a | q |",
    "|q|\n|q-|",
    "- [q] a",
    "- [ ]q",
    "\\q",
    "a *b* q c",
    " ",
    "",
    "a",
    "# h",
    "- i",
    "> a",
    "*e*",
];

fn document() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(PIECES);
    let between = prop::sample::select(&["\n", "\n\n", " ", "\r\n", "\n  ", "\n> "][..]);
    prop::collection::vec((piece, between), 1..8)
        .prop_map(|parts| parts.iter().flat_map(|&(p, b)| [p, b]).collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    /// The same blocks, spans and ranges, with the NUL where the letter was.
    #[test]
    fn a_nul_in_the_place_of_a_letter_changes_nothing_else(md in document()) {
        // Neither `Debug` nor a range has a `q` of its own; a NUL is printed
        // as `\0`.
        let with_letter = printed(&md).replace('q', "\\0");
        let with_nul = printed(&md.replace('q', "\0"));
        prop_assert_eq!(with_nul, with_letter, "{:?}", md);
    }
}
