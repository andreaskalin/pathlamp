//! Markdown to document model: block structure.
//!
//! [`parse`] turns markdown text into a [`Document`] of kind `markdown`
//! whose blocks are the typed, source-ranged structure of the file:
//! `heading`, `paragraph`, `list`, `item`, `quote`, `alert`, `code`,
//! `table`, `rule`, `html` and `footnote`. Spans are left empty (the
//! inlines story fills them). This crate is pure: it does no I/O.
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
//!
//! # Nesting cap
//!
//! The model is a recursive tree (ids, serialisation and drop all
//! recurse), so pathological nesting must not reach it. Blocks nested
//! deeper than [`MAX_DEPTH`] levels keep their own block but lose their
//! children. The walk itself is iterative.

use codeless_model::INITIAL_REVISION;
use codeless_model::{AlertKind, Alignment, Block, BlockKind, Document, DocumentKind};
use codeless_text::{Pos, PosSpec, Range, TextStore};
use comrak::nodes::{AlertType, NodeValue, TableAlignment};
use comrak::{Arena, Node, Options};

/// Blocks at this depth (top level is 0) keep their own block but their
/// children are dropped.
pub const MAX_DEPTH: usize = 100;

/// Parse markdown into a document of kind `markdown`. Block and link ids
/// are assigned by [`Document::new`]. The store's decoded text is parsed,
/// so invalid UTF-8 has already become U+FFFD.
pub fn parse(path: impl Into<String>, text: TextStore) -> Document {
    let path = path.into();
    let blocks = blocks(&text);
    Document::new(
        path.clone(),
        DocumentKind::Markdown,
        path,
        INITIAL_REVISION,
        text,
        blocks,
    )
}

fn options() -> Options<'static> {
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

fn blocks(text: &TextStore) -> Vec<Block> {
    let input = text.text().replace('\0', " ");
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, &input, &options());
    let ctx = Ctx { text };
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
    top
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

struct Ctx<'t> {
    text: &'t TextStore,
}

impl Ctx<'_> {
    /// The block for `node`, or `None` for a node that is not a block of
    /// the model (inline nodes, front matter, and so on).
    fn block(&self, node: Node<'_>, parent: Range) -> Option<Block> {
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
            },
            NodeValue::ThematicBreak => BlockKind::Rule,
            NodeValue::HtmlBlock(_) => BlockKind::Html,
            NodeValue::FootnoteDefinition(_) => BlockKind::Footnote,
            _ => return None,
        };
        let sp = ast.sourcepos;
        let range = self.range(
            (sp.start.line, sp.start.column),
            (sp.end.line, sp.end.column),
            parent,
            !matches!(kind, BlockKind::Code { .. } | BlockKind::Html),
        );
        Some(Block::new(kind, range))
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

    fn range(
        &self,
        start: (usize, usize),
        end: (usize, usize),
        parent: Range,
        markers: bool,
    ) -> Range {
        let s = self.text.text();
        // The end is inclusive: the last byte of the last character.
        let mut a = self.offset(start.0, start.1);
        let mut b = self.offset(end.0, 1) + end.1;
        b = b.min(s.len());
        while !s.is_char_boundary(a) {
            a -= 1;
        }
        while !s.is_char_boundary(b) {
            b += 1;
        }
        a = a.max(parent.start.offset).min(parent.end.offset);
        b = b.max(a).min(parent.end.offset);
        b = trim_end(s, a, b, markers);
        Range {
            start: self.pos(a),
            end: self.pos(b),
        }
    }

    fn pos(&self, offset: usize) -> Pos {
        self.text
            .offset_to_pos(offset)
            .expect("offset is a character boundary inside the text")
    }
}

/// Move `end` back over trailing line terminators and whitespace-only
/// lines, never past `start`. With `markers`, a line holding only
/// whitespace and `>` quote markers counts as blank too (comrak ends a
/// list inside a quote on the quote's empty `>` line); code and html
/// blocks keep such lines, as they are content there.
fn trim_end(s: &str, start: usize, mut end: usize, markers: bool) -> usize {
    loop {
        let body = s[start..end].trim_end_matches(['\n', '\r']);
        end = start + body.len();
        let line_start = s[start..end]
            .rfind(['\n', '\r'])
            .map_or(start, |i| start + i + 1);
        let blank = |c: char| c.is_whitespace() || (markers && c == '>');
        if line_start > start && s[line_start..end].chars().all(blank) {
            end = line_start;
        } else {
            return end;
        }
    }
}
