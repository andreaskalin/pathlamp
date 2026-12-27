//! Long lines of a source or text document wrap (release 2,
//! wrap-long-lines): with [`LayoutOptions::wrap_lines`] on (the default,
//! the option `view.wrap`), a `line` block wider than the layout width
//! is laid out on several rows, hard-wrapped at grapheme boundaries as a
//! code block's line is (whitespace kept, no marker), every row of it
//! carrying the block's id and the piece of the source line it shows.
//! With it off the line is one row however wide, as before. Markdown is
//! not changed by the option.
//!
//! The gutter that numbers the first row only is the client's (it reads
//! `Line::source`); it is tested in `pathlamp-tui`. Here: a row's
//! `source` starts on the line it shows, so every row of a wrapped line
//! is on that source line, and only the first starts where the line
//! does.

use pathlamp_layout::{
    Cell, Glyphs, Layout, LayoutOptions, Line, heights, layout, layout_pieces, line_width,
    pieces_with_tables,
};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, Document, Span, SpanKind};
use pathlamp_text::{AmbiguousWidth, Range, TextStore, graphemes};
use proptest::prelude::*;

fn text_doc(text: &str) -> Document {
    Document::from_text("t.txt", TextStore::from_bytes(text.as_bytes()))
}

/// The document as a source document's `line` blocks are: each
/// non-empty line with one `token` span over it, as `pathlamp-source`
/// gives them before highlighting.
fn token_doc(text: &str) -> Document {
    let plain = Document::from_text("t.sql", TextStore::from_bytes(text.as_bytes()));
    let mut tokens = plain.clone();
    for (i, block) in tokens.blocks.iter_mut().enumerate() {
        let line = plain.text.line_text(i + 1).unwrap();
        if !line.is_empty() {
            block
                .spans
                .push(Span::new(SpanKind::Token, block.source, line));
        }
    }
    tokens
}

fn wrapping(wrap: bool) -> LayoutOptions {
    LayoutOptions {
        wrap_lines: wrap,
        ..LayoutOptions::default()
    }
}

fn lay(d: &Document, width: usize, wrap: bool) -> Layout {
    layout(d, width, &wrapping(wrap), Glyphs::Unicode)
}

fn text(line: &Line) -> String {
    line.runs.iter().map(|r| r.text.as_str()).collect()
}

fn texts(l: &Layout) -> Vec<String> {
    l.lines.iter().map(text).collect()
}

const LONG: &str = "0123456789abcdefghij";

#[test]
fn wrapping_is_the_default() {
    assert!(LayoutOptions::default().wrap_lines);
}

#[test]
fn a_line_wider_than_the_width_is_laid_out_on_several_rows() {
    let d = text_doc(&format!("{LONG}\nshort\n"));
    let l = layout(&d, 8, &LayoutOptions::default(), Glyphs::Unicode);
    assert_eq!(texts(&l), ["01234567", "89abcdef", "ghij", "short"]);
    let ids: Vec<&str> = l.lines.iter().map(|line| line.block.as_str()).collect();
    assert_eq!(ids, ["b1", "b1", "b1", "b2"]);
}

#[test]
fn the_rows_of_a_wrapped_line_show_its_pieces_in_order() {
    let d = text_doc(&format!("{LONG}\nshort\n"));
    let l = lay(&d, 8, true);
    let ranges: Vec<(usize, usize)> = l
        .lines
        .iter()
        .map(|line| (line.source.start.offset, line.source.end.offset))
        .collect();
    assert_eq!(ranges, [(0, 8), (8, 16), (16, 20), (21, 26)]);
    let lines: Vec<usize> = l.lines.iter().map(|line| line.source.start.line).collect();
    assert_eq!(lines, [1, 1, 1, 2], "every row is on the line it shows");
}

#[test]
fn no_row_is_wider_than_the_width() {
    let d = text_doc(&format!("{LONG}{LONG}{LONG}\n"));
    for width in 2..=70 {
        let l = lay(&d, width, true);
        let options = LayoutOptions::default();
        for line in &l.lines {
            assert!(
                line_width(line, &options) <= width,
                "{:?} at {width}",
                text(line)
            );
        }
    }
}

#[test]
fn a_line_that_fits_is_one_row() {
    let d = text_doc("exactly8\n");
    assert_eq!(texts(&lay(&d, 8, true)), ["exactly8"]);
}

#[test]
fn the_wrap_is_hard_at_graphemes_and_keeps_whitespace_as_a_code_line_s() {
    let d = text_doc("aaaa bbbb cccc\n");
    assert_eq!(texts(&lay(&d, 5, true)), ["aaaa ", "bbbb ", "cccc"]);
    let d = text_doc("    indented words\n");
    assert_eq!(texts(&lay(&d, 6, true)), ["    in", "dented", " words"]);
}

#[test]
fn a_wide_grapheme_is_never_split_and_goes_to_the_next_row() {
    let d = text_doc("ab日本\n");
    assert_eq!(texts(&lay(&d, 3, true)), ["ab", "日", "本"]);
}

#[test]
fn a_tab_is_expanded_from_the_start_of_the_line_before_wrapping() {
    // `ab` then a tab to column 4, then `cdef`: eight columns.
    let d = text_doc("ab\tcdef\n");
    let options = LayoutOptions {
        tab_width: 4,
        ..LayoutOptions::default()
    };
    let l = layout(&d, 5, &options, Glyphs::Unicode);
    assert_eq!(texts(&l).concat(), "ab  cdef");
    for line in &l.lines {
        assert!(line_width(line, &options) <= 5, "{:?}", texts(&l));
    }
}

#[test]
fn a_source_line_of_token_spans_wraps_as_a_text_line_does() {
    let text = format!("-- {LONG} {LONG}\nselect 1;\n");
    let plain = lay(&text_doc(&text), 10, true);
    let tokens = lay(&token_doc(&text), 10, true);
    assert_eq!(texts(&tokens), texts(&plain));
    assert!(tokens.lines.len() > 3, "{:?}", texts(&tokens));
}

#[test]
fn a_line_without_spans_in_a_source_document_wraps_too() {
    // A line over `source.long_line_threshold` is not highlighted: it is
    // a `line` block without spans. It wraps like any other.
    let text = format!("{LONG}{LONG}\nshort\n");
    let mut d = token_doc(&text);
    d.blocks[0].spans.clear();
    let l = lay(&d, 10, true);
    assert_eq!(
        texts(&l),
        [
            "0123456789",
            "abcdefghij",
            "0123456789",
            "abcdefghij",
            "short"
        ]
    );
}

#[test]
fn a_line_of_coloured_input_wraps_too() {
    // `parse_ansi`'s shape (P58): a `text` span over each visible stretch.
    let raw = format!("\x1b[31m{LONG}\x1b[0m\n");
    let mut d = text_doc(&raw);
    let start = raw.find('0').unwrap();
    let source = Range {
        start: d.text.offset_to_pos(start).unwrap(),
        end: d.text.offset_to_pos(start + LONG.len()).unwrap(),
    };
    d.blocks[0]
        .spans
        .push(Span::new(SpanKind::Text, source, LONG));
    let l = lay(&d, 8, true);
    assert_eq!(texts(&l), ["01234567", "89abcdef", "ghij"]);
}

#[test]
fn with_wrapping_off_a_line_is_one_row_however_wide() {
    let d = text_doc(&format!("{LONG}\nshort\n"));
    assert_eq!(texts(&lay(&d, 8, false)), [LONG, "short"]);
    let d = token_doc(&format!("{LONG}\nshort\n"));
    assert_eq!(texts(&lay(&d, 8, false)), [LONG, "short"]);
}

#[test]
fn markdown_is_laid_out_the_same_with_wrapping_on_or_off() {
    let md = format!(
        "# Title\n\nA paragraph {LONG} {LONG} {LONG}.\n\n```\n{LONG}{LONG}{LONG}\n```\n\n| a | b |\n|---|---|\n| {LONG} | {LONG} |\n"
    );
    let d = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    for width in [8, 20, 40] {
        assert_eq!(lay(&d, width, true), lay(&d, width, false), "at {width}");
    }
}

#[test]
fn the_height_pass_counts_the_rows_of_a_wrapped_line() {
    let d = text_doc(&format!("{LONG}\nshort\n{LONG}{LONG}\n"));
    let options = LayoutOptions::default();
    let measured = heights(&d, 8, &options, Glyphs::Unicode);
    let counts: Vec<usize> = measured.blocks.iter().map(|b| b.height).collect();
    assert_eq!(counts, [3, 1, 5]);
    let widest: Vec<usize> = measured.blocks.iter().map(|b| b.widest).collect();
    assert_eq!(widest, [8, 5, 8]);
    let off = heights(&d, 8, &wrapping(false), Glyphs::Unicode);
    let counts: Vec<usize> = off.blocks.iter().map(|b| b.height).collect();
    assert_eq!(counts, [1, 1, 1]);
}

#[test]
fn a_window_of_blocks_has_the_rows_the_full_layout_has() {
    let d = text_doc(&format!("{LONG}\nshort\n{LONG}{LONG}\n"));
    let options = LayoutOptions::default();
    let full = layout(&d, 8, &options, Glyphs::Unicode);
    let table = pieces_with_tables(&d, 8, &options, Glyphs::Unicode);
    let window = layout_pieces(&d, &table, 8, &options, Glyphs::Unicode, 2..3, None);
    assert_eq!(texts(&window), texts(&full)[4..]);
}

// ---------------------------------------------------------------------
// The property (criterion 2).
// ---------------------------------------------------------------------

fn lit(s: &'static str) -> BoxedStrategy<String> {
    Just(s.to_string()).boxed()
}

/// Text documents with long lines: printable ASCII in stretches, broken
/// by everything that is a unit of its own (wide, multibyte, combining,
/// zero-width, tabs, controls, bidi) and by line endings; as
/// `heights.rs`'s `textish`, with longer stretches.
fn long_lines() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        8 => "[ -~]{1,60}".boxed(),
        2 => lit("\n"),
        1 => lit("\r\n"),
        2 => lit("\t"),
        1 => lit("  \t "),
        1 => lit("é"),
        1 => lit("e\u{301}"),
        1 => lit("\u{301}"),
        1 => lit("\u{200b}"),
        2 => lit("日本"),
        1 => lit("😀"),
        1 => lit("👨\u{200d}👩\u{200d}👧"),
        1 => lit("\x1b[31m"),
        1 => lit("\x7f"),
        1 => lit("\0"),
        1 => lit("\u{202e}"),
    ];
    prop::collection::vec(piece, 0..30).prop_map(|v| v.concat())
}

/// The start offset of every grapheme of the line block `b`, in order.
fn grapheme_offsets(d: &Document, b: &Block) -> Vec<usize> {
    let (start, end) = (b.source.start.offset, b.source.end.offset);
    let mut at = start;
    graphemes(&d.text.text()[start..end])
        .map(|g| {
            let o = at;
            at += g.len();
            o
        })
        .collect()
}

fn check(d: &Document, w: usize, options: &LayoutOptions) -> Result<(), TestCaseError> {
    let l = layout(d, w, options, Glyphs::Unicode);
    // The rows of each line block, in layout order.
    let mut seen_blocks = Vec::new();
    for b in &d.blocks {
        let rows: Vec<usize> = (0..l.lines.len())
            .filter(|&i| l.lines[i].block == b.id)
            .collect();
        prop_assert!(!rows.is_empty(), "block {} has no row", b.id);
        // The rows of a line are consecutive in the layout.
        prop_assert_eq!(rows.last().unwrap() - rows[0] + 1, rows.len());
        seen_blocks.push(rows[0]);
        // Their sources tile the line, in order.
        prop_assert_eq!(l.lines[rows[0]].source.start.offset, b.source.start.offset);
        prop_assert_eq!(
            l.lines[*rows.last().unwrap()].source.end.offset,
            b.source.end.offset
        );
        for pair in rows.windows(2) {
            prop_assert_eq!(
                l.lines[pair[0]].source.end.offset,
                l.lines[pair[1]].source.start.offset,
                "rows {} and {} of {}",
                pair[0],
                pair[1],
                &b.id
            );
        }
        // Every grapheme's start offset is a unit on exactly one row, and
        // the rows show them in order.
        let shown: Vec<usize> = rows
            .iter()
            .flat_map(|&i| l.map.units(i).map(|u| u.offset).collect::<Vec<_>>())
            .collect();
        prop_assert_eq!(&shown, &grapheme_offsets(d, b), "block {}", &b.id);
        for &i in &rows {
            let line = &l.lines[i];
            let cells = line_width(line, options);
            let units: Vec<_> = l.map.units(i).collect();
            // No row is wider than the width, but for a row of a single
            // grapheme wider than it (and any zero-width ones after it).
            let visible = units.iter().filter(|u| u.width > 0).count();
            prop_assert!(
                cells <= w || visible <= 1,
                "row {} {:?} is {} wide at {}",
                i,
                text(line),
                cells,
                w
            );
            // A row ends only where the next grapheme would not fit.
            if let Some(&next) = rows.iter().find(|&&r| r > i)
                && let Some(first) = l.map.units(next).next()
                && first.width > 0
            {
                prop_assert!(
                    cells + first.width > w,
                    "row {} {:?} ({} wide) had room for {:?} at {}",
                    i,
                    text(line),
                    cells,
                    text(&l.lines[next]),
                    w
                );
            }
            // The map round-trips on every row, wrapped or not.
            for u in units.iter().filter(|u| u.width > 0) {
                let cell = l.map.to_cell(u.offset);
                prop_assert_eq!(
                    cell,
                    Some(Cell {
                        line: i,
                        col: u.col
                    }),
                    "offset {} on row {}",
                    u.offset,
                    i
                );
                prop_assert_eq!(l.map.to_source(cell.unwrap()), Some(u.offset));
                for col in u.col..u.col + u.width {
                    prop_assert_eq!(l.map.to_source(Cell { line: i, col }), Some(u.offset));
                }
            }
        }
    }
    // With wrapping off, every line is one row.
    let chopped = layout(
        d,
        w,
        &LayoutOptions {
            wrap_lines: false,
            ..options.clone()
        },
        Glyphs::Unicode,
    );
    prop_assert_eq!(chopped.lines.len(), d.blocks.len());
    // The height pass agrees with the rows.
    let measured = heights(d, w, options, Glyphs::Unicode);
    let counts: Vec<usize> = measured.blocks.iter().map(|b| b.height).collect();
    let mut expected = Vec::new();
    for b in &d.blocks {
        expected.push(l.lines.iter().filter(|line| line.block == b.id).count());
    }
    prop_assert_eq!(counts, expected);
    Ok(())
}

fn config() -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 128;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn every_byte_of_a_wrapped_line_is_on_exactly_one_row_and_the_map_round_trips(
        t in long_lines(),
        w in 1usize..=50,
        tab_width in 1usize..=8,
        wide in any::<bool>(),
        tokens in any::<bool>(),
    ) {
        let d = if tokens { token_doc(&t) } else { text_doc(&t) };
        let mut options = LayoutOptions { tab_width, ..LayoutOptions::default() };
        if wide {
            options.width.ambiguous = AmbiguousWidth::Wide;
        }
        check(&d, w, &options)?;
    }
}
