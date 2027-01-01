//! Code blocks: a frame with the language in the top border, the code
//! inside, and code lines too long for the frame wrapped within it.
//!
//! ```text
//! ┌ rust ────────────┐
//! │ fn main() {      │
//! │     println!(    │
//! │ }                │
//! └──────────────────┘
//! ```
//!
//! # Geometry
//!
//! The frame is as wide as the layout width `W` less the prefix the
//! containers put on the line (a quote bar, a list's indent or marker),
//! always: a correction of the ported behaviour, see [`frame_line`].
//! The containers' prefix comes first on every line of the frame. A
//! body row is the left border, a space, `W - 4` columns of code, a
//! space and the right border. A code line wider than that is
//! hard-wrapped at unit (grapheme) boundaries: the continuation is a row
//! of its own inside the same frame, whitespace is kept, and no marker is
//! drawn. A tab wider than the room is split into as many rows of spaces
//! as it needs. Tabs are expanded by column from the start of the code
//! line, before wrapping.
//!
//! A frame needs `W >= 6` (two columns of code at least, room for any
//! grapheme). The borders' cells are measured: where ambiguous characters
//! are taken as wide and the Unicode borders would leave the code under
//! two columns (below `W` 8), the frame is drawn with the Ascii glyphs,
//! which are one cell. A border is filled by cells, with a space for a
//! cell left over, as a table's divider is. The code, its padding and the
//! label are measured as drawn too, a style run at a time: a spacing mark
//! joins the space before it, and a prepended mark the space after it,
//! where the padding is a space longer if that space adds no cell.
//!
//! Below `W` 6 the code is laid out without a frame: the same hard wrap at
//! `W` columns (0 counts as 1), class `code.block` only, no borders and no
//! label. No text is ever dropped.
//!
//! With [`code_line_numbers`] a framed block is numbered:
//! a body row is the left border, a space, the gutter, the code, a space
//! and the right border. The gutter is the code line's number, counted
//! from 1 in the block, right-aligned in as many columns as the block's
//! highest number needs, and a space; a wrapped continuation row has
//! blanks there. The code's room shrinks by the gutter; the frame keeps
//! its width and its top and bottom borders. A gutter that would leave
//! the code under two columns is not drawn (scrolled, the frame grows to
//! fit it instead). Each block numbered at a framing width is listed in
//! [`code_blocks`] with the cells, containers' prefix included,
//! that stay in place when the view scrolls sideways: through the
//! gutter, or none without it.
//!
//! ```text
//! ┌ rust ────────────┐
//! │ 1 fn main() {    │
//! │ 2     let answer │
//! │    = 42;         │
//! │ 3 }              │
//! └──────────────────┘
//! ```
//!
//! [`code_line_numbers`]: crate::LayoutOptions::code_line_numbers
//! [`code_blocks`]: crate::Layout::code_blocks
//!
//! # Content
//!
//! A fenced block's code is the source lines between its fences (all of
//! them when the closing fence is missing). On every line after the
//! first, the text the block's own first line has before it is taken
//! off: the prefix of its containers (`> `, list indentation) and, for an
//! indented block, its four columns of indent. Only what is there is
//! taken off (a blank or lazy line has less), so nothing but prefix is
//! ever removed, and a closing fence is found after the prefix. The
//! code is a separate step from the frame (`render`, `wrap`): highlighting
//! will replace its runs without touching the frame.
//!
//! # Drawings
//!
//! A block with rows of text in [`drawings`] has the rows of its drawing in
//! the frame instead of its code, a run of the drawing being a run with
//! the class of its role (`diagram.node`, `diagram.edge`,
//! `diagram.label`, `diagram.group`; `code.block` for its blanks). A
//! drawing is not wrapped and has no gutter, whatever the block's mode
//! and [`code_line_numbers`] say: a frame it does not fit is as wide as
//! it needs, also where the layout width has no room for a frame. The
//! source of every row is the whole code of the block, and its one unit,
//! as wide as the drawing, maps to it: no cell of a drawing is from one
//! character of the code.
//!
//! [`drawings`]: crate::LayoutOptions::drawings
//!
//! # Glyphs
//!
//! `Unicode` and `Basic` draw `┌ ─ ┐ │ └ ┘`, as the other bars do under
//! both sets; `Ascii` draws `+ - + | + +`.
//!
//! # Classes and mapping
//!
//! `code.frame` is every border glyph, `code.lang` the language label,
//! `rule` the gutter (as the gutter of a source document) and
//! `code.block` the code (with its padding), or `math.block` where the block
//! is a formula in a fence of the language `math`. A border line is one unit
//! that maps to the start of its fence line (unmapped for an indented
//! block or a missing closing fence); the side borders, padding and
//! gutter map to nothing; code cells map to the graphemes they show (a
//! tab split over rows maps its first piece only), so `to_source` is
//! never anywhere but on a code character, a fence, or nothing. A line's
//! `source` is its fence line, or the piece of the code line it shows.

use crate::builder::{Builder, fill};
use crate::map::Unit;
use crate::{BlockMode, CodeLayout, Glyphs, Run};
use pathlamp_draw::{Role, TextDrawing};
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::{WidthOptions, byte_order_mark_len, graphemes, joins, sanitise, width_of};

/// The narrowest layout width that is framed, with one-cell borders.
const MIN_FRAME: usize = 6;

const CODE: &str = "code.block";
const MATH: &str = "math.block";
const FRAME: &str = "code.frame";
const LANG: &str = "code.lang";
const GUTTER: &str = "rule";

/// One rendered grapheme: text, display cells and source range.
#[derive(Debug, Clone)]
struct Cell {
    text: String,
    width: usize,
    source: std::ops::Range<usize>,
    /// Whether the cell maps to its source: not the continuation of a
    /// tab split over rows.
    mapped: bool,
}

/// A byte range of the document, a source line or a piece of one.
type Span = (usize, usize);

pub(crate) fn lay_out(b: &mut Builder<'_>, text: &str, block: &Block) {
    let (lang, class) = match &block.kind {
        BlockKind::Code { lang, .. } => (lang.as_deref(), CODE),
        BlockKind::Math { .. } => (Some("math"), MATH),
        _ => (None, CODE),
    };
    let fence = fence_of(block);
    let glyphs = b.glyphs();
    // The cells of a side border, and what both sides and the padding
    // take of a row: the code's room is what is left.
    let side = width_of(frame_glyphs(glyphs).vertical, b.width_options());
    let chrome = 2 * side + 2;
    // The frame fills what the containers leave of the layout width.
    let width = b.width().saturating_sub(b.context_width());
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    let (open, close, code) = fenced_lines(text, block, fence);
    // A formula's drawing has no frame (`picture.rs`).
    if matches!(block.kind, BlockKind::Code { .. }) {
        b.code_rooms
            .push((block.id.clone(), width.saturating_sub(chrome).max(1)));
    }
    if let Some(drawing) = b.drawing(&block.id) {
        let fences = (open.unwrap_or((start, start)), close.unwrap_or((end, end)));
        let source = match (code.first(), code.last()) {
            (Some(first), Some(last)) => (first.0, last.1),
            // No code between the fences: where it would start.
            _ => (fences.1.0, fences.1.0),
        };
        let fenced = (open.is_some(), close.is_some());
        draw(b, block, lang, &drawing, width, (fences, fenced), source);
        return;
    }
    let rendered: Vec<Vec<Cell>> = code
        .iter()
        .map(|&(s, e)| render(b, &text[s..e], s))
        .collect();
    let scroll = b.block_mode(&block.id) == Some(BlockMode::Scroll);
    let longest = rendered
        .iter()
        .map(|cells| cells.iter().map(|c| c.width).sum::<usize>())
        .max()
        .unwrap_or(0);
    // Numbered when the layout width frames the block; the gutter is
    // drawn when it leaves the code a frame's minimum room.
    let numbered = b.numbers_code() && width >= MIN_FRAME;
    let digits = code.len().max(1).to_string().len();
    let gutter = if numbered { digits + 1 } else { 0 };
    // Scrolled, the frame grows to the longest line instead of wrapping
    // it, and to the gutter's room.
    let width = if scroll {
        let least = if numbered {
            (chrome + 2 + gutter).max(MIN_FRAME)
        } else {
            0
        };
        width.max(longest + chrome + gutter).max(least)
    } else {
        width
    };
    let framed = width >= MIN_FRAME;
    // Borders drawn two cells wide that would leave the code under two
    // columns give way to the Ascii ones, which are never wide.
    let (glyphs, chrome) = if framed && width < chrome + 2 {
        (Glyphs::Ascii, 4)
    } else {
        (glyphs, chrome)
    };
    let gutter = if width >= (chrome + 2 + gutter).max(MIN_FRAME) {
        gutter
    } else {
        0
    };
    let room = if framed {
        width - chrome - gutter
    } else {
        width.max(1)
    };
    let room = if scroll { room.max(longest) } else { room };
    let id = block.id.as_str();
    if numbered {
        let frozen_width = if gutter > 0 {
            b.context_width() + side + 1 + gutter
        } else {
            0
        };
        b.code_blocks.push(CodeLayout {
            block: block.id.clone(),
            frozen_width,
        });
    }

    if framed {
        let label = label_of(b, lang);
        let range = open.unwrap_or((start, start));
        frame_line(b, id, width, glyphs, Some(&label), open.is_some(), range);
    }
    // What a row's code is drawn after in its style run: the padding
    // space of an unnumbered frame; the gutter and the frame's borders
    // are runs of their own.
    let lead = if framed && gutter == 0 { " " } else { "" };
    for (n, (&(s, e), cells)) in code.iter().zip(rendered).enumerate() {
        for (i, (cells, from, to)) in rows(wrap(cells, room, lead, b.width_options()), s, e)
            .into_iter()
            .enumerate()
        {
            let side = framed.then(|| {
                let number = (gutter > 0).then(|| {
                    let shown = if i == 0 {
                        (n + 1).to_string()
                    } else {
                        String::new()
                    };
                    format!("{shown:>digits$} ")
                });
                (room, glyphs, number)
            });
            body_line(b, id, (&cells, class), (from, to), side);
        }
    }
    if framed {
        let range = close.unwrap_or((end, end));
        frame_line(b, id, width, glyphs, None, close.is_some(), range);
    }
}

/// The rows of `drawing` in the frame of `block`, which is `width` cells
/// wide or as wide as the drawing needs (see the module documentation,
/// Drawings). `fences` are the source of the frame's borders and whether
/// each has a fence line, `source` is the block's code.
fn draw(
    b: &mut Builder<'_>,
    block: &Block,
    lang: Option<&str>,
    drawing: &TextDrawing,
    width: usize,
    (fences, fenced): ((Span, Span), (bool, bool)),
    source: Span,
) {
    let options = b.width_options();
    let id = block.id.as_str();
    // Measured as it is drawn, a run at a time.
    let cells = |row: &Vec<pathlamp_draw::Run>| -> usize {
        row.iter().map(|run| width_of(&run.text, options)).sum()
    };
    let widths = drawing.rows.iter().map(cells).enumerate();
    let (at, widest) = widths.max_by_key(|&(_, cells)| cells).unwrap_or((0, 0));
    let glyphs = b.glyphs();
    let side = width_of(frame_glyphs(glyphs).vertical, options);
    let width = width.max(widest + 2 * side + 2).max(MIN_FRAME);
    let room = width - 2 * side - 2;
    let vertical = frame_glyphs(glyphs).vertical;

    let label = label_of(b, lang);
    frame_line(b, id, width, glyphs, Some(&label), fenced.0, fences.0);
    let rows = if b.only_heights && !drawing.rows.is_empty() {
        b.rows_left_out
            .push((b.lines.len(), drawing.rows.len() - 1));
        &drawing.rows[at..=at]
    } else {
        &drawing.rows[..]
    };
    for row in rows {
        let mut runs = vec![run(vertical.to_string(), FRAME), run(" ".to_string(), CODE)];
        runs.extend(row.iter().map(|part| {
            let class = match part.role {
                Role::Node => "diagram.node",
                Role::Edge => "diagram.edge",
                Role::Label => "diagram.label",
                Role::Group => "diagram.group",
                Role::Blank => CODE,
            };
            run(part.text.clone(), class)
        }));
        runs.push(run(" ".repeat(room - cells(row) + 1), CODE));
        runs.push(run(vertical.to_string(), FRAME));
        let units = vec![
            Unit::single(0, side + 1, None),
            Unit::single(side + 1, widest, Some(source.0..source.1)),
            Unit::single(side + 1 + widest, room - widest + 1 + side, None),
        ];
        b.line(id, runs, units, source.0, source.1);
    }
    frame_line(b, id, width, glyphs, None, fenced.1, fences.1);
}

/// The graphemes of the label of a block in the language `lang`; none
/// without one.
fn label_of(b: &Builder<'_>, lang: Option<&str>) -> Vec<String> {
    lang.filter(|l| !l.is_empty())
        .map(|l| label_texts(b, &sanitise(l)))
        .unwrap_or_default()
}

/// The code lines of the code block `block` of the document `text`:
/// the byte range of each, without its line ending and without the
/// prefix of its containers (see the module documentation, Content).
/// What a highlighter is given, a line at a time.
pub fn code_lines(text: &str, block: &Block) -> Vec<std::ops::Range<usize>> {
    let (_, _, code) = fenced_lines(text, block, fence_of(block));
    code.into_iter().map(|(s, e)| s..e).collect()
}

/// The fence of a block of code, or of a formula in one.
fn fence_of(block: &Block) -> Option<&str> {
    match &block.kind {
        BlockKind::Code { fence, .. } | BlockKind::Math { fence, .. } => fence.as_deref(),
        _ => None,
    }
}

/// What a line of a code block is, with its byte range: without its line
/// ending and without the prefix of the block's containers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeLine {
    /// The fence the block starts with and what is after it.
    Open(std::ops::Range<usize>),
    /// A line of the code, one of [`code_lines`].
    Code(std::ops::Range<usize>),
    /// The fence the block ends with.
    Close(std::ops::Range<usize>),
}

/// What `line`, the byte range of a line of the document `text` without its
/// line ending, is in the code block `block`, which is on it. The other
/// lines of the block are not looked at.
pub fn code_line(text: &str, block: &Block, line: std::ops::Range<usize>) -> CodeLine {
    let fence = fence_of(block);
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    let to = line.end.min(end);
    if line.start <= start {
        let first = start..to;
        return match fence {
            Some(_) => CodeLine::Open(first),
            None => CodeLine::Code(first),
        };
    }
    let from = strip(text, &container_prefix(text, start), line.start, to);
    if to == end && fence.is_some_and(|fence| closes(&text[from..to], fence)) {
        CodeLine::Close(from..to)
    } else {
        CodeLine::Code(from..to)
    }
}

/// The opening fence, the closing fence and the code lines of `block`,
/// container prefix taken off every line after the first.
fn fenced_lines(
    text: &str,
    block: &Block,
    fence: Option<&str>,
) -> (Option<Span>, Option<Span>, Vec<Span>) {
    let (start, end) = (block.source.start.offset, block.source.end.offset);
    let container = container_prefix(text, start);
    let lines: Vec<Span> = source_lines(text, start, end)
        .into_iter()
        .enumerate()
        .map(|(i, (s, e))| {
            (
                if i == 0 {
                    s
                } else {
                    strip(text, &container, s, e)
                },
                e,
            )
        })
        .collect();
    let (open, close, code) = split_fences(text, &lines, fence);
    (open, close, code.to_vec())
}

/// One step of the prefix a container puts before its lines.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// A quote marker `>`.
    Quote,
    /// This many columns of indentation, list markers included.
    Indent(usize),
}

/// The container prefix on the line the block starts on: the text
/// before the block, as steps to take off the lines that follow (a list
/// marker is indentation on the lines after its own). A byte order mark
/// is no part of it.
fn container_prefix(text: &str, start: usize) -> Vec<Step> {
    let line_start = text[..start]
        .rfind('\n')
        .map_or_else(|| byte_order_mark_len(text).min(start), |i| i + 1);
    let mut steps: Vec<Step> = Vec::new();
    for c in text[line_start..start].chars() {
        match (c, steps.last_mut()) {
            ('>', _) => steps.push(Step::Quote),
            ('\t', Some(Step::Indent(n))) => *n += 4 - *n % 4,
            ('\t', _) => steps.push(Step::Indent(4)),
            (_, Some(Step::Indent(n))) => *n += 1,
            (_, _) => steps.push(Step::Indent(1)),
        }
    }
    steps
}

/// Where the code of the line `text[start..end]` starts, after the
/// container prefix `steps`. A step that is not there (a lazy line, a
/// blank one) ends the prefix: only what is there is taken off.
fn strip(text: &str, steps: &[Step], start: usize, end: usize) -> usize {
    let bytes = text.as_bytes();
    let mut at = start;
    for step in steps {
        match *step {
            Step::Quote => {
                let mut a = at;
                while a < end && bytes[a] == b' ' && a - at < 3 {
                    a += 1;
                }
                if a < end && bytes[a] == b'>' {
                    at = a + 1;
                } else {
                    break;
                }
            }
            Step::Indent(n) => {
                let mut cols = 0;
                while at < end && cols < n {
                    match bytes[at] {
                        b' ' => cols += 1,
                        b'\t' => cols += 4 - cols % 4,
                        _ => break,
                    }
                    at += 1;
                }
            }
        }
    }
    at
}

/// The byte range of each line of `text[start..end]`, without its line
/// ending.
fn source_lines(text: &str, start: usize, end: usize) -> Vec<Span> {
    let mut at = start;
    text[start..end]
        .split_inclusive('\n')
        .map(|line| {
            let s = at;
            at += line.len();
            let body = line.strip_suffix('\n').unwrap_or(line);
            let body = body.strip_suffix('\r').unwrap_or(body);
            (s, s + body.len())
        })
        .collect()
}

/// The opening fence, the closing fence and the code lines between.
fn split_fences<'a>(
    text: &str,
    lines: &'a [Span],
    fence: Option<&str>,
) -> (Option<Span>, Option<Span>, &'a [Span]) {
    let Some(fence) = fence else {
        return (None, None, lines);
    };
    let Some((&open, rest)) = lines.split_first() else {
        return (None, None, lines);
    };
    match rest.split_last() {
        Some((&last, code)) if closes(&text[last.0..last.1], fence) => {
            (Some(open), Some(last), code)
        }
        _ => (Some(open), None, rest),
    }
}

/// Whether `line` is a closing fence for `fence`: a run of the same
/// character, at least as long, after up to three spaces.
fn closes(line: &str, fence: &str) -> bool {
    let Some(c) = fence.chars().next() else {
        return false;
    };
    let line = line.trim_start_matches(' ').trim_end_matches([' ', '\t']);
    // A line of code is known by its first character, however long it is.
    line.chars().all(|x| x == c) && line.chars().count() >= fence.chars().count()
}

/// `s` as cells: sanitised, tabs expanded and widths measured by the
/// builder, as everywhere else. `at` is the document offset of `s`.
fn render(b: &Builder<'_>, s: &str, at: usize) -> Vec<Cell> {
    let mut off = at;
    graphemes(s)
        .zip(b.cells(s))
        .map(|(g, (text, width))| {
            let source = off..off + g.len();
            off += g.len();
            Cell {
                text,
                width,
                source,
                mapped: true,
            }
        })
        .collect()
}

/// The graphemes of a language label as shown, sanitised and with tabs
/// expanded.
fn label_texts(b: &Builder<'_>, s: &str) -> Vec<String> {
    b.cells(s).into_iter().map(|(text, _)| text).collect()
}

/// The cells `text` adds after `last`, the last grapheme of what is
/// drawn before it in its style run: the two are measured as one, as
/// the paragraph wrapper does. And the new last grapheme.
fn added(text: &str, last: &str, width: WidthOptions) -> (usize, String) {
    let joined = format!("{last}{text}");
    let added = width_of(&joined, width).saturating_sub(width_of(last, width));
    (
        added,
        graphemes(&joined).last().unwrap_or_default().to_string(),
    )
}

/// The cells `cell` adds after `last`, the end of what is drawn before
/// it in its style run, which becomes that of the run with the cell.
/// `before` is the text before it in the code line. A cell that joins
/// neither is as wide as where it was collected, and is not measured
/// again.
fn on_row(cell: &Cell, before: &str, last: &mut String, width: WidthOptions) -> usize {
    if joins(last, &cell.text) || (last != before && joins(before, &cell.text)) {
        let (cells, next) = added(&cell.text, last, width);
        *last = next;
        cells
    } else {
        last.clear();
        last.push_str(&cell.text);
        cell.width
    }
}

/// The spaces that add `cells` cells, one at least, at the end of the
/// style run `run`: a space each, and one more when the first joins a
/// prepended mark `run` ends with and adds nothing.
fn padding(run: &str, cells: usize, width: WidthOptions) -> String {
    let lost = joins(run, " ") && added(" ", run, width).0 == 0;
    " ".repeat(cells + usize::from(lost))
}

/// Hard-wrap `cells` into rows of at most `room` columns; a tab
/// wider than the room is split into space cells that fit, any other
/// cell wider than it goes alone on its row. Always at least one row. A cell is as wide as
/// it is after the one before it on its row, or after `lead` at the start
/// of one: a cluster that joined what came before it in the line is
/// another width where a row starts.
fn wrap(cells: Vec<Cell>, room: usize, lead: &str, width: WidthOptions) -> Vec<Vec<Cell>> {
    let mut rows = vec![Vec::new()];
    let mut used = 0;
    let mut last = lead.to_string();
    for cell in cells {
        // A tab's spaces are what it is wide at the start of a row, which
        // is where one wider than the room goes: a space more than it
        // added where its first one joined a prepended mark.
        let pieces = if cell.text.len() > room && cell.text.chars().all(|c| c == ' ') {
            let mut left = cell.text.len();
            let mut pieces = Vec::new();
            while left > 0 {
                let w = left.min(room);
                pieces.push(Cell {
                    text: " ".repeat(w),
                    width: w,
                    source: cell.source.clone(),
                    mapped: cell.mapped && pieces.is_empty(),
                });
                left -= w;
            }
            pieces
        } else {
            vec![cell]
        };
        for mut piece in pieces {
            let before = rows.iter().rev().find_map(|row| row.last());
            let before = before.map_or("", |c: &Cell| c.text.as_str());
            let mut w = on_row(&piece, before, &mut last, width);
            let taken = rows.last().is_some_and(|row| !row.is_empty());
            if taken && w > 0 && used + w > room {
                last.clear();
                last.push_str(lead);
                w = on_row(&piece, before, &mut last, width);
                rows.push(Vec::new());
                used = 0;
            }
            piece.width = w;
            used += w;
            rows.last_mut().expect("there is a row").push(piece);
        }
    }
    rows
}

/// Each row with the source range it shows: from its first cell (the
/// code line's start for the first row) to the next row's first cell
/// (the code line's end for the last).
fn rows(rows: Vec<Vec<Cell>>, s: usize, e: usize) -> Vec<(Vec<Cell>, usize, usize)> {
    let starts: Vec<usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| match r.first() {
            Some(c) if i > 0 => c.source.start,
            _ => s,
        })
        .collect();
    rows.into_iter()
        .enumerate()
        .map(|(i, r)| (r, starts[i], starts.get(i + 1).copied().unwrap_or(e)))
        .collect()
}

fn run(text: String, class: &str) -> Run {
    Run {
        text,
        class: class.to_string(),
        link: None,
        style: None,
    }
}

/// The frame's glyphs: left, right, horizontal, vertical, corners.
struct Frame {
    top_left: &'static str,
    top_right: &'static str,
    bottom_left: &'static str,
    bottom_right: &'static str,
    horizontal: &'static str,
    vertical: &'static str,
}

fn frame_glyphs(glyphs: Glyphs) -> Frame {
    match glyphs {
        Glyphs::Unicode | Glyphs::Basic => Frame {
            top_left: "┌",
            top_right: "┐",
            bottom_left: "└",
            bottom_right: "┘",
            horizontal: "─",
            vertical: "│",
        },
        Glyphs::Ascii => Frame {
            top_left: "+",
            top_right: "+",
            bottom_left: "+",
            bottom_right: "+",
            horizontal: "-",
            vertical: "|",
        },
    }
}

/// Add a unit of `width` cells that is not from the source.
fn unmapped(units: &mut Vec<Unit>, col: &mut usize, width: usize) {
    units.push(Unit::single(*col, width, None));
    *col += width;
}

/// One row of code: `cells` of a class shown from source `span`. Framed, it has the
/// borders and padding around the code, which fills `room` columns, and
/// the gutter's text, if numbered, before the code.
fn body_line(
    b: &mut Builder<'_>,
    id: &str,
    (cells, class): (&[Cell], &str),
    span: Span,
    framed: Option<(usize, Glyphs, Option<String>)>,
) {
    let used: usize = cells.iter().map(|c| c.width).sum();
    let mut code: String = cells.iter().map(|c| c.text.as_str()).collect();
    let mut units = Vec::new();
    let mut runs = Vec::new();
    let mut col = 0;
    let edge = framed.as_ref().map_or(0, |&(_, glyphs, _)| {
        width_of(frame_glyphs(glyphs).vertical, b.width_options())
    });
    let side = framed.map(|(room, glyphs, number)| (room, frame_glyphs(glyphs).vertical, number));
    if let Some((_, v, number)) = &side {
        runs.push(run(v.to_string(), FRAME));
        unmapped(&mut units, &mut col, edge);
        unmapped(&mut units, &mut col, 1);
        // The padding is code; the gutter after it is not.
        match number {
            Some(number) => {
                runs.push(run(" ".to_string(), class));
                runs.push(run(number.clone(), GUTTER));
                unmapped(&mut units, &mut col, number.len());
            }
            None => code.insert(0, ' '),
        }
    }
    for c in cells {
        units.push(Unit::single(
            col,
            c.width,
            c.mapped.then(|| c.source.clone()),
        ));
        col += c.width;
    }
    match side {
        Some((room, v, _)) => {
            let fill = room.saturating_sub(used) + 1;
            code.push_str(&padding(&code, fill, b.width_options()));
            runs.push(run(code, class));
            unmapped(&mut units, &mut col, fill);
            runs.push(run(v.to_string(), FRAME));
            unmapped(&mut units, &mut col, edge);
        }
        None if !code.is_empty() => runs.push(run(code, class)),
        None => {}
    }
    b.line(id, runs, units, span.0, span.1);
}

/// The style run of a label, its graphemes `texts`, with a cell of space
/// on each side and cut to `room` cells, and its width as drawn. None
/// when no grapheme of it fits.
fn label_run(texts: &[String], room: usize, width: WidthOptions) -> Option<(String, usize)> {
    let mut shown = String::from(" ");
    let mut used = 1;
    let mut last = shown.clone();
    for text in texts {
        let (w, next) = added(text, &last, width);
        if used + w + 1 > room {
            break;
        }
        shown.push_str(text);
        used += w;
        last = next;
    }
    if shown.len() == 1 {
        return None;
    }
    shown.push_str(&padding(&shown, 1, width));
    Some((shown, used + 1))
}

/// A border line of the frame: the top with the `label`'s graphemes, or,
/// without one, the bottom. Its one unit maps to the start of the fence
/// line in `range` when `fenced`, and to nothing otherwise.
///
/// Ported from `emit_code_block` in markless 0.9.29
/// (`src/document/parser.rs`), https://github.com/jvanderberg/markless,
/// under the MIT licence:
///
/// > Copyright (c) 2026 Josh V
/// >
/// > Permission is hereby granted, free of charge, to any person
/// > obtaining a copy of this software and associated documentation
/// > files (the "Software"), to deal in the Software without
/// > restriction, including without limitation the rights to use, copy,
/// > modify, merge, publish, distribute, sublicense, and/or sell copies
/// > of the Software, and to permit persons to whom the Software is
/// > furnished to do so, subject to the following conditions:
/// >
/// > The above copyright notice and this permission notice shall be
/// > included in all copies or substantial portions of the Software.
/// >
/// > THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
/// > EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
/// > MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
/// > NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS
/// > BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN
/// > ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
/// > CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
/// > SOFTWARE.
///
/// Kept: the shape (`┌ lang ───┐`, `└───┘`, a label between spaces).
/// **Corrected, not ported faithfully:** markless sizes the frame to
/// the longest code line plus three columns of padding and clips longer
/// lines, taking the raw terminal width; this frame is exactly `width`
/// columns at every width, and long lines wrap inside it. Also new: a
/// label too long for the border is cut, the ASCII glyph set, and the
/// source mapping.
fn frame_line(
    b: &mut Builder<'_>,
    id: &str,
    width: usize,
    glyphs: Glyphs,
    label: Option<&[String]>,
    fenced: bool,
    span: Span,
) {
    let g = frame_glyphs(glyphs);
    let (left, right) = match label {
        Some(_) => (g.top_left, g.top_right),
        None => (g.bottom_left, g.bottom_right),
    };
    let options = b.width_options();
    let room = width - width_of(left, options) - width_of(right, options);
    let runs = match label.and_then(|texts| label_run(texts, room, options)) {
        None => {
            let fill = fill(g.horizontal, room, options);
            vec![run(format!("{left}{fill}{right}"), FRAME)]
        }
        Some((shown, label_width)) => {
            let fill = fill(g.horizontal, room - label_width, options);
            vec![
                run(left.to_string(), FRAME),
                run(shown, LANG),
                run(format!("{fill}{right}"), FRAME),
            ]
        }
    };
    let unit = Unit::single(0, width, fenced.then_some(span.0..span.1));
    b.line(id, runs, vec![unit], span.0, span.1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pathlamp_text::AmbiguousWidth;
    use proptest::prelude::*;

    /// A cell of `text` that adds `width` cells where it was collected.
    fn cell(text: &str, width: usize) -> Cell {
        Cell {
            text: text.to_string(),
            width,
            source: 0..1,
            mapped: true,
        }
    }

    fn texts(rows: &[Vec<Cell>]) -> Vec<Vec<&str>> {
        rows.iter()
            .map(|row| row.iter().map(|c| c.text.as_str()).collect())
            .collect()
    }

    /// Two prepended marks and the first space of the tab after them are
    /// one cluster of two cells, so the tab's three spaces add two there.
    /// They are three at the start of the next row, wider than it.
    #[test]
    fn a_tab_that_joined_is_split_by_its_width_at_the_start_of_a_row() {
        let cells = vec![cell("\u{600}\u{600}", 2), cell("   ", 2)];
        let rows = wrap(cells, 2, " ", WidthOptions::default());
        assert_eq!(
            texts(&rows),
            [vec!["\u{600}\u{600}"], vec!["  "], vec![" "]]
        );
        let mapped: Vec<bool> = rows.iter().map(|r| r[0].mapped).collect();
        assert_eq!(mapped, [true, true, false]);
    }

    /// `texts` as the cells of a code line: each as wide as it is after
    /// the ones before it, as the builder collects them.
    fn collected(texts: &[String], width: WidthOptions) -> Vec<Cell> {
        let mut last = String::new();
        texts
            .iter()
            .map(|text| {
                let (cells, next) = added(text, &last, width);
                last = next;
                cell(text, cells)
            })
            .collect()
    }

    /// What [`wrap`] gives, every cell measured joined: the text and
    /// width of each, by row.
    fn joined_wrap(
        cells: Vec<Cell>,
        room: usize,
        lead: &str,
        width: WidthOptions,
    ) -> Vec<Vec<(String, usize)>> {
        let mut rows: Vec<Vec<(String, usize)>> = vec![Vec::new()];
        let mut used = 0;
        let mut last = lead.to_string();
        for cell in cells {
            let mut pieces = vec![cell.text];
            if pieces[0].len() > room && pieces[0].chars().all(|c| c == ' ') {
                let left = pieces[0].len();
                pieces = (0..left)
                    .step_by(room)
                    .map(|at| " ".repeat(room.min(left - at)))
                    .collect();
            }
            for text in pieces {
                let taken = rows.last().is_some_and(|row| !row.is_empty());
                let (mut w, mut next) = added(&text, &last, width);
                if taken && w > 0 && used + w > room {
                    rows.push(Vec::new());
                    used = 0;
                    (w, next) = added(&text, lead, width);
                }
                used += w;
                last = next;
                rows.last_mut().expect("there is a row").push((text, w));
            }
        }
        rows
    }

    /// A piece of a code line as shown: what joins and what does not, and
    /// a tab's spaces.
    fn shown_piece() -> impl Strategy<Value = String> {
        prop_oneof![
            3 => "[a-c ]",
            1 => (1..9usize).prop_map(|n| " ".repeat(n)),
            3 => prop::sample::select(vec![
                "\u{301}", "\u{9cb}", "\u{600}", "\u{1933}", "\u{11d93}", "\u{200d}",
                "👨", "👨\u{200d}👩", "🇸", "🇸🇪", "\u{1100}", "\u{1161}",
                "\u{11a8}", "\u{4e2d}", "①",
            ])
            .prop_map(str::to_string),
        ]
    }

    proptest! {
        /// Cells that cannot join are not measured again, and the rows
        /// are those of measuring every cell joined.
        #[test]
        fn rows_are_those_of_every_cell_measured_joined(
            pieces in prop::collection::vec(shown_piece(), 0..24),
            graphemes_of_the_line in any::<bool>(),
            room in 1..12usize,
            lead in prop::sample::select(vec!["", " "]),
            wide in any::<bool>(),
        ) {
            let mut width = WidthOptions::default();
            if wide {
                width.ambiguous = AmbiguousWidth::Wide;
            }
            // The graphemes of one text, or pieces that may join: what
            // is shown for a tab or a control joins what follows it.
            let texts: Vec<String> = if graphemes_of_the_line {
                graphemes(&pieces.concat()).map(str::to_string).collect()
            } else {
                pieces
            };
            let cells = collected(&texts, width);
            let expected = joined_wrap(cells.clone(), room, lead, width);
            let rows: Vec<Vec<(String, usize)>> = wrap(cells, room, lead, width)
                .into_iter()
                .map(|row| row.into_iter().map(|c| (c.text, c.width)).collect())
                .collect();
            prop_assert_eq!(rows, expected);
        }
    }

    #[test]
    fn padding_is_a_space_a_cell_but_for_one_that_joins_without_adding() {
        let width = WidthOptions::default();
        for (run, cells, spaces) in [
            (" ab", 3, 3),
            (" ", 3, 3),
            ("", 1, 1),
            // One prepended mark and a space are a cluster of two cells.
            (" \u{600}", 1, 1),
            // Two are two cells, with the space after them or without.
            (" \u{600}\u{600}", 1, 2),
            (" \u{600}\u{600}", 3, 4),
        ] {
            let padding = padding(run, cells, width);
            assert_eq!(padding, " ".repeat(spaces), "{run:?}, {cells}");
            let drawn = width_of(&format!("{run}{padding}"), width);
            assert_eq!(drawn, width_of(run, width) + cells, "{run:?}, {cells}");
        }
    }

    /// Spacing marks take a cell less after the space before the label,
    /// and prepended marks may take the space after it: the width is that
    /// of the run as drawn, with a cell of space at its end, and the label
    /// is cut by it.
    #[test]
    fn a_label_is_cut_and_counted_by_the_cells_it_is_drawn_with() {
        let width = WidthOptions::default();
        let marks = ["\u{9cb}\u{9cb}".to_string()];
        let prepended = ["\u{600}\u{600}".to_string()];
        let plain = ["a".to_string(), "b".to_string()];
        for (texts, room, expected) in [
            (&plain[..], 4, Some((" ab ", 4))),
            (&plain, 3, Some((" a ", 3))),
            (&plain, 2, None),
            (&marks, 3, Some((" \u{9cb}\u{9cb} ", 3))),
            (&marks, 2, None),
            (&prepended, 4, Some((" \u{600}\u{600}  ", 4))),
            (&prepended, 3, None),
        ] {
            let shown = label_run(texts, room, width);
            let expected = expected.map(|(text, cells)| (text.to_string(), cells));
            assert_eq!(shown, expected, "room {room}");
        }
    }
}
