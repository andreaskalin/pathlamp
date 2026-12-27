//! The height pass (markdown/m5, viewport-layout, criterion 6): for any
//! document, width and options, `heights` gives every top-level block
//! the height, first line with text, heading starts and widest line
//! that the full `layout` gives it, and `heights_blocks` measures the
//! blocks asked for again and keeps the others from a previous result.
//!
//! The expected values are read off the full layout, as the viewer reads
//! it today: a block's lines are those whose top-level block id is the
//! block's (the blank spacing above a block is the block's); its first
//! line with text and its heading starts are where `block_starts` and
//! `heading_starts` of `pathlamp-tui`'s `motion.rs` find them over the
//! whole layout (copied below as they are, blank lines skipped); its
//! widest line is the most cells any of its lines takes, each run's
//! text measured with the layout's width options.
//!
//! The generators are those of `map_compact.rs` (and so of `props.rs`),
//! copied, with block modes for any of the first top-level blocks.

use pathlamp_layout::{
    BlockHeight, BlockMode, Glyphs, Heights, Layout, LayoutOptions, Line, heights, heights_blocks,
    heights_pieces, layout, layout_pieces, measure_laid_out, pieces_with_tables,
};
use pathlamp_markdown::parse;
use pathlamp_model::Document;
use pathlamp_text::{AmbiguousWidth, TextStore, width_of};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn doc(md: &str) -> Document {
    parse("t.md", TextStore::from_bytes(md.as_bytes()))
}

// ---------------------------------------------------------------------
// Generators: those of `map_compact.rs`.
// ---------------------------------------------------------------------

fn lit(s: &'static str) -> BoxedStrategy<String> {
    Just(s.to_string()).boxed()
}

/// Paragraph-ish markdown, as `props.rs` makes it.
fn paragraphish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        4 => "[a-z]{1,4}".boxed(),
        3 => lit(" "),
        2 => lit("*"),
        2 => lit("_"),
        2 => lit("**"),
        1 => lit("__"),
        2 => lit("~~"),
        2 => lit("`"),
        1 => lit("``"),
        1 => lit("` "),
        2 => lit("\\"),
        1 => lit("\\*"),
        1 => lit("&amp;"),
        1 => lit("&copy;"),
        1 => lit("<b>"),
        1 => lit("</b>"),
        1 => lit("  "),
        3 => lit("\n"),
        1 => lit("\r\n"),
        1 => lit("  \n"),
        1 => lit("\\\n"),
        1 => lit("\n\n"),
        1 => lit("é"),
        1 => lit("e\u{301}"),
        1 => lit("日本"),
        1 => lit("😀"),
        1 => lit("👨\u{200d}👩\u{200d}👧"),
        1 => lit("\t"),
        1 => lit("\x1b"),
        1 => lit("\x7f"),
        1 => lit("\u{202e}"),
    ];
    prop::collection::vec(piece, 0..30).prop_map(|v| v.concat())
}

/// Everything, as `props.rs` makes it: links, block markup, tables,
/// footnotes, HTML and arbitrary strings.
fn nasty() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => paragraphish().boxed(),
        1 => lit("> "),
        1 => lit("- "),
        1 => lit("1. "),
        1 => lit("# "),
        1 => lit("```\n"),
        1 => lit("    "),
        1 => lit("| a | b |\n|---|---|\n"),
        1 => lit("["),
        1 => lit("](x)"),
        1 => lit("![a](b)"),
        1 => lit("<http://a.b>"),
        1 => lit("www.x.com"),
        1 => lit("[^1]\n\n[^1]: n\n"),
        1 => lit("<div>\n"),
        1 => lit("\0"),
        1 => any::<String>().boxed(),
    ];
    prop::collection::vec(piece, 0..12).prop_map(|v| v.concat())
}

/// Nested lists, as `props.rs` makes them.
fn listish() -> impl Strategy<Value = String> {
    let item = prop_oneof![
        4 => "[a-z]{1,6}( [a-z]{1,6}){0,5}".boxed(),
        1 => lit("[ ] task"),
        1 => lit("[x] task done"),
        1 => lit("x\n\n  second paragraph here"),
        1 => lit("x\n\n  ```\n  code\n  ```"),
        1 => lit("x\n\n  ```rust\n  a rather long line of code\n\tx\n  ```"),
        1 => lit("x\n\n      indented code\n      more"),
        1 => lit("日本語 日本語 日本語"),
        1 => lit(""),
    ];
    let marker = prop_oneof![
        Just("- ".to_string()),
        Just("* ".to_string()),
        Just("1. ".to_string()),
        Just("9. ".to_string()),
        Just("10) ".to_string()),
    ];
    let line = (0usize..4, marker, item, prop::bool::ANY).prop_map(|(depth, m, t, blank)| {
        let pad = "   ".repeat(depth);
        let sep = if blank { "\n" } else { "" };
        format!("{pad}{m}{t}\n{sep}")
    });
    prop::collection::vec(line, 1..8).prop_map(|v| v.concat())
}

/// Quotes and alerts nested in each other and in lists, as `props.rs`
/// makes them.
fn quoteish() -> impl Strategy<Value = String> {
    let text = prop_oneof![
        4 => "[a-z]{1,6}( [a-z]{1,6}){0,5}".boxed(),
        1 => lit("日本語 日本語 日本語"),
        1 => lit("a  \nb"),
        1 => lit("**bold** `code` \\* &amp;"),
        1 => lit("\tx\x1b[31mred"),
    ];
    let leaf = prop_oneof![
        5 => text,
        1 => lit("```\ncode line\n```"),
        1 => lit("```rust\na rather long line of code\n\n\tx\x1b\n```"),
        1 => lit("    indented code\n    more"),
        1 => lit("# head"),
    ];
    let alert = prop_oneof![
        Just("[!NOTE]"),
        Just("[!tip]"),
        Just("[!IMPORTANT]"),
        Just("[!Warning]"),
        Just("[!CAUTION]"),
        Just("[!NOTE] title"),
        Just("[!Warning] abc def ghi"),
        Just("[!TIP]  日本 title \\* x "),
    ];
    let marker = prop_oneof![Just("- "), Just("1. "), Just("10. "), Just("- [ ] "),];
    leaf.prop_recursive(4, 24, 3, move |inner| {
        let kids = prop::collection::vec(inner, 1..3);
        prop_oneof![
            kids.clone()
                .prop_map(|k| prefixed(&k.join("\n\n"), "> ", "> ")),
            (alert.clone(), kids.clone())
                .prop_map(|(a, k)| { prefixed(&format!("{a}\n{}", k.join("\n\n")), "> ", "> ") }),
            (marker.clone(), kids)
                .prop_map(|(m, k)| { prefixed(&k.join("\n\n"), m, &" ".repeat(m.len())) }),
        ]
    })
    .prop_map(|s| format!("{s}\n"))
}

fn prefixed(text: &str, first: &str, rest: &str) -> String {
    text.lines()
        .enumerate()
        .map(|(i, l)| {
            let p = if i == 0 { first } else { rest };
            if l.is_empty() {
                p.trim_end().to_string()
            } else {
                format!("{p}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Plain text for a `text` document: mostly ASCII runs, the common case
/// the compact map coalesces, broken by everything that is a unit of its
/// own (wide, multibyte, combining, zero-width, tabs, controls, bidi)
/// and by line endings.
fn textish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        8 => "[ -~]{1,40}".boxed(),
        3 => lit("\n"),
        1 => lit("\r\n"),
        1 => lit("\t"),
        1 => lit("  \t "),
        1 => lit("é"),
        1 => lit("e\u{301}"),
        1 => lit("\u{301}"),
        1 => lit("\u{200b}"),
        1 => lit("日本"),
        1 => lit("😀"),
        1 => lit("👨\u{200d}👩\u{200d}👧"),
        1 => lit("\x1b[31m"),
        1 => lit("\x7f"),
        1 => lit("\r"),
        1 => lit("\0"),
        1 => lit("\u{202e}"),
        1 => any::<String>().boxed(),
    ];
    prop::collection::vec(piece, 0..40).prop_map(|v| v.concat())
}

fn text_doc(text: &str) -> Document {
    Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
}

/// How a layout is made apart from the document and the width.
#[derive(Debug, Clone)]
struct Params {
    tab_width: usize,
    join_lines: bool,
    code_line_numbers: bool,
    /// `LayoutOptions::wrap_lines`: a long line of a text document wraps.
    wrap_lines: bool,
    ambiguous_wide: bool,
    /// 0 Unicode, 1 Basic, 2 Ascii.
    glyphs: u8,
    /// A mode for each of the blocks `b1` to `b6` (a table or code
    /// block, if it is one): 0 none, 1 wrap, 2 scroll.
    modes: Vec<u8>,
}

fn params() -> impl Strategy<Value = Params> {
    (
        0usize..9,
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        0u8..3,
        prop::collection::vec(0u8..3, 6),
    )
        .prop_map(
            |(
                tab_width,
                join_lines,
                code_line_numbers,
                wrap_lines,
                ambiguous_wide,
                glyphs,
                modes,
            )| {
                Params {
                    tab_width,
                    join_lines,
                    code_line_numbers,
                    wrap_lines,
                    ambiguous_wide,
                    glyphs,
                    modes,
                }
            },
        )
}

fn options(p: &Params) -> (LayoutOptions, Glyphs) {
    let mut block_modes = BTreeMap::new();
    for (i, mode) in p.modes.iter().enumerate() {
        let id = format!("b{}", i + 1);
        match mode {
            1 => drop(block_modes.insert(id, BlockMode::Wrap)),
            2 => drop(block_modes.insert(id, BlockMode::Scroll)),
            _ => {}
        }
    }
    let mut options = LayoutOptions {
        tab_width: p.tab_width,
        block_modes,
        join_lines: p.join_lines,
        code_line_numbers: p.code_line_numbers,
        wrap_lines: p.wrap_lines,
        ..LayoutOptions::default()
    };
    if p.ambiguous_wide {
        options.width.ambiguous = AmbiguousWidth::Wide;
    }
    let glyphs = [Glyphs::Unicode, Glyphs::Basic, Glyphs::Ascii][usize::from(p.glyphs)];
    (options, glyphs)
}

fn any_width() -> impl Strategy<Value = usize> {
    1usize..=200
}

// ---------------------------------------------------------------------
// What the full layout gives: `motion.rs`'s starts, copied.
// ---------------------------------------------------------------------

fn is_blank(line: &Line) -> bool {
    line.runs.iter().all(|run| run.text.is_empty())
}

/// The layout lines where a block starts: the first line with text of
/// each run of lines of one block, blank spacing lines skipped. `key`
/// names the block a line belongs to.
fn starts_by<'a>(layout: &'a Layout, key: impl Fn(&'a Line) -> &'a str) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut previous = None;
    for (index, line) in layout.lines.iter().enumerate() {
        if is_blank(line) {
            continue;
        }
        let id = key(line);
        if previous != Some(id) {
            starts.push(index);
        }
        previous = Some(id);
    }
    starts
}

/// Where each top-level block starts: `b3.1.1` belongs to `b3`.
fn block_starts(layout: &Layout) -> Vec<usize> {
    starts_by(layout, |line| line.block.split('.').next().unwrap_or(""))
}

/// Where each heading starts.
fn heading_starts(layout: &Layout) -> Vec<usize> {
    starts_by(layout, |line| line.block.as_str())
        .into_iter()
        .filter(|&index| {
            layout.lines[index]
                .runs
                .iter()
                .any(|run| run.class.starts_with("heading."))
        })
        .collect()
}

/// What the full layout gives each top-level block of `d`.
fn expected(d: &Document, w: usize, options: &LayoutOptions, glyphs: Glyphs) -> Heights {
    let laid = layout(d, w, options, glyphs);
    let top_level = |line: &Line| line.block.split('.').next().unwrap_or("").to_owned();
    let firsts = block_starts(&laid);
    let headings = heading_starts(&laid);
    let mut next = 0;
    let blocks = d
        .blocks
        .iter()
        .map(|block| {
            let start = next;
            while next < laid.lines.len() && top_level(&laid.lines[next]) == block.id {
                next += 1;
            }
            let lines = start..next;
            let inside = |starts: &[usize]| -> Vec<usize> {
                starts
                    .iter()
                    .filter(|index| lines.contains(index))
                    .map(|index| index - start)
                    .collect()
            };
            let first = inside(&firsts);
            assert!(first.len() <= 1, "one start per top-level block: {first:?}");
            BlockHeight {
                height: lines.len(),
                first_text: first.first().copied(),
                heading_starts: inside(&headings),
                widest: laid.lines[lines.clone()]
                    .iter()
                    .map(|line| {
                        line.runs
                            .iter()
                            .map(|run| width_of(&run.text, options.width))
                            .sum()
                    })
                    .max()
                    .unwrap_or(0),
            }
        })
        .collect();
    assert_eq!(
        next,
        laid.lines.len(),
        "every line belongs to a top-level block, in order"
    );
    Heights { blocks }
}

fn agrees(d: &Document, w: usize, p: &Params) -> Result<(), TestCaseError> {
    let (options, glyphs) = options(p);
    let want = expected(d, w, &options, glyphs);
    prop_assert_eq!(&heights(d, w, &options, glyphs), &want);
    let all: Vec<String> = d.blocks.iter().map(|b| b.id.clone()).collect();
    prop_assert_eq!(
        heights_blocks(d, w, &options, glyphs, None, &all),
        want,
        "heights_blocks of every block, no previous"
    );
    Ok(())
}

/// `heights_blocks` at width `w` with the measure at width `old` as
/// `previous`: the blocks asked for are measured at `w`, the others kept
/// from `previous` as they were.
fn keeps(
    d: &Document,
    w: usize,
    old: usize,
    asked: &[bool],
    p: &Params,
) -> Result<(), TestCaseError> {
    let (options, glyphs) = options(p);
    let now = expected(d, w, &options, glyphs);
    let before = expected(d, old, &options, glyphs);
    let pick = |i: usize| asked.get(i).copied().unwrap_or(true);
    let ids: Vec<String> = d
        .blocks
        .iter()
        .enumerate()
        .filter(|&(i, _)| pick(i))
        .map(|(_, b)| b.id.clone())
        .collect();
    let want = Heights {
        blocks: (0..d.blocks.len())
            .map(|i| {
                if pick(i) {
                    now.blocks[i].clone()
                } else {
                    before.blocks[i].clone()
                }
            })
            .collect(),
    };
    prop_assert_eq!(
        heights_blocks(d, w, &options, glyphs, Some(&before), &ids),
        want
    );
    Ok(())
}

/// `measure_laid_out` of a layout of the pieces `start..end` (one per
/// block of a markdown document) is what `heights_pieces` measures.
fn laid_out_agrees(
    d: &Document,
    w: usize,
    p: &Params,
    start: prop::sample::Index,
    end: prop::sample::Index,
) -> Result<(), TestCaseError> {
    let (options, glyphs) = options(p);
    let table = pieces_with_tables(d, w, &options, glyphs);
    let (a, b) = (start.index(table.len() + 1), end.index(table.len() + 1));
    let range = a.min(b)..a.max(b);
    let laid_out = layout_pieces(d, &table, w, &options, glyphs, range.clone(), None);
    prop_assert_eq!(
        measure_laid_out(d, &table, &options, &laid_out, range.clone()),
        heights_pieces(d, &table, w, &options, glyphs, range)
    );
    Ok(())
}

/// One long line of a text document made of wide characters, combining
/// marks, tabs and ASCII, wrapped, with the pieces the table cuts it
/// into (long-line-not-ascii-heights).
fn not_ascii_line() -> impl Strategy<Value = String> {
    let atom = prop_oneof![
        6 => "[ -~]{1,12}".boxed(),
        3 => lit("\u{6f22}\u{5b57}"),
        2 => lit("\u{1f600}"),
        3 => lit("e\u{301}"),
        2 => lit("\u{301}"),
        2 => lit("\t"),
        1 => lit("\u{e9}"),
        1 => lit(" "),
    ];
    (prop::collection::vec(atom, 1..24), 1usize..400)
        .prop_map(|(atoms, times)| format!("{}\n", atoms.concat().repeat(times)))
}

/// The case count: 64 unless `PROPTEST_CASES` says otherwise.
fn config() -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 64;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn paragraphs_measure_as_laid_out(md in paragraphish(), w in any_width(), p in params()) {
        agrees(&doc(&md), w, &p)?;
    }

    #[test]
    fn lists_measure_as_laid_out(md in listish(), w in any_width(), p in params()) {
        agrees(&doc(&md), w, &p)?;
    }

    #[test]
    fn quotes_and_alerts_measure_as_laid_out(md in quoteish(), w in any_width(), p in params()) {
        agrees(&doc(&md), w, &p)?;
    }

    #[test]
    fn anything_measures_as_laid_out(md in nasty(), w in any_width(), p in params()) {
        agrees(&doc(&md), w, &p)?;
    }

    #[test]
    fn text_documents_measure_as_laid_out(t in textish(), w in any_width(), p in params()) {
        agrees(&text_doc(&t), w, &p)?;
    }

    #[test]
    fn a_layout_of_pieces_measures_as_heights_pieces(
        md in nasty(),
        w in any_width(),
        p in params(),
        start in any::<prop::sample::Index>(),
        end in any::<prop::sample::Index>(),
    ) {
        laid_out_agrees(&doc(&md), w, &p, start, end)?;
    }

    #[test]
    fn a_long_line_that_is_not_ascii_measures_as_laid_out(
        line in not_ascii_line(),
        w in any_width(),
        p in params(),
        start in any::<prop::sample::Index>(),
        end in any::<prop::sample::Index>(),
    ) {
        let mut p = p;
        p.wrap_lines = true;
        laid_out_agrees(&text_doc(&line), w, &p, start, end)?;
    }

    #[test]
    fn blocks_not_asked_for_are_kept_from_the_previous_measure(
        md in nasty(),
        w in any_width(),
        old in any_width(),
        asked in prop::collection::vec(any::<bool>(), 0..16),
        p in params(),
    ) {
        keeps(&doc(&md), w, old, &asked, &p)?;
    }
}

#[test]
fn fixtures_measure_as_laid_out() {
    let p = Params {
        tab_width: 4,
        join_lines: true,
        code_line_numbers: true,
        wrap_lines: true,
        ambiguous_wide: false,
        glyphs: 0,
        modes: vec![0; 6],
    };
    for md in [
        include_str!("../../../fixtures/markdown/inlines.md"),
        include_str!("../../../fixtures/markdown/inlines-crlf.md"),
        include_str!("../../../fixtures/markdown/blocks.md"),
        include_str!("../../../fixtures/markdown/prompt.md"),
        include_str!("../../../fixtures/markdown/nested-lists.md"),
        include_str!("../../../fixtures/markdown/gfm.md"),
        include_str!("../../../fixtures/markdown/outline.md"),
        include_str!("../../../fixtures/markdown/wide-tables.md"),
        include_str!("../../../fixtures/markdown/idea-review.md"),
    ] {
        for w in [1, 7, 40, 80, 200] {
            agrees(&doc(md), w, &p).unwrap();
        }
    }
    for t in [
        include_str!("../../../fixtures/text/cjk.txt"),
        include_str!("../../../fixtures/text/emoji.txt"),
        include_str!("../../../fixtures/text/combining-chars.txt"),
        include_str!("../../../fixtures/hostile/escape-sequences.txt"),
    ] {
        for w in [1, 80] {
            agrees(&text_doc(t), w, &p).unwrap();
        }
    }
}
