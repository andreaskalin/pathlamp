//! Text that goes on in the paragraph of a link reference definition has
//! its own source (release 2, places-after-definition). comrak 0.55 took
//! the definitions out of the paragraph without counting their lines. A
//! setext heading is such a paragraph with an underline.

mod common;

use common::{read_nul, verify_ranges};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, LinkKind, Span, SpanKind};
use pathlamp_text::TextStore;
use proptest::prelude::*;
use std::fmt::Write;

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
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

/// The spans of the last paragraph or heading of `md`.
fn spans(md: &str) -> String {
    let doc = parse_str(md);
    let mut out = String::new();
    let block = text_block(&doc.blocks).expect("a paragraph");
    dump(&doc, &block.spans, 0, &mut out);
    out
}

/// The source of every span of the last paragraph or heading of `md`,
/// depth first.
fn sources(md: &str) -> Vec<String> {
    fn walk(spans: &[Span], md: &str, out: &mut Vec<String>) {
        for s in spans {
            out.push(md[s.source.start.offset..s.source.end.offset].to_string());
            walk(&s.children, md, out);
        }
    }
    let doc = parse_str(md);
    let mut out = Vec::new();
    let block = text_block(&doc.blocks).expect("a paragraph");
    walk(&block.spans, md, &mut out);
    out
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

// After one and after several definitions.

#[test]
fn text_after_one_definition() {
    let expected = r#"Text 8 "b " "b "
Emphasis 10 "*c*" ""
 Text 11 "c" "c"
Text 13 " d" " d"
"#;
    assert_eq!(spans("[z]: /z\nb *c* d\n"), expected);
}

#[test]
fn lines_after_two_definitions() {
    let expected = r#"Text 16 "b " "b "
Emphasis 18 "*c*" ""
 Text 19 "c" "c"
Break 21 "\n" "\n"
Text 22 "e " "e "
Link 24 "[z]" ""
 Text 25 "z" "z"
Text 27 " f" " f"
"#;
    let md = "[z]: /z\n[y]: /y\nb *c*\ne [z] f\n";
    assert_eq!(spans(md), expected);
    assert_eq!(links(md), [link(LinkKind::Reference, "/z")]);
}

/// Definitions of one line and of more: the destination, the title or the
/// label goes on over a line ending.
#[test]
fn text_after_definitions_written_in_every_way() {
    for definitions in [
        "[z]: /z\n",
        "[z]:\n/z\n",
        "[z]: /z\n\"t\"\n",
        "[z]:\n/z\n'long title'\n",
        "[z]: /z \"t\nu\"\n",
        "[z\ny]: /z\n",
        "[z]: <>\n",
        "[z]: /z   \n",
        "[z]: /z\n[y]:\n/y\n(t)\n[x]: /x \"t\"\n",
    ] {
        for end in ["\n", "\r\n"] {
            let md = format!("{definitions}b *c* d\n日 `e`\n").replace('\n', end);
            assert_eq!(
                sources(&md),
                ["b ", "*c*", "c", " d", end, "日 ", "`e`"],
                "{md:?}"
            );
        }
    }
}

/// An invalid definition is text; the valid ones before it are not.
#[test]
fn an_invalid_definition_after_a_valid_one_is_text() {
    let expected = r#"Text 8 "[z]: /z x" "[z]: /z x"
Break 17 "\n" "\n"
Text 18 "b " "b "
Emphasis 20 "*c*" ""
 Text 21 "c" "c"
"#;
    assert_eq!(spans("[a]: /a\n[z]: /z x\nb *c*\n"), expected);
}

#[test]
fn what_follows_a_destination_on_its_own_line_is_text() {
    let expected = r#"Text 8 "\"t\" x" "\"t\" x"
Break 13 "\n" "\n"
Text 14 "b " "b "
Emphasis 16 "*c*" ""
 Text 17 "c" "c"
"#;
    assert_eq!(spans("[z]: /z\n\"t\" x\nb *c*\n"), expected);
}

#[test]
fn indented_lines_after_a_definition() {
    let expected = r#"Text 10 "b " "b "
Emphasis 12 "*c*" ""
 Text 13 "c" "c"
Break 15 "\n" "\n"
Text 22 "d " "d "
Emphasis 24 "*e*" ""
 Text 25 "e" "e"
"#;
    assert_eq!(spans("[z]: /z\n  b *c*\n      d *e*\n"), expected);
}

#[test]
fn breaks_and_a_code_span_over_two_lines_after_a_definition() {
    let expected = r#"Code 8 "`a\nb`" "a b"
Break 13 "\\\n" "\n"
Text 15 "c" "c"
Break 16 "  \r\n" "\n"
Emphasis 20 "*d*" ""
 Text 21 "d" "d"
"#;
    assert_eq!(spans("[z]: /z\n`a\nb`\\\nc  \r\n*d*\n"), expected);
}

#[test]
fn a_hard_break_that_is_the_first_line_of_the_text() {
    let expected = r#"Break 8 "\\\n" "\n"
Text 10 "b" "b"
"#;
    assert_eq!(spans("[z]: /z\n\\\nb\n"), expected);
}

// Quotes, lists and footnotes.

#[test]
fn text_after_a_definition_in_a_quote() {
    let expected = r#"Text 12 "b " "b "
Emphasis 14 "*c*" ""
 Text 15 "c" "c"
Break 17 "\n" "\n"
Text 20 "e " "e "
Emphasis 22 "*f*" ""
 Text 23 "f" "f"
"#;
    assert_eq!(spans("> [z]: /z\n> b *c*\n> e *f*\n"), expected);
}

#[test]
fn text_after_definitions_in_containers() {
    for md in [
        // Quotes, also with lazy lines.
        "> [z]: /z\n> b *c*\n",
        "> [z]: /z\nb *c*\n",
        ">[z]: /z\n>    b *c*\n",
        "> > [z]: /z\n> > b *c*\n",
        "> [z]: /z\r\n> [y]: /y\r\n> b *c*\r\n",
        "> [!NOTE]\n> [z]: /z\n> b *c*\n",
        // Lists, also with lazy lines.
        "- [z]: /z\n  b *c*\n",
        "- [z]: /z\nb *c*\n",
        "1. [z]:\n   /z\n   b *c*\n",
        "- x\n\n  [z]: /z\n  b *c*\n",
        "- a\n  - [z]: /z\n    b *c*\n",
        "> - [z]: /z\n>   b *c*\n",
        // Lines indented with a tab.
        "- [z]: /z\n\tb *c*\n",
        "- x\n\n  [z]: /z\n\tb *c*\n",
        "- - [z]: /z\n\tb *c*\n",
        "1. - [z]: /z\n\tb *c*\n",
        "1. - [z]:\n\t/z\n\tb *c*\n",
        "1. - x\n\n\t[z]: /z\n\tb *c*\n",
        "1. - [z]: /z\r\n\tb *c*\r\n",
        // A footnote.
        "[^1]: [z]: /z\n    b *c*\n\nx[^1]\n",
    ] {
        let doc_end = md.find("\n\nx[^1]").map_or(md.len(), |i| i + 1);
        assert_eq!(
            sources(&md[..doc_end]),
            ["b ", "*c*", "c"],
            "{:?}",
            &md[..doc_end]
        );
    }
}

#[test]
fn lines_after_a_definition_in_a_tabbed_list() {
    let expected = r#"Text 14 "b " "b "
Emphasis 16 "*c*" ""
 Text 17 "c" "c"
Text 19 " d" " d"
Break 21 "\n" "\n"
Emphasis 23 "*e*" ""
 Text 24 "e" "e"
"#;
    assert_eq!(spans("1. - [z]: /z\n\tb *c* d\n\t*e*\n"), expected);
}

/// A tab of which the list takes a part leaves no space at the start of
/// the text.
#[test]
fn markup_first_on_a_tabbed_line_after_a_definition() {
    let expected = r#"Emphasis 14 "*b*" ""
 Text 15 "b" "b"
Text 17 " c" " c"
"#;
    assert_eq!(spans("1. - [z]: /z\n\t*b* c\n"), expected);
}

// Setext headings.

#[test]
fn the_text_of_a_setext_heading_after_a_definition() {
    let expected = r#"Text 8 "b " "b "
Emphasis 10 "*c*" ""
 Text 11 "c" "c"
Text 13 " d" " d"
"#;
    assert_eq!(spans("[z]: /z\nb *c* d\n===\n"), expected);
}

#[test]
fn setext_headings_after_definitions_in_containers() {
    for md in [
        "[z]: /z\nb *c*\n---\n",
        "[z]: /z\r\n[y]: /y\r\nb *c*\r\n===\r\n",
        "> [z]: /z\n> b *c*\n> ===\n",
        "- [z]: /z\n  b *c*\n  ---\n",
    ] {
        assert_eq!(sources(md), ["b ", "*c*", "c"], "{md:?}");
    }
}

/// An underline right under a definition makes no heading: it is the
/// first line of the text.
#[test]
fn an_underline_right_under_a_definition_is_text() {
    let expected = r#"Text 8 "===" "==="
Break 11 "\n" "\n"
Text 12 "b " "b "
Emphasis 14 "*c*" ""
 Text 15 "c" "c"
"#;
    assert_eq!(spans("[z]: /z\n===\nb *c*\n"), expected);
}

// Link kinds.

#[test]
fn links_after_definitions_have_their_kinds() {
    let kinds = [
        link(LinkKind::Reference, "/z"),
        link(LinkKind::Autolink, "http://a.b"),
        link(LinkKind::Explicit, "u"),
        link(LinkKind::Reference, "/y"),
    ];
    let text = "b [z] <http://a.b>\n[e](u) [f][y]\n";
    let definitions = "[z]: /z\n[y]:\n/y\n";
    assert_eq!(links(&format!("{definitions}{text}")), kinds, "paragraph");
    let md = format!("{definitions}{text}").replace('\n', "\r\n");
    assert_eq!(links(&md), kinds, "CRLF");
    let quote = "> [z]: /z\n> [y]:\n> /y\n> b [z] <http://a.b>\n> [e](u) [f][y]\n";
    assert_eq!(links(quote), kinds, "quote");
    let list = "- [z]: /z\n  [y]:\n  /y\n  b [z] <http://a.b>\n\t[e](u) [f][y]\n";
    assert_eq!(links(list), kinds, "list");
}

// Properties.

/// Every text leaf whose text is in the source has exactly that source.
fn check_leaves(doc: &Document, spans: &[Span]) -> Result<(), TestCaseError> {
    let all = read_nul(doc.text.text());
    for s in spans {
        if s.kind == SpanKind::Text && s.children.is_empty() && all.contains(&s.text) {
            let own = &doc.text.text()[s.source.start.offset..s.source.end.offset];
            prop_assert_eq!(&read_nul(own), &s.text, "source {:?} of {:?}", own, s);
        }
        check_leaves(doc, &s.children)?;
    }
    Ok(())
}

/// Definitions, one or more lines each.
const DEFINITIONS: &[&str] = &[
    "[z]: /z",
    "[y]: /y \"t\"",
    "[x]:\n/x",
    "[w]: /w\n'a title'",
    "[v]: /v \"a\ntitle\"",
    "[u\nu]: <a b>",
    "[日]: /日",
];

/// A line that looks like a definition and is text; none may follow.
const INVALID: &[&str] = &["", "", "", "[n]: /n x", "[n] : /n", "[n]:"];

/// What a line of the text holds.
const PIECES: &[&str] = &[
    "a",
    "b c",
    "日本",
    "é",
    "*a*",
    "**b**",
    "~~a~~",
    "`a`",
    "`a\nx b`",
    "[a](u)",
    "[z]",
    "[*a* 日][y]",
    "![*a* b](i)",
    "<http://a.b>",
    "[a](\nu)",
    "[a](u \"x\ny\")",
    "![*a* b](i\n)",
    "[a][\nz]",
];

/// Where the paragraph stands: the prefix of its first line, and those
/// that a later line can have (an empty one is a lazy line).
const CONTAINERS: &[(&str, &[&str])] = &[
    ("", &["", "  ", "      ", "\t"]),
    ("> ", &["> ", ">", ">    ", ""]),
    ("> > ", &["> > ", ">>", ""]),
    ("- ", &["  ", "\t", "      ", ""]),
    ("12. ", &["    ", "\t", ""]),
    ("- - ", &["    ", "\t", ""]),
    ("1. - ", &["     ", "\t", "\t\t", ""]),
    ("> - ", &[">   ", ""]),
    // A task's marker alone on its line, and the paragraph below it.
    ("- [ ]\n\n  ", &["  ", "\t", " ", ""]),
    ("* [x]\n\n  ", &["  ", "\t", " ", ""]),
    ("1. [ ]\n\n   ", &["   ", "\t", " ", ""]),
    ("- - [X]\n\n    ", &["    ", "\t", " ", ""]),
    ("> - [ ]\n>\n>   ", &[">   ", "> ", ""]),
];

/// A document that is one paragraph, or one setext heading, of
/// definitions and lines of text, and the byte where the text starts.
fn paragraph() -> impl Strategy<Value = (String, usize)> {
    let words = prop::collection::vec(prop::sample::select(PIECES), 1..4);
    let line = (
        words,
        any::<prop::sample::Index>(),
        prop::sample::select(vec!["", "", "  ", "\\"]),
    );
    (
        prop::sample::select(CONTAINERS),
        prop::collection::vec(prop::sample::select(DEFINITIONS), 1..4),
        prop::sample::select(INVALID),
        prop::collection::vec(line, 1..5),
        prop::sample::select(vec!["", "", "===", "---"]),
        any::<bool>(),
    )
        .prop_map(
            |((first, later), definitions, invalid, lines, underline, crlf)| {
                // A line of a quote cannot be lazy where it underlines.
                let under = format!("{}{underline}", later[0]);
                let mut all: Vec<String> = definitions
                    .iter()
                    .flat_map(|d| d.split('\n'))
                    .map(str::to_string)
                    .collect();
                // The line, counted from 0, at which the text starts.
                let text_line = all.len();
                if !invalid.is_empty() {
                    all.push(invalid.to_string());
                }
                let last = lines.len() - 1;
                for (i, (words, _, end)) in lines.iter().enumerate() {
                    let end = if i == last { "" } else { end };
                    // Each line starts with a word, so none starts a block.
                    let line = format!("x {} y{end}", words.join(" "));
                    all.extend(line.split('\n').map(str::to_string));
                }
                let end = if crlf { "\r\n" } else { "\n" };
                let first = first.replace('\n', end);
                for (i, line) in all.iter_mut().enumerate() {
                    let prefix = if i == 0 {
                        first.as_str()
                    } else {
                        let (_, at, _) = &lines[i % lines.len()];
                        later[at.index(later.len())]
                    };
                    // comrak 0.55 took a definition on a line that a tab
                    // leads into a list for text.
                    let prefix = if i < text_line {
                        prefix.trim_end_matches('\t')
                    } else {
                        prefix
                    };
                    line.insert_str(0, prefix);
                }
                if !underline.is_empty() {
                    all.push(under);
                }
                let mut md = String::new();
                let mut start = 0;
                for (i, line) in all.iter().enumerate() {
                    // The text starts after the prefix of its first line.
                    if i == text_line {
                        start = md.len() + line.find(['x', '[']).expect("a word");
                    }
                    md.push_str(line);
                    md.push_str(end);
                }
                (md, start)
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn spans_of_paragraphs_that_start_with_definitions_are_exact(
        (md, start) in paragraph(),
    ) {
        let doc = parse_str(&md);
        let block = text_block(&doc.blocks).expect("a paragraph");
        let spans = &block.spans;
        prop_assert_eq!(spans.first().map(|s| s.source.start.offset), Some(start));
        let within = (start, block.source.end.offset);
        let exact = verify_ranges(&doc, spans, within);
        prop_assert!(exact.is_ok(), "{:?}", exact);
        check_leaves(&doc, spans)?;
    }
}
