//! Markdown to document model: block structure.
//!
//! [`parse`] turns markdown text into a [`Document`] of kind `markdown`
//! whose blocks are the typed, source-ranged structure of the file:
//! `heading`, `paragraph`, `list`, `item`, `quote`, `alert`, `code`,
//! `table`, `rule`, `html` and `footnote`. Paragraphs and headings carry
//! inline spans (see the `inlines` module docs for their rules), and the
//! cells of a table carry theirs in `rows`. [`outline`] lists a document's
//! headings with GitHub-style slugs. This crate is pure: it does no I/O.
//!
//! # Source ranges
//!
//! comrak reports 1-based line and 1-based *byte* column positions with
//! an inclusive end. They are converted through the [`TextStore`] to the
//! model's exclusive [`Range`]. A block's range covers *its own source
//! text*: the contiguous slice of the input from the first to the last
//! character that belongs to the block. Container prefixes on the lines
//! in between (the `> ` of a quote, the indent of a list item) are part
//! of that slice. Per kind:
//!
//! * `heading`: an ATX heading from its `#`s to the end of its text
//!   (a closing `#` run included); a setext heading from the start of its
//!   text through the end of its underline.
//! * `paragraph`: from the first to the last non-blank character.
//! * `list`: from its first item's marker to the end of its last item.
//! * `item`: from its marker (`-`, `*`, `+`, `1.`, `1)`) to the end of
//!   its last content, nested content included.
//! * `quote` and `alert`: from the first `>` to the end of its last line
//!   of content (a lazy continuation line is included).
//! * `code`, fenced: from the opening fence through the closing fence;
//!   an unclosed fence runs to the end of its last content line.
//!   Indented: from the first character after the four columns of
//!   indent on the first line through the last non-blank code line.
//! * `rule`: the thematic break line's characters.
//! * `html`: the raw HTML lines of the block. The literal text is the
//!   slice of the store at this range; the parser never interprets it.
//! * `table`: from the header row's first pipe or cell to the end of the
//!   last row. `footnote`: from `[^` to the end of its last content.
//!
//! # GitHub-flavoured extras
//!
//! * `table`: `rows` holds the header row first, then the body rows, each
//!   a list of cells and each cell the inline spans of its content (with
//!   links numbered like any other). A cell has no block and no range of
//!   its own: its spans carry exact ranges, and an empty or missing cell
//!   is an empty list. Rows are padded to the column count and cut to it,
//!   as GFM says, but the padding is bounded by the text: in a table with
//!   more than eight empty cells at the ends of its body rows for each of
//!   its bytes, a body row stops at its last cell with content (or its
//!   first, if it has none). Nothing written is lost, and the header row
//!   always has every column. `alignments` come from the delimiter row and `widths`
//!   holds per column the display width of the widest cell's plain text
//!   (`WidthOptions::default()`), unwrapped. In a cell, comrak reduces
//!   `\|` to `|` before parsing and reports later positions one byte too
//!   early per escape; they are mapped back onto the source. It also
//!   counts the columns of every row from where the header starts, so all
//!   places in a row that starts elsewhere are moved by the difference.
//!   The cells' bounds come from the row's own source line, split on
//!   unescaped pipes; a cell whose place disagrees with them, or whose
//!   spans are unusable, is one text span of its source. Cell spans never overlap, and a span
//!   with text never has an empty range.
//! * `item` with `task`: `Some(true)` for `[x]` or `[X]`, `Some(false)`
//!   for `[ ]`. The marker belongs to the item's range but to none of its
//!   children: the item's paragraph starts after `[x] `.
//! * `alert`: `> [!NOTE]`, `TIP`, `IMPORTANT`, `WARNING` and `CAUTION`,
//!   in any case. The `[!KIND] title` line is part of the alert's range
//!   but not of its children.
//! * `footnote`: `label` is the definition's label as comrak normalises
//!   it, and the `target` of the footnote-reference links to it.
//! * Front matter: a first line of exactly `---` up to the next line of
//!   exactly `---` is [`Document::front_matter`], delimiters included
//!   (empty allowed), and is not a block. It starts after a byte order mark.
//!   It is found here rather than by comrak, which drops or shifts positions
//!   after it and picks a later closing line when line endings are mixed; the
//!   front matter is blanked (same bytes, line endings kept) before comrak
//!   sees the text.
//!   An unclosed `---` is an ordinary thematic break.
//!
//! A range never includes a trailing line terminator or trailing blank
//! lines, and always lies inside its parent's range.
//!
//! # Repairs of comrak's positions
//!
//! * comrak ends some blocks (list items, indented code) on the blank
//!   line after them, with column 0 (`11:0`). Trailing line terminators
//!   and whitespace-only lines are trimmed off every range.
//! * A list's range is recomputed from its first and last item, since
//!   comrak can extend it into a directly following list.
//! * Positions are clamped to the text and moved to a character boundary,
//!   and a child range is clamped into its parent's range, so no input
//!   can produce an invalid range.
//! * NUL bytes are replaced by a space before parsing: comrak would
//!   substitute the three-byte U+FFFD and shift every later column of
//!   the line. The text in the store is untouched.
//! * comrak ends an indented code block inside a list item at its start
//!   column. The block ends at the last non-blank character of the last
//!   line it covers, found from its start line and the number of lines of
//!   its `literal`; the enclosing items and lists reach it too. Code
//!   columns beyond the four of indent are code: a line indented eight
//!   spaces under an item whose content starts at column 3 keeps one
//!   leading space.
//! * comrak ends a table without counting what the blocks around it take off
//!   the start of its last line. The table ends with that line, and the
//!   blocks that end with it reach it too.
//!
//! # Limit on the marks of a line
//!
//! At most 16 marks of a line (`>`, `-`, `1.`, `[^a]:`; two columns of indent
//! count as one, so a list indented by four has eight levels) open or go on
//! with blocks. The next mark is text, and so is
//! what follows it on the line. A text that has very nearly every ASCII
//! character in it, control characters too, leaves nothing to tell comrak so
//! with: if it has such a line, it is one block of `code`.
//!
//! # Limit on the cells that tables miss
//!
//! Every short row of a table is filled up, so a table takes the product of
//! its columns and rows. A document whose tables miss more than 500 000 cells
//! is one block of `code` instead, everything behind the front matter as it is
//! written, and [`misses_too_many_cells`] says so. Cells that are written do
//! not count, so complete tables of any size are tables. They are counted
//! before the text is parsed: a line after a table counts as a row of it unless it
//! ends a table for certain, and a table in a fence counts too.
//!
//! # Nesting cap
//!
//! The model is a recursive tree (ids, serialisation and drop all
//! recurse), so pathological nesting must not reach it. Blocks nested
//! deeper than [`MAX_DEPTH`] levels keep their own block but lose their
//! children. The walk itself is iterative.

mod blocks;
mod definitions;
mod inlines;
mod joined;
mod limit;
mod links;
mod outline;
mod places;
mod prefix;
pub use inlines::MAX_SPAN_DEPTH;
pub use limit::misses_too_many_cells;
pub use outline::{Heading, Slugger, outline};

use comrak::Options;
use pathlamp_model::INITIAL_REVISION;
use pathlamp_model::{Document, DocumentKind};
use pathlamp_text::TextStore;

/// Blocks at this depth (top level is 0) keep their own block but their
/// children are dropped.
pub const MAX_DEPTH: usize = 100;

/// Parse markdown into a document of kind `markdown`. Block and link ids
/// are assigned by [`Document::new`]. The store's decoded text is parsed,
/// so invalid UTF-8 has already become U+FFFD.
pub fn parse(path: impl Into<String>, text: TextStore) -> Document {
    let path = path.into();
    let parsed = blocks::blocks(&text);
    let doc = Document::new(
        path.clone(),
        DocumentKind::Markdown,
        path,
        INITIAL_REVISION,
        text,
        parsed.blocks,
    );
    match parsed.front_matter {
        Some(range) => doc.with_front_matter(range),
        None => doc,
    }
}

pub(crate) fn options() -> Options<'static> {
    let mut options = Options::default();
    let ext = &mut options.extension;
    ext.strikethrough = true;
    ext.table = true;
    ext.autolink = true;
    ext.tasklist = true;
    ext.footnotes = true;
    ext.alerts = true;
    // Keep footnote definitions where they are written, in source order.
    options.parse.leave_footnote_definitions = true;
    options
}
