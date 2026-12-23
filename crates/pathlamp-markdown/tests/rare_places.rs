//! Inline spans after something unusual have their own source (release
//! 2, inline-places-parser): escaped pipes before a character of several
//! bytes in a table cell, a NUL between markup, and a line of a
//! tab-indented nested list that starts by closing a link. A span's
//! source holds its own text and markup, siblings are in order and do
//! not overlap, and children lie inside their parent.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, LinkKind, Span};
use pathlamp_text::TextStore;
use std::fmt::Write;

fn parse_str(s: &str) -> Document {
    parse("t.md", TextStore::from_bytes(s.as_bytes()))
}

/// One line per span, depth first, indented by depth: kind, start byte,
/// the source it covers, its text.
fn dump(doc: &Document, spans: &[Span], depth: usize, out: &mut String) {
    for s in spans {
        let (a, b) = (s.source.start.offset, s.source.end.offset);
        let source = &doc.text.text()[a..b];
        writeln!(out, "{:depth$}{:?} {a} {source:?} {:?}", "", s.kind, s.text).unwrap();
        dump(doc, &s.children, depth + 1, out);
    }
}

fn dumped(doc: &Document, spans: &[Span]) -> String {
    let mut out = String::new();
    dump(doc, spans, 0, &mut out);
    out
}

/// The last block with spans.
fn text_block(blocks: &[Block]) -> Option<&Block> {
    blocks.iter().rev().find_map(|b| {
        text_block(&b.children).or(matches!(
            b.kind,
            BlockKind::Paragraph | BlockKind::Heading { .. }
        )
        .then_some(b))
    })
}

/// The spans of the last paragraph or heading of `md`.
fn paragraph(md: &str) -> String {
    let doc = parse_str(md);
    dumped(&doc, &text_block(&doc.blocks).expect("a paragraph").spans)
}

/// The spans of the one cell of a table with the body `| {cell} |`, which
/// starts at byte 14.
fn cell(cell: &str) -> String {
    let doc = parse_str(&format!("| h |\n|---|\n| {cell} |\n"));
    dumped(&doc, &doc.blocks[0].rows[1][0])
}

fn links(md: &str) -> Vec<(LinkKind, String)> {
    parse_str(md)
        .links()
        .map(|l| (l.kind, l.target.clone()))
        .collect()
}

fn link(kind: LinkKind, target: &str) -> (LinkKind, String) {
    (kind, target.to_string())
}

// Escaped pipes and characters of several bytes in a cell.

#[test]
fn a_link_after_two_escaped_pipes_and_a_wide_character() {
    let expected = r#"Text 14 "\\|\\|世" "||世"
Link 21 "[x](v)" ""
 Text 22 "x" "x"
"#;
    assert_eq!(cell(r"\|\|世[x](v)"), expected);
}

#[test]
fn a_link_after_one_escaped_pipe_and_a_wide_character_is_explicit() {
    let expected = r#"Text 14 "\\|世" "|世"
Link 19 "[x](v)" ""
 Text 20 "x" "x"
"#;
    assert_eq!(cell(r"\|世[x](v)"), expected);
    let md = "| h |\n|---|\n| \\|世[x](v) |\n";
    assert_eq!(links(md), [link(LinkKind::Explicit, "v")]);
}

#[test]
fn a_link_after_escaped_pipes_and_letters_of_two_bytes() {
    let expected = r#"Text 14 "é\\|é\\|é " "é|é|é "
Link 25 "[x](v)" ""
 Text 26 "x" "x"
"#;
    assert_eq!(cell(r"é\|é\|é [x](v)"), expected);
}

#[test]
fn emphasis_after_a_pipe_in_code_a_pipe_and_wide_characters() {
    let expected = r#"Code 14 "`a\\|b`" "a|b"
Text 20 " a\\|b 日本 " " a|b 日本 "
Emphasis 33 "*a*" ""
 Text 34 "a" "a"
"#;
    assert_eq!(cell(r"`a\|b` a\|b 日本 *a*"), expected);
}

#[test]
fn a_link_of_wide_emphasis_and_an_escaped_pipe_after_one() {
    let expected = r#"Text 14 "a\\|b " "a|b "
Link 19 "[*日* a\\|b](u \"t\")" ""
 Emphasis 20 "*日*" ""
  Text 21 "日" "日"
 Text 25 " a\\|b" " a|b"
"#;
    assert_eq!(cell(r#"a\|b [*日* a\|b](u "t")"#), expected);
}

// A NUL between markup.

#[test]
fn a_nul_between_two_emphases() {
    let spans = |at: usize| {
        format!(
            r#"Emphasis {} "*a*" ""
 Text {} "a" "a"
Text {} "\0" " "
Emphasis {} "*b*" ""
 Text {} "b" "b"
Text {} " c" " c"
"#,
            at,
            at + 1,
            at + 3,
            at + 4,
            at + 5,
            at + 7
        )
    };
    assert_eq!(paragraph("*a*\0*b* c\n"), spans(0));
    assert_eq!(paragraph("# *a*\0*b* c\n"), spans(2));
    assert_eq!(paragraph("- *a*\0*b* c\n"), spans(2));
}

#[test]
fn nuls_between_and_after_emphasis_in_a_line() {
    let expected = r#"Text 0 "x " "x "
Emphasis 2 "*a*" ""
 Text 3 "a" "a"
Text 5 "\0" " "
Emphasis 6 "*b*" ""
 Text 7 "b" "b"
Text 9 "\0c d" " c d"
"#;
    assert_eq!(paragraph("x *a*\0*b*\0c d\n"), expected);
}

#[test]
fn a_nul_before_a_code_span() {
    let expected = r#"Emphasis 0 "*a*" ""
 Text 1 "a" "a"
Text 3 "\0" " "
Code 4 "`b`" "b"
Text 7 " c d" " c d"
"#;
    assert_eq!(paragraph("*a*\0`b` c d\n"), expected);
}

#[test]
fn a_nul_before_a_link_in_a_cell() {
    let expected = r#"Emphasis 14 "*a*" ""
 Text 15 "a" "a"
Text 17 "\0" " "
Link 18 "[b](u)" ""
 Text 19 "b" "b"
Text 24 " c" " c"
"#;
    assert_eq!(cell("*a*\0[b](u) c"), expected);
}

#[test]
fn a_link_beside_a_nul_has_its_kind() {
    assert_eq!(
        links("*a*\0[b](u) c\n"),
        [link(LinkKind::Explicit, "u")],
        "explicit"
    );
    assert_eq!(
        links("*a*\0[b][r] c\n\n[r]: /x\n"),
        [link(LinkKind::Reference, "/x")],
        "reference"
    );
    assert_eq!(
        links("[a]\0[b](u) c\n\n[a]: /x\n"),
        [
            link(LinkKind::Reference, "/x"),
            link(LinkKind::Explicit, "u")
        ]
    );
    assert_eq!(
        links("*a*\0<http://a.b> c\n"),
        [link(LinkKind::Autolink, "http://a.b")],
        "autolink"
    );
}

// A line of a tab-indented nested list that starts by closing a link.
// Under `1. - ` the tab leaves comrak's columns one too far; under `- - `
// they are right.

#[test]
fn emphasis_after_the_closing_of_a_link_on_a_shifted_line() {
    let expected = r#"Link 5 "[a\n\t](u)" ""
 Text 6 "a" "a"
 Break 7 "\n" "\n"
Emphasis 13 "*b*" ""
 Text 14 "b" "b"
Text 16 " c" " c"
"#;
    let md = "1. - [a\n\t](u)*b* c\n";
    assert_eq!(paragraph(md), expected);
    assert_eq!(links(md), [link(LinkKind::Explicit, "u")]);
}

#[test]
fn text_after_the_closing_of_a_link_on_a_shifted_line() {
    let expected = r#"Link 5 "[a\n\t](u)" ""
 Text 6 "a" "a"
 Break 7 "\n" "\n"
Text 13 " b " " b "
Emphasis 16 "*c*" ""
 Text 17 "c" "c"
"#;
    assert_eq!(paragraph("1. - [a\n\t](u) b *c*\n"), expected);
}

#[test]
fn wide_characters_after_the_closing_of_a_link_on_a_shifted_line() {
    let expected = r#"Link 5 "[x *a*\n\t](u)" ""
 Text 6 "x " "x "
 Emphasis 8 "*a*" ""
  Text 9 "a" "a"
 Break 11 "\n" "\n"
Text 17 "日 " "日 "
Emphasis 21 "*本*" ""
 Text 22 "本" "本"
"#;
    assert_eq!(paragraph("1. - [x *a*\n\t](u)日 *本*\n"), expected);
}

#[test]
fn a_shifted_line_that_closes_a_link_and_the_line_after_it() {
    let expected = r#"Link 5 "[a\n\t](u)" ""
 Text 6 "a" "a"
 Break 7 "\n" "\n"
Text 13 "b " "b "
Emphasis 15 "*c*" ""
 Text 16 "c" "c"
Break 18 "\n" "\n"
Emphasis 20 "*d*" ""
 Text 21 "d" "d"
Text 23 " e" " e"
"#;
    assert_eq!(paragraph("1. - [a\n\t](u)b *c*\n\t*d* e\n"), expected);
}

#[test]
fn an_image_closed_at_the_start_of_a_shifted_line() {
    let expected = r#"Image 5 "![a\n\t](u)" ""
 Text 7 "a" "a"
 Break 8 "\n" "\n"
Emphasis 14 "*b*" ""
 Text 15 "b" "b"
Text 17 " c" " c"
"#;
    assert_eq!(paragraph("1. - ![a\n\t](u)*b* c\n"), expected);
}

#[test]
fn a_reference_closed_at_the_start_of_a_line_that_is_not_shifted() {
    let expected = r#"Link 4 "[a\n\t]" ""
 Text 5 "a" "a"
 Break 6 "\n" "\n"
Text 9 "b " "b "
Emphasis 11 "*c*" ""
 Text 12 "c" "c"
"#;
    let md = "- - [a\n\t]b *c*\n\n[a]: /x\n";
    let doc = parse_str(md);
    let first = &doc.blocks[0].children[0].children[0].children[0].children[0];
    assert_eq!(dumped(&doc, &first.spans), expected);
    assert_eq!(links(md), [link(LinkKind::Reference, "/x")]);
}
