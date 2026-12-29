//! The room of a picture: what a block with a picture in
//! [`drawings`](crate::LayoutOptions::drawings) is laid out as, and in a
//! paragraph a formula on lines of its own ([`crate::formula`]) or an image on
//! one ([`crate::image`]).
//!
//! As many rows as the picture has, each as wide as it and [`EDGES`], the
//! blank column at each side. They are blanks, with what the containers put
//! before a block's rows and nothing else: no frame, no fence, no gutter, and
//! no wrapping where the picture is wider than the layout. The cells of an
//! image's picture, and not the blank columns beside it, are of its link, or of
//! that round it, on every row. What tells such a
//! line from any other is its [`picture`](crate::Line::picture), not its text.
//! The source of every row is all that the picture is of, its marks included, and the
//! row's one unit maps to it, the blank columns too: no cell of a picture is
//! from one character of the source. The first row of one that begins its
//! paragraph has the source before it there as well, which its unit has not.

use crate::builder::Builder;
use crate::inline::IMAGE;
use crate::map::Unit;
use crate::{DrawnId, PictureSize, Run};
use pathlamp_model::{Block, BlockKind, Span, SpanKind};
use pathlamp_text::Range as SourceRange;

/// The blank columns beside a picture, one at each side.
const EDGES: usize = 2;

/// Lays `block` out as the room of a picture of `size`.
pub(crate) fn lay_out(b: &mut Builder<'_>, block: &Block, size: PictureSize) {
    let class = match block.kind {
        BlockKind::Math { .. } => "math.block",
        BlockKind::Code { .. } => "code.block",
        _ => "text",
    };
    let start = block.source.start.offset;
    rows(
        b,
        &block.id.as_str().into(),
        block.source,
        start,
        class,
        None,
        size,
    );
}

/// Lays `of`, which is `span` in a paragraph, a formula or an image, out as the
/// room of a picture of `size`. The source of its first row starts at `start`.
pub(crate) fn lay_out_span(
    b: &mut Builder<'_>,
    of: &DrawnId,
    span: &Span,
    start: usize,
    size: PictureSize,
) {
    let class = match span.kind {
        SpanKind::Math => "math.block",
        _ => IMAGE,
    };
    // That round an image, if there is one, is of the span as well.
    let link = span.link.as_ref().map(|link| link.id.as_str());
    rows(b, of, span.source, start, class, link, size);
}

fn rows(
    b: &mut Builder<'_>,
    of: &DrawnId,
    source: SourceRange,
    first: usize,
    class: &str,
    link: Option<&str>,
    size: PictureSize,
) {
    let (start, end) = (source.start.offset, source.end.offset);
    let cols = usize::from(size.cols);
    let cells = cols + EDGES;
    let blank = |cells: usize, link: Option<&str>| Run {
        text: " ".repeat(cells),
        class: class.to_string(),
        link: link.map(str::to_owned),
        style: None,
    };
    for row in 0..usize::from(size.rows) {
        let blanks = match link {
            Some(_) => vec![blank(1, None), blank(cols, link), blank(1, None)],
            None => vec![blank(cells, None)],
        };
        let unit = Unit::single(0, cells, Some(start..end));
        let from = if row == 0 { first } else { start };
        b.picture_line(of, row, blanks, unit, (from, end));
    }
}

/// The columns a picture may have in what is laid out next, without a row
/// wider than the layout: one at least.
pub(crate) fn room(b: &Builder<'_>) -> usize {
    let width = b.width().saturating_sub(b.context_width());
    width.saturating_sub(EDGES).max(1)
}

#[cfg(test)]
mod tests {
    use crate::{Drawing, Glyphs, LayoutOptions, PictureSize, layout, line_width};
    use pathlamp_markdown::parse;
    use pathlamp_text::TextStore;

    /// The columns and the rows of the room of a picture of `cols` by `rows`
    /// cells.
    fn room(cols: u16, rows: u16) -> (usize, usize) {
        let document = parse("t.md", TextStore::from_bytes(b"$$x$$\n"));
        let mut options = LayoutOptions::default();
        let picture = Drawing::Picture(PictureSize { cols, rows });
        options.drawings.insert("b1".into(), picture);
        let lines = layout(&document, 40, &options, Glyphs::Unicode).lines;
        let widths = lines.iter().map(|line| line_width(line, &options));
        (widths.max().unwrap_or(0), lines.len())
    }

    #[test]
    fn a_picture_larger_than_the_bound_has_a_room_of_the_bound() {
        assert_eq!(room(999, 1000), (1001, 1000));
        assert_eq!(room(1000, 999), (1002, 999));
        for more in [1001, u16::MAX - 1, u16::MAX] {
            assert_eq!(room(more, 2), (1002, 2), "{more} columns");
            assert_eq!(room(3, more), (5, 1000), "{more} rows");
        }
    }
}
