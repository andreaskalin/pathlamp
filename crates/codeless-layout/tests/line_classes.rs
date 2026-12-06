//! A `line` block of `text` spans that carry a class (the gutter of a
//! `blame` document: `blame.id`, `blame.author`, `blame.date`, `rule`,
//! then the code with no class) is drawn in those classes, `text` where
//! a span has none, and laid out exactly as the same line without
//! classes: the same rows, the same text, the same position map. A
//! `line` block of coloured input (P58), whose spans have no class, is
//! laid out as before: every run `text`, the spans' styles kept.
//!
//! The documents are built here as the blame builder builds them (one
//! `line` block per line, five spans covering it), so this is the
//! layout alone.

use codeless_layout::{Cell, Glyphs, Layout, LayoutOptions, Line, layout, line_width};
use codeless_model::{Document, Span, SpanKind, SpanStyle};
use codeless_text::{Range, TextStore};

/// The pieces of a blame line: class (none for the code) and text.
type Pieces<'a> = &'a [(Option<&'a str>, &'a str)];

const GUTTER_A: Pieces<'static> = &[
    (Some("blame.id"), "1e06d4c9 "),
    (Some("blame.author"), "Alice "),
    (Some("blame.date"), "2023-11-14 "),
    (Some("rule"), "│ "),
    (None, "fn main() {"),
];

const GUTTER_B: Pieces<'static> = &[
    (Some("blame.id"), "00000000 "),
    (Some("blame.author"), "Not Committed Yet "),
    (Some("blame.date"), "2026-12-06 "),
    (Some("rule"), "│ "),
    (None, "\tlet s = \"日本 😀 é\";"),
];

const GUTTER_EMPTY_CODE: Pieces<'static> = &[
    (Some("blame.id"), "1e06d4c9 "),
    (Some("blame.author"), "Bob   "),
    (Some("blame.date"), "2024-03-10 "),
    (Some("rule"), "│ "),
    (None, ""),
];

/// A document of `lines`, a `line` block each with a `text` span per
/// piece; with `classes` off, the spans carry no class.
fn document(lines: &[Pieces<'_>], classes: bool) -> Document {
    let mut text = String::new();
    let mut ranges: Vec<Vec<(Option<&str>, std::ops::Range<usize>)>> = Vec::new();
    for line in lines {
        let mut own = Vec::new();
        for (class, piece) in *line {
            own.push((*class, text.len()..text.len() + piece.len()));
            text.push_str(piece);
        }
        text.push('\n');
        ranges.push(own);
    }
    let store = TextStore::from_bytes(text.as_bytes());
    let mut document = Document::from_text("git:blame:/x/main.rs", store);
    assert_eq!(document.blocks.len(), lines.len());
    for (block, own) in document.blocks.iter_mut().zip(ranges) {
        for (class, r) in own {
            let source = Range {
                start: document.text.offset_to_pos(r.start).unwrap(),
                end: document.text.offset_to_pos(r.end).unwrap(),
            };
            let mut span = Span::new(SpanKind::Text, source, &document.text.text()[r]);
            if classes {
                span.class = class.map(str::to_owned);
            }
            block.spans.push(span);
        }
    }
    document
}

fn lay(document: &Document, width: usize, wrap: bool) -> Layout {
    let options = LayoutOptions {
        wrap_lines: wrap,
        ..LayoutOptions::default()
    };
    layout(document, width, &options, Glyphs::Unicode)
}

fn text(line: &Line) -> String {
    line.runs.iter().map(|r| r.text.as_str()).collect()
}

/// The runs of `line`, adjacent runs of the same class joined.
fn classed(line: &Line) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for run in &line.runs {
        match out.last_mut() {
            Some((class, text)) if *class == run.class => text.push_str(&run.text),
            _ => out.push((run.class.clone(), run.text.clone())),
        }
    }
    out
}

fn expected(pieces: Pieces<'_>) -> Vec<(String, String)> {
    pieces
        .iter()
        .filter(|(_, t)| !t.is_empty())
        .map(|(c, t)| (c.unwrap_or("text").to_owned(), (*t).to_owned()))
        .collect()
}

#[test]
fn a_blame_line_s_gutter_runs_are_in_their_classes_and_its_code_in_text() {
    let doc = document(&[GUTTER_A], true);
    let l = lay(&doc, 200, true);
    assert_eq!(l.lines.len(), 1);
    assert_eq!(classed(&l.lines[0]), expected(GUTTER_A));
}

#[test]
fn every_line_of_a_blame_document_is_drawn_in_its_classes() {
    let lines = [GUTTER_A, GUTTER_B, GUTTER_EMPTY_CODE];
    let doc = document(&lines, true);
    let l = lay(&doc, 200, true);
    assert_eq!(l.lines.len(), 3);
    // A tab in the code is drawn as cells, not as its text: compare the
    // classes, and the text of every gutter run.
    for (line, pieces) in l.lines.iter().zip(lines) {
        let got = classed(line);
        let want = expected(pieces);
        let classes: Vec<&str> = got.iter().map(|(c, _)| c.as_str()).collect();
        let want_classes: Vec<&str> = want.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(classes, want_classes, "{line:?}");
        assert_eq!(got[..4], want[..4], "{line:?}");
    }
}

#[test]
fn a_classed_line_lays_out_as_the_same_line_without_classes() {
    let lines = [GUTTER_A, GUTTER_B, GUTTER_EMPTY_CODE];
    let with = document(&lines, true);
    let without = document(&lines, false);
    let options = LayoutOptions::default();
    for wrap in [true, false] {
        for width in [1, 5, 9, 17, 30, 44, 200] {
            let a = lay(&with, width, wrap);
            let b = lay(&without, width, wrap);
            let at = format!("width {width}, wrap {wrap}");
            assert_eq!(a.lines.len(), b.lines.len(), "{at}");
            for (la, lb) in a.lines.iter().zip(&b.lines) {
                assert_eq!(text(la), text(lb), "{at}");
                assert_eq!(la.block, lb.block, "{at}");
                assert_eq!(la.source, lb.source, "{at}");
                assert_eq!(line_width(la, &options), line_width(lb, &options), "{at}");
            }
            // The same position map, both ways.
            for (i, line) in a.lines.iter().enumerate() {
                for col in 0..=line_width(line, &options) + 1 {
                    let cell = Cell { line: i, col };
                    assert_eq!(
                        a.map.to_source(cell),
                        b.map.to_source(cell),
                        "{at}: {cell:?}"
                    );
                }
            }
            for offset in 0..=with.text.text().len() {
                assert_eq!(
                    a.map.to_cell(offset),
                    b.map.to_cell(offset),
                    "{at}: offset {offset}"
                );
            }
        }
    }
}

#[test]
fn without_classes_every_run_is_text_as_before() {
    let doc = document(&[GUTTER_A, GUTTER_EMPTY_CODE], false);
    let l = lay(&doc, 200, true);
    for line in &l.lines {
        assert!(line.runs.iter().all(|r| r.class == "text"), "{line:?}");
    }
}

#[test]
fn a_coloured_input_line_is_laid_out_as_before_in_text_with_its_styles() {
    // P58: `\x1b[31mred\x1b[0m plain`, the visible stretches as `text`
    // spans with a style and no class.
    let source = "\x1b[31mred\x1b[0m plain\n";
    let store = TextStore::from_bytes(source.as_bytes());
    let mut doc = Document::from_text("-", store);
    let red = SpanStyle {
        fg: Some("red".to_owned()),
        ..SpanStyle::default()
    };
    for (r, style) in [(5..8, Some(red.clone())), (12..18, None)] {
        let range = Range {
            start: doc.text.offset_to_pos(r.start).unwrap(),
            end: doc.text.offset_to_pos(r.end).unwrap(),
        };
        let mut span = Span::new(SpanKind::Text, range, &source[r]);
        span.style = style;
        doc.blocks[0].spans.push(span);
    }
    let l = lay(&doc, 80, true);
    assert_eq!(l.lines.len(), 1);
    let runs: Vec<(String, String, Option<SpanStyle>)> = l.lines[0]
        .runs
        .iter()
        .map(|r| (r.text.clone(), r.class.clone(), r.style.as_deref().cloned()))
        .collect();
    assert_eq!(
        runs,
        [
            ("red".to_owned(), "text".to_owned(), Some(red)),
            (" plain".to_owned(), "text".to_owned(), None),
        ]
    );
    let cell = |col| Cell { line: 0, col };
    assert_eq!(l.map.to_source(cell(0)), Some(5));
    assert_eq!(l.map.to_source(cell(3)), Some(12));
    for offset in 0..=5 {
        assert_eq!(l.map.to_cell(offset), Some(cell(0)), "offset {offset}");
    }
}

#[test]
fn a_classed_span_with_a_style_keeps_both() {
    let mut doc = document(&[GUTTER_A], true);
    let bold = SpanStyle {
        bold: true,
        ..SpanStyle::default()
    };
    doc.blocks[0].spans[1].style = Some(bold.clone());
    let l = lay(&doc, 200, true);
    let author: Vec<(&str, Option<&SpanStyle>)> = l.lines[0]
        .runs
        .iter()
        .filter(|r| r.class == "blame.author")
        .map(|r| (r.text.as_str(), r.style.as_deref()))
        .collect();
    assert!(!author.is_empty(), "{:?}", l.lines[0]);
    assert!(author.iter().all(|(_, s)| *s == Some(&bold)), "{author:?}");
}
