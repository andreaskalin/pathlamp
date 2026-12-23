//! The places of spans, pinned before they are computed differently
//! (release 2, inline-markup-quadratic): expected spans for lines that
//! mix wide characters, tabs, escaped pipes and breaks, and properties of
//! every position and of cell ranges on generated long lines.
//!
//! `inline_props.rs` checks order, nesting and positions of the spans of
//! paragraphs and headings (not of table cells), and their exact shapes
//! without links, images, tabs or pipes; `gfm.rs` checks only that cell
//! spans do not overlap, and exact cells on fixtures.

mod common;

use common::{verify_cell_ranges, verify_ranges};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, Document, Span};
use pathlamp_text::TextStore;
use proptest::prelude::*;
use std::fmt::Write;

fn parse_str(s: &str) -> Document {
    parse("t.md", TextStore::from_bytes(s.as_bytes()))
}

/// One line per span, depth first: kind, byte offsets, `line:col` of both
/// ends, and the text.
fn dump_spans(spans: &[Span], depth: usize, out: &mut String) {
    for s in spans {
        let (a, b) = (s.source.start, s.source.end);
        writeln!(
            out,
            "{:depth$}{:?} {}..{} {}:{}-{}:{} {:?}",
            "", s.kind, a.offset, b.offset, a.line, a.col, b.line, b.col, s.text
        )
        .unwrap();
        dump_spans(&s.children, depth + 1, out);
    }
}

fn dump(blocks: &[Block], out: &mut String) {
    for b in blocks {
        dump_spans(&b.spans, 0, out);
        for (r, row) in b.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                writeln!(out, "cell {r},{c}").unwrap();
                dump_spans(cell, 1, out);
            }
        }
        dump(&b.children, out);
    }
}

fn dumped(md: &str) -> String {
    let mut out = String::new();
    dump(&parse_str(md).blocks, &mut out);
    out
}

#[test]
fn wide_characters_and_repeated_words() {
    let md = "日本 *日本* **日本** `日本` 日本 日本 [日本](u) ![日 *本*](i) 日本\n";
    let expected = r#"Text 0..7 1:1-1:4 "日本 "
Emphasis 7..15 1:4-1:8 ""
 Text 8..14 1:5-1:7 "日本"
Text 15..16 1:8-1:9 " "
Strong 16..26 1:9-1:15 ""
 Text 18..24 1:11-1:13 "日本"
Text 26..27 1:15-1:16 " "
Code 27..35 1:16-1:20 "日本"
Text 35..50 1:20-1:27 " 日本 日本 "
Link 50..61 1:27-1:34 ""
 Text 51..57 1:28-1:30 "日本"
Text 61..62 1:34-1:35 " "
Image 62..77 1:35-1:46 ""
 Text 64..68 1:37-1:39 "日 "
 Text 69..72 1:40-1:41 "本"
Text 77..84 1:46-1:49 " 日本"
"#;
    assert_eq!(dumped(md), expected);
}

#[test]
fn tabs_in_the_indent_of_continuation_lines() {
    let md = "- a *b* a\n\ta *b* a\n\t  日 *日* 日\\\n \ta `a` a  \n\ta a\n";
    let expected = r#"Text 2..4 1:3-1:5 "a "
Emphasis 4..7 1:5-1:8 ""
 Text 5..6 1:6-1:7 "b"
Text 7..9 1:8-1:10 " a"
Break 9..10 1:10-2:1 "\n"
Text 11..13 2:2-2:4 "a "
Emphasis 13..16 2:4-2:7 ""
 Text 14..15 2:5-2:6 "b"
Text 16..18 2:7-2:9 " a"
Break 18..19 2:9-3:1 "\n"
Text 22..26 3:4-3:6 "日 "
Emphasis 26..31 3:6-3:9 ""
 Text 27..30 3:7-3:8 "日"
Text 31..35 3:9-3:11 " 日"
Break 35..37 3:11-4:1 "\n"
Text 39..41 4:3-4:5 "a "
Code 41..44 4:5-4:8 "a"
Text 44..46 4:8-4:10 " a"
Break 46..49 4:10-5:1 "\n"
Text 50..53 5:2-5:5 "a a"
"#;
    assert_eq!(dumped(md), expected);
}

#[test]
fn escaped_pipes_in_cells() {
    let md = "| h \\| h | 日 |\n|---|---|\n| a\\|b *a\\|b* a\\|b `a\\|b` [a\\|b](u) a\\|b | 日\\|日 **日** \\| |\n";
    let expected = r#"cell 0,0
 Text 2..8 1:3-1:9 "h | h"
cell 0,1
 Text 11..14 1:12-1:13 "日"
cell 1,0
 Text 29..34 3:3-3:8 "a|b "
 Emphasis 34..40 3:8-3:14 ""
  Text 35..39 3:9-3:13 "a|b"
 Text 40..46 3:14-3:20 " a|b "
 Code 46..52 3:20-3:26 "a|b"
 Text 52..53 3:26-3:27 " "
 Link 53..62 3:27-3:36 ""
  Text 54..58 3:28-3:32 "a|b"
 Text 62..67 3:36-3:41 " a|b"
cell 1,1
 Text 70..79 3:44-3:49 "日|日 "
 Strong 79..86 3:49-3:54 ""
  Text 81..84 3:51-3:52 "日"
 Text 86..89 3:54-3:57 " |"
"#;
    assert_eq!(dumped(md), expected);
}

#[test]
fn breaks_and_escapes() {
    let md = "a a\\\na a  \r\na a\n\\*a\\* a &amp; a\n";
    let expected = r#"Text 0..3 1:1-1:4 "a a"
Break 3..5 1:4-2:1 "\n"
Text 5..8 2:1-2:4 "a a"
Break 8..12 2:4-3:1 "\n"
Text 12..15 3:1-3:4 "a a"
Break 15..16 3:4-4:1 "\n"
Text 16..31 4:1-4:16 "*a* a & a"
"#;
    assert_eq!(dumped(md), expected);
}

#[test]
fn a_heading_with_autolinks() {
    let md = "# 日 www.x.com 日 <http://a.b> 日 a@b.co 日\n";
    let expected = r#"Text 2..6 1:3-1:5 "日 "
Link 6..15 1:5-1:14 ""
 Text 6..15 1:5-1:14 "www.x.com"
Text 15..20 1:14-1:17 " 日 "
Link 20..32 1:17-1:29 ""
 Text 21..31 1:18-1:28 "http://a.b"
Text 32..37 1:29-1:32 " 日 "
Link 37..43 1:32-1:38 ""
 Text 37..43 1:32-1:38 "a@b.co"
Text 43..47 1:38-1:40 " 日"
"#;
    assert_eq!(dumped(md), expected);
}

/// Whole constructs with wide characters, escaped pipes and the same
/// words again and again, so that a place found by the text of a span, or
/// counted on from the place before it, can go wrong.
const CONSTRUCTS: &[&str] = &[
    "a",
    "a",
    "日本",
    "é",
    "😀",
    "a\\|b",
    "\\|",
    "\\*a",
    "&amp;",
    "*a*",
    "**日本**",
    "~~a~~",
    "*a `a` **a***",
    "`a`",
    "`a\\|b`",
    "``a ` a``",
    "[a](u)",
    "[*日* a\\|b](u \"t\")",
    "![a *b* `c`](i)",
    "![*日*\\|a](i)",
    "<http://a.b>",
    "www.x.com",
    "a@b.co",
    "<b>",
];

/// A long line of constructs, apart by spaces.
fn long_line() -> impl Strategy<Value = String> {
    line_of(CONSTRUCTS.to_vec())
}

fn line_of(constructs: Vec<&'static str>) -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(constructs), 1..120).prop_map(|v| v.join(" "))
}

/// A long line for a cell (see `long_cells_have_exact_spans`).
fn cell_line() -> impl Strategy<Value = String> {
    let kept =
        |keep: fn(&str) -> bool| line_of(CONSTRUCTS.iter().copied().filter(|c| keep(c)).collect());
    prop_oneof![kept(|c| c.is_ascii()), kept(|c| !c.contains('|'))]
}

/// Every position is what the store says of its offset.
fn check_positions(doc: &Document, spans: &[Span]) -> Result<(), TestCaseError> {
    for s in spans {
        for p in [s.source.start, s.source.end] {
            prop_assert_eq!(doc.text.offset_to_pos(p.offset).ok(), Some(p), "{:?}", s);
        }
        check_positions(doc, &s.children)?;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Spans of a long paragraph of several lines, and of a long
    /// heading, are exact.
    #[test]
    fn long_lines_of_a_paragraph_and_a_heading_have_exact_spans(
        lines in prop::collection::vec(long_line(), 1..4),
        end in prop::sample::select(vec!["\n", "  \n", "\\\n", "\r\n"]),
    ) {
        // Each line starts with a word, so none starts a block of its own.
        let paragraph = lines.iter().map(|l| format!("x {l}")).collect::<Vec<_>>().join(end);
        for md in [paragraph, format!("# x {}", lines[0])] {
            let doc = parse_str(&md);
            prop_assert_eq!(doc.blocks.len(), 1);
            let block = &doc.blocks[0];
            check_positions(&doc, &block.spans)?;
            let within = (block.source.start.offset, block.source.end.offset);
            let exact = verify_ranges(&doc, &block.spans, within);
            prop_assert!(exact.is_ok(), "{:?}", exact);
        }
    }

    /// Spans of long cells, two in a row, are exact. A cell has either
    /// wide characters or escaped pipes: with both, a later span can be
    /// misplaced today. `escaped_pipes_in_cells` pins one that is right.
    #[test]
    fn long_cells_have_exact_spans(one in cell_line(), two in cell_line()) {
        let head = "| h | h |\n|---|---|\n";
        let md = format!("{head}| {one} | {two} |\n");
        let doc = parse_str(&md);
        prop_assert_eq!(doc.blocks.len(), 1);
        let row = &doc.blocks[0].rows[1];
        // Each cell from just after its pipe to the next cell's start.
        let first = head.len() + 1;
        let second = first + one.len() + 3;
        let bounds = [(first, second), (second, md.len() - 1)];
        for (cell, within) in row.iter().zip(bounds) {
            check_positions(&doc, cell)?;
            let exact = verify_cell_ranges(&doc, cell, within);
            prop_assert!(exact.is_ok(), "{:?}", exact);
        }
    }
}
