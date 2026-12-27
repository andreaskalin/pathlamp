//! Shared helpers of the tests of formulas: what of a document is one, and
//! the document as it is without them.

#![allow(dead_code)]

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document, Span, SpanKind};
use pathlamp_text::{Range, TextStore};

pub fn doc(md: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    assert!(!doc.parse_failed, "{md:?}");
    doc
}

/// A `math` span or block of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub block: bool,
    pub fence: Option<String>,
    pub source: Range,
    pub tex: String,
    /// The leaves of what is written.
    pub leaves: Vec<Span>,
}

/// Every formula of `blocks`, in document order.
pub fn found(blocks: &[Block]) -> Vec<Found> {
    let mut out = Vec::new();
    in_blocks(blocks, &mut out);
    out
}

fn in_blocks(blocks: &[Block], out: &mut Vec<Found>) {
    for block in blocks {
        if let BlockKind::Math { tex, fence } = &block.kind {
            out.push(Found {
                block: true,
                fence: fence.clone(),
                source: block.source,
                tex: tex.clone(),
                leaves: block.spans.clone(),
            });
        } else {
            in_spans(&block.spans, out);
        }
        for cell in block.rows.iter().flatten() {
            in_spans(cell, out);
        }
        in_blocks(&block.children, out);
    }
}

fn in_spans(spans: &[Span], out: &mut Vec<Found>) {
    for span in spans {
        if span.kind == SpanKind::Math {
            out.push(Found {
                block: false,
                fence: None,
                source: span.source,
                tex: span.tex.clone().expect("a formula has its TeX"),
                leaves: span.children.clone(),
            });
        } else {
            assert_eq!(span.tex, None, "TeX of what is no formula: {span:?}");
            in_spans(&span.children, out);
        }
    }
}

/// `blocks` with each formula as the text it is written as, in a paragraph
/// or, from a fence, in a code block.
pub fn without_formulas(blocks: Vec<Block>) -> Vec<Block> {
    blocks
        .into_iter()
        .map(|mut block| {
            match block.kind {
                BlockKind::Math { fence: None, .. } => {
                    block.kind = BlockKind::Paragraph;
                    block.spans = without_class(block.spans);
                }
                BlockKind::Math { fence, .. } => {
                    block.kind = BlockKind::Code {
                        lang: Some("math".into()),
                        fence,
                    };
                    block.spans = Vec::new();
                }
                _ => {}
            }
            block.spans = as_text(block.spans);
            for cell in block.rows.iter_mut().flatten() {
                *cell = as_text(std::mem::take(cell));
            }
            block.children = without_formulas(block.children);
            block
        })
        .collect()
}

/// `leaves`, any of which may name the class of its formula, as the text
/// they are.
fn without_class(leaves: Vec<Span>) -> Vec<Span> {
    let bare = |mut leaf: Span| {
        leaf.class = None;
        leaf
    };
    leaves.into_iter().map(bare).collect()
}

/// `spans` with the leaves of each formula in its place, and texts that
/// touch as one.
fn as_text(spans: Vec<Span>) -> Vec<Span> {
    let plain = |span: &Span| span.kind == SpanKind::Text && span.class.is_none();
    let leaves = spans.into_iter().flat_map(|mut span| {
        if span.kind != SpanKind::Math {
            span.children = as_text(span.children);
            return vec![span];
        }
        without_class(span.children)
    });
    let mut out: Vec<Span> = Vec::new();
    for span in leaves {
        match out.last_mut() {
            Some(last)
                if plain(last)
                    && plain(&span)
                    && last.source.end.offset == span.source.start.offset =>
            {
                last.text.push_str(&span.text);
                last.source.end = span.source.end;
            }
            _ => out.push(span),
        }
    }
    out
}

/// Changes every text of `blocks` that comes from the file.
pub fn change_texts(blocks: &mut [Block], change: &dyn Fn(&str) -> String) {
    fn in_spans(spans: &mut [Span], change: &dyn Fn(&str) -> String) {
        for span in spans {
            span.text = change(&span.text);
            if let Some(link) = &mut span.link {
                link.target = change(&link.target);
                link.title = link.title.as_deref().map(change);
            }
            in_spans(&mut span.children, change);
        }
    }
    for block in blocks {
        match &mut block.kind {
            BlockKind::Code { lang, .. } => *lang = lang.as_deref().map(change),
            BlockKind::Footnote { label } => *label = change(label),
            _ => {}
        }
        in_spans(&mut block.spans, change);
        for cell in block.rows.iter_mut().flatten() {
            in_spans(cell, change);
        }
        change_texts(&mut block.children, change);
    }
}
