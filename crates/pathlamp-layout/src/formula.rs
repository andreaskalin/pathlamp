//! Which formulas of a paragraph may have a picture: a `$$…$$` on lines of its
//! own.
//!
//! It begins its line and ends one: nothing but blanks and the marks of the
//! containers is before it there, and nothing but blanks after it. The spans
//! say the first, since all that a line shows is in one, and the source the
//! second, where the mark of a hard break is no blank. One in other markup (a
//! link, emphasis) is a part of that.
//!
//! This is the one place that decides. The layout makes a room for these and
//! for no others, and whoever draws asks here which there are.

use std::ops::Range;

use pathlamp_model::{Block, BlockKind, Span, SpanKind};

use crate::DrawnId;

/// The formulas on lines of their own in `block`, a block of the document's
/// `text`, that have a byte in `within`, in order, each with its place among
/// the block's spans. None for a block that is no paragraph. Only the spans
/// there are looked at.
pub(crate) fn placed<'a>(
    text: &'a str,
    block: &'a Block,
    within: Range<usize>,
) -> impl Iterator<Item = (usize, &'a Span)> {
    let spans = match block.kind {
        BlockKind::Paragraph => &block.spans[..],
        _ => &[],
    };
    let first = spans.partition_point(|span| span.source.end.offset <= within.start);
    let there = spans.iter().enumerate().skip(first);
    there
        .take_while(move |(_, span)| span.source.start.offset < within.end)
        .filter(move |(nth, _)| is_on_lines_of_its_own(text, spans, *nth))
}

/// The formulas on lines of their own in `block`, a block of the document's
/// `text`, that have a byte in `within`, in order, each with what a drawing of
/// it is of. None for a block that is no paragraph. It costs what the spans in
/// `within` do.
pub fn formulas_in_paragraph<'a>(
    text: &'a str,
    block: &'a Block,
    within: Range<usize>,
) -> impl Iterator<Item = (DrawnId, &'a Span)> {
    placed(text, block, within).map(|(_, span)| (id_of(block, span), span))
}

/// What a drawing of the formula `span` in `block` is of.
pub(crate) fn id_of(block: &Block, span: &Span) -> DrawnId {
    DrawnId {
        block: block.id.clone(),
        span: Some(span.source.start.offset - block.source.start.offset),
    }
}

fn is_on_lines_of_its_own(text: &str, spans: &[Span], nth: usize) -> bool {
    let span = &spans[nth];
    if span.kind != SpanKind::Math || !text[span.source.start.offset..].starts_with("$$") {
        return false;
    }
    let before = spans[..nth].iter().rev().find(|span| !is_blank(span));
    let after = text[span.source.end.offset..].trim_start_matches([' ', '\t']);
    before.is_none_or(|span| span.kind == SpanKind::Break)
        && (after.is_empty() || after.starts_with(['\n', '\r']))
}

/// Whether `span` is blanks that are written beside a formula on its line.
pub(crate) fn is_blank(span: &Span) -> bool {
    let is_blank = |c| matches!(c, ' ' | '\t');
    span.kind == SpanKind::Text && span.children.is_empty() && span.text.chars().all(is_blank)
}

#[cfg(test)]
mod tests {
    use pathlamp_markdown::parse;
    use pathlamp_text::TextStore;

    use super::*;

    /// Where the formulas begin that have a byte in `within` of the paragraph
    /// `text`.
    fn found(text: &str, within: Range<usize>) -> Vec<usize> {
        let document = parse("t.md", TextStore::from_bytes(text.as_bytes()));
        let block = &document.blocks[0];
        let found = formulas_in_paragraph(document.text.text(), block, within);
        found.map(|(id, _)| id.span.unwrap()).collect()
    }

    #[test]
    fn those_with_a_byte_in_the_range_are_found() {
        let text = "above\n$$x$$\nso $$y$$\n$$z$$\n";
        for (within, starts) in [
            (0..text.len(), vec![6, 21]),
            (0..6, vec![]),
            (0..7, vec![6]),
            (10..11, vec![6]),
            (11..21, vec![]),
            (10..22, vec![6, 21]),
            (15..16, vec![]),
        ] {
            assert_eq!(found(text, within.clone()), starts, "{within:?}");
        }
    }

    /// A blank that the parser leaves is no text; another space is.
    #[test]
    fn a_space_that_is_no_blank_is_text_beside_it() {
        for (text, count) in [
            ("a\n$$x$$ \t \nb\n", 1),
            ("a\n\t $$x$$\nb\n", 1),
            ("a\n\u{a0}$$x$$\nb\n", 0),
            ("a\n$$x$$\u{a0}\nb\n", 0),
            ("a\n&nbsp;$$x$$\nb\n", 0),
            ("a\n     > $$x$$\nb\n", 0),
        ] {
            assert_eq!(found(text, 0..text.len()).len(), count, "{text:?}");
        }
    }

    /// After the box of a task the blank stays in the text.
    #[test]
    fn a_blank_that_the_parser_keeps_before_it_is_no_text() {
        for (text, count) in [
            ("- [ ] \t$$x$$\n", 1),
            ("- [ ] \t$$x$$\n  b\n", 1),
            ("- [ ] \ta $$x$$\n", 0),
        ] {
            let document = parse("t.md", TextStore::from_bytes(text.as_bytes()));
            let paragraph = &document.blocks[0].children[0].children[0];
            let found = formulas_in_paragraph(document.text.text(), paragraph, 0..text.len());
            assert_eq!(found.count(), count, "{text:?}: {paragraph:?}");
        }
    }
}
