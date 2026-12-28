//! Block structure: walks comrak's tree into model blocks with source
//! ranges. See the crate docs for the range rules and repairs.

use std::borrow::Cow;
use std::cell::Cell;

use comrak::nodes::{AlertType, LineColumn, NodeTaskItem, NodeValue, Sourcepos, TableAlignment};
use comrak::{Arena, Node};
use pathlamp_model::{AlertKind, Alignment, Block, BlockKind, Span};
use pathlamp_text::{Pos, PosSpec, Range, TextStore, WidthOptions, byte_order_mark_len, width_of};

use crate::formulas::{self, Formulas, Leaves, TaskIndents};
use crate::stand_ins::StandIns;
use crate::{MAX_DEPTH, labels, limit, options};

/// What [`blocks`] found: the block tree and the front matter range.
pub(crate) struct Parsed {
    pub(crate) blocks: Vec<Block>,
    pub(crate) front_matter: Option<Range>,
}

pub(crate) fn blocks(text: &TextStore) -> Parsed {
    let mut ctx = Ctx::new(text);
    let mut input = ctx.read.to_string();
    let front_matter = front_matter(&input).inspect(|matter| {
        // comrak would drop or shift positions after front matter, and
        // picks a later closing line when line endings are mixed. Blank it
        // out instead, byte for byte, so every position stays the store's.
        let blank: String = input[matter.clone()]
            .chars()
            .map(|c| match c {
                '\n' | '\r' => c.to_string(),
                c => " ".repeat(c.len_utf8()),
            })
            .collect();
        input.replace_range(matter.clone(), &blank);
    });
    crate::forced::check(text.text());
    let parsed = |ctx: &Ctx<'_>, blocks| Parsed {
        blocks,
        front_matter: front_matter.clone().map(|matter| Range {
            start: ctx.pos(matter.start),
            end: ctx.pos(matter.end),
        }),
    };
    let from = front_matter.as_ref().map_or(0, |matter| matter.end);
    let marks = limit::past(&input, from);
    if !marks.is_empty() {
        if limit::hide(&input, &marks, &mut ctx.stand_ins).is_none() {
            let blocks = vec![ctx.as_code(from)];
            return parsed(&ctx, blocks);
        }
        ctx.stand_ins.put_in(&mut input, &marks);
        ctx.stand_ins.put_in(ctx.read.to_mut(), &marks);
    }
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, &input, &options());
    if input.contains('$') {
        ctx.formulas = Formulas::find(&ctx, &input, root);
    }
    let read = ctx.read.clone();
    for _ in 0..MOST_DRAWN {
        if ctx.formulas.all.is_empty() {
            break;
        }
        let mut drawn = formulas::draw(&input, &ctx.formulas.all);
        ctx.stand_ins.put_in(&mut drawn, &marks);
        let arena = Arena::new();
        let root = comrak::parse_document(&arena, &drawn, &options());
        ctx.read = drawn.into();
        let leaves = Leaves::below(root);
        let blocks = tree(&ctx, root);
        if !ctx.formulas.drop_lost(&leaves, &blocks) {
            return parsed(&ctx, blocks);
        }
    }
    ctx.formulas = Formulas::default();
    ctx.read = read;
    let blocks = tree(&ctx, root);
    parsed(&ctx, blocks)
}

/// How often a text is parsed with its formulas drawn, until none is lost.
const MOST_DRAWN: usize = 2;

/// The blocks below `root`.
fn tree(ctx: &Ctx<'_>, root: Node<'_>) -> Vec<Block> {
    let whole = Range {
        start: ctx.pos(0),
        end: ctx.pos(ctx.text.text().len()),
    };

    let mut top: Vec<Block> = Vec::new();
    // Open containers: the block being built and its next unvisited child.
    let mut stack: Vec<(Block, Option<Node<'_>>)> = Vec::new();
    let mut root_cursor = root.first_child();
    loop {
        let cursor = match stack.last_mut() {
            Some((_, cursor)) => cursor,
            None => &mut root_cursor,
        };
        if let Some(node) = cursor.take() {
            *cursor = node.next_sibling();
            let parent = stack.last().map_or(whole, |(b, _)| b.source);
            let Some(block) = ctx.block(node, parent) else {
                continue;
            };
            if is_container(node) && stack.len() < MAX_DEPTH {
                stack.push((block, node.first_child()));
            } else {
                push_child(&mut stack, &mut top, block);
            }
        } else if let Some((block, _)) = stack.pop() {
            push_child(&mut stack, &mut top, block);
        } else {
            break;
        }
    }
    top
}

/// The front matter of `s`: a first line of exactly `---`, after a byte
/// order mark if there is one, up to the first later line of exactly `---`,
/// without its line terminator. `None` if `s` has no closed front matter.
fn front_matter(s: &str) -> Option<std::ops::Range<usize>> {
    let start = byte_order_mark_len(s);
    let mut lines = s[start..].split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end_matches(['\n', '\r']) != "---" || !first.ends_with('\n') {
        return None;
    }
    let mut at = start + first.len();
    for line in lines {
        if line
            .strip_suffix('\n')
            .unwrap_or(line)
            .trim_end_matches('\r')
            == "---"
        {
            return Some(start..at + 3);
        }
        at += line.len();
    }
    None
}

fn push_child(stack: &mut [(Block, Option<Node<'_>>)], top: &mut Vec<Block>, block: Block) {
    match stack.last_mut() {
        Some((parent, _)) => parent.children.push(block),
        None => top.push(block),
    }
}

fn is_container(node: Node<'_>) -> bool {
    matches!(
        node.data.borrow().value,
        NodeValue::BlockQuote
            | NodeValue::Alert(_)
            | NodeValue::List(_)
            | NodeValue::Item(_)
            | NodeValue::TaskItem(_)
            | NodeValue::FootnoteDefinition(_)
    )
}

/// `leaves`, what is written in a formula, as the spans of its block.
fn in_math_block(leaves: Vec<Span>) -> Vec<Span> {
    let classed = |leaf: Span| leaf.with_class("math.block");
    leaves.into_iter().map(classed).collect()
}

fn is_definition(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::LinkReferenceDefinition(_))
}

/// Where the link definitions start that are the first lines of `node`, a
/// paragraph or a setext heading: comrak puts them before it.
fn first_definition(node: Node<'_>) -> Option<LineColumn> {
    let ast = node.data();
    match &ast.value {
        NodeValue::Paragraph => {}
        NodeValue::Heading(heading) if heading.setext => {}
        _ => return None,
    }
    let mut first = None;
    let mut line = ast.sourcepos.start.line;
    for before in node.preceding_siblings().skip(1) {
        let at = before.data().sourcepos;
        if !is_definition(before) || at.end.line + 1 != line {
            break;
        }
        first = Some(at.start);
        line = at.start.line;
    }
    first
}

/// Number of columns of a table `node`.
fn widths_len(node: Node<'_>) -> usize {
    match &node.data.borrow().value {
        NodeValue::Table(t) => t.alignments.len(),
        _ => 0,
    }
}

/// The most cells without text at the ends of a table's rows, for each byte
/// of the table, that its rows are filled up with. A header of very many
/// columns over very many rows `|x` is a small file that misses their
/// product. An ordinary table is far below: with ten columns, all its rows
/// may be `|x`.
const FILLED_PER_BYTE: usize = 8;

/// The cells of the table row `node` up to the last with content; at least
/// one, so that no row is without cells.
fn written_cells(node: Node<'_>) -> usize {
    node.children()
        .enumerate()
        .filter(|(_, cell)| cell.first_child().is_some())
        .last()
        .map_or(1, |(i, _)| i + 1)
}

/// The unwrapped display width of the widest cell per column.
fn natural_widths(rows: &[Vec<Vec<Span>>], columns: usize) -> Vec<usize> {
    let mut widths = vec![0; columns];
    for row in rows {
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(width_of(&plain_text(cell), WidthOptions::default()));
        }
    }
    widths
}

fn plain_text(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| {
            if s.children.is_empty() {
                s.text.clone()
            } else {
                plain_text(&s.children)
            }
        })
        .collect()
}

/// A character that can stand for each `\\|` of `s`, a pipe after an even
/// number of backslashes, or `None` if `s` has no such pipe.
///
/// GitHub's parser takes a pipe right after any backslash for a part of its
/// table cell, and comrak ends the cell there if the backslash is escaped
/// itself: cells that are too many for the table then hide the rest of the
/// row. So comrak gets another character for it, as long as the `\\|` and
/// punctuation as well, which makes no difference outside a table. It is one
/// that `s` does not have, not as an entity either; a text with all of them
/// is left as it is.
fn stand_in(s: &str) -> Option<char> {
    if !s.contains(r"\\|") {
        return None;
    }
    let s = s.to_ascii_lowercase();
    // Marks of old manuscripts.
    ('\u{2e00}'..='\u{2e2e}').find(|&mark| {
        let code = u32::from(mark);
        let written = [mark.to_string(), format!("{code:x}"), code.to_string()];
        written.iter().all(|mark| !s.contains(mark))
    })
}

/// `s` with `paired` for the last two backslashes and the pipe wherever an
/// even number of backslashes is before a pipe.
fn stand_for_pairs(s: &str, paired: char) -> String {
    let mut out = String::with_capacity(s.len());
    for part in s.split_inclusive('|') {
        let before = part.strip_suffix('|').unwrap_or(part);
        let backslashes = before.len() - before.trim_end_matches('\\').len();
        if before.len() < part.len() && backslashes > 0 && backslashes % 2 == 0 {
            out.push_str(&before[..before.len() - 2]);
            out.push(paired);
        } else {
            out.push_str(part);
        }
    }
    out
}

pub(crate) struct Ctx<'t> {
    pub(crate) text: &'t TextStore,
    /// The text as comrak reads it, byte for byte: a NUL is a space, a
    /// `\\|` is `paired`, and some labels and marks have `stand_ins`.
    pub(crate) read: Cow<'t, str>,
    /// What stands for a `\\|` in `read` (see [`stand_in`]).
    pub(crate) paired: Option<char>,
    /// What stands in `read` for white space in the labels of footnotes, and
    /// for the marks past a limit.
    pub(crate) stand_ins: StandIns,
    /// The formulas within text, in order; `read` has their images.
    pub(crate) formulas: Formulas,
    pub(crate) task_indents: TaskIndents,
    /// The last position given: the next is counted on from there.
    known: Cell<Pos>,
}

impl<'t> Ctx<'t> {
    pub(crate) fn new(text: &'t TextStore) -> Self {
        let mut read = Cow::from(text.text());
        if read.contains('\0') {
            read = read.replace('\0', " ").into();
        }
        let mut stand_ins = StandIns::default();
        if let Some(labelled) = labels::read(&read) {
            (read, stand_ins) = (labelled.0.into(), labelled.1);
        }
        let paired = stand_in(&read);
        if let Some(paired) = paired {
            read = stand_for_pairs(&read, paired).into();
        }
        Ctx {
            text,
            read,
            paired,
            stand_ins,
            formulas: Formulas::default(),
            task_indents: TaskIndents::default(),
            known: Cell::new(Pos {
                offset: 0,
                line: 1,
                col: 1,
            }),
        }
    }

    /// The text from the byte `from` on as one block of code, which has all that
    /// is written: for one that comrak cannot be given, as it has every
    /// character that could stand for a mark.
    fn as_code(&self, from: usize) -> Block {
        let text = self.text.text();
        let from = from.max(byte_order_mark_len(text));
        let written = &text[from..];
        let start = from + written.len() - written.trim_start_matches(['\n', '\r']).len();
        let source = Range {
            start: self.pos(start),
            end: self.pos(text.trim_end().len()),
        };
        let kind = BlockKind::Code {
            lang: None,
            fence: None,
        };
        Block::new(kind, source)
    }

    /// `text`, which comrak has read the escapes in, with what a `\\|` is.
    pub(crate) fn unescaped(&self, text: &str) -> String {
        self.put_back(text, r"\|")
    }

    /// `text`, which comrak has as it is written, with each `\\|` again.
    pub(crate) fn written(&self, text: &str) -> String {
        self.put_back(text, r"\\|")
    }

    fn put_back(&self, text: &str, pair: &str) -> String {
        self.stand_ins.put_back(match self.paired {
            Some(paired) => text.replace(paired, pair),
            None => text.to_string(),
        })
    }

    /// Make a task of `item` if its text starts with the marker of a task after
    /// link definitions, and take the marker off the text. comrak does so
    /// itself unless something is before the text, and the definitions it
    /// leaves in the tree for us are.
    fn task_after_definitions(&self, item: Node<'_>) {
        let is_item = matches!(item.data().value, NodeValue::Item(_));
        if !is_item || !item.first_child().is_some_and(is_definition) {
            return;
        }
        let Some(paragraph) = item.children().find(|&child| !is_definition(child)) else {
            return;
        };
        let is_paragraph = matches!(paragraph.data().value, NodeValue::Paragraph);
        let Some(first) = paragraph.first_child().filter(|_| is_paragraph) else {
            return;
        };
        let start = paragraph.data().sourcepos.start;
        let written = &self.read.as_bytes()[self.offset(start.line, start.column)..];
        let ends_line = first.next_sibling().is_none_or(|next| {
            let next = &next.data().value;
            matches!(next, NodeValue::SoftBreak | NodeValue::LineBreak)
        });
        let mut ast = first.data_mut();
        let NodeValue::Text(text) = &mut ast.value else {
            return;
        };
        // Neither an escape nor an entity makes a marker: it is as written.
        let Some((marker, rest)) = ["[ ]", "[x]", "[X]"].into_iter().find_map(|marker| {
            let rest = text.strip_prefix(marker)?;
            written
                .starts_with(marker.as_bytes())
                .then_some((marker, rest))
        }) else {
            return;
        };
        let rest = match rest.strip_prefix([' ', '\t']) {
            Some(rest) => rest,
            None if rest.is_empty() && ends_line => rest,
            None => return,
        };
        let len = text.len() - rest.len();
        *text = rest.to_string().into();
        let empty = text.is_empty();
        ast.sourcepos.start.column += len;
        drop(ast);
        paragraph.data_mut().sourcepos.start.column += len;
        if empty {
            first.detach();
        }
        if paragraph.first_child().is_none() {
            paragraph.detach();
        }
        let symbol = (marker != "[ ]").then_some('x');
        item.data_mut().value = NodeValue::TaskItem(NodeTaskItem::new(symbol));
    }

    /// Where the block `node` ends. comrak ends an unclosed fence with its last
    /// line that is not blank, but the empty `>` lines of a quote after that
    /// are lines of the code too.
    fn end(&self, node: Node<'_>) -> LineColumn {
        let ast = node.data();
        let Sourcepos { start, end } = ast.sourcepos;
        let NodeValue::CodeBlock(code) = &ast.value else {
            return end;
        };
        if !code.fenced || code.closed {
            return end;
        }
        let last = start.line + code.literal.matches('\n').count();
        // The literal lacks a last line with no ending. The fence runs on to
        // the end of what is around it, but a list item ends with its text.
        let around = node.parent().map_or(0, |p| p.data().sourcepos.end.line);
        let text = |line| self.text.line_text(line).unwrap_or("");
        (end.line + 1..=last.max(around))
            .rev()
            .find(|&line| !text(line).trim().is_empty())
            .map_or(end, |line| (line, text(line).len()).into())
    }

    /// The block for `node`, or `None` for a node that is not a block of
    /// the model (inline nodes, front matter, and so on).
    fn block(&self, node: Node<'_>, parent: Range) -> Option<Block> {
        self.task_after_definitions(node);
        let ast = node.data.borrow();
        let kind = match &ast.value {
            NodeValue::Heading(h) => BlockKind::Heading { level: h.level },
            NodeValue::Paragraph => BlockKind::Paragraph,
            NodeValue::List(l) => BlockKind::List {
                ordered: l.list_type == comrak::nodes::ListType::Ordered,
                start: (l.list_type == comrak::nodes::ListType::Ordered).then_some(l.start as u64),
                tight: l.tight,
            },
            NodeValue::Item(_) => BlockKind::Item { task: None },
            NodeValue::TaskItem(t) => BlockKind::Item {
                task: Some(t.symbol.is_some()),
            },
            NodeValue::BlockQuote => BlockKind::Quote,
            NodeValue::Alert(a) => BlockKind::Alert {
                alert: match a.alert_type {
                    AlertType::Note => AlertKind::Note,
                    AlertType::Tip => AlertKind::Tip,
                    AlertType::Important => AlertKind::Important,
                    AlertType::Warning => AlertKind::Warning,
                    AlertType::Caution => AlertKind::Caution,
                    // The list can grow; these five are what GitHub has.
                    _ => AlertKind::Note,
                },
            },
            NodeValue::CodeBlock(c) => {
                let info = self.unescaped(&c.info);
                let lang = info.split_whitespace().next().filter(|_| c.fenced);
                let fence = c
                    .fenced
                    .then(|| char::from(c.fence_char).to_string().repeat(c.fence_length));
                if lang == Some("math") {
                    let tex = c.literal.strip_suffix('\n').unwrap_or(&c.literal);
                    BlockKind::Math {
                        tex: self.written(tex),
                        fence,
                    }
                } else {
                    BlockKind::Code {
                        lang: lang.map(str::to_string),
                        fence,
                    }
                }
            }
            NodeValue::Table(t) => BlockKind::Table {
                alignments: t
                    .alignments
                    .iter()
                    .map(|a| match a {
                        TableAlignment::None => Alignment::None,
                        TableAlignment::Left => Alignment::Left,
                        TableAlignment::Center => Alignment::Center,
                        TableAlignment::Right => Alignment::Right,
                    })
                    .collect(),
                widths: Vec::new(),
            },
            NodeValue::ThematicBreak(_) => BlockKind::Rule,
            NodeValue::HtmlBlock(_) => BlockKind::Html,
            NodeValue::FootnoteDefinition(f) => BlockKind::Footnote {
                label: self.written(&f.name),
            },
            _ => return None,
        };
        let sp = ast.sourcepos;
        let start = first_definition(node).unwrap_or(sp.start);
        let range = self.range((start, self.end(node)).into(), parent);
        let inline = matches!(kind, BlockKind::Paragraph | BlockKind::Heading { .. });
        drop(ast);
        let mut block = Block::new(kind, range);
        if inline {
            let text = self.offset(sp.start.line, sp.start.column);
            let text = text.clamp(range.start.offset, range.end.offset);
            let within = Range {
                start: self.pos(text),
                end: range.end,
            };
            block.spans = self.level(node, within, 0);
            self.make_formula(&mut block);
        }
        if let BlockKind::Math { fence: Some(_), .. } = &block.kind {
            let written = range.start.offset..range.end.offset;
            block.spans = in_math_block(formulas::of_fence(self, node, written));
        }
        if let BlockKind::Table { widths, .. } = &mut block.kind {
            block.rows = self.rows(node, range.end.offset - range.start.offset);
            *widths = natural_widths(&block.rows, widths_len(node));
        }
        Some(block)
    }

    /// Make a formula of `block` if it is a paragraph of nothing but a `$$…$$`.
    fn make_formula(&self, block: &mut Block) {
        let [span] = &mut block.spans[..] else {
            return;
        };
        let is_display = self.text.text()[span.source.start.offset..].starts_with("$$");
        if block.kind != BlockKind::Paragraph || span.source != block.source || !is_display {
            return;
        }
        if let Some(tex) = span.tex.take() {
            block.spans = in_math_block(std::mem::take(&mut span.children));
            block.kind = BlockKind::Math { tex, fence: None };
        }
    }

    /// The rows of a table `node` of `bytes` bytes: header first, each cell
    /// the inline spans of its content. A cell has no block of its own; its
    /// spans lie between its first source byte (just after the pipe) and the
    /// start of the next cell, or the end of the row. comrak fills every row
    /// up to the table's columns, and so are they here, unless that takes
    /// more than [`FILLED_PER_BYTE`].
    fn rows(&self, node: Node<'_>, bytes: usize) -> Vec<Vec<Vec<Span>>> {
        let columns = widths_len(node);
        let written: Vec<usize> = node.children().skip(1).map(written_cells).collect();
        let missing: usize = written
            .iter()
            .map(|cells| columns.saturating_sub(*cells))
            .sum();
        let fill = missing <= FILLED_PER_BYTE * bytes;
        let body = written
            .into_iter()
            .map(|cells| if fill { columns } else { cells });
        node.children()
            .zip([columns].into_iter().chain(body))
            .map(|(row, cells)| self.row(row, cells))
            .collect()
    }

    /// The first `cells` cells of the row `node`.
    fn row(&self, node: Node<'_>, cells: usize) -> Vec<Vec<Span>> {
        let place = |node: Node<'_>| self.offsets(node.data().sourcepos);
        let (_, row_end) = place(node);
        node.children()
            .take(cells)
            .map(|cell| {
                let start = place(cell).0;
                let end = cell.next_sibling().map_or(row_end, |next| place(next).0);
                let within = Range {
                    start: self.pos(start),
                    end: self.pos(end.max(start)),
                };
                self.level(cell, within, 0)
            })
            .collect()
    }

    /// Byte offset of 1-based `line`, `col` (clamped into the text).
    fn offset(&self, line: usize, col: usize) -> usize {
        let len = self.text.text().len();
        let line = line.clamp(1, self.text.line_count());
        let start = self
            .text
            .resolve(&PosSpec::at_line_col(line, 1))
            .map_or(len, |p| p.offset);
        (start + col.saturating_sub(1)).min(len)
    }

    /// Byte offsets `[start, end)` of comrak's 1-based lines and columns, the
    /// end being inclusive. Both are clamped into the text and moved out to
    /// the bounds of a character, and the end into its own line, so no place
    /// comrak gives can be one that is not in the text.
    pub(crate) fn offsets(&self, Sourcepos { start, end }: Sourcepos) -> (usize, usize) {
        let s = self.text.text();
        let mut a = self.offset(start.line, start.column);
        // The end is inclusive: the last byte of the last character.
        let next_line = self.line_start(end.line + 1).unwrap_or(s.len());
        let mut b = (self.offset(end.line, 1) + end.column).min(next_line);
        while !s.is_char_boundary(a) {
            a -= 1;
        }
        while !s.is_char_boundary(b) {
            b += 1;
        }
        (a, b)
    }

    /// The range of `at` within `parent`.
    fn range(&self, at: Sourcepos, parent: Range) -> Range {
        let (a, b) = self.offsets(at);
        let a = a.max(parent.start.offset).min(parent.end.offset);
        let b = b.max(a).min(parent.end.offset);
        Range {
            start: self.pos(a),
            end: self.pos(b),
        }
    }

    /// The position of `offset`, a character boundary inside the text.
    ///
    /// The store counts a column from the start of its line. The positions
    /// asked for lie close together, so on the line of the last one the
    /// column is counted from there, on or back.
    pub(crate) fn pos(&self, offset: usize) -> Pos {
        let known = self.known.get();
        let on_its_line = self
            .line_start(known.line)
            .is_some_and(|start| start <= offset)
            && self
                .line_start(known.line + 1)
                .is_none_or(|next| offset < next);
        let pos = if on_its_line {
            let s = self.text.text();
            let col = if offset >= known.offset {
                known.col + s[known.offset..offset].chars().count()
            } else {
                known.col - s[offset..known.offset].chars().count()
            };
            Pos {
                offset,
                line: known.line,
                col,
            }
        } else {
            self.text
                .offset_to_pos(offset)
                .expect("offset is a character boundary inside the text")
        };
        self.known.set(pos);
        pos
    }

    /// The first byte of 1-based `line`, or `None` past the last line.
    fn line_start(&self, line: usize) -> Option<usize> {
        let start = self.text.resolve(&PosSpec::at_line_col(line, 1));
        start.ok().map(|p| p.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The sources of the paragraphs right before a table in `s`.
    fn before_tables(s: &str) -> Vec<&str> {
        fn find<'s>(s: &'s str, blocks: &[Block], out: &mut Vec<&'s str>) {
            for pair in blocks.windows(2) {
                if let (BlockKind::Paragraph, BlockKind::Table { .. }) =
                    (&pair[0].kind, &pair[1].kind)
                {
                    out.push(&s[pair[0].source.start.offset..pair[0].source.end.offset]);
                }
            }
            blocks.iter().for_each(|b| find(s, &b.children, out));
        }
        let mut out = Vec::new();
        let parsed = blocks(&TextStore::from_bytes(s.as_bytes()));
        find(s, &parsed.blocks, &mut out);
        out
    }

    #[test]
    fn a_paragraph_ends_on_the_line_above_the_table_only_if_it_reaches_it() {
        let table = "  | h |\r\n  |---|\r\n";
        let above = |lines: &str| format!("{lines}{table}");
        // The end is moved to the start, a task's before its marker.
        assert_eq!(before_tables(&above("- a\r\nb\r\n")), ["a\r\nb"]);
        assert_eq!(before_tables(&above("- [ ] a\r\nb\r\n")), ["a\r\nb"]);
        // One byte that ends where it starts, with a blank line under it.
        assert_eq!(before_tables(&above("- a\r\n\r\n")), ["a"]);
        assert_eq!(before_tables(&above("- [ ] a\r\n\r\n")), ["a"]);
    }

    #[test]
    fn code_in_an_item_has_all_its_lines_whatever_ends_them() {
        for end in ["\n", "\r\n", "\r"] {
            for (md, code) in [
                ("- a\n\n      c\n\n      d\n\nx", "c\n\n      d"),
                ("- a\n\n  ```\n  c\n\n  d\n\nx", "```\n  c\n\n  d"),
            ] {
                let (md, code) = (md.replace('\n', end), code.replace('\n', end));
                let parsed = blocks(&TextStore::from_bytes(md.as_bytes()));
                let list = &parsed.blocks[0];
                let last = &list.children[0].children[1];
                let source = &md[last.source.start.offset..last.source.end.offset];
                assert_eq!(source, code, "{md:?}");
                assert_eq!(list.source.end, last.source.end, "{md:?}");
            }
        }
    }

    #[test]
    fn a_pipe_behind_the_indent_of_a_lazy_header_leads_the_row() {
        let md = "> a\n    | h *b* | i\n> --|--\n> *c* | d\n";
        let parsed = blocks(&TextStore::from_bytes(md.as_bytes()));
        let table = &parsed.blocks[0].children[1];
        let sources = |cell: &Vec<Span>| -> Vec<&str> {
            cell.iter()
                .map(|s| &md[s.source.start.offset..s.source.end.offset])
                .collect()
        };
        let header: Vec<_> = table.rows[0].iter().map(sources).collect();
        assert_eq!(header, [vec!["h ", "*b*"], vec!["i"]]);
        let body: Vec<_> = table.rows[1].iter().map(sources).collect();
        assert_eq!(body, [["*c*"], ["d"]]);
    }

    /// Nothing is left to stand for a mark.
    #[test]
    fn a_text_with_every_stand_in_is_one_block_of_code_with_all_of_it() {
        let is_other = |b: &u8| !b.is_ascii_alphanumeric() && !b"\n\r".contains(b);
        let all: String = (1..=127).filter(is_other).map(char::from).collect();
        for start in ["", "\u{feff}", "---\nt: v\n---\n"] {
            let code = format!("{}a{all}b\n\n# c", ">".repeat(17));
            let md = format!("{start}{code}\n\n");
            let parsed = blocks(&TextStore::from_bytes(md.as_bytes()));
            let [block] = &parsed.blocks[..] else {
                panic!("{} blocks", parsed.blocks.len());
            };
            let kind = BlockKind::Code {
                lang: None,
                fence: None,
            };
            assert_eq!(block.kind, kind);
            let source = block.source.start.offset..block.source.end.offset;
            assert_eq!(md[source], code);
            assert_eq!(parsed.front_matter.is_some(), start.starts_with('-'));
        }
    }

    /// The character boundary at or before `at`, taken into the text.
    fn boundary(s: &str, at: usize) -> usize {
        (0..=at % (s.len() + 1))
            .rev()
            .find(|&i| s.is_char_boundary(i))
            .unwrap()
    }

    proptest! {
        #[test]
        fn a_position_is_the_one_the_store_gives_whatever_came_before(
            s in "[a日\n\r]{0,30}",
            offsets in prop::collection::vec(any::<usize>(), 1..20),
        ) {
            let store = TextStore::from_bytes(s.as_bytes());
            let ctx = Ctx::new(&store);
            for at in offsets {
                let at = boundary(&s, at);
                prop_assert_eq!(ctx.pos(at), store.offset_to_pos(at).unwrap());
            }
        }
    }
}
