//! Release 2, escaped-pipe-above-table. In the lines right above a table
//! `\|` is read as `|`, as in a cell, and the columns of comrak 0.55 after
//! one were short of the source. Also: the table with a header only in a quote, a
//! list and a footnote, a code span over two lines, and a byte order mark
//! before a link definition.

mod common;

use common::reduce_pipes;
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, LinkKind, Span, SpanKind};
use pathlamp_text::{Range, TextStore};

const ENDINGS: [&str; 3] = ["\n", "\r\n", "\r"];

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

fn slice(md: &str, range: Range) -> &str {
    &md[range.start.offset..range.end.offset]
}

/// The first block that `wanted` holds for, depth first.
fn find<'b>(blocks: &'b [Block], wanted: &dyn Fn(&Block) -> bool) -> Option<&'b Block> {
    blocks.iter().find_map(|b| {
        if wanted(b) {
            Some(b)
        } else {
            find(&b.children, wanted)
        }
    })
}

fn paragraph(doc: &Document) -> &Block {
    find(&doc.blocks, &|b| matches!(b.kind, BlockKind::Paragraph)).expect("a paragraph")
}

/// The source of every span, depth first.
fn sources<'m>(md: &'m str, spans: &[Span], out: &mut Vec<&'m str>) {
    for s in spans {
        out.push(slice(md, s.source));
        sources(md, &s.children, out);
    }
}

/// With every line ending, the spans of the first paragraph of `md` have
/// the sources `expected`, both written with `\n`.
fn check(md: &str, expected: &[&str]) {
    for end in ENDINGS {
        let md = md.replace('\n', end);
        let doc = parse_str(&md);
        let mut found = Vec::new();
        sources(&md, &paragraph(&doc).spans, &mut found);
        let expected: Vec<_> = expected.iter().map(|s| s.replace('\n', end)).collect();
        assert_eq!(found, expected, "{md:?}");
    }
}

/// [`check`] for `paragraph` right above a table.
fn above(paragraph: &str, expected: &[&str]) {
    check(&format!("{paragraph}\n| t |\n|---|\n"), expected);
}

// `\|` in the lines above a table.

#[test]
fn markup_after_an_escaped_pipe() {
    above(
        r"a \| b *c* [d](u)",
        &[r"a \| b ", "*c*", "c", " ", "[d](u)", "d"],
    );
    above(r"日\|*é*\| x", &[r"日\|", "*é*", "é", r"\| x"]);
}

/// `\\|` is a backslash and a pipe, which stay as they are; `\\\|` is
/// reduced once.
#[test]
fn markup_after_an_escaped_backslash_and_an_escaped_pipe() {
    above(r"a \\\| b *c*", &[r"a \\\| b ", "*c*", "c"]);
}

#[test]
fn an_escaped_pipe_inside_and_at_the_edges_of_markup() {
    above(
        r"*\|a* **b\|** `c`\| d",
        &[
            r"*\|a*", r"\|a", " ", r"**b\|**", r"b\|", " ", "`c`", r"\| d",
        ],
    );
}

#[test]
fn escaped_pipes_on_any_of_several_lines() {
    above(
        "one \\| *a*\ntwo *b* \\| *c*\nthree \\| *d*",
        &[
            r"one \| ",
            "*a*",
            "a",
            "\n",
            "two ",
            "*b*",
            "b",
            r" \| ",
            "*c*",
            "c",
            "\n",
            r"three \| ",
            "*d*",
            "d",
        ],
    );
    above("a \\|\n*b*", &[r"a \|", "\n", "*b*", "b"]);
    above("a \\|\\\n*b*", &[r"a \|", "\\\n", "*b*", "b"]);
}

#[test]
fn a_code_span_over_two_lines_with_an_escaped_pipe() {
    above(
        "`x\\|\ny` *c* [a](u\\|\n\"t\\|\") *d*",
        &[
            "`x\\|\ny`",
            " ",
            "*c*",
            "c",
            " ",
            "[a](u\\|\n\"t\\|\")",
            "a",
            " ",
            "*d*",
            "d",
        ],
    );
}

#[test]
fn escaped_pipes_in_code_destinations_titles_alt_text_and_tags() {
    above(
        r#"`x\|y` <http://a\|b> <k a="\|"> ![a\|b *e*](i\|j "t\|u") [f](v\|w "x\|y") z"#,
        &[
            r"`x\|y`",
            " ",
            r"<http://a\|b>",
            r"http://a\|b",
            " ",
            r#"<k a="\|">"#,
            " ",
            r#"![a\|b *e*](i\|j "t\|u")"#,
            r"a\|b ",
            "e",
            " ",
            r#"[f](v\|w "x\|y")"#,
            "f",
            " z",
        ],
    );
}

#[test]
fn links_after_escaped_pipes_have_their_kinds_and_targets() {
    let paragraph = "a \\| \\| [e](u) [f][y] <http://a.b>\n\\| [g](v\\|w \"x\\|y\")";
    let link = |kind, target: &str| (kind, target.to_string());
    let expected = [
        link(LinkKind::Explicit, "u"),
        link(LinkKind::Reference, "/y"),
        link(LinkKind::Autolink, "http://a.b"),
        link(LinkKind::Explicit, "v|w"),
    ];
    for end in ENDINGS {
        let md = format!("{paragraph}\n| t |\n|---|\n\n[y]: /y\n").replace('\n', end);
        let found: Vec<_> = parse_str(&md)
            .links()
            .map(|l| (l.kind, l.target.clone()))
            .collect();
        assert_eq!(found, expected, "{md:?}");
    }
}

#[test]
fn escaped_pipes_above_a_table_in_quotes_lists_and_after_definitions() {
    check(
        "> a \\| *b*\nc \\| [d](u)\n> | t |\n> |---|\n",
        &[r"a \| ", "*b*", "b", "\n", r"c \| ", "[d](u)", "d"],
    );
    check(
        "- a \\| *b*\n\t`c\\|d` \\| *e*\n  | t |\n  |---|\n",
        &[r"a \| ", "*b*", "b", "\n", r"`c\|d`", r" \| ", "*e*", "e"],
    );
    above(
        "[z]: /z\na \\| *b*",
        &["[z]: /z", "\n", r"a \| ", "*b*", "b"],
    );
}

/// The texts stay what comrak reads.
#[test]
fn texts_above_a_table_have_no_backslash_before_a_pipe() {
    let md = "a \\| `b\\|c` *d\\|e*\n| t |\n|---|\n";
    let doc = parse_str(md);
    let spans = &paragraph(&doc).spans;
    let text: Vec<_> = spans.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(text, ["a | ", "b|c", " ", ""]);
    let emphasis = &spans[3];
    assert_eq!(emphasis.kind, SpanKind::Emphasis);
    assert_eq!(emphasis.children[0].text, "d|e");
    assert_eq!(slice(md, emphasis.children[0].source), r"d\|e");
    assert_eq!(reduce_pipes(slice(md, spans[0].source)), "a | ");
}

// A table in a container, followed by more.

/// What stands around the table: the text before it, its own two lines
/// with the prefix of the second, the block that holds it.
const HOLDERS: &[(&str, &str, &str, &str)] = &[
    ("x[^1]\n\n", "[^1]: x\n    ", "| a |", "    "),
    ("x[^1]\n\n", "[^1]: ", "| a |", "    "),
    ("", "> ", "| a |", "> "),
    ("", "> ", "a | b", "> "),
    ("", "- ", "| a |", "  "),
    ("", "1. x\n   ", "| a |", "   "),
    ("", "> - ", "| a |", ">   "),
    ("", "- - ", "| a |", "    "),
];

/// A table with `rows` body rows in each of the holders, and the holder,
/// have their whole source.
fn has_its_whole_source(rows: usize) {
    for &(before, first, header, prefix) in HOLDERS {
        let delimiter = if header.starts_with('|') {
            "|---|"
        } else {
            "--|--"
        };
        for end in ENDINGS {
            let body = format!("\n{prefix}{header}").repeat(rows);
            let held = format!("{first}{header}\n{prefix}{delimiter}{body}");
            let md = format!("{before}{held}\n\np\n").replace('\n', end);
            let held = held.replace('\n', end);
            let doc = parse_str(&md);
            let table = find(&doc.blocks, &|b| matches!(b.kind, BlockKind::Table { .. }))
                .unwrap_or_else(|| panic!("no table: {md:?}"));
            let expected = format!("{header}\n{prefix}{delimiter}{body}").replace('\n', end);
            assert_eq!(slice(&md, table.source), expected, "{md:?}");
            let holder = doc
                .blocks
                .iter()
                .find(|b| !matches!(b.kind, BlockKind::Paragraph))
                .expect("a container");
            assert_eq!(slice(&md, holder.source), held, "{md:?}");
        }
    }
}

#[test]
fn a_table_with_a_header_only_has_its_whole_source_in_its_container() {
    has_its_whole_source(0);
}

#[test]
fn a_table_with_rows_has_its_whole_source_in_its_container() {
    has_its_whole_source(1);
    has_its_whole_source(3);
}

// A code span over two lines.

/// Every code span of `doc`, and the alt text and title of its images.
fn code_texts(doc: &Document) -> Vec<String> {
    fn walk(spans: &[Span], out: &mut Vec<String>) {
        for s in spans {
            if s.kind == SpanKind::Code {
                out.push(s.text.clone());
            }
            if s.kind == SpanKind::Image {
                out.extend(s.link.as_ref().and_then(|l| l.title.clone()));
            }
            walk(&s.children, out);
        }
    }
    fn blocks(list: &[Block], out: &mut Vec<String>) {
        for b in list {
            walk(&b.spans, out);
            blocks(&b.children, out);
        }
    }
    let mut out = Vec::new();
    blocks(&doc.blocks, &mut out);
    out
}

#[test]
fn a_code_span_with_line_endings_inside_its_backticks_has_one_text() {
    for (md, expected) in [
        ("`\nb\n`", &["b"][..]),
        ("x `\n b \n` y", &["b "]),
        ("> `\n> b\n> `", &["b"]),
        ("![`\nb\n`](i)", &["b", "b"]),
    ] {
        for end in ENDINGS {
            let md = md.replace('\n', end);
            assert_eq!(code_texts(&parse_str(&md)), expected, "{md:?}");
        }
    }
}

// A byte order mark before a link definition.

#[test]
fn what_follows_a_definition_after_a_byte_order_mark_has_its_own_source() {
    for (md, expected) in [
        ("[z]: /z\n*b* c\n", &["*b*", "b", " c"][..]),
        (
            "[z]: /z\n[y]: /y\n[z] *b*\n[y]\n",
            &["[z]", "z", " ", "*b*", "b", "\n", "[y]", "y"],
        ),
        ("> [z]: /z\n> *b* c\n", &["*b*", "b", " c"]),
        ("- [z]: /z\n  *b* c\n", &["*b*", "b", " c"]),
    ] {
        check(&format!("\u{feff}{md}"), expected);
    }
}
