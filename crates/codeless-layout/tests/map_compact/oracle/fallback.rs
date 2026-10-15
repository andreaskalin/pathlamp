//! Fallback for block kinds whose own layout story has not landed yet.
//!
//! Nothing is lost and nothing is decorated: no prefixes, markers,
//! frames or spacing.
//!
//! * A block with children lays out each child in turn (through the
//!   block dispatch), each line carrying the child's own id.
//! * A table lays out one line per non-empty cell, header row first.
//! * A block with spans lays them out like a paragraph, except a
//!   `line` block of `token` spans (a source document's), which is laid
//!   out as its source text.
//! * Any other block (`html`, `rule`, `line`) lays out its source text,
//!   one line per source line, delimiters included, with class
//!   `html.block` or `text`.

use crate::oracle::builder::Builder;
use crate::oracle::{inline, lay_out_block, paragraph};
use codeless_model::{Block, BlockKind, SpanKind};
use codeless_text::graphemes;

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    if !block.children.is_empty() {
        for child in &block.children {
            lay_out_block(b, text, child);
        }
    } else if !block.rows.is_empty() {
        for cell in block.rows.iter().flatten() {
            if let (Some(first), Some(last)) = (cell.first(), cell.last()) {
                b.begin(&block.id, first.source.start.offset);
                inline::spans(b, text, cell);
                b.end(last.source.end.offset);
            }
        }
    } else if !block.spans.is_empty() && !is_token_line(block) {
        paragraph::lay_out(b, text, block);
    } else {
        let class = match block.kind {
            BlockKind::Html => "html.block",
            _ => "text",
        };
        source_lines(b, text, block, class);
    }
}

/// Whether `block` is a `line` of a source document: its spans are
/// `token` spans, which carry no layout of their own.
fn is_token_line(block: &Block) -> bool {
    block.kind == BlockKind::Line && block.spans.iter().all(|s| s.kind == SpanKind::Token)
}

/// The block's source text, a line per source line.
fn source_lines(b: &mut Builder<'_>, text: &str, block: &Block, class: &str) {
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    b.begin(&block.id, start);
    let mut at = start;
    for g in graphemes(&text[start..end]) {
        b.push(g, at..at + g.len(), class, None);
        at += g.len();
    }
    b.end(end);
}
