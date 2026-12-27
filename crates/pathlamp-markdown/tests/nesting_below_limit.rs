//! What the limit on the marks of a line (`nesting_limit.rs`) leaves as it
//! was: documents with fewer marks, long thematic breaks, and marks that are
//! no marks where they stand.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::TextStore;
use std::fmt::Write;

/// The marks of a line that open or go on with a block.
const LIMIT: usize = 16;

fn parse_str(md: &str) -> Document {
    parse("t.md", TextStore::from_bytes(md.as_bytes()))
}

fn source<'d>(doc: &'d Document, block: &Block) -> &'d str {
    &doc.text.text()[block.source.start.offset..block.source.end.offset]
}

fn text(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| format!("{}{}", span.text, text(&span.children)))
        .collect()
}

/// The innermost of the first blocks of `doc`, and how many are around it
/// without the lists.
fn innermost(doc: &Document) -> (usize, &Block) {
    let (mut around, mut block) = (0, &doc.blocks[0]);
    while let Some(first) = block.children.first() {
        around += usize::from(!matches!(block.kind, BlockKind::List { .. }));
        block = first;
    }
    (around, block)
}

#[test]
fn as_many_marks_as_the_limit_all_open_blocks() {
    for unit in [">", "> ", "- ", "+ ", "1. ", "-    ", "[^a]: "] {
        let marks = unit.repeat(LIMIT);
        for (leaf, kind) in [
            ("a", BlockKind::Paragraph),
            ("# a", BlockKind::Heading { level: 1 }),
            ("***", BlockKind::Rule),
        ] {
            let doc = parse_str(&format!("{marks}{leaf}\n"));
            let (around, block) = innermost(&doc);
            assert_eq!((around, &block.kind), (LIMIT, &kind), "{unit:?}");
            assert_eq!(source(&doc, block), leaf);
            assert_eq!(block.source.start.offset, marks.len());
        }
    }
}

/// A break is one block however long it is, also behind marks.
#[test]
fn a_long_thematic_break_with_blanks_is_a_rule() {
    for unit in ["- ", "* ", "_ ", "-\t", "*   "] {
        let rule = unit.repeat(500);
        for before in ["", "> ", "> 1. "] {
            for md in [format!("{before}{rule}\n"), format!("{before}{rule}")] {
                let doc = parse_str(&md);
                let (around, block) = innermost(&doc);
                assert_eq!(block.kind, BlockKind::Rule, "{before:?} {unit:?}");
                assert_eq!(around, before.split_whitespace().count());
                assert_eq!(block.source.start.offset, before.len());
            }
        }
    }
}

/// Marks that are text where they stand, more than the limit of them.
#[test]
fn marks_in_code_and_html_are_in_its_source() {
    let deep = [">".repeat(50), "> - ".repeat(30), "+ ".repeat(40)];
    for marks in deep {
        for (md, kind) in [
            (format!("```\n{marks}x\n  {marks}y\n```"), "code"),
            (format!("    {marks}x\n    {marks}y"), "code"),
            (format!("<pre>\n{marks}x\n</pre>"), "html"),
            (format!("<!--\n{marks}x\n-->"), "html"),
        ] {
            let doc = parse_str(&md);
            assert_eq!(doc.blocks.len(), 1, "{md:?}");
            let found = match doc.blocks[0].kind {
                BlockKind::Code { .. } => "code",
                BlockKind::Html => "html",
                _ => "neither",
            };
            assert_eq!(found, kind, "{md:?}");
            assert_eq!(source(&doc, &doc.blocks[0]), md.trim_start());
        }
        // Behind marks that do open blocks.
        let md = format!("> - ```\n>   {marks}x\n>   ```\n");
        let doc = parse_str(&md);
        let (around, code) = innermost(&doc);
        assert_eq!(around, 2);
        assert!(matches!(code.kind, BlockKind::Code { .. }));
        assert_eq!(source(&doc, code), md["> - ".len()..].trim_end());
    }
}

/// Four columns in, a line goes on with the paragraph whatever it starts
/// with, and a code span can go over two lines.
#[test]
fn marks_in_a_line_that_goes_on_with_a_paragraph_are_its_text() {
    let marks = ">".repeat(50);
    let doc = parse_str(&format!("a\n    {marks}b\n"));
    assert_eq!(doc.blocks.len(), 1);
    assert_eq!(text(&doc.blocks[0].spans), format!("a\n{marks}b"));

    let doc = parse_str(&format!("`a\n    {marks}b`\n"));
    let span = &doc.blocks[0].spans[0];
    assert_eq!(span.kind, SpanKind::Code);
    assert_eq!(span.text, format!("a {marks}b"));
}

/// Numbers from a seed, the same on every machine.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 16) % n as u64).unwrap()
    }

    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }
}

/// A document whose lines each have a count (`nesting_limit.rs`) of at most
/// the limit: an indent of up to seven columns (three), up to twelve marks
/// with a blank each, and an indent of one more.
fn document(numbers: &mut Numbers) -> String {
    let mut md = String::new();
    for line in 0..1 + numbers.below(8) {
        md.push_str(&" ".repeat([0, 0, 0, 1, 2, 3, 4, 7][numbers.below(8)]));
        for _ in 0..[0, 1, 2, 3, 12][numbers.below(5)] {
            let marks = ["> ", ">", "- ", "+ ", "* ", "1. ", "7) ", "[^a]: "];
            md.push_str(numbers.pick(&marks));
        }
        md.push_str(numbers.pick(&["", "", "  "]));
        let leaf = numbers.pick(&[
            "", "a *b* c", "# a", "```", "***", "[^a]", "<b>", "`a", "[a]: /u", "===", "[!NOTE]",
        ]);
        write!(md, "{leaf}{}", if leaf.starts_with('a') { line } else { 0 }).unwrap();
        md.push_str(numbers.pick(&["\n", "\n", "\n\n", "\r\n"]));
    }
    md
}

/// FNV-1a.
fn digest(digest: u64, text: &str) -> u64 {
    text.bytes().fold(digest, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The blocks of random documents below the limit, with all their places,
/// have the digests they had before there was a limit. To see what one of
/// them has become, print its text and its blocks here and on the commit
/// before.
#[test]
fn documents_below_the_limit_are_what_they_were() {
    let mut numbers = Numbers(0x2545_f491_4f6c_dd1d);
    let found: Vec<u64> = (0..PINNED.len())
        .map(|_| {
            (0..500).fold(0xcbf2_9ce4_8422_2325, |sum, _| {
                let doc = parse_str(&document(&mut numbers));
                digest(sum, &format!("{:?}", doc.blocks))
            })
        })
        .collect();
    assert_eq!(found, PINNED);
}

const PINNED: [u64; 8] = [
    0x2d48_15a7_03be_8c97,
    0xa08f_a423_2d4a_d1eb,
    0x4c5d_e0c0_c445_6174,
    0xadbf_affe_f86c_afba,
    0xf240_03f2_b1d3_0fae,
    0xd362_8a87_18fa_3c76,
    0x4a1c_5b4a_5e4e_792b,
    0x4a23_5dcc_a4a9_fb4c,
];
