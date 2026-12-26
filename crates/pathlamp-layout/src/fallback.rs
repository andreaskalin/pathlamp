//! Fallback for block kinds whose own layout story has not landed yet.
//!
//! Nothing is lost and nothing is decorated: no prefixes, markers,
//! frames or spacing.
//!
//! * A `line` block of a directory document's entry is laid out by
//!   the `directory` module.
//! * A block with children lays out each child in turn (through the
//!   block dispatch), each line carrying the child's own id.
//! * A table lays out one line per non-empty cell, header row first.
//! * A block with spans lays them out like a paragraph, except a
//!   `line` block of `token` spans (a source document's), which is laid
//!   out as its source text, the link of a span on its runs (markdown
//!   shown as it is written), and a `line` block of `text` spans
//!   (coloured input's, P58), which [`line_spans`] lays out. A `line`
//!   block is wrapped hard at the width unless the layout's
//!   `wrap_lines` is off. A `line` block of other spans, an entry of a
//!   `results` document, wraps like a paragraph, and is one line when
//!   `wrap_lines` is off.
//! * With a plan of formatted data in the options
//!   ([`crate::LayoutOptions::format`]), a `line` block that would be
//!   laid out as its source text (a source or text document's) is laid
//!   out as the plan's rows by the `format` module instead.
//! * Any other block (`html`, `rule`, `line`) lays out its source text,
//!   one line per source line, delimiters included, with class
//!   `html.block` or `text`. A `line` block longer than
//!   [`PIECE_BYTES`](crate::PIECE_BYTES) is laid out piece by piece
//!   (see the `pieces` module): each piece is a line of its own,
//!   wrapped on its own.

use crate::builder::Builder;
use crate::{directory, format, inline, lay_out_block, paragraph, pieces};
use pathlamp_data::Plan;
use pathlamp_model::{Block, BlockKind, SpanKind};
use pathlamp_text::graphemes;
use std::sync::Arc;

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    if block.entry.is_some() && block.kind == BlockKind::Line {
        directory::lay_out(b, text, block);
    } else if !block.children.is_empty() {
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
    } else if is_text_line(block) {
        b.set_hard_wrap(b.wraps_lines());
        line_spans(b, text, block);
        b.set_hard_wrap(false);
    } else if !block.spans.is_empty() && !is_token_line(block) {
        if block.kind == BlockKind::Line && !b.wraps_lines() {
            one_row(b, text, block);
        } else {
            paragraph::lay_out(b, text, block);
        }
    } else {
        if let Some(plan) = formatted(b, block) {
            format::lay_out(b, text, block, &plan);
            return;
        }
        let (start, end) = (block.source.start.offset, block.source.end.offset);
        if block.kind == BlockKind::Line {
            let starts = pieces::cut_starts(&text[start..end]);
            let ends = starts.iter().skip(1).map(|&at| start + at).chain([end]);
            for (from, to) in starts.iter().map(|&at| start + at).zip(ends) {
                source_piece(b, text, block, from..to);
            }
        } else {
            let class = match block.kind {
                BlockKind::Html => "html.block",
                _ => "text",
            };
            source_lines(b, text, block, start..end, class);
        }
    }
}

/// The spans of the `line` block `block` on one row, however wide: an
/// entry of a list that is cut, not wrapped.
pub(crate) fn one_row(b: &mut Builder<'_>, text: &str, block: &Block) {
    b.begin(&block.id, block.source.start.offset);
    inline::spans(b, text, &block.spans);
    b.end(block.source.end.offset);
}

/// The text of the `line` block `block` when it is an entry of a list
/// that shows its line of `text` as it is, in one link: what
/// [`one_row`] lays out.
pub(crate) fn entry_text<'t>(text: &'t str, block: &Block) -> Option<&'t str> {
    let [span] = &block.spans[..] else {
        return None;
    };
    let own = block.entry.is_none() && block.children.is_empty() && block.rows.is_empty();
    let line = text.get(block.source.start.offset..block.source.end.offset)?;
    let whole = span.kind == SpanKind::Link && span.children.is_empty() && span.text == line;
    (block.kind == BlockKind::Line && own && whole && !line.contains('\n')).then_some(line)
}

/// A piece of the `line` block `block`, the bytes `bytes` of its source
/// (see the `pieces` module): its text, wrapped hard at the width on its
/// own when the layout wraps lines, one line when it does not. The text
/// of a `token` span with a link is that link's.
pub(crate) fn source_piece(
    b: &mut Builder<'_>,
    text: &str,
    block: &Block,
    bytes: std::ops::Range<usize>,
) {
    b.set_hard_wrap(b.wraps_lines());
    source_lines(b, text, block, bytes, "text");
    b.set_hard_wrap(false);
}

/// The plan `block` is laid out with: the options' plan when `block` is
/// formattable ([`is_formatted`]).
fn formatted(b: &Builder<'_>, block: &Block) -> Option<Arc<Plan>> {
    let plan = b.format()?;
    is_formatted(block).then(|| plan.clone())
}

/// Whether `block` is laid out as a plan's rows when the options have a
/// plan: a `line` of a source or text document (its spans, if any,
/// `token` spans; not a directory's entry).
pub(crate) fn is_formatted(block: &Block) -> bool {
    block.kind == BlockKind::Line
        && block.entry.is_none()
        && block.children.is_empty()
        && block.rows.is_empty()
        && is_token_line(block)
}

/// Whether `block` is a `line` of a source document: its spans are
/// `token` spans, which carry no layout of their own.
pub(crate) fn is_token_line(block: &Block) -> bool {
    block.kind == BlockKind::Line && block.spans.iter().all(|s| s.kind == SpanKind::Token)
}

/// A `line` block of spans over the visible stretches of its line, as
/// coloured input has (P58): one line of the spans' text in order, as a
/// `text` line of that text is laid out (class `text`, tabs and
/// whitespace as they are; wrapped hard at the width when the layout
/// wraps lines), each grapheme in its span's style. What lies between
/// the spans (the escape sequences) is not shown, and so maps to the
/// text after it, as markup delimiters do. A span's own class (the
/// gutter of a `blame` document) is the class of its runs.
fn line_spans(b: &mut Builder<'_>, text: &str, block: &Block) {
    b.begin(&block.id, block.source.start.offset);
    for span in &block.spans {
        let (start, end) = (span.source.start.offset, span.source.end.offset);
        let class = span.class.as_deref().unwrap_or("text");
        let mut at = start;
        for g in graphemes(&text[start..end]) {
            b.push_styled(g, at..at + g.len(), class, None, span.style.as_ref());
            at += g.len();
        }
    }
    b.end(block.source.end.offset);
}

/// Whether `block` is a `line` of coloured input: it has spans, and they
/// are `text` spans over the visible stretches of the line.
fn is_text_line(block: &Block) -> bool {
    block.kind == BlockKind::Line
        && !block.spans.is_empty()
        && block.spans.iter().all(|s| s.kind == SpanKind::Text)
}

/// The source text `bytes` of `block`, a line per source line. A grapheme
/// that starts in a span of the block with a link has its id.
fn source_lines(
    b: &mut Builder<'_>,
    text: &str,
    block: &Block,
    bytes: std::ops::Range<usize>,
    class: &str,
) {
    let (start, end) = (bytes.start, bytes.end);
    let mut links = linked(block, start).peekable();
    b.begin(&block.id, start);
    let mut at = start;
    for g in graphemes(&text[start..end]) {
        while links.next_if(|(bytes, _)| bytes.end <= at).is_some() {}
        let link = links.peek().filter(|(bytes, _)| bytes.contains(&at));
        b.push(g, at..at + g.len(), class, link.map(|(_, id)| *id));
        at += g.len();
    }
    b.end(end);
}

/// The spans of `block` with a link that end after source offset `from`,
/// in order: the bytes of each and the id of its link.
fn linked(block: &Block, from: usize) -> impl Iterator<Item = (std::ops::Range<usize>, &str)> {
    let first = block
        .spans
        .partition_point(|span| span.source.end.offset <= from);
    block.spans[first..].iter().filter_map(|span| {
        let link = span.link.as_ref()?;
        let bytes = span.source.start.offset..span.source.end.offset;
        Some((bytes, link.id.as_str()))
    })
}
