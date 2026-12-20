//! Shared helpers of the layout tests.

#![allow(dead_code)]

use pathlamp_layout::{Glyphs, Layout, LayoutOptions, Line, layout};
use pathlamp_markdown::parse;
use pathlamp_model::{Block, Document, Span, SpanKind};
use pathlamp_text::{TextStore, WidthOptions, grapheme_width, graphemes};

pub fn doc(md: &str) -> Document {
    parse("t.md", TextStore::from_bytes(md.as_bytes()))
}

pub fn lay(doc: &Document) -> Layout {
    layout(doc, 80, &LayoutOptions::default(), Glyphs::Unicode)
}

/// The text of a line: its runs concatenated.
pub fn text(line: &Line) -> String {
    line.runs.iter().map(|r| r.text.as_str()).collect()
}

/// Every line's text.
pub fn texts(layout: &Layout) -> Vec<String> {
    layout.lines.iter().map(text).collect()
}

/// The graphemes of a line with the display column each starts at. Each
/// style run is measured on its own, as the renderer draws it and as
/// `pathlamp_layout::line_width` measures it: a grapheme does not join
/// the one before it across a run.
pub fn cells(line: &Line) -> Vec<(usize, String)> {
    let mut col = 0;
    let mut out = Vec::new();
    for run in &line.runs {
        for g in graphemes(&run.text) {
            out.push((col, g.to_string()));
            col += grapheme_width(g, WidthOptions::default());
        }
    }
    out
}

/// Display width of a line, its runs measured each on its own.
pub fn width(line: &Line) -> usize {
    cells(line)
        .last()
        .map_or(0, |(c, g)| c + grapheme_width(g, WidthOptions::default()))
}

/// The plain text of a paragraph's spans: leaf texts, breaks as `"\n"`.
pub fn plain_text(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| match s.kind {
            SpanKind::Break => "\n".to_string(),
            _ if s.children.is_empty() => s.text.clone(),
            _ => plain_text(&s.children),
        })
        .collect()
}

/// A block by id, at any depth.
pub fn block<'a>(blocks: &'a [Block], id: &str) -> Option<&'a Block> {
    blocks.iter().find_map(|b| {
        if b.id == id {
            Some(b)
        } else {
            block(&b.children, id)
        }
    })
}
