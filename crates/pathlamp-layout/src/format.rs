//! Formatted data: a `line` block of a source or text document laid
//! out as the rows of its [`Plan`] (JSON, JSON Lines, XML) instead of as its
//! source text.
//!
//! * Each row of the plan is a logical line of the block: its indent
//!   (two spaces per depth, at most [`MAX_INDENT_DEPTH`] levels, class
//!   `prefix`, no source), then its pieces. Every grapheme of a piece
//!   goes through [`Builder::push`], so a row is sanitised and its tabs
//!   expanded as an unformatted line is, and every cell of a piece maps
//!   to the byte it shows. The white space between tokens is not shown.
//! * A piece that follows a key's colon on its row has one space before
//!   it: a cell of class `text` that maps to nothing.
//! * A piece's class is the `token.*` class the highlighter gives the
//!   same text on a short line (keys and strings `token.string`, numbers
//!   `token.number`, `true`, `false` and `null` `token.constant`; XML
//!   tag names `token.keyword`, attribute names `token.attribute`,
//!   comments `token.comment`); punctuation and XML text are `text`. A minified line is too long to highlight,
//!   so the rows colour themselves.
//! * A row wider than the width is broken hard, as a source line is,
//!   and its continuation lines hang at its indent; with
//!   [`LayoutOptions::wrap_lines`](crate::LayoutOptions::wrap_lines)
//!   off a row is one line however wide.
//! * A row without pieces (an empty source line) is an empty line, as
//!   such a line is unformatted.
//! * JSON Lines: a line that is not one value (a `broken` row) is shown
//!   as written behind `! ` (class `format.broken`, no source), its
//!   continuation lines hanging two cells in; every line but the first
//!   has one blank line above it, which belongs to it, as the blank
//!   lines above a block do ([`crate::spacing`]).
//!
//! [`heights`](crate::heights) counts the same lines without laying the
//! block out (see [`measure`]).

use crate::builder::{Builder, Prefix};
use crate::heights::BlockHeight;
use pathlamp_data::{Class, Kind, Plan, Row};
use pathlamp_model::Block;
use pathlamp_text::graphemes;

/// The deepest nesting that still indents further.
pub(crate) const MAX_INDENT_DEPTH: usize = 64;

/// The marker in front of a JSON Lines line that is not one value.
const BROKEN: &str = "! ";

/// The class of the runs of a piece of class `class`.
fn class_name(class: Class) -> &'static str {
    match class {
        Class::Key | Class::String => "token.string",
        Class::Number => "token.number",
        Class::Constant => "token.constant",
        Class::Tag => "token.keyword",
        Class::Attribute => "token.attribute",
        Class::Comment => "token.comment",
        Class::Punctuation | Class::Plain | Class::Text => "text",
    }
}

/// The cells of a row's indent.
fn indent(row: &Row) -> usize {
    2 * row.depth.min(MAX_INDENT_DEPTH)
}

/// The prefixes of a row's first line and of its continuation lines.
fn prefixes(row: &Row) -> (Prefix, Prefix) {
    if row.broken {
        let hang = Prefix {
            text: " ".repeat(BROKEN.len()),
            class: "prefix".to_string(),
        };
        let marker = Prefix {
            text: BROKEN.to_string(),
            class: "format.broken".to_string(),
        };
        (marker, hang)
    } else {
        let indent = Prefix {
            text: " ".repeat(indent(row)),
            class: "prefix".to_string(),
        };
        (indent.clone(), indent)
    }
}

/// Whether piece `k` of `row` has the space of a key's colon before it.
fn spaced(row: &Row, k: usize) -> bool {
    k > 0 && row.pieces[k].space_before
}

/// Whether a blank line goes above `block`: a JSON Lines line after the
/// first.
fn blank_above(plan: &Plan, block: &Block) -> bool {
    plan.kind() == Kind::JsonLines && block.source.start.line > 1
}

/// The plan's rows of `block`.
fn rows(plan: &Plan, text: &str, block: &Block) -> Vec<Row> {
    let range = block.source.start.offset..block.source.end.offset;
    plan.rows(text, block.source.start.line, range)
}

/// Lay out the `line` block `block` as the plan's rows.
pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block, plan: &Plan) {
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    if blank_above(plan, block) {
        b.blank(&block.id, start);
    }
    let wrap = b.wraps_lines();
    for row in rows(plan, text, block) {
        let (Some(first), Some(last)) = (row.pieces.first(), row.pieces.last()) else {
            b.begin(&block.id, start);
            b.end(end);
            continue;
        };
        let (row_start, row_end) = (first.range.start, last.range.end);
        let (first, next) = prefixes(&row);
        b.set_hanging(&[first], &[next], wrap);
        b.begin(&block.id, row_start);
        for (k, piece) in row.pieces.iter().enumerate() {
            if spaced(&row, k) {
                b.push_unmapped(" ", piece.range.start, "text", None);
            }
            let class = class_name(piece.class);
            let mut at = piece.range.start;
            for g in graphemes(&text[piece.range.clone()]) {
                b.push(g, at..at + g.len(), class, None);
                at += g.len();
            }
        }
        b.end(row_end);
        b.clear_wrap();
    }
}

/// The height of `block`, laid out by [`lay_out`] at `width`, read off
/// its rows without the builder when its source is printable ASCII (one
/// byte and one cell per character): each row's lines are its cells
/// over the room its prefix leaves, as the hard wrap fills them. `None`
/// for any other source, which is measured by laying it out.
pub(crate) fn measure(
    plan: &Plan,
    text: &str,
    block: &Block,
    width: usize,
    wrap: bool,
) -> Option<BlockHeight> {
    let source = text.get(block.source.start.offset..block.source.end.offset)?;
    if !source.bytes().all(|byte| matches!(byte, b' '..=b'~')) {
        return None;
    }
    let mut measured = BlockHeight::default();
    if blank_above(plan, block) {
        measured.height = 1;
    }
    for row in rows(plan, text, block) {
        if row.pieces.is_empty() {
            measured.height += 1;
            continue;
        }
        let prefix = if row.broken {
            BROKEN.len()
        } else {
            indent(&row)
        };
        let cells: usize = row
            .pieces
            .iter()
            .enumerate()
            .map(|(k, piece)| piece.range.len() + usize::from(spaced(&row, k)))
            .sum();
        let room = if wrap {
            width.saturating_sub(prefix).max(1)
        } else {
            usize::MAX
        };
        measured.first_text.get_or_insert(measured.height);
        measured.height += cells.div_ceil(room).max(1);
        measured.widest = measured.widest.max(prefix + cells.min(room));
    }
    Some(measured)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Glyphs, LayoutOptions, build_block};
    use pathlamp_model::Document;
    use pathlamp_text::TextStore;
    use std::sync::Arc;

    fn options(plan: Plan, wrap: bool) -> LayoutOptions {
        LayoutOptions {
            wrap_lines: wrap,
            format: Some(Arc::new(plan)),
            ..LayoutOptions::default()
        }
    }

    /// The fast measure agrees with the lines the builder gives, for a
    /// row whose prefix is as wide as the width or wider.
    #[test]
    fn the_fast_measure_is_the_laid_out_lines_when_the_indent_fills_the_width() {
        let cases = [
            ("[[[\"abcdef\"]]]", Kind::Json),
            ("[[\"ab\"]]\nnot json\n", Kind::JsonLines),
        ];
        for (text, kind) in cases {
            let plan = pathlamp_data::plan(text, kind).expect("a plan");
            let d = Document::from_text("t", TextStore::from_bytes(text.as_bytes()));
            for width in 0..12 {
                for wrap in [true, false] {
                    let o = options(plan.clone(), wrap);
                    for index in 0..d.blocks.len() {
                        let fast = measure(&plan, d.text.text(), &d.blocks[index], width, wrap)
                            .expect("printable ASCII");
                        let b = build_block(&d, index, width, &o, Glyphs::Unicode);
                        assert_eq!(fast.height, b.lines.len(), "width {width} wrap {wrap}");
                        let widest = b.lines.iter().map(|l| crate::line_width(l, &o)).max();
                        assert_eq!(fast.widest, widest.unwrap_or(0));
                    }
                }
            }
        }
    }
}
