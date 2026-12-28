//! Shared by the tests of a picture's room (markdown 6, room-for-pictures):
//! formulas alone in their paragraph and in a fence, and the containers one
//! may be in, with what is drawn in front of its rows there.
#![allow(dead_code)]

use std::ops::Range;

use pathlamp_layout::{Drawing, DrawnId, PictureSize};
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};

use Piece::{Formula, Text};

/// On one line, on several, and in a fence.
pub const FORMULAS: [&str; 3] = [
    "$$x^2$$\n",
    "$$\nx^2\n= y\n$$\n",
    "```math\nx^2\n= y\n```\n",
];

/// A container of a block.
pub struct Context {
    /// What is above the block.
    pub above: &'static str,
    /// What the block's first line and the others begin with.
    pub written: (&'static str, &'static str),
    /// What the block's first row and the others begin with.
    pub shown: (&'static str, &'static str),
    /// Whether a fence can be there.
    pub fence: bool,
}

const fn context(
    above: &'static str,
    written: (&'static str, &'static str),
    shown: (&'static str, &'static str),
) -> Context {
    Context {
        above,
        written,
        shown,
        fence: true,
    }
}

pub const CONTEXTS: &[Context] = &[
    // The first thing of an item, and later.
    context("", ("- ", "  "), ("• ", "  ")),
    context("- item\n\n", ("  ", "  "), ("  ", "  ")),
    context("- item\n", ("1. ", "   "), ("1. ", "   ")),
    // The box of a task needs text beside it.
    Context {
        fence: false,
        ..context("", ("- [ ] ", "  "), ("• ☐ ", "    "))
    },
    context("", ("> ", "> "), ("│ ", "│ ")),
    context("> said\n>\n", ("> ", "> "), ("│ ", "│ ")),
    context("> [!NOTE]\n", ("> ", "> "), ("│ ", "│ ")),
    // A footnote's blocks have no prefix.
    context("a[^1]\n\n", ("[^1]: ", "    "), ("", "")),
    context("a[^1]\n\n[^1]: note\n\n", ("    ", "    "), ("", "")),
    // A quote in a list, first and later, and a list in a quote.
    context("", ("- > ", "  > "), ("• │ ", "  │ ")),
    context("- item\n\n", ("  > ", "  > "), ("  │ ", "  │ ")),
    context("", ("> - ", ">   "), ("│ • ", "│   ")),
];

/// `formula` in the container `context`; `None` where it cannot be.
pub fn inside(context: &Context, formula: &str) -> Option<String> {
    if formula.starts_with("```") && !context.fence {
        return None;
    }
    let (first, others) = context.written;
    let mut md = context.above.to_owned();
    for (n, line) in formula.lines().enumerate() {
        md.push_str(if n == 0 { first } else { others });
        md.push_str(line);
        md.push('\n');
    }
    Some(md)
}

/// The ids of the formulas that are blocks, at any depth, in order.
pub fn formulas(blocks: &[Block]) -> Vec<String> {
    let own = |block: &Block| matches!(block.kind, BlockKind::Math { .. });
    let of = |block: &Block| {
        let id = own(block).then(|| block.id.clone());
        id.into_iter().chain(formulas(&block.children))
    };
    blocks.iter().flat_map(of).collect()
}

pub fn sized(cols: u16, rows: u16) -> Drawing {
    Drawing::Picture(PictureSize { cols, rows })
}

/// Every `math` span of `document`, at any depth, as what a drawing of it is
/// of, with its source, in order.
pub fn spans(document: &Document) -> Vec<(DrawnId, Range<usize>)> {
    fn within(block: &Block, spans: &[Span], found: &mut Vec<(DrawnId, Range<usize>)>) {
        for span in spans {
            let source = span.source.start.offset..span.source.end.offset;
            if span.kind == SpanKind::Math {
                let id = DrawnId {
                    block: block.id.clone(),
                    span: Some(source.start - block.source.start.offset),
                };
                found.push((id, source));
            } else {
                within(block, &span.children, found);
            }
        }
    }
    fn of(blocks: &[Block], found: &mut Vec<(DrawnId, Range<usize>)>) {
        for block in blocks {
            // Those of a formula that is a block are itself.
            if !matches!(block.kind, BlockKind::Math { .. }) {
                within(block, &block.spans, found);
                for cell in block.rows.iter().flatten() {
                    within(block, cell, found);
                }
            }
            of(&block.children, found);
        }
    }
    let mut found = Vec::new();
    of(&document.blocks, &mut found);
    found
}

/// Those of [`spans`] that are `$$…$$` on lines of their own in a paragraph,
/// in no other markup, as the source has them.
pub fn standing(document: &Document) -> Vec<(DrawnId, Range<usize>)> {
    fn in_paragraph(blocks: &[Block], id: &str, start: usize) -> bool {
        blocks.iter().any(|block| {
            let own = |span: &Span| span.source.start.offset == start;
            let here = block.id == id && block.kind == BlockKind::Paragraph;
            here && block
                .spans
                .iter()
                .any(|s| s.kind == SpanKind::Math && own(s))
                || in_paragraph(&block.children, id, start)
        })
    }
    let text = document.text.text();
    let mut found = spans(document);
    found.retain(|(id, source)| {
        let before = text[..source.start].rsplit('\n').next().unwrap();
        let after = text[source.end..].split('\n').next().unwrap();
        // A paragraph begins after the marks of its containers.
        let begins = id.span == Some(0) || before.trim_matches([' ', '\t', '>']).is_empty();
        let ends = after.trim_matches([' ', '\t', '\r']).is_empty();
        let marks = text[source.clone()].starts_with("$$");
        marks && begins && ends && in_paragraph(&document.blocks, &id.block, source.start)
    });
    found
}

/// A part of a paragraph, on lines of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    /// One line.
    Text(&'static str),
    /// A formula with its marks.
    Formula(&'static str),
}

/// Paragraphs with formulas on lines of their own: between text, first, last,
/// two with text between and with none, more than one line high, and beside
/// other markup.
pub const PARAGRAPHS: [&[Piece]; 10] = [
    &[Text("above"), Formula("$$x^2$$"), Text("below")],
    &[Formula("$$x^2$$"), Text("below")],
    &[Text("above"), Formula("$$x^2$$")],
    &[Text("above"), Formula("$$\nx^2\n= y\n$$"), Text("below")],
    &[Text("above"), Formula("$$x^2\n= y$$"), Text("below")],
    &[
        Text("above"),
        Formula("$$a$$"),
        Text("between"),
        Formula("$$\nb\n$$"),
        Text("below"),
    ],
    &[
        Text("above"),
        Formula("$$a$$"),
        Formula("$$b$$"),
        Text("below"),
    ],
    &[Formula("$$a$$"), Formula("$$\nb\n$$")],
    &[Formula("$$a$$"), Formula("$$b$$"), Formula("$$a$$")],
    &[
        Text("*some* `code` $y$"),
        Formula("$$a$$"),
        Text("a [link](u), *$z$*"),
    ],
];

/// The markdown of `pieces`.
pub fn paragraph(pieces: &[Piece]) -> String {
    let lines = pieces.iter().map(|piece| match piece {
        Text(text) | Formula(text) => format!("{text}\n"),
    });
    lines.collect()
}
