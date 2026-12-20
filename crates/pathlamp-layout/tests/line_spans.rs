//! The `line` path of coloured input (P58): a `line` block whose spans
//! are `text` spans over the visible stretches of the line, the escape
//! sequences between them, is laid out in order as a `text` line is
//! (one layout line, wrapped at the width while `wrap_lines` is on, no
//! joining, whitespace and tabs as they are); the sequences render nothing and map to the text that
//! follows them, as markup delimiters do.
//!
//! The documents are built here as `parse_ansi` builds them (one `line`
//! block per line, `Document::from_text`'s, with a `text` span per
//! visible stretch), so this is the layout alone.

use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, Line, heights, layout, line_width};
use pathlamp_model::{Document, Span, SpanKind, SpanStyle};
use pathlamp_text::{Range, TextStore, graphemes};
use proptest::prelude::*;

/// A stretch of a line: text that shows, or a sequence that does not.
#[derive(Debug, Clone)]
enum Piece {
    Shown(String),
    Hidden(String),
}

use Piece::{Hidden, Shown};

fn shown(text: &str) -> Piece {
    Shown(text.to_owned())
}

fn hidden(text: &str) -> Piece {
    Hidden(text.to_owned())
}

/// A coloured document of `lines`, each ended by `\n`, and the byte ranges
/// of its shown stretches. A line of sequences alone has one empty `text`
/// span at its end, so that it is told from a line of plain text, which
/// has no span and is laid out as its source.
fn coloured(lines: &[Vec<Piece>]) -> (Document, Vec<std::ops::Range<usize>>) {
    let mut text = String::new();
    let mut per_line = Vec::new();
    let mut all = Vec::new();
    for line in lines {
        let mut ranges = Vec::new();
        for piece in line {
            match piece {
                Shown(s) => {
                    ranges.push(text.len()..text.len() + s.len());
                    text.push_str(s);
                }
                Hidden(s) => text.push_str(s),
            }
        }
        text.push('\n');
        all.extend(ranges.iter().cloned());
        per_line.push(ranges);
    }
    let store = TextStore::from_bytes(text.as_bytes());
    let mut document = Document::from_text("-", store);
    assert_eq!(document.blocks.len(), lines.len());
    for (block, mut ranges) in document.blocks.iter_mut().zip(per_line) {
        let end = block.source.end.offset;
        if ranges.is_empty() && block.source.start.offset < end {
            ranges.push(end..end);
        }
        for r in ranges {
            let source = Range {
                start: document.text.offset_to_pos(r.start).unwrap(),
                end: document.text.offset_to_pos(r.end).unwrap(),
            };
            let span_text = document.text.text()[r].to_owned();
            block
                .spans
                .push(Span::new(SpanKind::Text, source, span_text));
        }
    }
    (document, all)
}

/// The same lines with only their shown text: a plain `text` document.
fn plain(lines: &[Vec<Piece>]) -> Document {
    let text: Vec<String> = lines
        .iter()
        .map(|line| {
            line.iter()
                .filter_map(|p| match p {
                    Shown(s) => Some(s.as_str()),
                    Hidden(_) => None,
                })
                .chain(["\n"])
                .collect()
        })
        .collect();
    Document::from_text("-", TextStore::from_bytes(text.concat().as_bytes()))
}

fn lay(document: &Document, width: usize) -> Layout {
    layout(document, width, &LayoutOptions::default(), Glyphs::Unicode)
}

/// Laid out with `wrap_lines` off: every line on one row.
fn chop(document: &Document, width: usize) -> Layout {
    let options = LayoutOptions {
        wrap_lines: false,
        ..LayoutOptions::default()
    };
    layout(document, width, &options, Glyphs::Unicode)
}

fn text(line: &Line) -> String {
    line.runs.iter().map(|r| r.text.as_str()).collect()
}

fn texts(l: &Layout) -> Vec<String> {
    l.lines.iter().map(text).collect()
}

fn diff_line() -> Vec<Vec<Piece>> {
    vec![vec![
        hidden("\x1b[31m"),
        shown("red"),
        hidden("\x1b[0m"),
        shown(" plain"),
        hidden("\x1b[1m"),
        shown(" bold"),
        hidden("\x1b[0m"),
    ]]
}

#[test]
fn a_line_block_of_spans_is_one_line_of_its_shown_text() {
    let (document, _) = coloured(&diff_line());
    let l = lay(&document, 80);
    assert_eq!(texts(&l), ["red plain bold"]);
    assert!(l.lines[0].runs.iter().all(|r| r.class == "text"), "{l:?}");
    assert_eq!(l.lines[0].block, document.blocks[0].id);
    assert_eq!(l.lines[0].source, document.blocks[0].source);
}

#[test]
fn it_wraps_as_a_text_line_does_not_as_a_paragraph_is() {
    let lines = vec![vec![
        hidden("\x1b[32m"),
        shown("aaa bbb ccc ddd eee"),
        hidden("\x1b[0m"),
    ]];
    let (document, _) = coloured(&lines);
    for width in [1, 4, 8, 12] {
        let l = lay(&document, width);
        assert_eq!(texts(&l), texts(&lay(&plain(&lines), width)), "at {width}");
        let l = chop(&document, width);
        assert_eq!(texts(&l), ["aaa bbb ccc ddd eee"], "at {width}");
    }
    // Hard, at graphemes, whitespace kept (release 2, wrap-long-lines).
    assert_eq!(texts(&lay(&document, 8)), ["aaa bbb ", "ccc ddd ", "eee"]);
}

/// Sequences that leave the style as it is split a cluster (U+0600 and
/// two U+1933) over spans of one run. At the start of a row the second
/// U+1933 joins the first alone, and adds a cell it did not add before.
#[test]
fn no_row_exceeds_the_width_where_a_cluster_is_split_by_sequences() {
    let reset = || hidden("\x1b[0m");
    let lines = vec![vec![
        shown("a\u{600}"),
        reset(),
        shown("\u{1933}"),
        reset(),
        shown("\u{1933}"),
        reset(),
        shown("bc"),
    ]];
    let (document, _) = coloured(&lines);
    for width in 2..8 {
        let l = lay(&document, width);
        for line in &l.lines {
            let cells = line_width(line, &LayoutOptions::default());
            assert!(cells <= width, "at {width}: {:?}", texts(&l));
        }
    }
}

#[test]
fn whitespace_and_tabs_are_kept_as_a_text_line_keeps_them() {
    let lines = vec![
        vec![shown("    indented"), hidden("\x1b[1m"), shown("  two  ")],
        vec![
            hidden("\x1b[31m"),
            shown("\tafter a tab"),
            hidden("\x1b[0m"),
            shown("\tand\tmore"),
        ],
    ];
    let (document, _) = coloured(&lines);
    let l = lay(&document, 80);
    assert_eq!(texts(&l), texts(&lay(&plain(&lines), 80)));
}

#[test]
fn each_line_block_is_its_own_line_and_one_of_sequences_only_is_empty() {
    let lines = vec![
        vec![hidden("\x1b[1m"), shown("one")],
        vec![hidden("\x1b[0m\x1b[31m")],
        vec![shown("three"), hidden("\x1b[0m")],
    ];
    let (document, _) = coloured(&lines);
    let l = lay(&document, 80);
    assert_eq!(texts(&l), ["one", "", "three"]);
    let blocks: Vec<&str> = l.lines.iter().map(|l| l.block.as_str()).collect();
    assert_eq!(blocks, ["b1", "b2", "b3"]);
}

#[test]
fn cells_map_to_the_shown_bytes_and_sequences_to_the_text_after_them() {
    // `\x1b[31m` is 0..5, `red` 5..8, `\x1b[0m` 8..12, ` plain` 12..18,
    // `\x1b[1m` 18..22, ` bold` 22..27, `\x1b[0m` 27..31.
    let (document, _) = coloured(&diff_line());
    let l = lay(&document, 80);
    let cell = |col| Cell { line: 0, col };
    assert_eq!(l.map.to_source(cell(0)), Some(5));
    assert_eq!(l.map.to_source(cell(2)), Some(7));
    assert_eq!(l.map.to_source(cell(3)), Some(12));
    assert_eq!(l.map.to_source(cell(9)), Some(22));
    for offset in 0..=5 {
        assert_eq!(l.map.to_cell(offset), Some(cell(0)), "offset {offset}");
    }
    for offset in 8..=12 {
        assert_eq!(l.map.to_cell(offset), Some(cell(3)), "offset {offset}");
    }
    for offset in 18..=22 {
        assert_eq!(l.map.to_cell(offset), Some(cell(9)), "offset {offset}");
    }
    // After the last shown text: the end of the last line.
    for offset in 27..=31 {
        assert_eq!(l.map.to_cell(offset), Some(cell(14)), "offset {offset}");
    }
}

#[test]
fn a_sequence_at_the_end_of_a_line_maps_to_the_next_lines_text() {
    let lines = vec![
        vec![shown("ab"), hidden("\x1b[0m")],
        vec![hidden("\x1b[1m"), shown("cd")],
    ];
    let (document, _) = coloured(&lines);
    let l = lay(&document, 80);
    // `ab` 0..2, `\x1b[0m` 2..6, `\n` 6, `\x1b[1m` 7..11, `cd` 11..13.
    for offset in [2, 5, 7, 10, 11] {
        assert_eq!(
            l.map.to_cell(offset),
            Some(Cell { line: 1, col: 0 }),
            "offset {offset}"
        );
    }
}

// ---------------------------------------------------------------------
// Property: any coloured lines, at any width.
// ---------------------------------------------------------------------

fn shown_piece() -> impl Strategy<Value = Piece> {
    let chars = prop::sample::select(vec![
        'a', 'b', 'z', ' ', ' ', '[', 'm', ';', '1', '\t', 'é', '日', '😀', '\u{7}',
    ]);
    proptest::collection::vec(chars, 1..10).prop_map(|c| Shown(c.into_iter().collect()))
}

fn hidden_piece() -> impl Strategy<Value = Piece> {
    prop::sample::select(vec![
        "\x1b[31m",
        "\x1b[0m",
        "\x1b[m",
        "\x1b[1;4;38;5;208m",
        "\x1b[2K",
        "\x1b]0;title\x07",
        "\x1b]8;;http://x/\x1b\\",
        "\x1b7",
        "\x1b[31",
    ])
    .prop_map(hidden)
}

fn lines() -> impl Strategy<Value = Vec<Vec<Piece>>> {
    let line = proptest::collection::vec(prop_oneof![shown_piece(), hidden_piece()], 0..8);
    proptest::collection::vec(line, 1..6)
}

proptest! {
    #[test]
    fn coloured_lines_lay_out_as_their_text_and_map_around_their_sequences(
        lines in lines(),
        width in 1usize..200,
    ) {
        let (document, shown) = coloured(&lines);
        let l = lay(&document, width);
        prop_assert_eq!(texts(&l), texts(&lay(&plain(&lines), width)));
        prop_assert_eq!(chop(&document, width).lines.len(), document.blocks.len());

        let is_shown = |offset: usize| shown.iter().any(|r| r.contains(&offset));
        // A cell shows a shown byte, never one of a sequence.
        for (i, line) in l.lines.iter().enumerate() {
            for col in 0..line_width(line, &LayoutOptions::default()) {
                let cell = Cell { line: i, col };
                if let Some(offset) = l.map.to_source(cell) {
                    prop_assert!(is_shown(offset), "{:?} shows offset {}", cell, offset);
                }
            }
        }
        // A shown grapheme's first byte round-trips.
        for r in &shown {
            let mut at = r.start;
            for g in graphemes(&document.text.text()[r.clone()]) {
                let cell = l.map.to_cell(at).unwrap();
                prop_assert_eq!(l.map.to_source(cell), Some(at), "offset {}", at);
                at += g.len();
            }
        }
        // A sequence's bytes map to the text that follows them.
        let len = document.text.text().len();
        for offset in 0..len {
            if is_shown(offset) || document.text.text().as_bytes()[offset] == b'\n' {
                continue;
            }
            let next = shown.iter().map(|r| r.start).find(|&s| s > offset).unwrap_or(len);
            prop_assert_eq!(l.map.to_cell(offset), l.map.to_cell(next), "offset {}", offset);
        }
    }

    #[test]
    fn the_height_pass_agrees_with_the_layout_on_coloured_lines(
        lines in lines(),
        width in 1usize..200,
    ) {
        let (document, _) = coloured(&lines);
        let options = LayoutOptions::default();
        let l = lay(&document, width);
        let measured = heights(&document, width, &options, Glyphs::Unicode);
        for (block, height) in document.blocks.iter().zip(&measured.blocks) {
            let own: Vec<&Line> = l.lines.iter().filter(|line| line.block == block.id).collect();
            prop_assert_eq!(height.height, own.len(), "{}", block.id);
            let widest = own.iter().map(|line| line_width(line, &options)).max().unwrap_or(0);
            prop_assert_eq!(height.widest, widest, "{}", block.id);
        }
    }
}

fn style(fg: &str, bold: bool) -> SpanStyle {
    SpanStyle {
        fg: Some(fg.to_owned()),
        bold,
        ..SpanStyle::default()
    }
}

#[test]
fn each_run_carries_the_style_of_its_span() {
    // Red, green, red again, then a span with no style: the styles are
    // stored once each and every run gets back its own.
    let lines = vec![vec![
        hidden("\x1b[31m"),
        shown("r1"),
        hidden("\x1b[32m"),
        shown("g"),
        hidden("\x1b[31m"),
        shown("r2"),
        hidden("\x1b[0m"),
        shown("p"),
    ]];
    let (mut document, _) = coloured(&lines);
    let styles = [
        Some(style("red", false)),
        Some(style("green", true)),
        Some(style("red", false)),
        None,
    ];
    for (span, style) in document.blocks[0].spans.iter_mut().zip(&styles) {
        span.style = style.clone();
    }
    let l = lay(&document, 80);
    let seen: Vec<(String, Option<SpanStyle>)> = l.lines[0]
        .runs
        .iter()
        .map(|r| (r.text.clone(), r.style.as_deref().cloned()))
        .collect();
    assert_eq!(
        seen,
        [
            ("r1".to_owned(), styles[0].clone()),
            ("g".to_owned(), styles[1].clone()),
            ("r2".to_owned(), styles[2].clone()),
            ("p".to_owned(), None),
        ]
    );
}
