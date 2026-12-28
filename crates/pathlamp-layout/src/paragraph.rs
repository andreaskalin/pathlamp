//! Paragraphs: their inline spans, wrapped at the layout width.
//!
//! Lines are broken at hard `break` spans and, greedily, at the width
//! (see the `wrap` module). A soft break is a space whose source is the
//! line ending, so the paragraph rewraps to the width; with
//! `join_lines` off it breaks the line as a hard one does. A line's
//! source runs from the paragraph's start, or the end of the break
//! before it, or the start of its first unit, to the start of the break
//! after it, the start of the next line's first unit, or the
//! paragraph's end. Whitespace dropped at a wrap belongs to
//! the source of the line it ends.
//!
//! A formula on lines of its own ([`crate::formula`]) that has a picture is
//! the room of it. The text above ends at the break before it, and that below
//! begins after the break behind it, soft or hard, whatever `join_lines` says:
//! each is laid out as if it were alone. Where no text is above the first
//! formula there are no rows above its room, and the room's first row has the
//! source from where the paragraph begins: the link definitions there, and the
//! line of a task's box.

use crate::builder::{Builder, Prefix};
use crate::{PictureSize, formula, inline, picture};
use pathlamp_model::{Block, Span};

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    let mut rest = Some(Rest {
        spans: &block.spans,
        start: block.source.start.offset,
    });
    b.set_wrap(&[], &[]);
    for (nth, size) in drawn(b, text, block) {
        let span = &block.spans[nth];
        let is_first = rest.is_some_and(|rest| rest.spans.len() == block.spans.len());
        let (above, below) = rest.map_or((None, None), |rest| rest.around(block, nth));
        let mut start = span.source.start.offset;
        match above {
            Some((spans, source)) => rows(b, text, block, spans, source),
            None if is_first => start = block.source.start.offset,
            None => {}
        }
        picture::lay_out_formula(b, &formula::id_of(block, span), span.source, start, size);
        rest = below;
    }
    if let Some(Rest { spans, start }) = rest {
        rows(b, text, block, spans, start..block.source.end.offset);
    }
    b.clear_wrap();
}

/// The formulas of `block` that are laid out as rooms: the place of the span of
/// each, and the size of its picture.
fn drawn(b: &Builder<'_>, text: &str, block: &Block) -> Vec<(usize, PictureSize)> {
    if !b.has_drawings() {
        return Vec::new();
    }
    let formulas = formula::placed(text, block, 0..usize::MAX);
    formulas
        .filter_map(|(nth, span)| Some((nth, b.picture(&formula::id_of(block, span))?)))
        .collect()
}

/// What is left of a paragraph to lay out: its last spans, and where the source
/// of their first row starts.
#[derive(Clone, Copy)]
struct Rest<'s> {
    spans: &'s [Span],
    start: usize,
}

impl<'s> Rest<'s> {
    /// The spans above the formula that is the span `nth` of `block`, with their
    /// source, and what is below the formula. `None` for either where there is
    /// no line of text. Before the first formula a line of blanks is none: that
    /// is where a task's box is. Further down it has its row.
    fn around(self, block: &'s Block, nth: usize) -> (Option<Rows<'s>>, Option<Self>) {
        let from = block.spans.len() - self.spans.len();
        let is_text = |span: &Span| !formula::is_blank(span);
        // What is beside the formula is a break, or nothing.
        let before = block.spans[from..nth].iter().rposition(is_text);
        let has_row = |at: &usize| from > 0 || block.spans[..*at].iter().any(is_text);
        let before = before.filter(has_row);
        let above = before.map(|at| {
            let end = block.spans[from + at].source.start.offset;
            (&block.spans[from..from + at], self.start..end)
        });
        let after = block.spans[nth + 1..].iter().position(is_text);
        let below = after.map(|at| Rest {
            spans: &block.spans[nth + at + 2..],
            start: block.spans[nth + 1 + at].source.end.offset,
        });
        (above, below)
    }
}

/// Spans that are laid out together, and their source.
type Rows<'s> = (&'s [Span], std::ops::Range<usize>);

#[cfg(test)]
thread_local! {
    /// How often text of a paragraph was laid out on this thread.
    pub(crate) static LAID_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Lays `spans` of `block` out, whose source is `source`. Where only the rooms
/// are wanted it is a row without the text, which takes what is to be put before
/// the first row alone: what comes after has the prefixes it always has.
fn rows(
    b: &mut Builder<'_>,
    text: &str,
    block: &Block,
    spans: &[Span],
    source: std::ops::Range<usize>,
) {
    b.begin(&block.id, source.start);
    if !b.only_rooms {
        #[cfg(test)]
        LAID_OUT.set(LAID_OUT.get() + 1);
        inline::spans(b, text, spans);
    }
    b.end(source.end);
}

/// Lay out the paragraph with `first` at the start of its first line and
/// `next` at the start of every other (the hanging indent of a list item,
/// the bar of a quote).
pub(crate) fn lay_out_prefixed(
    b: &mut Builder<'_>,
    text: &str,
    block: &Block,
    first: &[Prefix],
    next: &[Prefix],
) {
    b.set_wrap(first, next);
    let source = block.source.start.offset..block.source.end.offset;
    rows(b, text, block, &block.spans, source);
    b.clear_wrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cell, Layout, LayoutOptions, Line, PositionMap};
    use pathlamp_markdown::parse;
    use pathlamp_text::{TextStore, width_of};

    fn prefix(text: &str, class: &str) -> Prefix {
        Prefix {
            text: text.to_string(),
            class: class.to_string(),
        }
    }

    fn lay(md: &str, width: usize, first: &[Prefix], next: &[Prefix]) -> Layout {
        let d = parse("t.md", TextStore::from_bytes(md.as_bytes()));
        let mut b = Builder::new(&d.text, LayoutOptions::default(), width);
        lay_out_prefixed(&mut b, d.text.text(), &d.blocks[0], first, next);
        Layout {
            lines: b.lines,
            map: PositionMap::new(b.units),
            tables: Vec::new(),
            code_blocks: Vec::new(),
        }
    }

    fn text(line: &Line) -> String {
        line.runs.iter().map(|r| r.text.as_str()).collect()
    }

    fn item() -> (Vec<Prefix>, Vec<Prefix>) {
        (
            vec![prefix("1. ", "list.marker")],
            vec![prefix("   ", "prefix")],
        )
    }

    #[test]
    fn the_first_line_has_prefix_first_and_the_others_prefix_next() {
        let (first, next) = item();
        let l = lay("aaa bbb ccc ddd", 10, &first, &next);
        let texts: Vec<String> = l.lines.iter().map(text).collect();
        assert_eq!(texts, vec!["1. aaa bbb", "   ccc ddd"]);
        assert_eq!(l.lines[0].runs[0].class, "list.marker");
        assert_eq!(l.lines[0].runs[0].text, "1. ");
        assert_eq!(l.lines[1].runs[0].class, "prefix");
        assert_eq!(l.lines[1].runs[1].class, "text");
    }

    #[test]
    fn the_prefix_counts_toward_the_width() {
        let (first, next) = item();
        let l = lay("日本語 日本語 abc", 9, &first, &next);
        for line in &l.lines {
            assert!(
                width_of(&text(line), Default::default()) <= 9,
                "{:?}",
                text(line)
            );
        }
        assert_eq!(l.lines[0].runs[0].text, "1. ");
        assert!(
            l.lines[1..]
                .iter()
                .all(|line| text(line).starts_with("   "))
        );
    }

    #[test]
    fn a_break_starts_a_line_with_prefix_next() {
        let (first, next) = item();
        let l = lay("a  \nb", 20, &first, &next);
        let texts: Vec<String> = l.lines.iter().map(text).collect();
        assert_eq!(texts, vec!["1. a", "   b"]);
    }

    #[test]
    fn prefix_cells_map_to_no_source_and_source_never_maps_into_a_prefix() {
        let (first, next) = item();
        let md = "aaa bbb ccc";
        let l = lay(md, 10, &first, &next);
        for line in 0..l.lines.len() {
            for col in 0..3 {
                assert_eq!(l.map.to_source(Cell { line, col }), None);
            }
        }
        assert_eq!(l.map.to_source(Cell { line: 0, col: 3 }), Some(0));
        for o in 0..=md.len() {
            let c = l.map.to_cell(o).unwrap();
            assert!(c.col >= 3, "offset {o} maps into a prefix: {c:?}");
        }
        let c = l.map.to_cell(md.find("ccc").unwrap()).unwrap();
        assert_eq!(c, Cell { line: 1, col: 3 });
    }

    #[test]
    fn an_empty_paragraph_still_shows_its_prefix() {
        let (first, next) = item();
        let d = parse("t.md", TextStore::from_bytes(b"x"));
        let mut b = Builder::new(&d.text, LayoutOptions::default(), 10);
        b.set_wrap(&first, &next);
        b.begin("b1", 0);
        b.end(0);
        assert_eq!(text(&b.lines[0]), "1. ");
    }

    #[test]
    fn a_prefix_as_wide_as_the_width_leaves_one_unit_per_line_and_loses_nothing() {
        let (first, next) = item();
        let l = lay("abc", 3, &first, &next);
        let texts: Vec<String> = l.lines.iter().map(text).collect();
        assert_eq!(texts, vec!["1. a", "   b", "   c"]);
    }

    #[test]
    fn text_units_keep_their_source_after_the_prefix() {
        let (first, next) = item();
        let l = lay("**bb** cc", 6, &first, &next);
        assert_eq!(l.lines.len(), 2);
        assert_eq!(l.lines[1].source.start.offset, 7);
        assert_eq!(l.map.to_source(Cell { line: 1, col: 3 }), Some(7));
    }
}
