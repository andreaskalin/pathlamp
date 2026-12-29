//! Which formulas within text may have a picture, and which one: a `$$…$$` on
//! lines of its own in a paragraph a room, any other one a picture within its
//! line, one row high ([`Line::inline`](crate::Line::inline)).
//!
//! The first begins its line and ends one: nothing but blanks and the marks of the
//! containers is before it there, and nothing but blanks after it. The spans
//! say the first, since all that a line shows is in one, and the source the
//! second, where the mark of a hard break is no blank. One in other markup (a
//! link, emphasis) is a part of that, and so within a line.
//!
//! This is the one place that decides. The layout makes a room for the first
//! and for no others, and whoever draws asks here which there are.

use std::ops::Range;
use std::sync::Arc;

use pathlamp_model::{Block, BlockKind, Span, SpanKind};

use crate::{Drawing, Drawings, DrawnId};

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
    spans_in(spans, within).filter(move |(nth, _)| is_on_lines_of_its_own(text, spans, *nth))
}

/// A formula within the text of a block.
#[derive(Debug, Clone, PartialEq)]
pub struct Formula<'a> {
    /// What a drawing of it is of.
    pub id: DrawnId,
    pub span: &'a Span,
    /// Whether it is on lines of its own in a paragraph: its picture has a
    /// room. That of any other is within its line.
    pub has_lines: bool,
}

/// The formulas in the text of `block`, a block of the document's `text`, that
/// have a byte in `within`, in order: those on lines of their own, and those
/// within a line, in other markup and in the cells of a table as well. None for
/// a block that is a formula. It costs what the spans in `within` do.
pub fn formulas_in<'a>(text: &'a str, block: &'a Block, within: Range<usize>) -> Vec<Formula<'a>> {
    let mut found = Vec::new();
    if matches!(block.kind, BlockKind::Math { .. }) {
        return found;
    }
    let is_paragraph = block.kind == BlockKind::Paragraph;
    let mut add = |span, has_lines| {
        found.push(Formula {
            id: id_of(block, span),
            span,
            has_lines,
        });
    };
    for (nth, span) in spans_in(&block.spans, within.clone()) {
        if is_paragraph && is_on_lines_of_its_own(text, &block.spans, nth) {
            add(span, true);
        } else {
            within_lines(span, &within, &mut |span| add(span, false));
        }
    }
    for row in rows_in(&block.rows, &within) {
        for (_, span) in row.iter().flat_map(|cell| spans_in(cell, within.clone())) {
            within_lines(span, &within, &mut |span| add(span, false));
        }
    }
    found
}

/// An image that may have a picture: one alone on its line in a paragraph.
#[derive(Debug, Clone, PartialEq)]
pub struct Image<'a> {
    /// What a drawing of it is of.
    pub id: DrawnId,
    /// The image, or the link that it is all of.
    pub span: &'a Span,
    /// The file it names, as written.
    pub target: &'a str,
}

/// The images in the text of `block` that may have a picture, in order.
pub fn images_in(block: &Block) -> impl Iterator<Item = Image<'_>> {
    let _ = block;
    std::iter::empty()
}

/// The spans with a byte in `within`, each with its place among `spans`.
fn spans_in(spans: &[Span], within: Range<usize>) -> impl Iterator<Item = (usize, &Span)> {
    let first = spans.partition_point(|span| span.source.end.offset <= within.start);
    let end = within.end;
    let there = spans.iter().enumerate().skip(first);
    there.take_while(move |(_, span)| span.source.start.offset < end)
}

/// Calls `f` with `span` if it is a formula, else with those in it, as
/// [`spans_in`] has them.
fn within_lines<'a>(span: &'a Span, within: &Range<usize>, f: &mut dyn FnMut(&'a Span)) {
    if span.kind == SpanKind::Math {
        return f(span);
    }
    for (_, span) in spans_in(&span.children, within.clone()) {
        within_lines(span, within, f);
    }
}

/// The rows of a table that may have a byte in `within`. A row without text is
/// at no place.
fn rows_in<'a>(
    rows: &'a [Vec<Vec<Span>>],
    within: &Range<usize>,
) -> impl Iterator<Item = &'a Vec<Vec<Span>>> {
    let (mut first, mut end) = (0, rows.len());
    while first < end {
        let middle = first.midpoint(end);
        let mut from_there = rows[middle..end].iter().enumerate();
        let text = from_there.find_map(|(n, row)| {
            let last = row.iter().rev().find_map(|cell| cell.last())?;
            Some((middle + n, last.source.end.offset))
        });
        match text {
            Some((at, last)) if last <= within.start => first = at + 1,
            _ => end = middle,
        }
    }
    let to = within.end;
    let begins = |row: &Vec<Vec<Span>>| {
        let first = row.iter().find_map(|cell| cell.first());
        first.map(|span| span.source.start.offset)
    };
    rows[first..]
        .iter()
        .take_while(move |row| begins(row).is_none_or(|start| start < to))
}

/// The pictures within the lines of a block.
#[derive(Debug, Default)]
pub(crate) struct Pictures {
    /// Where the source of the block begins.
    start: usize,
    /// Where each formula begins in the block's source, in order, and the
    /// columns of its picture.
    cells: Vec<(usize, usize)>,
}

impl Pictures {
    /// Those that `drawings` has for `block`: one row high. It costs what the
    /// drawings of the block do.
    pub fn of(block: &Block, drawings: &Drawings) -> Self {
        let mut pictures = Pictures {
            start: block.source.start.offset,
            cells: Vec::new(),
        };
        // The text of a block that is a formula is no formula in a line.
        if matches!(block.kind, BlockKind::Math { .. }) {
            return pictures;
        }
        let of_block = drawings.range(DrawnId::from(block.id.as_str())..);
        let of_block = of_block.take_while(|(id, _)| id.block == block.id);
        pictures.cells.extend(of_block.filter_map(|(id, drawing)| {
            let Drawing::Picture(size) = drawing else {
                return None;
            };
            let cols = usize::from(size.bounded().cols);
            (size.rows == 1 && cols > 0).then_some((id.span?, cols))
        }));
        pictures
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// The columns of the picture of `span`, if it is a formula with one.
    fn cells_of(&self, span: &Span) -> Option<usize> {
        if self.cells.is_empty() || span.kind != SpanKind::Math {
            return None;
        }
        let at = span.source.start.offset.checked_sub(self.start)?;
        let nth = self.cells.binary_search_by_key(&at, |(at, _)| *at).ok()?;
        Some(self.cells[nth].1)
    }

    /// What the picture is of that stands for the formula at `offset` of the
    /// text in `block`.
    pub fn id_at(&self, block: &str, offset: usize) -> DrawnId {
        DrawnId {
            block: block.to_owned(),
            span: Some(offset - self.start),
        }
    }
}

/// The pictures of a block that have a place in what is laid out.
pub(crate) struct Fitting {
    pub pictures: Arc<Pictures>,
    /// The most columns of one that has.
    pub most: usize,
}

impl Fitting {
    /// The columns of the picture that stands for `span`, if it is a formula
    /// with one that has a place.
    pub fn cells_of(&self, span: &Span) -> Option<usize> {
        let cols = self.pictures.cells_of(span)?;
        (cols <= self.most).then_some(cols)
    }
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

    /// Where the formulas on lines of their own begin that have a byte in
    /// `within` of the paragraph `text`.
    fn found(text: &str, within: Range<usize>) -> Vec<usize> {
        let document = parse("t.md", TextStore::from_bytes(text.as_bytes()));
        with_lines(document.text.text(), &document.blocks[0], within)
    }

    /// The same in `block` of `text`, from its beginning.
    fn with_lines(text: &str, block: &Block, within: Range<usize>) -> Vec<usize> {
        let found = formulas_in(text, block, within).into_iter();
        let found = found.filter(|formula| formula.has_lines);
        found.map(|formula| formula.id.span.unwrap()).collect()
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

    const TABLE: &str =
        "| a | $x$ |\n|---|---|\n| | |\n| b | c |\n| | |\n| | |\n| *$y$ d* | $z$ |\n";

    /// Where the formulas begin in `text` that have a byte in `within`, and
    /// whether each has lines of its own.
    fn found_in(text: &str, within: Range<usize>) -> Vec<(usize, bool)> {
        let document = parse("t.md", TextStore::from_bytes(text.as_bytes()));
        let blocks = document.blocks.iter();
        let found = blocks.flat_map(|block| {
            let found = formulas_in(document.text.text(), block, within.clone());
            found.into_iter().map(|formula| {
                let start = formula.span.source.start.offset;
                let place = start - block.source.start.offset;
                assert_eq!(
                    formula.id,
                    DrawnId {
                        block: block.id.clone(),
                        span: Some(place)
                    }
                );
                (start, formula.has_lines)
            })
        });
        found.collect()
    }

    #[test]
    fn those_within_a_line_are_found_among_the_others() {
        let text = "a $x$\n$$y$$\n*b [$z$](u)* $$u$$\n\n# $v$\n\n$$w$$\n";
        let at = |written: &str| text.find(written).unwrap();
        let found = found_in(text, 0..text.len());
        let expected = [
            ("$x$", false),
            ("$$y$$", true),
            ("$z$", false),
            ("$$u$$", false),
        ];
        let mut expected: Vec<_> = expected.map(|(of, lines)| (at(of), lines)).into();
        expected.push((at("$v$"), false));
        // The last is a block.
        assert_eq!(found, expected);
    }

    /// In a table with rows without text as well.
    #[test]
    fn those_within_a_line_are_found_by_a_byte_in_them() {
        for text in ["a $x$\n$$y$$\n*b [$z$](u) $v$* $$u$$\n", TABLE] {
            let all = found_in(text, 0..text.len());
            assert!(all.len() >= 3, "the premise");
            for at in 0..text.len() {
                let there = all.iter().copied().filter(|(start, _)| {
                    let source = text[*start..].trim_start_matches('$');
                    let marks = text[*start..].len() - source.len();
                    let end = start + 2 * marks + source.find('$').unwrap();
                    (*start..end).contains(&at)
                });
                let there: Vec<_> = there.collect();
                assert_eq!(found_in(text, at..at + 1), there, "{at} of {text:?}");
            }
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
            let found = with_lines(document.text.text(), paragraph, 0..text.len());
            assert_eq!(found.len(), count, "{text:?}: {paragraph:?}");
        }
    }
}
