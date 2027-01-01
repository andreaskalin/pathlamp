//! Layout: a document model, a width and a glyph set become laid-out
//! lines of styled runs, with a two-way position map.
//!
//! ```text
//! layout(document, width, options, glyphs) -> Layout
//! Layout { lines: [Line], map: PositionMap }
//! Line   { runs: [Run { text, class, style?, link? }], source: Range, block: BlockId, picture? }
//! ```
//!
//! This is a pure crate: no I/O, no terminal, no colour. A run's `class`
//! names what the text is; a theme, owned by another crate, decides how
//! it looks.
//!
//! # Lines and runs
//!
//! A [`Line`] is one row of output. Its `block` is the id of the block
//! that produced it (the innermost one: a paragraph in a list item gives
//! lines of the paragraph's id, `b3.1.1`), and its `source` the range of
//! source text the line shows, markup included. A [`Run`] is a stretch
//! of a line with one class and one link.
//!
//! Run text is always sanitised: every grapheme passes through
//! [`pathlamp_text::sanitise`], tabs are expanded to spaces, and line
//! endings end lines, so a run never holds a control, escape or bidi
//! character, a tab or a newline. The position map accounts for every
//! replacement (see [`map`](PositionMap)).
//!
//! # Classes
//!
//! Classes emitted so far:
//!
//! | Class | For |
//! |---|---|
//! | `text` | plain inline text, and the source lines of `rule` and `line` blocks |
//! | `emphasis`, `strong`, `strike` | text inside those spans (the innermost wins) |
//! | `link` | link text, and a link leaf without its own class |
//! | `image` | an image's alt text and the `[image: ` and `]` round it |
//! | `code.inline`, `html.inline`, `footnote.ref`, … | a span's own class, passed through unchanged |
//! | `code.block`, `code.frame`, `code.lang` | a code block's code, its border glyphs, and its language label (see `code.rs`) |
//! | `diagram.node`, `diagram.edge`, `diagram.label`, `diagram.group` | the parts of a drawing in a code block's frame (see `code.rs`) |
//! | `html.block` | the source lines of an HTML block (fallback) |
//! | `heading.N`, `heading.N.prefix`, `heading.N.<class>` | a heading's text, its kept `#` prefix, and inline markup inside it (see `heading.rs`) |
//! | `prefix` | generic indentation (a hanging indent) |
//! | `quote.bar`, `alert.<kind>` | the bar of a quote, and of an alert of that kind (see `quote.rs`) |
//! | `alert.<kind>.title` | an alert's label line |
//! | `rule` | the run of a horizontal rule |
//! | `table.border` | a table's column separators and header divider (see `table.rs`) |
//! | `token.string`, `token.number`, `token.constant` | a formatted row's keys and strings, numbers, and `true`, `false`, `null`: the classes the highlighter gives them (see `format.rs`) |
//! | `format.broken` | the `! ` before a JSON Lines line that is not one value (see `format.rs`) |
//!
//! Later stories add theirs.
//!
//! # Block dispatch
//!
//! `lay_out_block` is one `match` on [`BlockKind`] that calls one
//! module per kind. Paragraphs
//! (`paragraph.rs`), headings and rules (`heading.rs`) and code
//! (`code.rs`) and tables (`table.rs`) have their own modules. A paragraph:
//! its inline spans, split into runs at nested spans, with a new line at
//! each hard `break` span (and each soft one with
//! [`LayoutOptions::join_lines`] off; else a soft break is a space).
//! Every other kind goes to `fallback.rs` until its own story replaces its arm with its own module (`heading.rs`,
//! `list.rs`, `quote.rs`, `code.rs`, `table.rs`): the fallback keeps all
//! text and adds nothing.
//!
//! # Spacing
//!
//! Blank lines between blocks follow one rule, documented in
//! [`spacing`]: two above a heading, one above any other block, none
//! before the first block. Blank lines belong to the block they precede.
//!
//! # Wrapping
//!
//! Paragraphs (and every block laid out like one, headings through the
//! fallback) are wrapped greedily at `width` display columns: see the
//! `wrap` module for the rules (long words are broken at grapheme
//! boundaries, whitespace at a wrap point is dropped, the one line that
//! may exceed the width). A block may carry a prefix on its first line
//! and another on the others (a list marker and its hanging indent, a
//! quote bar): prefix text is a run of its own class, counts toward the
//! width, and its cells map to no source offset. Code and other
//! source-line blocks are not wrapped; a table too wide for its natural
//! widths wraps its cells inside shrunk columns (`table.rs`). The glyph set is accepted for the
//! stories that draw frames, bars and rules.
//!
//! # Room for the text
//!
//! What the blocks around a text draw before it (a quote's bar, an item's
//! marker or indent, the box of a task) leaves it at least 8 columns, or half
//! of the width, rounded down, if that is less. Where there is no room for all of it,
//! that of the outermost blocks is left out, a whole bar or indent at a time and no
//! more than it takes, on every row of a block alike. A task's box is always
//! drawn. The `#` of a heading and the frame of code are within the columns.
//! It is so in all that is laid out or measured, since the builder alone puts
//! the prefixes before a line (see the `builder` module).
//!
//! # Incremental layout
//!
//! Layout is by top-level block: a top-level block's lines depend only on
//! that block, the document text, the width, the options and the glyph
//! set. [`layout_blocks`] recomputes the listed top-level blocks, reuses
//! the lines of every other top-level block from a previous layout, and
//! leaves out blocks that are in neither. A line belongs to the top-level
//! block whose id is the first segment of its `block` (`b3` for `b3.1.1`,
//! by the model's id rule). Reuse is only valid when the previous layout
//! was made from the same document text with the same width, options and
//! glyph set; the caller lists every block that changed.
//!
//! A source line longer than [`PIECE_BYTES`] is laid out in pieces:
//! [`pieces_with_tables`] makes the table of a document's top-level blocks with
//! such lines cut at grapheme boundaries every 16 KiB, and
//! [`layout_pieces`] and [`heights_pieces`] lay out and measure a range
//! of pieces, so that a window inside a long line costs what one piece
//! does, whatever the line's length. Each piece is laid out on its own
//! (wrapped on its own, or one row with wrapping off; P98), and the
//! functions above lay a cut block out as all its pieces in order. A long
//! table is several pieces too, of some rows each, laid out by the one
//! plan for the whole table that the pieces hold. See the `pieces`
//! module.
//!
//! A table or code block can be laid out in a mode of its own, by block
//! id: see [`LayoutOptions::block_modes`]. The modes are part of the
//! options, so what the previous paragraph says about reuse covers them.
//!
//! Layout is deterministic: the same input always gives an equal
//! [`Layout`].

mod builder;
mod cell;
mod code;
mod directory;
mod fallback;
mod field;
mod format;
mod formula;
mod heading;
mod heights;
mod image;
mod inline;
mod list;
mod map;
mod paragraph;
mod parts;
mod picture;
mod pieces;
mod plain;
mod quote;
#[cfg(test)]
mod room_tests;
mod runs;
pub mod spacing;
mod table;
mod tokens;
mod wrap;

pub use code::{CodeLine, code_line, code_lines};
pub use formula::{Formula, formulas_in};
pub use heights::{BlockHeight, Heights, heights, heights_blocks};
pub use image::{Image, images_in, images_within};
pub use inline::span_class;
pub use map::{Cell, LineUnit, PositionMap};
pub use parts::layout_in_parts;
/// A run's [`Run::style`], the model's span style.
pub use pathlamp_model::SpanStyle;
pub use pieces::{
    FirstRow, PIECE_BYTES, Piece, Pieces, heights_pieces, layout_pieces, measure_laid_out,
    pieces_with_tables,
};
pub use plain::{plain_lines, render_plain};
pub use runs::{Runs, RunsIter};
pub use table::TALL_ROW;
pub use tokens::{TokenSpan, apply_tokens, tokens_in};

use builder::Builder;
use pathlamp_model::{Block, BlockKind, Document, DocumentKind};
use pathlamp_text::{Range, WidthOptions};
use std::collections::{BTreeMap, HashMap, HashSet, btree_map};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// A block id, as the model assigns it: `b3`, `b3.1.1`.
pub type BlockId = String;

/// Laid-out lines and the map between their cells and the source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    pub lines: Vec<Line>,
    pub map: PositionMap,
    /// The cascade stage of each table laid out by a stage, in document
    /// order; see [`TableLayout`].
    pub tables: Vec<TableLayout>,
    /// The numbered framed code blocks, in document order; see
    /// [`CodeLayout`].
    pub code_blocks: Vec<CodeLayout>,
}

/// A code block laid out with a line-number gutter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeLayout {
    /// The code block's id.
    pub block: BlockId,
    /// The cells from the start of every body line through the gutter's
    /// trailing space, which stay in place when the view scrolls
    /// horizontally.
    pub frozen_width: usize,
}

/// Which stage of the table cascade laid out a table, so a client can
/// show it and offer the alternatives. A table without cells has no entry
/// and is laid out by the fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableLayout {
    /// The table block's id.
    pub block: BlockId,
    pub stage: TableStage,
    /// The cells of the table's header lines and its divider, with what the
    /// containers (lists and quotes) put before them. The table's other
    /// lines are as wide, or less where a row has fewer cells.
    pub width: usize,
    /// What a client keeps in place while it scrolls the table
    /// horizontally; `Some` exactly for [`TableStage::Scroll`].
    pub frozen: Option<FrozenRegion>,
}

/// The frozen regions of a table laid out by [`TableStage::Scroll`]. The
/// table's lines are those with its block id, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrozenRegion {
    /// The table's first lines that stay in place when the view scrolls
    /// vertically past the table: the header row and its divider.
    pub header_lines: usize,
    /// The cells at the start of every line of the table that stay in
    /// place when the view scrolls horizontally: what the containers
    /// (lists and quotes) put before the table, then the first column
    /// with its padding and the separator after it.
    pub first_column_width: usize,
}

/// The stages of the table cascade. A later story adds the record
/// view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TableStage {
    /// Natural column widths: the table fits the layout width.
    Natural,
    /// Columns shrunk in proportion to their natural widths, down to a
    /// floor each, with cell text wrapped inside them.
    ShrinkWrap,
    /// Natural column widths in lines wider than the layout width, for
    /// horizontal scroll with the header and first column frozen: the
    /// columns cannot meet their floors, or a wrapped row would be
    /// taller than [`TALL_ROW`](crate::TALL_ROW).
    /// Where the padding would be far out of proportion to the table's
    /// source, the columns are capped and the wider cells wrap.
    Scroll,
}

/// One row of output.
#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    pub runs: Runs,
    /// The source text the line shows, markup included.
    pub source: Range,
    /// The innermost block the line belongs to.
    pub block: BlockId,
    /// The row of the table the line shows, the header row being 0: the
    /// row's every line when it wraps, the header's for the divider.
    /// `None` for a line that is not of a table row.
    pub row: Option<usize>,
    /// The row of a picture's room the line is; `None` for any other line.
    pub picture: Option<PictureRow>,
    /// The pictures within the line, in column order: each a formula's that
    /// is one row high. A slice, as a `Vec` is a third larger in every line.
    pub inline: Box<[InlinePicture]>,
}

/// As derived, but a line that is of no picture shows none, as a [`Run`]
/// without a style does.
impl std::fmt::Debug for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut line = f.debug_struct("Line");
        line.field("runs", &self.runs)
            .field("source", &self.source)
            .field("block", &self.block)
            .field("row", &self.row);
        if let Some(picture) = &self.picture {
            line.field("picture", picture);
        }
        if !self.inline.is_empty() {
            line.field("inline", &self.inline);
        }
        line.finish()
    }
}

/// Which row of which picture a line of a picture's room is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureRow {
    /// Whose picture it is.
    pub of: DrawnId,
    /// The display column of the line the picture begins at.
    pub col: usize,
    /// The row of the picture, from 0.
    pub row: usize,
}

/// A picture within a line of text, one row high.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlinePicture {
    /// Whose picture it is.
    pub of: DrawnId,
    /// The display column of the line it begins at.
    pub col: usize,
    /// The columns it has.
    pub width: usize,
}

/// Sanitised text with one class, one link and one style.
#[derive(Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub class: String,
    /// The id of the link the text belongs to, as the model assigns it.
    pub link: Option<String>,
    /// The style of the span the text is from, when coloured input gave
    /// it one (P58): the client merges it over the class's theme style.
    pub style: Option<Box<SpanStyle>>,
}

/// As derived, but a run without a style shows none: the runs of a
/// document that has no colour print as they always have.
impl std::fmt::Debug for Run {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut run = f.debug_struct("Run");
        run.field("text", &self.text)
            .field("class", &self.class)
            .field("link", &self.link);
        if let Some(style) = &self.style {
            run.field("style", style);
        }
        run.finish()
    }
}

/// The characters frames, bars, rules and markers are drawn with. Every
/// shape used under `Unicode` or `Basic` has an `Ascii` equivalent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Glyphs {
    #[default]
    Unicode,
    Basic,
    Ascii,
}

/// How one table or code block is fitted to the width, overriding what
/// the layout chooses on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockMode {
    /// Wrap: a table takes the cascade's best stage that does not scroll
    /// (it still scrolls when its columns cannot meet their floors); a
    /// code block's long lines wrap inside the frame.
    Wrap,
    /// Scroll: a table takes the [`TableStage::Scroll`] stage; a code
    /// block's lines are not wrapped and its frame is as wide as its
    /// longest line, so the lines may be wider than the layout width.
    Scroll,
}

/// What a drawing is of: a block, or a formula or image within a paragraph. In the
/// order of the block ids, those of a block together.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DrawnId {
    pub block: BlockId,
    /// For a formula or image within a paragraph, where in the block's source its
    /// span begins; `None` for a drawing of the whole block.
    pub span: Option<usize>,
}

impl From<BlockId> for DrawnId {
    /// The whole of `block`.
    fn from(block: BlockId) -> DrawnId {
        DrawnId { block, span: None }
    }
}

impl From<&str> for DrawnId {
    /// The whole of `block`.
    fn from(block: &str) -> DrawnId {
        block.to_owned().into()
    }
}

/// A finished drawing, as far as the layout has to know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawing {
    /// The rows of a diagram.
    Text(Arc<pathlamp_draw::TextDrawing>),
    /// The size of a picture.
    Picture(PictureSize),
}

impl From<Arc<pathlamp_draw::TextDrawing>> for Drawing {
    fn from(rows: Arc<pathlamp_draw::TextDrawing>) -> Drawing {
        Drawing::Text(rows)
    }
}

/// The size of a picture in cells, at least one each way. A room is laid out
/// as rows of blanks, so it has a bound: 1,000 columns and 1,000 rows
/// ([`PictureSize::bounded`]). Of a larger picture there is room for the
/// first of its columns and rows, as many as the bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureSize {
    pub cols: u16,
    pub rows: u16,
}

impl PictureSize {
    /// The most columns, and the most rows, of a picture that has room.
    pub const MOST: u16 = 1000;

    /// The part of a picture of this size that the layout makes room for.
    pub fn bounded(self) -> PictureSize {
        PictureSize {
            cols: self.cols.min(Self::MOST),
            rows: self.rows.min(Self::MOST),
        }
    }
}

/// The finished drawings of a document, by what they are of. It is read as the
/// map is. A clone costs nothing: it is the same one until either is changed,
/// which copies the map first when it is shared.
#[derive(Debug, Clone, Default, Eq)]
pub struct Drawings(Arc<BTreeMap<DrawnId, Drawing>>);

impl Drawings {
    pub fn new() -> Drawings {
        Drawings::default()
    }

    /// Whether `other` is this very one, so that no drawing needs to be
    /// compared to know that they are equal. Two that are not the same may be
    /// equal too.
    pub fn is_same(&self, other: &Drawings) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Has none from now on. The map is not copied for it.
    pub fn clear(&mut self) {
        *self = Drawings::new();
    }
}

impl PartialEq for Drawings {
    fn eq(&self, other: &Drawings) -> bool {
        self.is_same(other) || self.0 == other.0
    }
}

impl Deref for Drawings {
    type Target = BTreeMap<DrawnId, Drawing>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Drawings {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.0)
    }
}

impl FromIterator<(DrawnId, Drawing)> for Drawings {
    fn from_iter<I: IntoIterator<Item = (DrawnId, Drawing)>>(all: I) -> Drawings {
        Drawings(Arc::new(all.into_iter().collect()))
    }
}

impl<'a> IntoIterator for &'a Drawings {
    type Item = (&'a DrawnId, &'a Drawing);
    type IntoIter = btree_map::Iter<'a, DrawnId, Drawing>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// How text is measured, and how single blocks are fitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutOptions {
    /// Columns between tab stops; 0 is treated as 1.
    pub tab_width: usize,
    /// Width of East Asian ambiguous characters.
    pub width: WidthOptions,
    /// Overrides by block id, for tables and code blocks at any depth. A
    /// block without an entry is laid out as without this option. Part
    /// of the input of the layout, so of what makes a layout reusable.
    pub block_modes: BTreeMap<BlockId, BlockMode>,
    /// Whether a soft break (a plain line ending inside a paragraph,
    /// list item, quote, footnote or heading) is laid out as one
    /// breakable space, so the text rewraps to the width; false keeps
    /// the source line endings. Hard breaks always end the line. The
    /// `view.join_lines` option. Part of what makes a layout reusable.
    pub join_lines: bool,
    /// Whether a framed code block has a line-number gutter inside its
    /// frame. The `view.code_line_numbers` option. Part of what makes a
    /// layout reusable.
    pub code_line_numbers: bool,
    /// Whether a `line` block of a source or text document wider than
    /// the layout width is wrapped at the width, as a code block's line
    /// is: hard, at grapheme boundaries, whitespace kept, the
    /// continuation rows mapping to the pieces of the line they show.
    /// False lays every such line out on one line, however wide (it is
    /// chopped and scrolled sideways by the client), but for a line
    /// longer than [`PIECE_BYTES`], which is one line per piece. Wrapped
    /// or not, each piece of such a line is laid out on its own (see
    /// [`pieces_with_tables`]). An entry of a results or directory document is one
    /// line when this is false; wrapped, it breaks at words. The
    /// `view.wrap` option. Part of what makes a layout reusable.
    pub wrap_lines: bool,
    /// The columns a client draws before a directory entry's indent
    /// (the directory pane's marker and fold glyph): a wrapped entry's
    /// name is wrapped at the width less these and its own indent.
    /// 0 by default.
    pub entry_lead: usize,
    /// The plan of formatted data (JSON, JSON Lines) of the document's
    /// text: with one, a `line` block of a source or text document is
    /// laid out as the plan's rows, one value to a row, indented by
    /// depth, each row mapping to the part of the line it shows. `None`
    /// (the default) lays such a block out as its source text. Part of
    /// what makes a layout reusable.
    pub format: Option<Arc<pathlamp_data::Plan>>,
    /// The finished drawings, by what they are of, for blocks at any
    /// depth. A code block with one of text is laid out as its rows in
    /// its own frame, as wide as the drawing needs. A block with a picture
    /// is laid out as the picture's room: as many rows as it has, blank and
    /// without a frame, each with a [`Line::picture`]; and so is a formula
    /// on lines of its own in a paragraph ([`Formula::has_lines`]) and an
    /// image alone on its line there ([`images_in`]), between the rows of
    /// the text round it, the cells of the image's being of its link. Any other formula within text
    /// ([`formulas_in`]) with a picture one row high has it within its line
    /// ([`Line::inline`]); one of another height is not used, and outside a
    /// table one wider than a whole line neither. A block or formula without
    /// an entry is laid out as its source; layout never draws. Part of what
    /// makes a layout reusable.
    pub drawings: Drawings,
}

impl Default for LayoutOptions {
    /// Tab stops every 4 columns, as CommonMark counts them; narrow
    /// ambiguous width; soft breaks joined; source lines wrapped.
    fn default() -> Self {
        LayoutOptions {
            tab_width: 4,
            width: WidthOptions::default(),
            block_modes: BTreeMap::new(),
            join_lines: true,
            code_line_numbers: false,
            wrap_lines: true,
            entry_lead: 0,
            format: None,
            drawings: Drawings::new(),
        }
    }
}

/// Lay out the whole document.
pub fn layout(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Layout {
    let all: Vec<BlockId> = document.blocks.iter().map(|b| b.id.clone()).collect();
    layout_blocks(document, width, options, glyphs, None, &all)
}

/// Lay out the top-level `blocks`, reusing the lines of every other
/// top-level block from `previous` (see the crate docs). Lines are in
/// document order.
pub fn layout_blocks(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    previous: Option<&Layout>,
    blocks: &[BlockId],
) -> Layout {
    let all = 0..document.blocks.len();
    assemble(document, width, options, glyphs, previous, blocks, all)
}

/// The top-level blocks of `range`, those in `blocks` laid out and the
/// others reused from `previous` where it has them: [`layout_blocks`]
/// over a range of the document's blocks.
fn assemble(
    document: &Document,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
    previous: Option<&Layout>,
    blocks: &[BlockId],
    range: std::ops::Range<usize>,
) -> Layout {
    let wanted: HashSet<&str> = blocks.iter().map(String::as_str).collect();
    let mut reusable: HashMap<&str, Vec<usize>> = HashMap::new();
    if let Some(prev) = previous {
        for (i, line) in prev.lines.iter().enumerate() {
            reusable.entry(top_level(&line.block)).or_default().push(i);
        }
    }
    let mut lines = Vec::new();
    let mut units = Vec::new();
    let mut tables = Vec::new();
    let mut code_blocks = Vec::new();
    for index in range {
        let block = &document.blocks[index];
        if wanted.contains(block.id.as_str()) {
            let mut b = build_block(document, index, width, options, glyphs);
            lines.append(&mut b.lines);
            units.append(&mut b.units);
            tables.append(&mut b.tables);
            code_blocks.append(&mut b.code_blocks);
        } else if let (Some(prev), Some(indices)) = (previous, reusable.get(block.id.as_str())) {
            for &i in indices {
                lines.push(prev.lines[i].clone());
                units.push(prev.map.line(i).to_vec());
            }
            tables.extend(
                prev.tables
                    .iter()
                    .filter(|t| top_level(&t.block) == block.id)
                    .cloned(),
            );
            code_blocks.extend(
                prev.code_blocks
                    .iter()
                    .filter(|c| top_level(&c.block) == block.id)
                    .cloned(),
            );
        }
    }
    Layout {
        lines,
        map: PositionMap::new(units),
        tables,
        code_blocks,
    }
}

/// A builder for the top-level block at `index`, without lines.
pub(crate) fn block_builder<'a>(
    document: &'a Document,
    index: usize,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Builder<'a> {
    let drawings = drawings_in(&document.blocks[index].id, options);
    builder_with(document, index, width, options, drawings, glyphs)
}

/// As [`block_builder`], for the part `bytes` of a block that is cut, with the
/// drawings within text that begin there and no others.
pub(crate) fn piece_builder<'a>(
    document: &'a Document,
    (index, bytes): (usize, std::ops::Range<usize>),
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Builder<'a> {
    let block = &document.blocks[index];
    let at = |offset: usize| DrawnId {
        block: block.id.clone(),
        span: Some(offset.saturating_sub(block.source.start.offset)),
    };
    let drawings = options.drawings.range(at(bytes.start)..at(bytes.end));
    builder_with(document, index, width, options, drawings, glyphs)
}

fn builder_with<'a, 'o>(
    document: &'a Document,
    index: usize,
    width: usize,
    options: &LayoutOptions,
    drawings: impl Iterator<Item = (&'o DrawnId, &'o Drawing)>,
    glyphs: Glyphs,
) -> Builder<'a> {
    let block = &document.blocks[index];
    let options = LayoutOptions {
        block_modes: options.block_modes.clone(),
        format: options.format.clone(),
        drawings: drawings
            .map(|(id, drawing)| (id.clone(), drawing.clone()))
            .collect(),
        ..*options
    };
    let mut b = Builder::new(&document.text, options, width);
    b.set_glyphs(glyphs);
    b.set_delimited(document.kind == DocumentKind::Table);
    b.enter(block);
    b
}

/// A builder holding the lines of the top-level block at `index`, the
/// blank spacing above it included, as the full layout lays it out.
pub(crate) fn build_block<'a>(
    document: &'a Document,
    index: usize,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Builder<'a> {
    let mut b = block_builder(document, index, width, options, glyphs);
    fill_block(&mut b, document, index);
    b
}

/// Lays out the top-level block at `index` in `b`, its
/// [`block_builder`], the blank spacing above it included.
pub(crate) fn fill_block(b: &mut Builder<'_>, document: &Document, index: usize) {
    let block = &document.blocks[index];
    let gap = spacing::blank_lines_above(&block.kind, index);
    let previous = index.checked_sub(1).map(|i| &document.blocks[i]);
    spacing::blank_lines(b, &block.id, previous, block, gap);
    lay_out_block(b, document.text.text(), block);
}

/// The drawings `options` have for the top-level block `id` and the
/// blocks in it. The builder of a block gets no others: it copies its
/// options, also for every cell of a table, and a document may have many
/// diagrams.
fn drawings_in<'o>(
    id: &str,
    options: &'o LayoutOptions,
) -> impl Iterator<Item = (&'o DrawnId, &'o Drawing)> {
    // `b1.1` sorts between `b1` and `b10`: those of a block are together.
    let from = options.drawings.range(DrawnId::from(id)..);
    from.take_while(move |(at, _)| top_level(&at.block) == id)
}

/// Lay out the top-level block at `index` alone: the same lines as it
/// has in a full layout. Empty if there is no such block.
pub fn layout_block(
    document: &Document,
    index: usize,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Layout {
    match document.blocks.get(index) {
        Some(block) => layout_blocks(
            document,
            width,
            options,
            glyphs,
            None,
            std::slice::from_ref(&block.id),
        ),
        None => Layout::default(),
    }
}

/// The width a drawing of each of the blocks `ids`, at any depth, may take
/// in a document laid out at `width` columns ([`LayoutOptions::drawings`]):
/// the cells between the borders of a code block's frame, which a drawing of
/// that width does not widen, and for a formula, in a fence or not, and for a
/// paragraph with formulas on lines of their own ([`Formula::has_lines`]) or
/// images that may have a picture ([`images_in`]) those of a picture whose room is no wider than the layout. 1 where there is
/// no place for that. A block that is not there, or is of another kind, has
/// none. The text of a paragraph, which can be a megabyte, is not laid out for
/// it: the room is what the containers leave.
pub fn code_rooms(
    document: &Document,
    ids: &[BlockId],
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> BTreeMap<BlockId, usize> {
    let within: HashSet<&str> = ids.iter().map(|id| top_level(id)).collect();
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let tops = document.blocks.iter().enumerate();
    let rooms = |(index, block)| {
        let mut b = block_builder(document, index, width, options, glyphs);
        b.only_rooms = true;
        lay_out_block(&mut b, document.text.text(), block);
        b.code_rooms
    };
    tops.filter(|(_, block)| within.contains(block.id.as_str()))
        .flat_map(rooms)
        .filter(|(id, _)| wanted.contains(id.as_str()))
        .collect()
}

/// Lay out one row of the table `block_id` (at any depth) as field and
/// value lines, one field per line with the column's header as its
/// label: the record view (see the `table` module). `row` indexes the
/// table's rows, the header row being 0. Empty if there is no such
/// table or row. The layout has no table entry.
pub fn layout_record(
    document: &Document,
    block_id: &str,
    row: usize,
    width: usize,
    options: &LayoutOptions,
    glyphs: Glyphs,
) -> Layout {
    fn find<'a>(blocks: &'a [Block], id: &str) -> Option<&'a Block> {
        blocks.iter().find_map(|b| {
            if b.id == id {
                Some(b)
            } else {
                find(&b.children, id)
            }
        })
    }
    let mut b = Builder::new(&document.text, options.clone(), width);
    b.set_glyphs(glyphs);
    b.set_delimited(document.kind == DocumentKind::Table);
    if let Some(block) = find(&document.blocks, block_id)
        && matches!(block.kind, BlockKind::Table { .. })
    {
        b.enter(block);
        table::lay_out_record(&mut b, document.text.text(), block, row);
    }
    Layout {
        lines: b.lines,
        map: PositionMap::new(b.units),
        tables: Vec::new(),
        code_blocks: Vec::new(),
    }
}

/// The cells `line` takes, its runs measured with the width options of
/// `options`: the measure of a line's width the height pass gives
/// ([`BlockHeight::widest`]).
pub fn line_width(line: &Line, options: &LayoutOptions) -> usize {
    line.runs
        .iter()
        .map(|run| pathlamp_text::width_of(&run.text, options.width))
        .sum()
}

/// The top-level block id of a block id: its first segment.
fn top_level(id: &str) -> &str {
    id.split('.').next().unwrap_or(id)
}

/// Lay out one block, at any depth, into the builder: the dispatch.
pub(crate) fn lay_out_block(b: &mut Builder<'_>, text: &str, block: &Block) {
    let mut placed = formula::placed(text, block);
    if matches!(block.kind, BlockKind::Math { .. }) || placed.next().is_some() {
        b.code_rooms.push((block.id.clone(), picture::room(b)));
    }
    if let Some(size) = b.picture(&block.id.as_str().into()) {
        return picture::lay_out(b, block, size);
    }
    let around = b.enter(block);
    lay_out_kind(b, text, block);
    b.set_pictures(around);
}

fn lay_out_kind(b: &mut Builder<'_>, text: &str, block: &Block) {
    match block.kind {
        // A formula without a picture is shown as it is written.
        BlockKind::Paragraph | BlockKind::Math { fence: None, .. } => {
            paragraph::lay_out(b, text, block)
        }
        // Each arm below is replaced by its own story's module.
        BlockKind::Heading { .. } => heading::lay_out(b, text, block),
        BlockKind::List { .. } => list::lay_out(b, text, block),
        // An item is laid out by its list (`list.rs`); the model has no
        // item outside one.
        BlockKind::Item { .. } => fallback::lay_out(b, text, block),
        BlockKind::Quote | BlockKind::Alert { .. } => quote::lay_out(b, text, block),
        BlockKind::Code { .. } | BlockKind::Math { .. } => code::lay_out(b, text, block),
        BlockKind::Table { .. } => table::lay_out(b, text, block),
        BlockKind::Rule => heading::lay_out_rule(b, block),
        BlockKind::Image => fallback::lay_out(b, text, block),
        BlockKind::Html => fallback::lay_out(b, text, block),
        BlockKind::Footnote { .. } => fallback::lay_out(b, text, block),
        BlockKind::Line => fallback::lay_out(b, text, block),
    }
}
