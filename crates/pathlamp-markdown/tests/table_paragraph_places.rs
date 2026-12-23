//! A paragraph right above a table, with no blank line between, has the
//! same places whatever ends the lines (release 2,
//! places-above-crlf-table). comrak splits such a paragraph off the
//! table's header and, when its last line ends in CRLF, ends it where
//! that line starts.

mod common;

use common::{verify_ranges_above_table, verify_table};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, LinkKind, Span};
use pathlamp_text::{Range, TextStore};
use proptest::prelude::*;
use std::fmt::Write;

const ENDINGS: [&str; 3] = ["\n", "\r\n", "\r"];

fn parse_str(s: &str) -> Document {
    parse("t.md", TextStore::from_bytes(s.as_bytes()))
}

/// The paragraph that a table follows, and the table.
fn above_table(blocks: &[Block]) -> Option<(&Block, &Block)> {
    let here = blocks.windows(2).find_map(|pair| {
        let found = matches!(pair[0].kind, BlockKind::Paragraph)
            && matches!(pair[1].kind, BlockKind::Table { .. });
        found.then_some((&pair[0], &pair[1]))
    });
    here.or_else(|| blocks.iter().find_map(|b| above_table(&b.children)))
}

fn slice(md: &str, range: Range) -> &str {
    &md[range.start.offset..range.end.offset]
}

/// The source of every span, depth first.
fn sources<'m>(md: &'m str, spans: &[Span], out: &mut Vec<&'m str>) {
    for s in spans {
        out.push(slice(md, s.source));
        sources(md, &s.children, out);
    }
}

/// `text` with its `\n`s written as `end`.
fn ended(text: &str, end: &str) -> String {
    text.replace('\n', end)
}

/// With every line ending, the paragraph above the table of `md` has the
/// source `paragraph` and spans with the sources `spans`. All three are
/// written with `\n`.
fn check(md: &str, paragraph: &str, spans: &[&str]) {
    for end in ENDINGS {
        let md = ended(md, end);
        let doc = parse_str(&md);
        let (block, _) = above_table(&doc.blocks).expect("a paragraph above a table");
        assert_eq!(slice(&md, block.source), ended(paragraph, end), "{md:?}");
        let mut found = Vec::new();
        sources(&md, &block.spans, &mut found);
        let expected: Vec<_> = spans.iter().map(|s| ended(s, end)).collect();
        assert_eq!(found, expected, "{md:?}");
    }
}

// A paragraph of one and of several lines.

#[test]
fn a_paragraph_of_one_line_above_a_table() {
    check(
        "para *x* one\n| a |\n|---|\n| b |\n",
        "para *x* one",
        &["para ", "*x*", "x", " one"],
    );
}

#[test]
fn a_paragraph_of_one_line_above_a_table_without_rows() {
    check("é *日*\n| a |\n|---|\n", "é *日*", &["é ", "*日*", "日"]);
}

#[test]
fn a_paragraph_of_several_lines_above_a_table() {
    check(
        "one *a*\ntwo *b*\nthree *c*\n| a |\n|---|\n| b |\n",
        "one *a*\ntwo *b*\nthree *c*",
        &[
            "one ", "*a*", "a", "\n", "two ", "*b*", "b", "\n", "three ", "*c*", "c",
        ],
    );
}

#[test]
fn breaks_and_code_in_a_paragraph_above_a_table() {
    check(
        "one  \ntwo\\\n`a\nb` c\n| a |\n|---|\n",
        "one  \ntwo\\\n`a\nb` c",
        &["one", "  \n", "two", "\\\n", "`a\nb`", " c"],
    );
}

/// Lines that look like definitions are text there, and define nothing.
#[test]
fn definition_lines_above_a_table_are_text() {
    check(
        "[z]: /z\n[z] *a*\n| a |\n|---|\n",
        "[z]: /z\n[z] *a*",
        &["[z]: /z", "\n", "[z] ", "*a*", "a"],
    );
}

// Quotes, lists and footnotes.

#[test]
fn a_paragraph_above_a_table_in_quotes() {
    check(
        "> one *a*\n> two [b](u)\n> | a |\n> |---|\n> | b |\n",
        "one *a*\n> two [b](u)",
        &["one ", "*a*", "a", "\n", "two ", "[b](u)", "b"],
    );
    check(
        "> > one *a*\n> > | a |\n> > |---|\n",
        "one *a*",
        &["one ", "*a*", "a"],
    );
    check(
        "> [!NOTE]\n> one *a*\n> | a |\n> |---|\n",
        "one *a*",
        &["one ", "*a*", "a"],
    );
    // A lazy line in the paragraph.
    check(
        "> one\ntwo *b*\n> | a |\n> |---|\n",
        "one\ntwo *b*",
        &["one", "\n", "two ", "*b*", "b"],
    );
}

#[test]
fn a_paragraph_above_a_table_in_lists() {
    check(
        "- one *a*\n  two *b*\n  | a |\n  |---|\n  | b |\n",
        "one *a*\n  two *b*",
        &["one ", "*a*", "a", "\n", "two ", "*b*", "b"],
    );
    check(
        "- [ ] one *a*\n  | a |\n  |---|\n",
        "one *a*",
        &["one ", "*a*", "a"],
    );
    check(
        "> - one *a*\n>   two\n>   | a |\n>   |---|\n",
        "one *a*\n>   two",
        &["one ", "*a*", "a", "\n", "two"],
    );
}

#[test]
fn a_paragraph_above_a_table_in_tabbed_lists() {
    check(
        "- one *a*\n\ttwo *b*\n\t| a |\n\t|---|\n\t| b |\n",
        "one *a*\n\ttwo *b*",
        &["one ", "*a*", "a", "\n", "two ", "*b*", "b"],
    );
    check(
        "1. - one *a*\n\t two *b*\n\t | a |\n\t |---|\n",
        "one *a*\n\t two *b*",
        &["one ", "*a*", "a", "\n", "two ", "*b*", "b"],
    );
}

#[test]
fn a_paragraph_above_a_table_in_a_footnote() {
    check(
        "x[^1]\n\n[^1]: one *a*\n    two *b*\n    | a |\n    |---|\n    | b |\n",
        "one *a*\n    two *b*",
        &["one ", "*a*", "a", "\n", "two ", "*b*", "b"],
    );
}

/// A last line that is lazy in a list item: comrak can end such a
/// paragraph a line early besides.
#[test]
fn a_paragraph_above_a_table_that_ends_in_a_lazy_line_of_a_list() {
    check(
        "- x [a](u)\ny *b*\n  | a |\n  |---|\n",
        "x [a](u)\ny *b*",
        &["x ", "[a](u)", "a", "\n", "y ", "*b*", "b"],
    );
    check(
        "1. - `a`\nx\n     | a |\n     |---|\n",
        "`a`\nx",
        &["`a`", "\n", "x"],
    );
}

/// Only the ending of the paragraph's last line matters to comrak.
#[test]
fn a_paragraph_whose_last_line_alone_ends_in_crlf() {
    let md = "one *a*\ntwo *b*\r\n| a |\n|---|\n| b |\n";
    let doc = parse_str(md);
    let (block, _) = above_table(&doc.blocks).expect("a paragraph above a table");
    assert_eq!(slice(md, block.source), "one *a*\ntwo *b*");
    let mut found = Vec::new();
    sources(md, &block.spans, &mut found);
    assert_eq!(
        found,
        ["one ", "*a*", "a", "\n", "two ", "*b*", "b"],
        "{md:?}"
    );
}

/// The table has its own range and cells already; they stay.
#[test]
fn the_table_under_such_a_paragraph_keeps_its_range_and_cells() {
    for end in ENDINGS {
        let md = ended("> p\n> q\n> | *a* |\n> |---|\n> | b |\n", end);
        let doc = parse_str(&md);
        let (_, table) = above_table(&doc.blocks).expect("a paragraph above a table");
        let expected = ended("| *a* |\n> |---|\n> | b |", end);
        assert_eq!(slice(&md, table.source), expected, "{md:?}");
        assert_eq!(verify_table(&doc, table), Ok(()), "{md:?}");
    }
}

#[test]
fn links_in_a_paragraph_above_a_table_have_their_kinds() {
    let expected = [
        (LinkKind::Autolink, "http://a.b".to_string()),
        (LinkKind::Explicit, "u".to_string()),
        (LinkKind::Reference, "/y".to_string()),
    ];
    for end in ENDINGS {
        for prefix in ["", "> "] {
            let paragraph = format!("{prefix}b <http://a.b>\n{prefix}[e](u) [f][y]\n");
            let table = format!("{prefix}| a |\n{prefix}|---|\n");
            let md = ended(&format!("{paragraph}{table}\n[y]: /y\n"), end);
            let found: Vec<_> = parse_str(&md)
                .links()
                .map(|l| (l.kind, l.target.clone()))
                .collect();
            assert_eq!(found, expected, "{md:?}");
        }
    }
}

// Properties.

/// What a line of the paragraph holds. comrak reads `\|` as `|` there.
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
    "<k>",
    "<a\nk='1'>",
    "<b\nk\n/>",
    "<!-- c\nd -->",
    "[a](\nu)",
    "[é](u \"x\ny\")",
    "![*a* b](\ni\n)",
    "[*a* 日][\ny]",
    "\\|",
    "a\\|b",
    "\\\\|",
    "\\\\\\|é",
    "*\\|a*",
    "**a\\|**",
    "`a\\|b`",
    "`a\\|\nb`",
    "`\nb\n`",
    "![`\na\n`](i)",
    "[a\\|](u\\|v \"t\\|\")",
    "<http://a\\|b>",
    "<k a='\\|'>",
    "![a\\|b *c*](i\\|)",
];

/// The header, the delimiter row and a body row of a table, with leading
/// pipes and without. A body row without one is indented as the header
/// is, so both get the same prefix.
const TABLES: &[[&str; 3]] = &[
    ["| a |", "|---|", "| *b* |"],
    ["| a\\|b |", "|---|", "| \\| *b* |"],
    ["a | h", "--|--", "*b* | c"],
    ["a\\|b | h", "--|--", "c\\|d *b* | \\| [e](u)"],
];

/// Where the paragraph and the table stand: the prefix of the first line,
/// those a later line of the paragraph can have (an empty one is a lazy
/// line), and those a line of the table can have.
const CONTAINERS: &[(&str, &[&str], &[&str])] = &[
    ("", &["", "  ", "      ", "\t"], &["", "  "]),
    ("> ", &["> ", ">", ">    ", ""], &["> ", ">", ">  "]),
    ("> > ", &["> > ", ">>", ""], &["> > ", ">>"]),
    ("- ", &["  ", "\t", "      ", ""], &["  ", "\t"]),
    ("12. ", &["    ", "\t", ""], &["    ", "\t"]),
    ("- - ", &["    ", "\t", ""], &["    ", "\t"]),
    ("1. - ", &["     ", "\t", "\t\t", ""], &["     ", "\t "]),
    ("> - ", &[">   ", ""], &[">   "]),
    ("- [ ] ", &["  ", "\t", ""], &["  "]),
    ("[^1]: ", &["    ", "\t", ""], &["    ", "\t"]),
];

/// The lines of a document, without their endings.
#[derive(Debug)]
struct Sample {
    lines: Vec<String>,
    /// The line, from 0, and the byte in it where the paragraph starts.
    start: (usize, usize),
    /// The last line of the paragraph.
    last: usize,
    /// The delimiter row of a table that has no other row.
    header_only: Option<usize>,
}

impl Sample {
    /// The byte where line `line` of [`Sample::text`] ends.
    fn line_end(&self, line: usize, end: &str) -> usize {
        let lines = self.lines[..=line].iter();
        lines.map(|l| l.len() + end.len()).sum::<usize>() - end.len()
    }

    /// The document with `endings` taken in turn, and the bytes of the
    /// paragraph above the table.
    fn text(&self, endings: &[&str]) -> (String, (usize, usize)) {
        let mut md = String::new();
        let (mut start, mut end) = (0, 0);
        for (i, line) in self.lines.iter().enumerate() {
            if i == self.start.0 {
                start = md.len() + self.start.1;
            }
            md.push_str(line);
            if i == self.last {
                end = md.len();
            }
            md.push_str(endings[i % endings.len()]);
        }
        (md, (start, end))
    }
}

fn sample() -> impl Strategy<Value = Sample> {
    let words = prop::collection::vec(prop::sample::select(PIECES), 1..4);
    let line = (
        words,
        any::<prop::sample::Index>(),
        prop::sample::select(vec!["", "", "  ", "\\"]),
    );
    (
        prop::sample::select(CONTAINERS),
        prop::collection::vec(line, 1..5),
        prop::collection::vec(any::<prop::sample::Index>(), 4),
        0..3usize,
        any::<bool>(),
        prop::sample::select(TABLES),
    )
        .prop_map(
            |((first, later, table), lines, picks, rows, heading, parts)| {
                let mut all = Vec::new();
                for (i, (words, _, end)) in lines.iter().enumerate() {
                    let end = if i == lines.len() - 1 { "" } else { end };
                    // Each line starts with a word, so none starts a block.
                    let line = format!("x {} y{end}", words.join(" "));
                    all.extend(line.split('\n').map(str::to_string));
                }
                for (i, line) in all.iter_mut().enumerate() {
                    let (_, at, _) = &lines[i % lines.len()];
                    let prefix = if i == 0 {
                        first
                    } else {
                        later[at.index(later.len())]
                    };
                    line.insert_str(0, prefix);
                }
                let paragraph = all.len();
                let [header, delimiter, row] = parts;
                let body = std::iter::repeat_n(row, rows);
                let piped = header.starts_with('|');
                for (row, pick) in [header, delimiter].into_iter().chain(body).zip(&picks) {
                    let pick = if piped { pick } else { &picks[0] };
                    all.push(format!("{}{row}", table[pick.index(table.len())]));
                }
                let delimiter_line = all.len() - 1 - rows;
                // Something to refer to the footnote, and a block above.
                let above = heading || first.starts_with("[^");
                if above {
                    let note = if first.starts_with("[^") { "[^1]" } else { "" };
                    all.insert(0, format!("# h{note}"));
                }
                // What the references name, behind a line that is blank but
                // not empty: an LF after a CR would be one ending with it.
                all.extend([" ", "[y]: /y"].map(str::to_string));
                let at = usize::from(above);
                Sample {
                    lines: all,
                    start: (at, first.len()),
                    last: at + paragraph - 1,
                    header_only: (rows == 0).then_some(at + delimiter_line),
                }
            },
        )
}

/// Every block and span with its kind, text, link and places as lines and
/// columns. A line ending inside a text is written as `\n`.
fn shape(doc: &Document) -> String {
    fn at(range: Range) -> String {
        let (a, b) = (range.start, range.end);
        format!("{}:{}-{}:{}", a.line, a.col, b.line, b.col)
    }
    fn spans(list: &[Span], depth: usize, out: &mut String) {
        for s in list {
            let text = s.text.replace("\r\n", "\n").replace('\r', "\n");
            let (kind, place) = (s.kind, at(s.source));
            // A title over two lines keeps the file's line ending.
            let link = format!("{:?}", s.link)
                .replace("\\r\\n", "\\n")
                .replace("\\r", "\\n");
            writeln!(out, "{:depth$}{kind:?} {place} {text:?} {link}", "").unwrap();
            spans(&s.children, depth + 1, out);
        }
    }
    fn blocks(list: &[Block], depth: usize, out: &mut String) {
        for b in list {
            writeln!(out, "{:depth$}{:?} {}", "", b.kind, at(b.source)).unwrap();
            spans(&b.spans, depth + 1, out);
            for cell in b.rows.iter().flatten() {
                writeln!(out, "{:depth$} cell", "").unwrap();
                spans(cell, depth + 2, out);
            }
            blocks(&b.children, depth + 1, out);
        }
    }
    let mut out = String::new();
    blocks(&doc.blocks, 0, &mut out);
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn the_places_do_not_depend_on_the_line_endings(
        sample in sample(),
        mixed in prop::collection::vec(prop::sample::select(&ENDINGS[..]), 1..8),
    ) {
        let lf = shape(&parse_str(&sample.text(&["\n"]).0));
        for endings in [&["\r\n"][..], &["\r"], &mixed] {
            let md = sample.text(endings).0;
            prop_assert_eq!(&shape(&parse_str(&md)), &lf, "{:?}", md);
        }
    }

    #[test]
    fn the_ranges_of_a_paragraph_above_a_table_are_exact(
        sample in sample(),
        end in prop::sample::select(&ENDINGS[..]),
    ) {
        let (md, (start, last)) = sample.text(&[end]);
        let doc = parse_str(&md);
        let found = above_table(&doc.blocks);
        prop_assert!(found.is_some(), "no paragraph above a table: {:?}", md);
        let (block, table) = found.unwrap();
        let range = block.source;
        prop_assert_eq!((range.start.offset, range.end.offset), (start, last), "{:?}", md);
        let spans = &block.spans;
        prop_assert_eq!(spans.first().map(|s| s.source.start.offset), Some(start));
        prop_assert_eq!(spans.last().map(|s| s.source.end.offset), Some(last), "{:?}", md);
        let exact = verify_ranges_above_table(&doc, spans, (start, last));
        prop_assert!(exact.is_ok(), "{:?} in {:?}", exact, md);
        let exact = verify_table(&doc, table);
        prop_assert!(exact.is_ok(), "{:?} in {:?}", exact, md);
        if let Some(line) = sample.header_only {
            let ends = sample.line_end(line, end);
            prop_assert_eq!(table.source.end.offset, ends, "{:?}", md);
        }
    }
}
