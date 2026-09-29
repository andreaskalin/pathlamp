//! Block structure: walks comrak's tree into model blocks with source
//! ranges. See the crate docs for the range rules and repairs.

use codeless_model::{AlertKind, Alignment, Block, BlockKind};
use codeless_text::{Pos, PosSpec, Range, TextStore};
use comrak::nodes::{AlertType, NodeValue, TableAlignment};
use comrak::{Arena, Node};

use crate::{MAX_DEPTH, options};

pub(crate) fn blocks(text: &TextStore) -> Vec<Block> {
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

pub(crate) struct Ctx<'t> {
    pub(crate) text: &'t TextStore,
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
            if matches!(kind, BlockKind::Code { .. } | BlockKind::Html) {
                0
            } else {
                quote_depth(node)
            },
        );
        let inline = matches!(kind, BlockKind::Paragraph | BlockKind::Heading { .. });
        drop(ast);
        let mut block = Block::new(kind, range);
        if inline {
            block.spans = self.spans(node, range);
        }
        Some(block)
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
    /// and on a character boundary; nothing else is repaired.
    pub(crate) fn offsets(&self, start: (usize, usize), end: (usize, usize)) -> (usize, usize) {
        let s = self.text.text();
        let mut a = self.offset(start.0, start.1);
        // The end is inclusive: the last byte of the last character.
        let mut b = (self.offset(end.0, 1) + end.1).min(s.len());
        while !s.is_char_boundary(a) {
            a -= 1;
        }
        while !s.is_char_boundary(b) {
            b += 1;
        }
        (a, b)
    }

    fn range(
        &self,
        start: (usize, usize),
        end: (usize, usize),
        parent: Range,
        markers: usize,
    ) -> Range {
        let s = self.text.text();
        let (mut a, mut b) = self.offsets(start, end);
        a = a.max(parent.start.offset).min(parent.end.offset);
        b = b.max(a).min(parent.end.offset);
        b = trim_end(s, a, b, markers);
        Range {
            start: self.pos(a),
            end: self.pos(b),
        }
    }

    pub(crate) fn pos(&self, offset: usize) -> Pos {
        self.text
            .offset_to_pos(offset)
            .expect("offset is a character boundary inside the text")
    }
}

/// Move `end` back over trailing line terminators and whitespace-only
/// lines, never past `start`. A line holding only whitespace and at most
/// `markers` `>` characters counts as blank too: they are the markers of
/// the enclosing quotes (comrak ends a list inside a quote on the quote's
/// empty `>` line). Code and html blocks pass 0, as such lines are
/// content there; a `>` beyond the enclosing quotes is text and stays.
fn trim_end(s: &str, start: usize, mut end: usize, markers: usize) -> usize {
    loop {
        let body = s[start..end].trim_end_matches(['\n', '\r']);
        end = start + body.len();
        let line_start = s[start..end]
            .rfind(['\n', '\r'])
            .map_or(start, |i| start + i + 1);
        let line = &s[line_start..end];
        let blank = line.chars().all(|c| c.is_whitespace() || c == '>')
            && line.matches('>').count() <= markers;
        if line_start > start && blank {
            end = line_start;
        } else {
            return end;
        }
    }
}
