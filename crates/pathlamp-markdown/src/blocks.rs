//! Block structure: walks comrak's tree into model blocks with source
//! ranges. See the crate docs for the range rules and repairs.

use std::borrow::Cow;
use std::cell::{Cell, OnceCell};

use comrak::nodes::{AlertType, LineColumn, NodeValue, TableAlignment};
use comrak::{Arena, Node};
use pathlamp_model::{AlertKind, Alignment, Block, BlockKind, Span, SpanKind};
use pathlamp_text::{Pos, PosSpec, Range, TextStore, WidthOptions, byte_order_mark_len, width_of};

use crate::limit::{self, Delimiter, Found, StandIns, Written};
use crate::prefix::{Container, prefix};
use crate::{MAX_DEPTH, options};

/// What [`blocks`] found: the block tree and the front matter range.
pub(crate) struct Parsed {
    pub(crate) blocks: Vec<Block>,
    pub(crate) front_matter: Option<Range>,
}

pub(crate) fn blocks(text: &TextStore) -> Parsed {
    blocks_within(text, limit::MISSING_CELLS)
}

/// The blocks of `text`, whose tables may miss `most_missing` cells.
pub(crate) fn blocks_within(text: &TextStore, most_missing: usize) -> Parsed {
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
    let from = front_matter.as_ref().map_or(0, |matter| matter.end);
    let front_matter = front_matter.map(|matter| Range {
        start: ctx.pos(matter.start),
        end: ctx.pos(matter.end),
    });
    let found = limit::find(&input, from, most_missing);
    if !found.is_empty() {
        let Some(stand_ins) = StandIns::new(&input, &found) else {
            return Parsed {
                blocks: ctx.as_code(from),
                front_matter,
            };
        };
        input = ctx.hide(&input, found, stand_ins);
    }
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, &input, &options());
    ctx.end_tables(root);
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
        front_matter,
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

/// A cell of a table row in the source.
struct CellBounds {
    /// Just after the pipe before it, or the start of the row's text.
    start: usize,
    /// The pipe after it, or the end of the row.
    end: usize,
    /// Whether a pipe is before it.
    led: bool,
}

/// The cells of the table row whose text is `text`, split on its unescaped
/// pipes. A pipe at the end makes no empty cell, nor does one at the start,
/// unless comrak read an indent before it (`indented`).
fn cell_bounds(s: &str, text: std::ops::Range<usize>, indented: bool) -> Vec<CellBounds> {
    let bytes = &s.as_bytes()[text.clone()];
    let mut cells = Vec::new();
    let mut start = text.start;
    let mut led = false;
    let mut i = 0;
    if bytes.first() == Some(&b'|') && !indented {
        (start, led, i) = (start + 1, true, 1);
    }
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if bytes.get(i + 1) == Some(&b'|') => i += 1,
            b'|' => {
                let end = text.start + i;
                cells.push(CellBounds { start, end, led });
                (start, led) = (end + 1, true);
            }
            _ => {}
        }
        i += 1;
    }
    if !s[start..text.end].trim().is_empty() {
        let end = text.end;
        cells.push(CellBounds { start, end, led });
    }
    cells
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

/// Number of columns of a table `node`.
fn widths_len(node: Node<'_>) -> usize {
    match &node.data.borrow().value {
        NodeValue::Table(t) => t.alignments.len(),
        _ => 0,
    }
}

/// The lines of the table `node`, `None` for another node. They are counted
/// from its last one: below link definitions with a line of `---` under them,
/// comrak starts a table on too early a line.
fn table_lines(node: Node<'_>) -> Option<std::ops::Range<usize>> {
    let ast = node.data();
    if !matches!(ast.value, NodeValue::Table(_)) {
        return None;
    }
    // Besides the rows there is the line under the header.
    let last = ast.sourcepos.end.line;
    Some(last.checked_sub(node.children().count())?..last + 1)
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

/// A row of a table in the source.
struct Row {
    line: usize,
    /// The first byte of the line.
    first: usize,
    cells: Vec<CellBounds>,
    /// The end of the line, before its terminator.
    end: usize,
    /// How many columns further on than comrak has them its cells are.
    shift: isize,
}

/// Where a table cell is in the source, for the places of its spans.
#[derive(Clone, Copy)]
pub(crate) struct CellPlace {
    /// Its first byte.
    pub(crate) start: usize,
    /// How many columns further on than comrak has them its nodes are.
    pub(crate) shift: isize,
}

/// A place in the text as a signed number: no text is as long as `isize`.
fn signed(at: usize) -> isize {
    isize::try_from(at).unwrap_or(isize::MAX)
}

pub(crate) struct Ctx<'t> {
    pub(crate) text: &'t TextStore,
    /// The text as comrak reads it, byte for byte: a NUL is a space, and
    /// the `stand_ins` are in it.
    pub(crate) read: Cow<'t, str>,
    /// What stands for the bytes that are hidden from comrak, if any are.
    pub(crate) stand_ins: Option<StandIns>,
    /// The tables that are shown as they are written, in their order.
    written: Vec<Written>,
    /// The last position given: the next is counted on from there.
    known: Cell<Pos>,
    /// The escaped pipes of the text, found once for all table cells (see
    /// [`Ctx::unescape_pipes`]).
    pipes: OnceCell<Vec<EscapedPipe>>,
}

/// A `\|` in the text that comrak reduces to `|` in a cell.
struct EscapedPipe {
    at: usize,
    /// Its place in the text with every `\|` before it reduced to `|`.
    reduced: usize,
}

impl<'t> Ctx<'t> {
    pub(crate) fn new(text: &'t TextStore) -> Self {
        Ctx {
            text,
            read: limit::readable(text.text()),
            stand_ins: None,
            written: Vec::new(),
            known: Cell::new(Pos {
                offset: 0,
                line: 1,
                col: 1,
            }),
            pipes: OnceCell::new(),
        }
    }

    /// `input` as comrak is to read it for what is `found` in it; [`Ctx::read`]
    /// is made so too.
    pub(crate) fn hide(&mut self, input: &str, found: Found, stand_ins: StandIns) -> String {
        let marks = || found.marks.iter().copied();
        let mut input = stand_ins.put_in(input, marks());
        let mut read = stand_ins.put_in(&self.read, marks());
        if !found.delimiters.is_empty() {
            self.find_written(&input, &found.delimiters);
            let narrow = |text| limit::narrow(text, &found.delimiters, &self.written, &stand_ins);
            (input, read) = (narrow(&input), narrow(&read));
        }
        self.read = read.into();
        self.stand_ins = Some(stand_ins);
        input
    }

    /// Finds which of `rows`, rows as under the header of a table in `input`,
    /// comrak makes a table of. The lines of the others are text.
    fn find_written(&mut self, input: &str, rows: &[Delimiter]) {
        let arena = Arena::new();
        let draft = limit::draft(input, rows);
        let root = comrak::parse_document(&arena, &draft, &options());
        for node in root.descendants() {
            let Some(lines) = table_lines(node) else {
                continue;
            };
            let (start, end) = self.line_bytes(lines.start + 1);
            let next = rows.partition_point(|row| row.own.start < start);
            let Some(row) = rows.get(next).filter(|row| row.own.start < end) else {
                continue;
            };
            let line = self.read_line(lines.start);
            let prefix = prefix(line, lines.start, &self.around(node));
            let text = " ".repeat(prefix.spaces) + &line[prefix.len..];
            if row.cells > 1 && limit::cells(&text) == row.cells {
                let first = self.line_bytes(lines.start).0;
                self.written.push(Written {
                    header: first + prefix.len..first + line.len(),
                    delimiter: row.own.clone(),
                });
            }
        }
    }

    /// The table `node` as a paragraph of its lines as they are written, if
    /// it is one of those. Nothing in them is markup, and the line endings
    /// are hard breaks, so that the rows are not joined.
    fn written_table(&self, node: Node<'_>) -> Option<Block> {
        let lines = table_lines(node)?;
        let (start, end) = self.line_bytes(lines.start + 1);
        let next = self
            .written
            .partition_point(|table| table.delimiter.start < start);
        self.written
            .get(next)
            .filter(|table| table.delimiter.start < end)?;
        let around = self.around(node);
        let mut spans = Vec::new();
        for line in lines.clone() {
            let read = self.read_line(line);
            let prefix = prefix(read, line, &around);
            let (first, next) = self.line_bytes(line);
            let end = first + read.len();
            let start = (first + prefix.len + prefix.indent).min(end);
            let (start, end) = self.on_characters((start, end));
            let raw = self.text.text()[start..end].trim_end_matches([' ', '\t']);
            let range = |start, end| Range {
                start: self.pos(start),
                end: self.pos(end),
            };
            let text = range(start, start + raw.len());
            spans.push(Span::new(SpanKind::Text, text, limit::readable(raw)));
            if line + 1 < lines.end {
                spans.push(Span::line_break(range(end, next), true));
            }
        }
        let source = Range {
            start: spans.first()?.source.start,
            end: spans.last()?.source.end,
        };
        let mut block = Block::new(BlockKind::Paragraph, source);
        block.spans = spans;
        Some(block)
    }

    /// The text from the byte `from` on, a front matter's end or 0, as one
    /// block of code.
    fn as_code(&self, from: usize) -> Vec<Block> {
        let s = self.text.text();
        let start = if from == 0 {
            byte_order_mark_len(s)
        } else {
            s.len() - s[from..].trim_start_matches(['\n', '\r']).len()
        };
        let range = Range {
            start: self.pos(start),
            end: self.pos(trim_end(s, start, s.len(), 0, 0)),
        };
        let kind = BlockKind::Code {
            lang: None,
            fence: None,
        };
        vec![Block::new(kind, range)]
    }

    /// Put right the end of every table, and of the paragraph that comrak
    /// made of the lines above its header.
    fn end_tables(&self, root: Node<'_>) {
        for table in root.descendants() {
            if matches!(table.data().value, NodeValue::Table(_)) {
                self.end_paragraph_above(table);
                self.end_table(table);
            }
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

    /// comrak ends a table without counting what the blocks around it take
    /// off the start of its last line, and those that end with it can end
    /// there too, or on its header.
    fn end_table(&self, table: Node<'_>) {
        let end = self.last_column(table.data().sourcepos.end.line);
        table.data_mut().sourcepos.end = end;
        let mut last = table;
        while last.next_sibling().is_none()
            && let Some(around) = last.parent()
        {
            let mut ast = around.data_mut();
            ast.sourcepos.end = ast.sourcepos.end.max(end);
            last = around;
        }
    }

    /// The place of the last byte of `line`.
    fn last_column(&self, line: usize) -> LineColumn {
        (line, self.text.line_text(line).map_or(0, str::len)).into()
    }

    /// The block for `node`, or `None` for a node that is not a block of
    /// the model (inline nodes, front matter, and so on).
    fn block(&self, node: Node<'_>, parent: Range) -> Option<Block> {
        if !self.written.is_empty()
            && let Some(block) = self.written_table(node)
        {
            return Some(block);
        }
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
                widths: Vec::new(),
            },
            NodeValue::ThematicBreak => BlockKind::Rule,
            NodeValue::HtmlBlock(_) => BlockKind::Html,
            NodeValue::FootnoteDefinition(f) => BlockKind::Footnote {
                label: f.name.clone(),
            },
            _ => return None,
        };
        let sp = ast.sourcepos;
        let range = self.range(
            (sp.start.line, sp.start.column),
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
            self.code_reach(node),
        );
        let inline = matches!(kind, BlockKind::Paragraph | BlockKind::Heading { .. });
        drop(ast);
        let mut block = Block::new(kind, range);
        if inline {
            block.spans = self.spans(node, range);
        }
        if let BlockKind::Table { widths, .. } = &mut block.kind {
            block.rows = self.rows(node, range.end.offset - range.start.offset);
            *widths = natural_widths(&block.rows, widths_len(node));
        }
        Some(block)
    }

    /// The rows of a table `node` of `bytes` bytes: header first, each cell
    /// the inline spans of its content. A cell has no block of its own; its
    /// spans lie between its first source byte (just after the pipe) and the
    /// start of the next cell, or the end of the row. comrak fills every row
    /// up to the table's columns, and so are they here, unless that takes
    /// more than [`FILLED_PER_BYTE`].
    ///
    /// comrak counts the columns of every row from where the header starts,
    /// so all of a row's are off by as much as it starts elsewhere (see
    /// [`Ctx::row`]). The cells are found in the row's own source, split on
    /// unescaped pipes. Where comrak's cell does not start there, or its
    /// spans come out unsound, the cell is one text span of its own source
    /// (`\|` read as `|`).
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
        let around = self.around(node);
        let table = node.data().sourcepos.start.column;
        node.children()
            .zip([columns].into_iter().chain(body))
            .map(|(node, cells)| {
                let row = self.row(node, table, &around);
                node.children()
                    .take(cells)
                    .enumerate()
                    .map(|(i, cell)| self.cell(cell, &row, i))
                    .collect()
            })
            .collect()
    }

    /// Where the row `node` is, in a table that comrak starts at `table`, a
    /// column, in the blocks `around` it.
    fn row(&self, node: Node<'_>, table: usize, around: &[Container]) -> Row {
        let ast = node.data();
        let line = ast.sourcepos.start.line;
        let is_header = matches!(ast.value, NodeValue::TableRow(true));
        let prefix = prefix(self.read_line(line), line, around);
        let first = self.line_bytes(line).0;
        let end = first + self.read_line(line).len();
        let (start, end) = self.on_characters((first + prefix.len + prefix.indent, end));
        // A header that is a lazy line keeps its indent, as text does, and
        // comrak counts it. No other row can be lazy.
        let indent = if is_header {
            prefix.spaces + prefix.indent
        } else {
            0
        };
        Row {
            line,
            first,
            cells: cell_bounds(&self.read, start..end, indent > 0),
            end,
            shift: signed(start - first + 1) - signed(indent) - signed(table),
        }
    }

    /// The spans of the cell `node`, the one with index `i` in `row`.
    fn cell(&self, node: Node<'_>, row: &Row, i: usize) -> Vec<Span> {
        let Some(&CellBounds { start, end, led }) = row.cells.get(i) else {
            return Vec::new();
        };
        let within = Range {
            start: self.pos(start),
            end: self.pos(row.cells.get(i + 1).map_or(row.end, |next| next.start)),
        };
        let claimed = node.data().sourcepos.start;
        let column = |at: usize| signed(at - row.first + 1);
        let shift = if led {
            row.shift
        } else {
            // comrak does not count the indent it takes off the first cell.
            column(start) - signed(claimed.column)
        };
        if claimed.line == row.line && (!led || signed(claimed.column) + shift == column(start)) {
            let spans = self.cell_spans(node, within, CellPlace { start, shift });
            if sound(&spans) {
                return spans;
            }
        }
        self.literal_cell(start, end)
    }

    /// A cell whose comrak positions are unusable: its trimmed source as
    /// one text span, or nothing when it is blank.
    fn literal_cell(&self, start: usize, end: usize) -> Vec<Span> {
        let s = self.text.text();
        let raw = &s[start..end];
        let lead = raw.len() - raw.trim_start().len();
        let a = start + lead;
        let b = a + raw.trim().len();
        if a == b {
            return Vec::new();
        }
        let range = Range {
            start: self.pos(a),
            end: self.pos(b),
        };
        vec![Span::new(
            SpanKind::Text,
            range,
            s[a..b].replace("\\|", "|"),
        )]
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

    /// Where an indented code block ends, when `node` is one, or ends in
    /// one (its last leaf): at the last non-blank character of the last
    /// line it covers. comrak ends such a block inside a list item at its
    /// start column, but its `literal` is right, so the last line is found
    /// from the start line and the lines of the literal. 0 for anything
    /// else.
    fn code_reach(&self, node: Node<'_>) -> usize {
        let mut leaf = node;
        while let Some(last) = leaf.last_child() {
            leaf = last;
        }
        let ast = leaf.data.borrow();
        let NodeValue::CodeBlock(c) = &ast.value else {
            return 0;
        };
        if c.fenced {
            return 0;
        }
        let lines = c.literal.trim_end_matches(['\n', '\r']).split('\n').count();
        let last = (ast.sourcepos.start.line + lines.max(1) - 1).min(self.text.line_count());
        let line = self.text.line_text(last).unwrap_or("");
        self.offset(last, 1) + line.trim_end().len()
    }

    fn range(
        &self,
        start: (usize, usize),
        end: (usize, usize),
        parent: Range,
        markers: usize,
        floor: usize,
        reach: usize,
    ) -> Range {
        let s = self.text.text();
        let (mut a, mut b) = self.offsets(start, end);
        b = b.max(reach);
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

    /// The first byte of 1-based `line` and the one after its terminator.
    pub(crate) fn line_bytes(&self, line: usize) -> (usize, usize) {
        let len = self.text.text().len();
        let start = self.line_start(line).unwrap_or(len);
        (start, self.line_start(line + 1).unwrap_or(len))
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

    /// comrak parses a table cell with its `\|` escapes already reduced to
    /// `|`, so every position after one in the cell is one byte too early.
    /// `offset` counts bytes of the reduced cell from `start`, the cell's
    /// first source byte; return the offset in the source. Both count
    /// bytes, so the escapes are put back before a place is moved onto a
    /// character: the bytes of the reduced cell are other bytes here.
    pub(crate) fn unescape_pipes(&self, offset: usize, start: usize) -> usize {
        let s = self.text.text();
        if offset <= start.min(s.len()) {
            return offset;
        }
        let pipes = self.pipes.get_or_init(|| {
            s.match_indices("\\|")
                // A backslash that is escaped itself escapes nothing.
                .filter(|&(at, _)| {
                    let before = s[..at].bytes().rev();
                    before.take_while(|&b| b == b'\\').count() % 2 == 0
                })
                .enumerate()
                .map(|(before, (at, _))| EscapedPipe {
                    at,
                    reduced: at - before,
                })
                .collect()
        });
        let first = pipes.partition_point(|p| p.at < start);
        // In the cell only the pipes from `first` on are reduced.
        let reduced = pipes[first..].partition_point(|p| p.reduced + first < offset);
        (offset + reduced).min(s.len())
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

    /// The place in the source found by walking the cell from its start.
    fn walked(s: &str, offset: usize, start: usize) -> usize {
        let (mut pos, mut reduced) = (start, start);
        while reduced < offset && pos < s.len() {
            let rest = &s.as_bytes()[pos..];
            if rest.starts_with(b"\\\\") && reduced + 1 < offset {
                (pos, reduced) = (pos + 2, reduced + 2);
                continue;
            }
            pos += if rest.starts_with(b"\\|") { 2 } else { 1 };
            reduced += 1;
        }
        pos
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

        #[test]
        fn a_place_in_a_reduced_cell_is_found_as_by_walking(
            s in r"[a日|\\]{0,30}",
            start in any::<usize>(),
            offset in 0usize..120,
        ) {
            let start = boundary(&s, start);
            // No cell starts inside an escape.
            prop_assume!(!s[..start].ends_with('\\'));
            let store = TextStore::from_bytes(s.as_bytes());
            let expected = if offset <= start { offset } else { walked(&s, offset, start) };
            prop_assert_eq!(Ctx::new(&store).unescape_pipes(offset, start), expected);
        }
    }
}
