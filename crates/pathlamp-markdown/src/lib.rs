//! Markdown to document model: block structure.
//!
//! [`parse`] turns markdown text into a [`Document`] of kind `markdown`
//! whose blocks are the typed, source-ranged structure of the file:
//! `heading`, `paragraph`, `list`, `item`, `quote`, `alert`, `code`,
//! `table`, `rule`, `html`, `footnote` and `math`. Paragraphs and headings carry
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
//!   indent on the first line through the last non-blank code line; a line
//!   indented further keeps the rest of its indent.
//! * `rule`: the thematic break line's characters.
//! * `html`: the raw HTML lines of the block. The literal text is the
//!   slice of the store at this range; the parser never interprets it.
//! * `table`: from the header row's first pipe or cell to the end of the
//!   last row. `footnote`: from `[^` to the end of its last content.
//! * `math`: from its first dollar sign to its last, or, in a fence, as `code`.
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
//!   (`WidthOptions::default()`), unwrapped. In a cell and in the paragraph
//!   right above a table `\|` is read as `|`, also in code, and its source
//!   has the backslash. A pipe after a backslash that is escaped itself belongs
//!   to the cell too, as in GitHub's parser, and `\\|` is read as anywhere else.
//!   Past half a million missing cells in a document, or as many as it has
//!   bytes, comrak ends the table: the rows after that are a paragraph.
//!   Cell spans never overlap, and a span with text never has an empty range.
//! * `item` with `task`: `Some(true)` for `[x]` or `[X]`, `Some(false)`
//!   for `[ ]`. The marker belongs to the item's range but to none of its
//!   children: the item's paragraph starts after `[x] `.
//! * `alert`: `> [!NOTE]`, `TIP`, `IMPORTANT`, `WARNING` and `CAUTION`,
//!   in any case. The `[!KIND] title` line is part of the alert's range
//!   but not of its children.
//! * `footnote`: `label` is the definition's label as comrak normalises
//!   it, and the `target` of the footnote-reference links to it.
//! * `math`: a paragraph that is one `$$…$$`, or a fence of the language
//!   `math`. Its `spans` are what is written, `text` and `break` leaves of the
//!   class `math.block`, without what containers put before the lines. A `$$…$$`
//!   right under link definitions is a span in their paragraph. The `formulas`
//!   module says how formulas are found.
//! * Front matter: a first line of exactly `---` up to the next line of
//!   exactly `---` is [`Document::front_matter`], delimiters included
//!   (empty allowed), and is not a block. It starts after a byte order mark.
//!   It is found here and not by comrak, whose rule is another: comrak 1.4
//!   lets blanks and tabs follow either `---`, and takes a blank line after
//!   the second along. The front matter is blanked (same bytes, line endings
//!   kept) before comrak sees the text.
//!   An unclosed `---` is an ordinary thematic break.
//!
//! A range never includes a trailing line terminator or trailing blank
//! lines, and always lies inside its parent's range.
//!
//! # What comrak is not taken at its word for
//!
//! comrak's positions are right for nearly everything, and are used as they
//! are. The rest is:
//!
//! * Positions are clamped to the text and moved to a character boundary,
//!   and a child range is clamped into its parent's range, so no input
//!   can produce an invalid range.
//! * NUL bytes are replaced by a space before parsing: comrak would
//!   substitute the three-byte U+FFFD and shift every later column of
//!   the line. The text in the store is untouched.
//! * comrak ends a cell at the pipe of a `\\|`, and what is then a cell too
//!   many is not shown. It is given one other character of three bytes for a
//!   `\\|`, which is put back in what it reads.
//! * comrak panics on a footnote that refers to itself and that nothing before
//!   it refers to, if its label starts or ends with white space other than a
//!   blank, a tab or a line end. It is given other characters of the same
//!   length for that white space, which are put back in what it reads (see the
//!   `labels` module).
//! * comrak takes the link reference definitions at the start of a paragraph
//!   or a setext heading out of it. It is asked to leave them in the tree, and
//!   the block starts at the first of them; its spans start after the last. It
//!   then sees no marker of a task after them, so that is read here.
//! * comrak ends an unclosed fence at its last line that is not blank. In a
//!   quote the empty `>` lines after that are lines of the code too.
//!
//! # Limits of nesting
//!
//! At most 16 marks of a line (`>`, a list item's, `[^a]:`) open or go on with
//! blocks, and at most 48 levels: a mark is one, and each two whole columns of
//! indent before it are one. A thematic break is no marks, however long. The
//! first mark past either limit is text, and so is the rest of its line, shown
//! as it is written: it goes on with an open paragraph or starts one, with
//! the inline markup that is in it. So the blocks around a text do not cost
//! more than the text itself. The `limit` module sees to it before comrak reads
//! the text: it is given another character in the place of a byte of such a
//! mark, which is put back in what it reads. A text that has all of the
//! characters that could stand there is one `code` block with all of it.
//!
//! The model is a recursive tree (ids, serialisation and drop all
//! recurse), so pathological nesting must not reach it. Blocks nested
//! deeper than [`MAX_DEPTH`] levels would keep their own block but lose their
//! children; 48 levels of a list, two blocks each, are below that. The walk
//! itself is iterative.

mod blocks;
mod forced;
mod formulas;
mod inlines;
mod labels;
mod limit;
mod links;
mod net;
mod outline;
#[doc(hidden)]
pub use forced::panic_on;
mod reader;
mod stand_ins;
pub use inlines::MAX_SPAN_DEPTH;
pub use net::is_parsing;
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
///
/// A panic of the parser goes no further: the text is a document of kind
/// `text` then, a line block to a line, with `parse_failed`.
pub fn parse(path: impl Into<String>, text: TextStore) -> Document {
    let path = path.into();
    net::caught(|| markdown(path.clone(), text.clone())).unwrap_or_else(|| Document {
        parse_failed: true,
        ..Document::from_text(path, text)
    })
}

fn markdown(path: String, text: TextStore) -> Document {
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
    // They tell where the block of the text under them starts.
    options.parse.leave_link_reference_definitions = true;
    options
}
