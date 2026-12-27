//! How many blocks a line can put around its text, and what is made of the
//! rest of its marks.
//!
//! comrak 0.55 takes any number of `>` on a line, and looks at all of them
//! again at each (for `[!NOTE]`), so a line of them costs the square of its
//! length; and every later line walks through all the blocks that are open.
//! The model dropped what is deeper than `MAX_DEPTH`, text and all. So the
//! marks past a limit are not given to comrak as marks.
//!
//! # The rule
//!
//! Each line is looked at by itself, from its start (on the first line after
//! a byte order mark; in front matter there are no marks). At each step:
//!
//! 1. Spaces and tabs are passed over. They are the *indent*; its width is
//!    in columns, a tab leading to the next multiple of four columns of the
//!    line.
//! 2. If the rest of the line is a thematic break (three or more of one of
//!    `-`, `*` and `_`, with nothing but spaces and tabs between and after
//!    them), it has no more marks. (So `- - - -` of any length is a rule, as
//!    it is now.)
//! 3. A *mark* is `>`; or `-`, `+`, `*`, or one to nine digits with `.` or
//!    `)`, before a space, a tab or the end of the line; or `[^label]:`, whose
//!    label is not empty and has no `]`, space, tab or NUL. Anything else ends
//!    the marks of the line.
//! 4. The mark counts one, and its indent one for each two whole columns: no
//!    list item takes fewer, so that no line leads into more blocks than its
//!    count. The first mark with which the count of the line is over
//!    [`LIMIT`] is text, and so is everything after it on the line.
//! 5. Some of the blanks after a mark are its own and no indent: one column
//!    after `>`; after a list mark all of them when they are one to four
//!    columns with text after them, else one column; all of them after a
//!    `[^label]:`.
//!
//! What is made text is read as a line of text there is: it goes on with an
//! open paragraph or starts one, and what is in it is inline markup.
//! Nothing else of the document is read differently. The same marks where
//! they are no marks of blocks now (in a code block, in HTML, in a line that
//! goes on with a paragraph or a code span) are to be shown as they are
//! written (`nesting_below_limit.rs`). Not asked for: a link definition whose
//! destination is on such a line of its own may stop being one.
//!
//! # Why 16
//!
//! The 1 883 markdown files (10.8 MB) of the crates in the cargo registry of
//! the machine this was written on have at most 6 marks on a line, 11 in
//! comrak's own tests, and at most 8 columns of indent before one. Layout
//! draws a bar or an indent of two cells for every block on every line: 16
//! leave 48 cells of 80 and 8 of 40, while from half the width on every
//! character is on a line of its own behind all the bars. At 100 levels a
//! line of 300 kB of `>` was laid out in 6.7 GB.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span};
use pathlamp_text::TextStore;

/// The marks of a line that open or go on with a block.
const LIMIT: usize = 16;

fn parse_str(md: &str) -> Document {
    parse("t.md", TextStore::from_bytes(md.as_bytes()))
}

/// The names of the blocks from the first one of `doc` inwards, a letter
/// each (a list is left out, its items are not), and the innermost block.
fn way_in(doc: &Document) -> (String, &Block) {
    let mut block = &doc.blocks[0];
    let mut names = String::new();
    loop {
        match block.kind {
            BlockKind::Quote => names.push('q'),
            BlockKind::Alert { .. } => names.push('a'),
            BlockKind::Item { .. } => names.push('i'),
            BlockKind::Footnote { .. } => names.push('f'),
            BlockKind::List { .. } => {}
            _ => return (names, block),
        }
        let Some(first) = block.children.first() else {
            return (names, block);
        };
        block = first;
    }
}

fn text(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| format!("{}{}", span.text, text(&span.children)))
        .collect()
}

fn source<'d>(doc: &'d Document, block: &Block) -> &'d str {
    &doc.text.text()[block.source.start.offset..block.source.end.offset]
}

/// `md` is one paragraph `rest` in the blocks `names`, where it is written.
#[track_caller]
fn assert_text_in(md: &str, names: &str, rest: &str) {
    let doc = parse_str(md);
    let (found, block) = way_in(&doc);
    let start = &md[..md.len().min(20)];
    assert_eq!(found, names, "the blocks of {start:?}...");
    assert_eq!(block.kind, BlockKind::Paragraph, "in {start:?}...");
    assert_eq!(source(&doc, block), rest, "the source in {start:?}...");
    assert_eq!(text(&block.spans), rest, "the text in {start:?}...");
    assert_eq!(block.source.end.offset, md.trim_end().len());
}

/// `unit` over and over makes `names` over and over up to the limit, of
/// which it is `marks` marks; the rest of its marks are text.
#[track_caller]
fn assert_cut(unit: &str, names: &str) {
    let marks = names.len();
    // The byte in the unit at which each of its marks starts.
    let starts: Vec<usize> = unit
        .split(' ')
        .scan(0, |at, word| {
            let start = *at;
            *at += word.len() + 1;
            Some(start)
        })
        .collect();
    let at = LIMIT / marks * unit.len() + starts[LIMIT % marks];
    let kept: String = names.chars().cycle().take(LIMIT).collect();
    for times in [LIMIT / marks + 1, 40, 1_000] {
        let md = format!("{}a\n", unit.repeat(times));
        assert_text_in(&md, &kept, md[at..].trim_end());
    }
}

#[test]
fn the_marks_past_the_limit_are_text() {
    assert_cut(">", "q");
    assert_cut("> ", "q");
    assert_cut("+ ", "i");
    assert_cut("1. ", "i");
    assert_cut("2) ", "i");
    assert_cut("- ", "i");
    assert_cut("[^a]: ", "f");
}

#[test]
fn mixed_marks_count_one_each() {
    assert_cut("> - ", "qi");
    assert_cut("- > ", "iq");
    assert_cut("> - 1. ", "qii");
    assert_cut("* - + ", "iii");
    assert_cut("> [^a]: ", "qf");
    assert_text_in(
        &format!("- {}a\n", ">".repeat(40)),
        &format!("i{}", "q".repeat(LIMIT - 1)),
        &format!("{}a", ">".repeat(41 - LIMIT)),
    );
}

#[test]
fn blanks_after_a_mark_are_its_own() {
    assert_cut("-\t", "i");
    assert_cut("-   ", "i");
}

/// The three spaces after each `>`, or the tab, are its own and two columns
/// of indent.
#[test]
fn two_columns_of_indent_count_as_a_mark() {
    let md = format!("{}a\n", ">   ".repeat(20));
    // One, and then two each: 1 + 7 * 2 = 15, and the next is over.
    assert_text_in(&md, &"q".repeat(8), md[8 * 4..].trim_end());
    let md = format!("{}a\n", ">\t".repeat(20));
    assert_text_in(&md, &"q".repeat(8), md[8 * 2..].trim_end());
    // Two spaces: its own and one column, which is no whole two.
    let md = format!("{}a\n", ">  ".repeat(20));
    assert_text_in(&md, &"q".repeat(LIMIT), md[LIMIT * 3..].trim_end());
}

#[test]
fn a_line_of_marks_alone_ends_in_the_rest_of_them() {
    for times in [17, 100, 1_000] {
        let md = format!("{}\n", ">".repeat(times));
        assert_text_in(&md, &"q".repeat(LIMIT), &">".repeat(times - LIMIT));
        let md = format!("{}+", "+ ".repeat(times - 1));
        assert_text_in(&md, &"i".repeat(LIMIT), &md[LIMIT * 2..]);
    }
}

/// A list with a level more on each line, two columns further in: the first
/// line that is over the limit goes on with the paragraph above it.
#[test]
fn levels_from_the_indent_count_too() {
    let line = |i: usize| format!("- w{i}.");
    let md: String = (0..40)
        .map(|i| format!("{}{}\n", "  ".repeat(i), line(i)))
        .collect();
    let doc = parse_str(&md);
    let mut texts = Vec::new();
    let mut blocks = doc.blocks.as_slice();
    while let Some(list) = blocks.last() {
        let item = list.children[0].children.as_slice();
        texts.push(text(&item[0].spans));
        blocks = &item[1..];
    }
    let rest: Vec<String> = (LIMIT..40).map(line).collect();
    let mut expected: Vec<String> = (0..LIMIT).map(|i| format!("w{i}.")).collect();
    expected[LIMIT - 1] += &format!("\n{}", rest.join("\n"));
    assert_eq!(texts, expected);
}

#[test]
fn a_second_line_goes_on_with_the_text() {
    let quotes = "q".repeat(LIMIT);
    let deep = ">".repeat(LIMIT + 3);
    let doc = parse_str(&format!("{deep}a\n{deep}b\n\n# c\n"));
    let (names, block) = way_in(&doc);
    assert_eq!(names, quotes);
    assert_eq!(text(&block.spans), ">>>a\n>>>b");
    assert_eq!(doc.blocks.len(), 2);
    assert!(matches!(
        doc.blocks[1].kind,
        BlockKind::Heading { level: 1 }
    ));
}

/// What a mark would start behind the limit is text with it.
#[test]
fn no_other_block_starts_behind_the_rest_of_the_marks() {
    for rest in ["# a", "```", "| a |", "[!NOTE]", "    a", "---x"] {
        let md = format!("{} {rest}\n", ">".repeat(LIMIT + 1));
        assert_text_in(&md, &"q".repeat(LIMIT), &format!("> {rest}"));
    }
}

/// Any byte can be in a file, also one that no file has.
#[test]
fn a_control_character_in_the_file_stays_what_it_is() {
    let controls: String = (1..32u8)
        .chain([127])
        .map(char::from)
        .filter(|c| !matches!(c, '\t' | '\n' | '\r' | '\u{b}' | '\u{c}'))
        .collect();
    let rest = format!(">>a{controls}b");
    assert_text_in(
        &format!("{}{rest}\n", ">".repeat(LIMIT)),
        &"q".repeat(LIMIT),
        &rest,
    );
}
