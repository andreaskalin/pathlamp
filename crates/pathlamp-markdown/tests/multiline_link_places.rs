//! Markup after a link or an image whose closing part spans lines has its
//! own source (release 2, places-after-multiline-link). comrak 0.55 did
//! not count a line ending inside the `(...)` or `[label]` that closes one.

mod common;

use common::{read_nul, verify_ranges};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, LinkKind, Span, SpanKind};
use pathlamp_text::TextStore;
use proptest::prelude::*;

const ENDINGS: [&str; 3] = ["\n", "\r\n", "\r"];

/// Definitions that the references of the tests name; they stand after
/// the text, behind a blank line.
const REFERENCES: &str = "\n\n[r]: /x\n[r s]: /y\n[a]: /a\n[a b]: /ab\n";

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

/// The first paragraph or heading with a link or an image.
fn linked(blocks: &[Block]) -> Option<&Block> {
    fn has_link(spans: &[Span]) -> bool {
        spans.iter().any(|s| {
            let link = matches!(s.kind, SpanKind::Link | SpanKind::Image);
            link && s.class.as_deref() != Some("footnote.ref") || has_link(&s.children)
        })
    }
    blocks.iter().find_map(|b| {
        let own = matches!(b.kind, BlockKind::Paragraph | BlockKind::Heading { .. });
        (own && has_link(&b.spans))
            .then_some(b)
            .or_else(|| linked(&b.children))
    })
}

fn walk<'m>(md: &'m str, spans: &[Span], out: &mut Vec<&'m str>) {
    for s in spans {
        out.push(&md[s.source.start.offset..s.source.end.offset]);
        walk(md, &s.children, out);
    }
}

/// With every line ending, the spans of the block with a link in `md` have
/// the sources `expected`, both written with `\n`.
fn check(md: &str, expected: &[&str]) {
    for end in ENDINGS {
        let md = md.replace('\n', end);
        let doc = parse_str(&md);
        let block = linked(&doc.blocks).expect("a link");
        let mut found = Vec::new();
        walk(&md, &block.spans, &mut found);
        let expected: Vec<_> = expected.iter().map(|s| s.replace('\n', end)).collect();
        assert_eq!(found, expected, "{md:?}");
        // The block keeps the lines of definitions; its spans start later.
        let start = block.spans[0].source.start.offset;
        let within = (start, block.source.end.offset);
        assert_eq!(verify_ranges(&doc, &block.spans, within), Ok(()), "{md:?}");
    }
}

/// [`check`] with [`REFERENCES`] after `md`.
fn check_referring(md: &str, expected: &[&str]) {
    check(&format!("{md}{REFERENCES}"), expected);
}

/// `opening` is a link with the text `a`; `b *c*` follows it and a line
/// `d *e*` follows that.
fn check_after(opening: &str) {
    check_referring(
        &format!("{opening} b *c*\nd *e*"),
        &[opening, "a", " b ", "*c*", "c", "\n", "d ", "*e*", "e"],
    );
}

// What closes the link spans lines.

#[test]
fn a_destination_on_its_own_line() {
    check_after("[a](\nu)");
    check_after("[a](u\n)");
    check_after("[a](\nu\n)");
    check_after("[a](\n<u v>)");
    check_after("[a](u(1)\n)");
}

#[test]
fn a_title_on_its_own_line() {
    check_after("[a](u\n\"t\")");
    check_after("[a](u\n't')");
    check_after("[a](u\n(t))");
    check_after("[a](\nu\n\"t\"\n)");
}

#[test]
fn a_title_over_several_lines() {
    check_after("[a](u \"x\ny\nz\")");
    check_after("[a](<v>\n 't\nu' )");
    // A `)` and an escaped quote in the title do not close it.
    check_after("[a](u \"x)\n)y\")");
    check_after("[a](u \"x\\\"\n)\")");
}

#[test]
fn a_reference_label_over_two_lines() {
    check_after("[a][\nr]");
    check_after("[a][r\n]");
    check_after("[a][r\ns]");
    check_after("[a][\n]");
}

#[test]
fn the_text_and_the_closing_part_both_over_two_lines() {
    check_referring(
        "[a\nb](\nu) *c*",
        &["[a\nb](\nu)", "a", "\n", "b", " ", "*c*", "c"],
    );
    check_referring(
        "[a\nb][r\ns] *c*",
        &["[a\nb][r\ns]", "a", "\n", "b", " ", "*c*", "c"],
    );
}

/// Right today: the line ending is in the text, not in what closes it.
#[test]
fn a_collapsed_or_shortcut_reference_over_two_lines() {
    for link in ["[a\nb][]", "[a\nb]"] {
        check_referring(
            &format!("{link} *c*\nd"),
            &[link, "a", "\n", "b", " ", "*c*", "c", "\n", "d"],
        );
    }
}

#[test]
fn an_image_over_two_lines() {
    for image in ["![a](\ni)", "![a](i\n\"t\")", "![a][\nr]", "![a][\n]"] {
        check_referring(
            &format!("{image} *b*\nc"),
            &[image, "a", " ", "*b*", "b", "\n", "c"],
        );
    }
}

#[test]
fn an_image_in_a_link_both_over_two_lines() {
    check_referring(
        "[![i](\np)](\nu) *c*",
        &["[![i](\np)](\nu)", "![i](\np)", "i", " ", "*c*", "c"],
    );
}

#[test]
fn several_links_in_one_paragraph() {
    check_referring(
        "[a](\nu) *x* [b](v\n\"t\") *y* [c][\nr] z\nq [d](w) *r*",
        &[
            "[a](\nu)",
            "a",
            " ",
            "*x*",
            "x",
            " ",
            "[b](v\n\"t\")",
            "b",
            " ",
            "*y*",
            "y",
            " ",
            "[c][\nr]",
            "c",
            " z",
            "\n",
            "q ",
            "[d](w)",
            "d",
            " ",
            "*r*",
            "r",
        ],
    );
}

// What can follow.

#[test]
fn code_spans_over_two_lines_after_a_link() {
    check_referring(
        "[a](\nu) `p\nq` *b* ``r\n\ns``",
        &["[a](\nu)", "a", " ", "`p\nq`", " ", "*b*", "b", " ``r"],
    );
}

#[test]
fn tags_over_two_lines_after_a_link() {
    check_referring(
        "x [a](u\n\"t\"\n) `p\nq` <k\nl='1'> [m\nn](\no) *z*\nw",
        &[
            "x ",
            "[a](u\n\"t\"\n)",
            "a",
            " ",
            "`p\nq`",
            " ",
            "<k\nl='1'>",
            " ",
            "[m\nn](\no)",
            "m",
            "\n",
            "n",
            " ",
            "*z*",
            "z",
            "\n",
            "w",
        ],
    );
    check_referring(
        "> x\n> [a](\n> u) <k\n> l> *z*",
        &[
            "x",
            "\n",
            "[a](\n> u)",
            "a",
            " ",
            "<k\n> l>",
            " ",
            "*z*",
            "z",
        ],
    );
}

#[test]
fn breaks_and_escapes_after_a_link() {
    check_referring(
        "[a](\nu) \\* &amp; z  \nh\\\n**i** ~~j~~ k",
        &[
            "[a](\nu)",
            "a",
            " \\* &amp; z",
            "  \n",
            "h",
            "\\\n",
            "**i**",
            "i",
            " ",
            "~~j~~",
            "j",
            " k",
        ],
    );
}

#[test]
fn emphasis_autolinks_and_footnotes_around_and_after_a_link() {
    check_referring(
        "*x [a](\nu) y* www.a.com <http://b.c> z",
        &[
            "*x [a](\nu) y*",
            "x ",
            "[a](\nu)",
            "a",
            " y",
            " ",
            "www.a.com",
            "www.a.com",
            " ",
            "<http://b.c>",
            "http://b.c",
            " z",
        ],
    );
    check(
        "[a](\nu) x[^1] *y*\n\n[^1]: n\n",
        &["[a](\nu)", "a", " x", "[^1]", " ", "*y*", "y"],
    );
}

/// `[a](` and a blank line is no link: two paragraphs.
#[test]
fn a_blank_line_closes_nothing() {
    let md = "[a](\n\nu) *b*\n";
    let doc = parse_str(md);
    assert_eq!(doc.links().count(), 0);
    let mut found = Vec::new();
    walk(md, &doc.blocks[1].spans, &mut found);
    assert_eq!(found, ["u) ", "*b*", "b"]);
}

// Blocks.

#[test]
fn setext_headings() {
    check_referring("[a](\nu) *b*\n===", &["[a](\nu)", "a", " ", "*b*", "b"]);
    check_referring(
        "> [a](u\n> \"t\") *b*\n> c\n> ---",
        &["[a](u\n> \"t\")", "a", " ", "*b*", "b", "\n", "c"],
    );
}

#[test]
fn quotes() {
    check_referring(
        "> [a](\n> u) *b*\n> c [d](v) *e*",
        &[
            "[a](\n> u)",
            "a",
            " ",
            "*b*",
            "b",
            "\n",
            "c ",
            "[d](v)",
            "d",
            " ",
            "*e*",
            "e",
        ],
    );
    // Lines whose prefixes differ in length, and lazy ones.
    for (link, md) in [
        ("[a](\n>    u)", "> [a](\n>    u) *b*\n>  c"),
        ("[a](\nu)", "> [a](\nu) *b*\nc"),
        ("[a](\n u)", ">    [a](\n u) *b*\n> c"),
        ("[a](\n> > u)", "> > [a](\n> > u) *b*\n>> c"),
    ] {
        check_referring(md, &[link, "a", " ", "*b*", "b", "\n", "c"]);
    }
    check_referring(
        "> [!NOTE]\n> [a](\n> u) *b*",
        &["[a](\n> u)", "a", " ", "*b*", "b"],
    );
}

#[test]
fn lists() {
    check_referring(
        "- [a](\n  u) *b*\n\tc *d*\nlazy *e*",
        &[
            "[a](\n  u)",
            "a",
            " ",
            "*b*",
            "b",
            "\n",
            "c ",
            "*d*",
            "d",
            "\n",
            "lazy ",
            "*e*",
            "e",
        ],
    );
    check_referring(
        "1. - [a](\n\t u) *b*\n\t `c` d",
        &["[a](\n\t u)", "a", " ", "*b*", "b", "\n", "`c`", " d"],
    );
    check_referring(
        "> - [a](u\n>   \"t\") *b*\n>   c",
        &["[a](u\n>   \"t\")", "a", " ", "*b*", "b", "\n", "c"],
    );
    check_referring(
        "- [ ] [a](\n  u) *b*",
        &["[a](\n  u)", "a", " ", "*b*", "b"],
    );
}

#[test]
fn a_footnote() {
    check(
        "x[^1]\n\n[^1]: [a](\n    u) *b*\n    c *d*\n",
        &["[a](\n    u)", "a", " ", "*b*", "b", "\n", "c ", "*d*", "d"],
    );
}

#[test]
fn after_definitions() {
    check_referring(
        "[z]: /z\n[z](\nu) *b*\nc *d*",
        &["[z](\nu)", "z", " ", "*b*", "b", "\n", "c ", "*d*", "d"],
    );
    check_referring(
        "> [z]: /z\n> [y]:\n> /y\n> [z][\n> y] *b*\n> ===",
        &["[z][\n> y]", "z", " ", "*b*", "b"],
    );
}

/// The paragraph above a table keeps its range too.
#[test]
fn above_a_table() {
    for (paragraph, prefix) in [
        ("[a](\n> u) *b*\n> c *d*", "> "),
        ("[a](\nu) *b*\nc *d*", ""),
    ] {
        let md = format!("{prefix}{paragraph}\n{prefix}| t |\n{prefix}|---|\n");
        let link = &paragraph[..paragraph.find(')').unwrap() + 1];
        check(&md, &[link, "a", " ", "*b*", "b", "\n", "c ", "*d*", "d"]);
        for end in ENDINGS {
            let md = md.replace('\n', end);
            let doc = parse_str(&md);
            let range = linked(&doc.blocks).expect("a link").source;
            let source = &md[range.start.offset..range.end.offset];
            assert_eq!(source, paragraph.replace('\n', end), "{md:?}");
        }
    }
}

/// The blocks after the paragraph are where they are.
#[test]
fn the_next_paragraph_keeps_its_places() {
    let md = "# h\n[a](\nu) x\n\ny [b](\nv) *z*\n";
    let doc = parse_str(md);
    let mut found = Vec::new();
    walk(md, &doc.blocks[2].spans, &mut found);
    assert_eq!(found, ["y ", "[b](\nv)", "b", " ", "*z*", "z"]);
}

// Link kinds.

#[test]
fn links_have_their_kinds() {
    let text = "[a](\nu) [b](v\n\"t\") [c][\nr] [d](u(1)\n)\n![e](\ni) [f](w) <http://a.b>\n[g][\n] [r]\n\n[r]: /x\n[g]: /g\n";
    let expected = [
        (LinkKind::Explicit, "u"),
        (LinkKind::Explicit, "v"),
        (LinkKind::Reference, "/x"),
        (LinkKind::Explicit, "u(1)"),
        (LinkKind::Explicit, "i"),
        (LinkKind::Explicit, "w"),
        (LinkKind::Autolink, "http://a.b"),
        (LinkKind::Reference, "/g"),
        (LinkKind::Reference, "/x"),
    ];
    for end in ENDINGS {
        let md = text.replace('\n', end);
        let found: Vec<_> = parse_str(&md)
            .links()
            .map(|l| (l.kind, l.target.clone()))
            .collect();
        let expected: Vec<_> = expected.map(|(k, t)| (k, t.to_string())).to_vec();
        assert_eq!(found, expected, "{md:?}");
    }
}

// Properties.

use LinkKind::{Explicit, Reference};

/// What a line of the text holds, and the links in it.
const PIECES: &[(&str, &[(LinkKind, &str)])] = &[
    ("a", &[]),
    ("b c", &[]),
    ("日本", &[]),
    ("*a*", &[]),
    ("**b**", &[]),
    ("~~a~~", &[]),
    ("`a`", &[]),
    ("`a\nx b`", &[]),
    ("<k\nl='1'>", &[]),
    ("<!-- c\nd -->", &[]),
    ("[a](u)", &[(Explicit, "u")]),
    ("[a](\nu)", &[(Explicit, "u")]),
    ("[é](u\n\"t\")", &[(Explicit, "u")]),
    ("[a](u \"x\ny\n)z\")", &[(Explicit, "u")]),
    ("[*a*\nb](\n<u v>)", &[(Explicit, "u v")]),
    ("![*a* b](\ni)", &[(Explicit, "i")]),
    ("[![i](\np)](\nu)", &[(Explicit, "u"), (Explicit, "p")]),
    ("[a][\nr]", &[(Reference, "/x")]),
    ("[*a* 日][r\n]", &[(Reference, "/x")]),
    ("![a][r\ns]", &[(Explicit, "/y")]),
    ("[a\nb][]", &[(Reference, "/ab")]),
    ("[a\nb]", &[(Reference, "/ab")]),
    ("*[a](\nu)*", &[(Explicit, "u")]),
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
    ("- [ ] ", &["  ", "\t", ""]),
    // A task's marker alone on its line, with and without a blank line.
    ("- [ ]\n  ", &["  ", "\t", " ", ""]),
    ("1. [x]\n   ", &["   ", "\t", " ", ""]),
    ("> - [ ]\n>   ", &[">   ", ""]),
    ("- [ ]\n\n  ", &["  ", "\t", " ", ""]),
    ("* [x]\n\n  ", &["  ", "\t", " ", ""]),
    ("> - [ ]\n>\n>   ", &[">   ", ""]),
];

/// A document of one paragraph, the byte where it starts, the byte where
/// it ends, and its links. Right under a task's marker the paragraph starts
/// at the end of the marker's line.
fn paragraph() -> impl Strategy<Value = (String, (usize, usize), Vec<(LinkKind, &'static str)>)> {
    let words = prop::collection::vec(prop::sample::select(PIECES), 1..4);
    let line = (
        words,
        any::<prop::sample::Index>(),
        prop::sample::select(vec!["", "", "  ", "\\"]),
    );
    (
        prop::sample::select(CONTAINERS),
        prop::collection::vec(line, 1..5),
        prop::sample::select(&ENDINGS[..]),
    )
        .prop_map(|((first, later), lines, ending)| {
            let blank = first.contains("\n\n") || first.contains("\n>\n");
            let first = first.replace('\n', ending);
            let start = match first.find(ending) {
                Some(marker_end) if !blank => marker_end,
                _ => first.len(),
            };
            let mut all = Vec::new();
            let mut links = Vec::new();
            for (i, (words, _, end)) in lines.iter().enumerate() {
                let end = if i == lines.len() - 1 { "" } else { end };
                links.extend(words.iter().flat_map(|(_, links)| links.iter().copied()));
                let words: Vec<_> = words.iter().map(|(word, _)| *word).collect();
                // Each line starts with a word, so none starts a block.
                let line = format!("x {} y{end}", words.join(" "));
                all.extend(line.split('\n').map(str::to_string));
            }
            for (i, line) in all.iter_mut().enumerate() {
                let (_, at, _) = &lines[i % lines.len()];
                let prefix = if i == 0 {
                    first.as_str()
                } else {
                    later[at.index(later.len())]
                };
                line.insert_str(0, prefix);
            }
            let text = all.join(ending);
            let within = (start, text.len());
            let md = format!("{text}{}", REFERENCES.replace('\n', ending));
            (md, within, links)
        })
}

/// Every text leaf whose text is in the source has exactly that source;
/// not a tag, whose later lines can have a prefix that another has not.
fn check_leaves(doc: &Document, spans: &[Span]) -> Result<(), TestCaseError> {
    let all = read_nul(doc.text.text());
    for s in spans {
        let tag = s.class.as_deref() == Some("html.inline");
        if s.kind == SpanKind::Text && !tag && s.children.is_empty() && all.contains(&s.text) {
            let own = &doc.text.text()[s.source.start.offset..s.source.end.offset];
            prop_assert_eq!(&read_nul(own), &s.text, "source {:?} of {:?}", own, s);
        }
        check_leaves(doc, &s.children)?;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn spans_and_links_of_paragraphs_with_links_over_lines_are_exact(
        (md, (start, end), links) in paragraph(),
    ) {
        let doc = parse_str(&md);
        // A list around the paragraph puts it deeper in.
        let mut block = &doc.blocks[0];
        while let Some(child) = block.children.first() {
            block = child;
        }
        let range = block.source;
        prop_assert_eq!((range.start.offset, range.end.offset), (start, end), "{:?}", md);
        let spans = &block.spans;
        prop_assert_eq!(spans.first().map(|s| s.source.start.offset), Some(start));
        prop_assert_eq!(spans.last().map(|s| s.source.end.offset), Some(end), "{:?}", md);
        let exact = verify_ranges(&doc, spans, (start, end));
        prop_assert!(exact.is_ok(), "{:?} in {:?}", exact, md);
        check_leaves(&doc, spans)?;
        let found: Vec<_> = doc.links().map(|l| (l.kind, l.target.as_str())).collect();
        prop_assert_eq!(found, links, "{:?}", md);
    }
}
