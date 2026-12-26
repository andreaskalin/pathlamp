//! Block structure: walks comrak's tree into model blocks with source
//! ranges. See the crate docs for the range rules and repairs.

use std::borrow::Cow;
use std::cell::Cell;

use comrak::nodes::{AlertType, LineColumn, NodeTaskItem, NodeValue, Sourcepos, TableAlignment};
use comrak::{Arena, Node};
use pathlamp_model::{AlertKind, Alignment, Block, BlockKind, Span};
use pathlamp_text::{Pos, PosSpec, Range, TextStore, WidthOptions, byte_order_mark_len, width_of};

use crate::{MAX_DEPTH, options};

/// What [`blocks`] found: the block tree and the front matter range.
pub(crate) struct Parsed {
    pub(crate) blocks: Vec<Block>,
    pub(crate) front_matter: Option<Range>,
}

pub(crate) fn blocks(text: &TextStore) -> Parsed {
    let ctx = Ctx::new(text);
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
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, &input, &options());
    ctx.end_blocks(root);
    let whole = Range {
        start: text.offset_to_pos(0).expect("0 is a boundary"),
        end: text
            .offset_to_pos(text.text().len())
            .expect("end is a boundary"),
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
        } else if let Some((mut block, _)) = stack.pop() {
            fit_list_to_items(&mut block);
            push_child(&mut stack, &mut top, block);
        } else {
            break;
        }
    }
    Parsed {
        blocks: top,
        front_matter: front_matter.map(|matter| Range {
            start: ctx.pos(matter.start),
            end: ctx.pos(matter.end),
        }),
    }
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

/// comrak's end for a list can run into the next list (`* a` followed by
/// `- b`); a list covers exactly its items.
fn fit_list_to_items(block: &mut Block) {
    if let (BlockKind::List { .. }, Some(first), Some(last)) =
        (&block.kind, block.children.first(), block.children.last())
    {
        block.source = Range {
            start: first.source.start,
            end: last.source.end,
        };
    }
}

fn push_child(stack: &mut [(Block, Option<Node<'_>>)], top: &mut Vec<Block>, block: Block) {
    match stack.last_mut() {
        Some((parent, _)) => parent.children.push(block),
        None => top.push(block),
    }
}

/// No span with text has an empty range, and siblings are in order.
pub(crate) fn sound(spans: &[Span]) -> bool {
    let mut prev = 0;
    spans.iter().all(|s| {
        let (a, e) = (s.source.start.offset, s.source.end.offset);
        let ok = a >= prev && (s.text.is_empty() || a < e) && sound(&s.children);
        prev = e;
        ok
    })
}

/// How many quotes (or alerts) enclose `node`: the most `>` markers a
/// line of its source can carry that are not content.
fn quote_depth(node: Node<'_>) -> usize {
    node.ancestors()
        .skip(1)
        .filter(|n| {
            matches!(
                n.data.borrow().value,
                NodeValue::BlockQuote | NodeValue::Alert(_)
            )
        })
        .count()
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

/// Whether `node`, which a table follows, is a paragraph whose last line is
/// `above`, the one above the table: comrak made both of one paragraph.
/// Otherwise a blank line is between them.
fn reaches_line(node: Node<'_>, above: usize) -> bool {
    let ast = node.data();
    let (start, end) = (ast.sourcepos.start, ast.sourcepos.end);
    // comrak moved the end to the start, which a task's marker moves on
    // later, unless the text is one byte and does end there.
    let moved = (end.line, end.column) <= (start.line, start.column);
    let one_byte = || {
        node.first_child().is_some_and(|only| {
            let is_byte = matches!(&only.data().value, NodeValue::Text(t) if t.len() == 1);
            is_byte && only.next_sibling().is_none()
        })
    };
    matches!(ast.value, NodeValue::Paragraph) && (end.line == above || moved && !one_byte())
}

/// Let `node`, and the blocks that end with it, end no earlier than `end`.
fn reach(node: Node<'_>, end: LineColumn) {
    let mut last = node;
    loop {
        let mut ast = last.data_mut();
        ast.sourcepos.end = ast.sourcepos.end.max(end);
        drop(ast);
        match last.parent() {
            Some(around) if last.next_sibling().is_none() => last = around,
            _ => return,
        }
    }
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

/// How many line endings `s` has: LF, CRLF or CR, as comrak ends lines.
fn line_endings(s: &str) -> usize {
    s.matches(['\n', '\r']).count() - s.matches("\r\n").count()
}

/// Number of columns of a table `node`.
fn widths_len(node: Node<'_>) -> usize {
    match &node.data.borrow().value {
        NodeValue::Table(t) => t.alignments.len(),
        _ => 0,
    }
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

pub(crate) struct Ctx<'t> {
    pub(crate) text: &'t TextStore,
    /// The text as comrak reads it, byte for byte: a NUL is a space.
    pub(crate) read: Cow<'t, str>,
    /// The last position given: the next is counted on from there.
    known: Cell<Pos>,
}

impl<'t> Ctx<'t> {
    pub(crate) fn new(text: &'t TextStore) -> Self {
        let read = if text.text().contains('\0') {
            text.text().replace('\0', " ").into()
        } else {
            text.text().into()
        };
        Ctx {
            text,
            read,
            known: Cell::new(Pos {
                offset: 0,
                line: 1,
                col: 1,
            }),
        }
    }

    /// Put right the end of every block that comrak ends too early, and of
    /// the blocks that end with it.
    fn end_blocks(&self, root: Node<'_>) {
        for node in root.descendants() {
            if matches!(node.data().value, NodeValue::Table(_)) {
                self.end_paragraph_above(node);
            }
            if let Some(end) = self.true_end(node) {
                reach(node, end);
            }
        }
    }

    /// Where `node` ends at least, when it is of a kind whose end comrak can
    /// get wrong:
    ///
    /// * It ends a table without counting what the blocks around it take
    ///   off the start of its last line, and a rule likewise.
    /// * When a blank line ends the list item or footnote around it, it
    ///   takes the start of an unclosed fence or of indented code for the
    ///   end. The `literal` is right, so the last line is found from the
    ///   lines of that. Indented code ends at its last non-blank character.
    fn true_end(&self, node: Node<'_>) -> Option<LineColumn> {
        let ast = node.data();
        let at = ast.sourcepos;
        match &ast.value {
            NodeValue::Table(_) => Some(self.last_column(at.end.line)),
            NodeValue::ThematicBreak(_) => Some(self.last_column(at.start.line)),
            NodeValue::CodeBlock(code) if !code.fenced => {
                let line = at.start.line + line_endings(code.literal.trim_end());
                let text = self.text.line_text(line).unwrap_or("");
                Some((line, text.trim_end().len()).into())
            }
            NodeValue::CodeBlock(code) if !code.closed => {
                let text = code.literal.trim_end();
                // The literal starts on the line after the fence.
                let lines = if text.is_empty() {
                    0
                } else {
                    1 + line_endings(text)
                };
                Some(self.last_column(at.start.line + lines))
            }
            _ => None,
        }
    }

    /// When the last line above the header of `table` ends in CRLF, comrak
    /// counts none of its bytes; when it is a lazy line of a list item
    /// besides, the end is then moved to the paragraph's start.
    fn end_paragraph_above(&self, table: Node<'_>) {
        let above = table.data().sourcepos.start.line.saturating_sub(1);
        if let Some(paragraph) = table.previous_sibling()
            && reaches_line(paragraph, above)
        {
            paragraph.data_mut().sourcepos.end = self.last_column(above);
        }
    }

    /// The place of the last byte of `line`.
    fn last_column(&self, line: usize) -> LineColumn {
        (line, self.text.line_text(line).map_or(0, str::len)).into()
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
                let lang = c.info.split_whitespace().next().map(str::to_string);
                BlockKind::Code {
                    lang: if c.fenced { lang } else { None },
                    fence: c
                        .fenced
                        .then(|| char::from(c.fence_char).to_string().repeat(c.fence_length)),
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
                label: f.name.clone(),
            },
            _ => return None,
        };
        let sp = ast.sourcepos;
        let start = first_definition(node).unwrap_or(sp.start);
        let range = self.range(
            (start.line, start.column),
            (sp.end.line, sp.end.column),
            parent,
            if matches!(
                kind,
                BlockKind::Code { .. } | BlockKind::Html | BlockKind::Paragraph
            ) {
                0
            } else {
                quote_depth(node)
            },
            self.content_end(node),
        );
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
        }
        if let BlockKind::Table { widths, .. } = &mut block.kind {
            block.rows = self.rows(node);
            *widths = natural_widths(&block.rows, widths_len(node));
        }
        Some(block)
    }

    /// The rows of a table `node`: header first, each cell the inline spans
    /// of its content. A cell has no block of its own; its spans lie between
    /// its first source byte (just after the pipe) and the start of the next
    /// cell, or the end of the row.
    fn rows(&self, node: Node<'_>) -> Vec<Vec<Vec<Span>>> {
        node.children().map(|row| self.row(row)).collect()
    }

    fn row(&self, node: Node<'_>) -> Vec<Vec<Span>> {
        let place = |node: Node<'_>| {
            let Sourcepos { start, end } = node.data().sourcepos;
            self.offsets((start.line, start.column), (end.line, end.column))
        };
        let (_, row_end) = place(node);
        node.children()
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

    /// Byte offsets `[start, end)` of comrak's 1-based `(line, column)`
    /// positions, the end being inclusive. Both are clamped into the text
    /// and on a character boundary, and the end into its own line: comrak
    /// counts columns after tabs and list indents in expanded columns, so a
    /// block's end can name a column past the end of the line it ends on.
    pub(crate) fn offsets(&self, start: (usize, usize), end: (usize, usize)) -> (usize, usize) {
        self.on_characters(self.bytes(start, end))
    }

    /// As [`Ctx::offsets`], the byte offsets as they are, which can lie
    /// inside a character.
    pub(crate) fn bytes(&self, start: (usize, usize), end: (usize, usize)) -> (usize, usize) {
        let a = self.offset(start.0, start.1);
        // The end is inclusive: the last byte of the last character.
        let end_line = end.0.clamp(1, self.text.line_count());
        let line_end = self.offset(end_line, 1) + self.text.line_text(end_line).map_or(0, str::len);
        let b = (self.offset(end.0, 1) + end.1).min(line_end.max(self.offset(end.0, 1)));
        (a, b)
    }

    /// `(a, b)` with a place inside a character moved out of the range: `a`
    /// back to the start of its character, `b` on to its end.
    pub(crate) fn on_characters(&self, (mut a, mut b): (usize, usize)) -> (usize, usize) {
        let s = self.text.text();
        while !s.is_char_boundary(a) {
            a -= 1;
        }
        while !s.is_char_boundary(b) {
            b += 1;
        }
        (a, b)
    }

    /// The end of the last leaf under `node`, or 0 for a leaf: what a
    /// container's own end can never be trimmed back past. A `>` line that a
    /// leaf (a lazy paragraph line) reaches is its text, not a marker.
    ///
    /// A paragraph is asked itself, as its inline nodes can be reported on
    /// too early a line (see `crate::inlines`).
    fn content_end(&self, node: Node<'_>) -> usize {
        let whole = |node: Node<'_>| matches!(node.data().value, NodeValue::Paragraph);
        let mut leaf = node;
        while !whole(leaf)
            && let Some(last) = leaf.last_child()
        {
            leaf = last;
        }
        if leaf.same_node(node) && !whole(node) {
            return 0;
        }
        let sp = leaf.data.borrow().sourcepos;
        self.offsets(
            (sp.start.line, sp.start.column),
            (sp.end.line, sp.end.column),
        )
        .1
    }

    fn range(
        &self,
        start: (usize, usize),
        end: (usize, usize),
        parent: Range,
        markers: usize,
        floor: usize,
    ) -> Range {
        let s = self.text.text();
        let (mut a, mut b) = self.offsets(start, end);
        a = a.max(parent.start.offset).min(parent.end.offset);
        b = b.max(a).min(parent.end.offset);
        b = trim_end(s, a, b, markers, floor);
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

    /// The start and the end, before its terminator, of the line `offset`
    /// is on. Any line ending byte ends a line here, so between the two
    /// of a CRLF is an empty one.
    pub(crate) fn line_around(&self, offset: usize) -> (usize, usize) {
        let (mut line, mut past) = (1, self.text.line_count() + 1);
        while past - line > 1 {
            let middle = line + (past - line) / 2;
            if self.line_start(middle).is_some_and(|start| start <= offset) {
                line = middle;
            } else {
                past = middle;
            }
        }
        let start = self.line_start(line).unwrap_or(0);
        let end = start + self.text.line_text(line).map_or(0, str::len);
        // Past the line's end is inside its CRLF, or the empty line after
        // the last line ending.
        if offset > end {
            (offset, offset)
        } else {
            (start, end)
        }
    }
}

/// Move `end` back over trailing line terminators and whitespace-only
/// lines, never past `start`. A line holding only whitespace and at most
/// `markers` `>` characters counts as blank too: they are the markers of
/// the enclosing quotes (comrak ends a list inside a quote on the quote's
/// empty `>` line). Code and html blocks pass 0, as such lines are
/// content there; a `>` beyond the enclosing quotes is text and stays. A
/// paragraph passes 0 too: its last line is text. `floor` is the end of the
/// last leaf under a container: no line that leaf reaches is trimmed.
fn trim_end(s: &str, start: usize, mut end: usize, markers: usize, floor: usize) -> usize {
    loop {
        let body = s[start..end].trim_end_matches(['\n', '\r']);
        end = start + body.len();
        let line_start = s[start..end]
            .rfind(['\n', '\r'])
            .map_or(start, |i| start + i + 1);
        let line = &s[line_start..end];
        let blank = line.chars().all(|c| c.is_whitespace() || c == '>')
            && line.matches('>').count() <= markers;
        if line_start > start && line_start >= floor && blank {
            end = line_start;
        } else {
            return end;
        }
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
    fn a_pipe_behind_the_indent_of_a_lazy_header_ends_an_empty_cell() {
        // comrak keeps the indent of a lazy line and reads it as a cell.
        let md = "> a\n    | h *b*\n> --|--\n> *c* | d\n";
        let parsed = blocks(&TextStore::from_bytes(md.as_bytes()));
        let table = &parsed.blocks[0].children[1];
        let sources = |cell: &Vec<Span>| -> Vec<&str> {
            cell.iter()
                .map(|s| &md[s.source.start.offset..s.source.end.offset])
                .collect()
        };
        let header: Vec<_> = table.rows[0].iter().map(sources).collect();
        assert_eq!(header, [vec![], vec!["h ", "*b*"]]);
        let body: Vec<_> = table.rows[1].iter().map(sources).collect();
        assert_eq!(body, [["*c*"], ["d"]]);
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

        #[test]
        fn the_line_around_an_offset_reaches_to_the_nearest_line_endings(
            s in "[a日\n\r]{0,30}",
            at in any::<usize>(),
        ) {
            let store = TextStore::from_bytes(s.as_bytes());
            let at = boundary(&s, at);
            let start = s[..at].rfind(['\n', '\r']).map_or(0, |i| i + 1);
            let end = s[at..].find(['\n', '\r']).map_or(s.len(), |i| at + i);
            prop_assert_eq!(Ctx::new(&store).line_around(at), (start, end));
        }
    }
}
