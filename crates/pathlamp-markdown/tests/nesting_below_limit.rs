//! What the limits on the marks of a line (`nesting_limit.rs`) leave as it
//! was: documents with fewer marks and levels, formulas, labels and tables
//! included, lists that go in by their indent, long thematic breaks, and marks
//! that are no marks where they stand.

mod nesting_common;

use nesting_common::{LEVELS, MARKS, past, source, text};
use pathlamp_model::{Block, BlockKind, Document, SpanKind};
use std::fmt::Write;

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
    for unit in [
        ">", "> ", "- ", "+ ", "1. ", "-    ", "[^a]: ", ">\t", "-\t",
    ] {
        let marks = unit.repeat(MARKS);
        for (leaf, kind) in [
            ("a", BlockKind::Paragraph),
            ("# a", BlockKind::Heading { level: 1 }),
            ("***", BlockKind::Rule),
        ] {
            let doc = nesting_common::doc(&format!("{marks}{leaf}\n"));
            let (around, block) = innermost(&doc);
            assert_eq!((around, &block.kind), (MARKS, &kind), "{unit:?}");
            assert_eq!(source(&doc, block), leaf);
            assert_eq!(block.source.start.offset, marks.len());
        }
    }
}

/// A list whose items each hold a paragraph and the next one: how many levels
/// it has, and the text of the last.
fn levels(md: &str) -> (usize, String) {
    let doc = nesting_common::doc(md);
    let (mut count, mut last, mut blocks) = (0, String::new(), &doc.blocks);
    while let Some(list) = blocks.last()
        && let [item] = &list.children[..]
        && matches!(list.kind, BlockKind::List { .. })
    {
        let paragraph = &item.children[0];
        assert_eq!(source(&doc, paragraph), text(&paragraph.spans));
        last = text(&paragraph.spans);
        if last.contains('\n') {
            break;
        }
        assert_eq!(last, format!("w{count}."));
        count += 1;
        blocks = &item.children;
    }
    (count, last)
}

fn list(count: usize, indent: &str) -> String {
    let line = |i: usize| format!("{}- w{i}.\n", indent.repeat(i));
    (0..count).map(line).collect()
}

/// Four columns are two levels, and the mark is one.
#[test]
fn a_list_32_levels_deep_by_four_columns_or_tabs_is_whole() {
    for indent in ["    ", "\t"] {
        assert_eq!(levels(&list(32, indent)), (32, "w31.".to_string()));
    }
}

/// comrak has a limit of its own, 50 lists in each other, and reads the marks
/// past it as text: no word of a list of 64 levels is lost.
#[test]
fn a_list_64_levels_deep_by_two_columns_is_as_before() {
    let md = list(LEVELS, "  ");
    assert!(md.lines().all(|line| past(line).is_none()));
    let doc = nesting_common::doc(&md);
    let (names, block) = nesting_common::around_word(&doc, "w63.");
    assert_eq!(names, "i".repeat(50));
    let rest: Vec<String> = (50..LEVELS).map(|i| format!("- w{i}.")).collect();
    let rest = format!("w49.\n{}", rest.join("\n"));
    // The indent of the lines is no part of their text.
    assert_eq!(text(&block.spans), rest);
    assert_eq!(levels(&list(49, "  ")), (49, "w48.".to_string()));
}

/// A break is one block however long it is, also behind marks.
#[test]
fn a_long_thematic_break_with_blanks_is_a_rule() {
    for unit in ["- ", "* ", "_ ", "-\t", "*   "] {
        let rule = unit.repeat(500);
        for before in ["", "> ", "> 1. "] {
            for md in [format!("{before}{rule}\n"), format!("{before}{rule}")] {
                let doc = nesting_common::doc(&md);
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
            let doc = nesting_common::doc(&md);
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
        let doc = nesting_common::doc(&md);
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
    let doc = nesting_common::doc(&format!("a\n    {marks}b\n"));
    assert_eq!(doc.blocks.len(), 1);
    assert_eq!(text(&doc.blocks[0].spans), format!("a\n{marks}b"));

    let doc = nesting_common::doc(&format!("`a\n    {marks}b`\n"));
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

/// What can be behind the marks of a line; `@` is the number of the line.
const LEAVES: [&str; 34] = [
    "",
    "",
    "a@ *b* c",
    "a@ *b* c",
    "a@ `b",
    "# a@",
    "```",
    "```math",
    "***",
    "===",
    "<b>",
    "<!--",
    "-->",
    "[a]: /u",
    "[!NOTE]",
    "[^a] a@",
    "[^\u{a0}k]: a@",
    "[^\u{a0}k] a@",
    "[^k\u{c}]:[^k\u{c}]",
    "$x_@$ and $5",
    "a $b@",
    "c@$ d",
    "$$",
    "$$ x@ $$",
    "$`x@`$ *b*",
    "| h | i |",
    "|---|---|",
    "| h |",
    "|---|",
    r"| a@ \| b | $c$ |",
    r"a@ \\| b | c",
    r"a@ \| b",
    r"\> a@ &gt;",
    "[a@](u \"t\")",
];

/// A document whose lines are each within the limits: an indent, up to twelve
/// marks with a blank each, and an indent of one more.
fn document(numbers: &mut Numbers) -> String {
    let mut md = String::new();
    for line in 0..1 + numbers.below(9) {
        let mut start = " ".repeat([0, 0, 0, 0, 1, 2, 3, 4, 7, 40][numbers.below(10)]);
        // Lines that belong together have the same marks as a rule.
        let mark = numbers.pick(&["> ", "> ", ">", "- ", "+ ", "* ", "1. ", "7) ", "[^a]: "]);
        for _ in 0..[0, 0, 0, 1, 1, 2, 3, 12][numbers.below(8)] {
            start += mark;
            if numbers.below(4) == 0 {
                start += numbers.pick(&["> ", "- ", "1. "]);
            }
        }
        start += numbers.pick(&["", "", "  "]);
        let mut leaves = vec![numbers.pick(&LEAVES)];
        if numbers.below(8) == 0 {
            // The lines above a table are read as its cells are.
            leaves.extend(["| h | i |", "|---|---|"]);
            leaves.extend((0..numbers.below(4)).map(|_| numbers.pick(&LEAVES)));
        }
        for leaf in leaves {
            let mut leaf = leaf.replace('@', &line.to_string());
            if numbers.below(12) == 0 {
                leaf = format!("# {leaf}");
            }
            let line = format!("{start}{leaf}");
            if past(&line).is_none() {
                let end = numbers.pick(&["\n", "\n", "\n", "\n\n", "\r\n"]);
                write!(md, "{line}{end}").unwrap();
            }
        }
    }
    md
}

/// FNV-1a.
fn digest(digest: u64, text: &str) -> u64 {
    text.bytes().fold(digest, |digest, byte| {
        (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The blocks of random documents within the limits, with all their places,
/// have the digests they had before there were limits. To see what one of
/// them has become, print its text and its blocks here and on the commit
/// before.
#[test]
fn documents_within_the_limits_are_what_they_were() {
    let mut numbers = Numbers(0x2545_f491_4f6c_dd1d);
    let mut seen = [0; 4];
    let found: Vec<u64> = (0..PINNED.len())
        .map(|_| {
            (0..500).fold(0xcbf2_9ce4_8422_2325, |sum, _| {
                let blocks = format!("{:?}", nesting_common::doc(&document(&mut numbers)).blocks);
                for (seen, what) in seen
                    .iter_mut()
                    .zip(["Table {", "Math", "Footnote", "Alert"])
                {
                    *seen += usize::from(blocks.contains(what));
                }
                digest(sum, &blocks)
            })
        })
        .collect();
    assert!(
        seen.iter().all(|&seen| seen > 40),
        "too few of a kind: {seen:?}"
    );
    assert_eq!(found, PINNED);
}

const PINNED: [u64; 8] = [
    0xa72e_9191_3b75_b78a,
    0x09a6_019b_a155_d3e4,
    0xec7c_7971_38d1_940d,
    0x5a62_ab1f_4741_9a90,
    0x4449_f39e_f88c_e4eb,
    0x1f6e_4e9e_b4a6_189f,
    0xf97a_d1d1_7bc6_9843,
    0xb0f5_644b_7933_1004,
];
