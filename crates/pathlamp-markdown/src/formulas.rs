//! Formulas: which dollar signs are theirs, and how the parser is kept out of
//! them.
//!
//! The rule is in `docs/architecture.md`, "Which dollar signs are a
//! formula's". comrak has formulas of its own, but another rule for them, and
//! what it takes for one by that rule has lost the markdown in it. So comrak is
//! not asked for formulas:
//!
//! 1. The text is parsed as it is. A text without a dollar sign is done here.
//! 2. [`Formulas::find`] reads the text of each paragraph, heading and table
//!    cell once, from left to right, as the parser does: an escape, a code span,
//!    a tag, an address and the target of a link are each passed over as one
//!    thing, and so is a formula by our rule.
//! 3. If there are any, the text is parsed again with an image of each
//!    formula in its place ([`draw`]), of the same length, and in
//!    [`crate::inlines`] a span is made of the formula where its image is.
//!
//! # The image
//!
//! The parser must find nothing in a formula, and must read what is around it
//! as step 2 has. So of the characters of a formula,
//!
//! * the dollar signs at its ends stay: they are punctuation, which decides
//!   what is emphasis beside them;
//! * quotes, angle brackets, parentheses, blanks and backslashes stay, since
//!   they can end, or keep from ending, a tag or the target of a link that
//!   seemed to start before the formula;
//! * bars, hyphens and colons stay, by which the parser knows a table;
//! * all others are a control character that the text does not have.
//!
//! What stays means nothing by itself after a dollar sign or a control
//! character. Both steps take time in proportion to the text.
//!
//! If a formula is not found in the document then, once and at its place, or if
//! that character is left anywhere, the formulas around that place are given up
//! and step 3 is done again, once ([`Formulas::drop_lost`]); then all are.
//!
//! # What is not found
//!
//! * A link that is found by its own text, `[$x$]` with a `[$x$]: /url`
//!   somewhere, and a footnote `[^$x$]`, keep their text as it is: the dollar
//!   signs are the label's.
//! * A formula with a square bracket in what would be the label of a link
//!   definition or a footnote without that bracket: `[$[0,1]$]: x`; and in any
//!   row of a table that starts with `[^`, without a bar before it.
//! * A formula with a backtick, in a line that starts with three: that line
//!   would be a fence without it.
//! * A formula in a word with eight addresses before it that are none, such as
//!   `www.$`.
//! * A text that has every control character has no formulas.

use crate::blocks::Ctx;
use crate::reader::{self, Unclosed, is_blank};
use comrak::Node;
use comrak::nodes::{NodeValue, Sourcepos};
use pathlamp_model::{Block, BlockKind, Span, SpanKind};
use pathlamp_text::{WidthOptions, byte_order_mark_len, graphemes, width_of};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::mem::{Discriminant, discriminant};
use std::ops::Range;

/// A formula within text.
#[derive(Debug)]
pub(crate) struct Formula {
    /// Its bytes, marks included.
    pub(crate) source: Range<usize>,
    /// What is between the marks.
    pub(crate) tex: String,
    /// What is written: the texts, and the line endings between them.
    leaves: Vec<Written>,
    /// The image of each line, by the bytes it stands for.
    image: Vec<(Range<usize>, String)>,
    /// The paragraph, heading or cell that it is in.
    leaf: Leaf,
    /// How many times it is in the document.
    made: Cell<usize>,
}

/// A paragraph, heading or table cell, by what it is and where: the kind, and
/// its first and last line and column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Leaf(Discriminant<NodeValue>, [usize; 4]);

impl Leaf {
    fn of(node: Node<'_>) -> Leaf {
        let ast = node.data();
        let Sourcepos { start, end } = ast.sourcepos;
        let place = [start.line, start.column, end.line, end.column];
        Leaf(discriminant(&ast.value), place)
    }
}

/// A piece of what is written in a formula.
#[derive(Debug)]
struct Written {
    source: Range<usize>,
    /// `None` for a line ending.
    text: Option<String>,
}

impl Formula {
    /// What is written, as it is shown.
    pub(crate) fn text(&self) -> String {
        let text = |leaf: &Written| leaf.text.clone().unwrap_or_else(|| "\n".into());
        self.leaves.iter().map(text).collect()
    }

    /// The spans of what is written.
    pub(crate) fn spans(&self, ctx: &Ctx<'_>) -> Vec<Span> {
        spans(ctx, &self.leaves)
    }

    /// What the parser reads of the first line of the image, and of the last:
    /// the same for a formula on one line.
    pub(crate) fn first_and_last(&self) -> (String, String) {
        let read = |line: Option<&(Range<usize>, String)>| {
            line.map_or_else(String::new, |(_, image)| unescaped(image))
        };
        (read(self.image.first()), read(self.image.last()))
    }

    /// Counts that it is made a span or text of the document.
    pub(crate) fn count(&self) {
        self.made.set(self.made.get() + 1);
    }

    pub(crate) fn is_on_one_line(&self) -> bool {
        self.image.len() == 1
    }
}

fn spans(ctx: &Ctx<'_>, leaves: &[Written]) -> Vec<Span> {
    let span = |leaf: &Written| {
        let range = pathlamp_text::Range {
            start: ctx.pos(leaf.source.start),
            end: ctx.pos(leaf.source.end),
        };
        match &leaf.text {
            Some(text) => Span::new(SpanKind::Text, range, text),
            None => Span::line_break(range, false),
        }
    };
    leaves.iter().map(span).collect()
}

/// `s` with the image of each of `formulas`, which are in order.
pub(crate) fn draw(s: &str, formulas: &[Formula]) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    let images = formulas.iter().enumerate().flat_map(|(i, formula)| {
        let is_wrong = wrong::is_wrong(i, &formula.tex);
        formula.image.iter().map(move |image| (image, is_wrong))
    });
    for ((source, image), is_wrong) in images {
        let wrong = is_wrong.then(|| wrong::image(image));
        let image = wrong.as_ref().unwrap_or(image);
        debug_assert_eq!(source.len(), image.len());
        out.push_str(&s[at..source.start]);
        out.push_str(image);
        at = source.end;
    }
    out.push_str(&s[at..]);
    out
}

/// Images that a test wants to be wrong, to see that nothing is lost by them.
mod wrong {
    #[cfg(test)]
    thread_local! {
        /// Which are: by its number among the formulas that are drawn, and its
        /// TeX.
        pub(super) static WHICH: std::cell::Cell<fn(usize, &str) -> bool> =
            const { std::cell::Cell::new(|_, _| false) };
    }

    #[cfg(test)]
    pub(super) fn is_wrong(number: usize, tex: &str) -> bool {
        WHICH.get()(number, tex)
    }

    #[cfg(not(test))]
    pub(super) fn is_wrong(_: usize, _: &str) -> bool {
        false
    }

    /// `image` without its dollar signs, by which it is known.
    pub(super) fn image(image: &str) -> String {
        image.replace('$', "%")
    }
}

/// `text` as the parser reads the escapes and entities in it.
pub(crate) fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['\\', '&']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let next = rest[1..].chars().next();
        if rest.starts_with('&') {
            let (shown, len) = entity(rest).unwrap_or_else(|| ("&".into(), 1));
            out.push_str(&shown);
            rest = &rest[len..];
        } else if let Some(escaped) = next.filter(char::is_ascii_punctuation) {
            out.push(escaped);
            rest = &rest[2..];
        } else {
            out.push('\\');
            rest = &rest[1..];
        }
    }
    out + rest
}

/// What the entity shows that `text` starts with, and its length. The parser
/// itself is asked: it alone knows all of them.
fn entity(text: &str) -> Option<(String, usize)> {
    let is_name = |b: u8| b.is_ascii_alphanumeric() || b == b'#';
    // No name is as long as this.
    let name = text[1..].bytes().take(40).take_while(|&b| is_name(b));
    let end = 1 + name.count();
    if text.as_bytes().get(end) != Some(&b';') {
        return None;
    }
    let arena = comrak::Arena::new();
    // Behind a letter, a blank that it shows is within the text.
    let written = format!("a{}", &text[..=end]);
    let root = comrak::parse_document(&arena, &written, &crate::options());
    let node = root.first_child()?.first_child()?;
    let NodeValue::Text(shown) = &node.data().value else {
        return None;
    };
    Some((shown.strip_prefix('a')?.to_string(), end + 1))
}

/// A control character that `s` does not have, and no entity in it shows.
fn stand_in(s: &str) -> Option<char> {
    let entity = |(at, _): (usize, &str)| {
        let number = &s[at + 2..];
        let (digits, radix) = match number.strip_prefix(['x', 'X']) {
            Some(digits) => (digits, 16),
            None => (number, 10),
        };
        let end = digits.find(|c: char| !c.is_digit(radix))?;
        u32::from_str_radix(&digits[..end], radix).ok()
    };
    let shown: HashSet<u32> = s.match_indices("&#").filter_map(entity).collect();
    // None of these is a blank to the parser.
    let mut controls = (1..=8u8).chain(14..=31).chain([127]);
    controls
        .find(|b| !s.as_bytes().contains(b) && !shown.contains(&u32::from(*b)))
        .map(char::from)
}

/// The formulas of a text and how they are drawn.
#[derive(Debug, Default)]
pub(crate) struct Formulas {
    /// In order.
    pub(crate) all: Vec<Formula>,
    /// What stands for the characters in them.
    stand_in: char,
}

impl Formulas {
    /// The formulas in the text of the blocks below `root`. `s` is what the
    /// parser has read. It is read here without the stand-ins of labels and
    /// marks, which are as long as what they stand for.
    pub(crate) fn find(ctx: &Ctx<'_>, s: &str, root: Node<'_>) -> Formulas {
        let mut out = Formulas::default();
        let Some(stand_in) = stand_in(s) else {
            return out;
        };
        out.stand_in = stand_in;
        // White space in a label and a mark are what they are to a formula.
        let s = &ctx.stand_ins.put_back(s.to_string());
        let mut labels = None;
        for node in root.descendants() {
            let Some(text) = Text::of(ctx, s, node) else {
                continue;
            };
            let labels = labels.get_or_insert_with(|| Labels::below(ctx, root));
            for found in text.formulas(labels) {
                let formula = text.formula(ctx, s, &found, stand_in);
                // They are in order, unless the parser gives a wrong place.
                let last = out.all.last().map_or(0, |last| last.source.end);
                if last <= formula.source.start {
                    out.all.push(formula);
                }
            }
        }
        out
    }

    /// Takes out the formulas of each paragraph, heading and cell where one is
    /// not once in `blocks`, or something of an image is; `leaves` are those of
    /// the text that `blocks` was made of. All, if it is not known where what is
    /// of an image comes from. Says whether there were any.
    ///
    /// No text is known where there are: each cause that was found is mended.
    /// This is for the one that was not, so that it costs a formula and no text.
    pub(crate) fn drop_lost(&mut self, leaves: &Leaves, blocks: &[Block]) -> bool {
        let mut left = Vec::new();
        left_in_blocks(blocks, self.stand_in, &mut left);
        let mut lost: HashSet<Leaf> = HashSet::new();
        let mut is_known = true;
        for place in left {
            let first = self.all.partition_point(|f| f.source.end <= place.start);
            let after = self.all.partition_point(|f| f.source.start < place.end);
            let there = self.all.get(first..after).unwrap_or_default();
            is_known &= !there.is_empty();
            lost.extend(there.iter().map(|formula| formula.leaf));
        }
        let is_lost = |f: &&Formula| f.made.get() != 1 || !leaves.0.contains(&f.leaf);
        lost.extend(self.all.iter().filter(is_lost).map(|formula| formula.leaf));
        self.all.retain(|f| is_known && !lost.contains(&f.leaf));
        self.all.iter().for_each(|formula| formula.made.set(0));
        !lost.is_empty() || !is_known
    }
}

/// The paragraphs, headings and cells of a parsed text.
pub(crate) struct Leaves(HashSet<Leaf>);

impl Leaves {
    pub(crate) fn below(root: Node<'_>) -> Leaves {
        let is_leaf = |node: &Node<'_>| {
            matches!(
                node.data().value,
                NodeValue::Paragraph | NodeValue::Heading(_) | NodeValue::TableCell
            )
        };
        Leaves(root.descendants().filter(is_leaf).map(Leaf::of).collect())
    }
}

/// Adds the places in `blocks` where `stand_in` is in something.
fn left_in_blocks(blocks: &[Block], stand_in: char, out: &mut Vec<Range<usize>>) {
    for block in blocks {
        let text = match &block.kind {
            BlockKind::Code { lang, .. } => lang.as_deref(),
            BlockKind::Footnote { label } => Some(label.as_str()),
            BlockKind::Math { tex, .. } => Some(tex.as_str()),
            _ => None,
        };
        if text.is_some_and(|text| text.contains(stand_in)) {
            out.push(block.source.start.offset..block.source.end.offset);
        }
        left_in_spans(&block.spans, stand_in, out);
        for cell in block.rows.iter().flatten() {
            left_in_spans(cell, stand_in, out);
        }
        left_in_blocks(&block.children, stand_in, out);
    }
}

fn left_in_spans(spans: &[Span], stand_in: char, out: &mut Vec<Range<usize>>) {
    for span in spans {
        let link = span.link.as_ref();
        let texts = [
            Some(&span.text),
            span.tex.as_ref(),
            link.map(|link| &link.target),
            link.and_then(|link| link.title.as_ref()),
        ];
        if texts.into_iter().flatten().any(|t| t.contains(stand_in)) {
            out.push(span.source.start.offset..span.source.end.offset);
        }
        left_in_spans(&span.children, stand_in, out);
    }
}

/// What the containers of a block put before each of its lines.
enum Container {
    Quote,
    /// A list item or a footnote, by the columns its lines are indented.
    Indent(usize),
}

/// The containers of `node`, the outermost first.
fn containers(ctx: &Ctx<'_>, node: Node<'_>) -> Vec<Container> {
    let around: Vec<_> = node.ancestors().skip(1).collect();
    let mut out = Vec::new();
    // The columns of the indents within the innermost quote so far.
    let mut within = 0;
    for node in around.into_iter().rev() {
        let columns = match &node.data().value {
            NodeValue::BlockQuote | NodeValue::Alert(_) => {
                out.push(Container::Quote);
                within = 0;
                continue;
            }
            NodeValue::Item(list) => list.marker_offset + list.padding,
            NodeValue::TaskItem(_) => ctx.task_indents.of(ctx, node, within),
            NodeValue::FootnoteDefinition(_) => 4,
            _ => continue,
        };
        out.push(Container::Indent(columns));
        within += columns;
    }
    out
}

/// The columns that the lines of each task are indented, by where its marker
/// is. The parser knows them of an item, but not when it has made a task of it.
#[derive(Default)]
pub(crate) struct TaskIndents(RefCell<HashMap<usize, usize>>);

impl TaskIndents {
    /// Those of `task`, whose containers within the innermost quote indent it
    /// `within` columns. What is before the marker is read once for a task,
    /// and not for each block in it.
    fn of(&self, ctx: &Ctx<'_>, task: Node<'_>, within: usize) -> usize {
        let place = task.data().sourcepos;
        let marker = ctx.offsets(place).0;
        let mut known = self.0.borrow_mut();
        *known.entry(marker).or_insert_with(|| {
            let line = (marker + 1).saturating_sub(place.start.column);
            let mark = if line == 0 {
                byte_order_mark_len(ctx.text.text())
            } else {
                0
            };
            task_indent(
                ctx.read.as_bytes(),
                (line + mark).min(marker)..marker,
                within,
            )
        })
    }
}

/// The columns that the lines of a task are indented as the parser counts them:
/// from where the text of what is around it starts, to its own text. `before` is
/// what is in its line before its marker.
fn task_indent(s: &[u8], before: Range<usize>, within: usize) -> usize {
    let is_blank = |b: &u8| matches!(b, b' ' | b'\t');
    let columns = |from: usize, s: &[u8]| s.iter().fold(from, |column, b| column_after(column, *b));
    let (marker, before) = (before.end, &s[before]);
    let blanks = before.iter().rposition(|b| !is_blank(b));
    let (marks, blanks) = before.split_at(blanks.map_or(0, |at| at + 1));
    let from = columns(0, marks);
    let column = columns(from, blanks);
    let offset = match marks.last() {
        None => (column - from).saturating_sub(within),
        // The first blank is the quote's.
        Some(b'>') => (column - from).saturating_sub(1 + within),
        // The marker of an item or a footnote, which has the blanks after it.
        Some(_) => 0,
    };

    let digits = s[marker..].iter().take_while(|b| b.is_ascii_digit());
    let width = digits.count() + 1;
    let (mut at, mut end) = (marker + width, column + width);
    while end - (column + width) < 5
        && let Some(b) = s.get(at).filter(|b| is_blank(b))
    {
        end = column_after(end, *b);
        at += 1;
    }
    let blanks = end - (column + width);
    // More are of a block of code, and the text can be on the next line.
    let is_text = (1..5).contains(&blanks) && !matches!(s.get(at), Some(b'\r' | b'\n'));
    offset + width + if is_text { blanks } else { 1 }
}

/// The column after `b`, which is at `column`.
fn column_after(column: usize, b: u8) -> usize {
    column + if b == b'\t' { 4 - column % 4 } else { 1 }
}

/// Where the text of `line` starts after what `containers` put before it, and
/// where it does without its indent. A line can lack the marks of a container,
/// and then has none of those within it.
fn text_start(line: &[u8], containers: &[Container]) -> (usize, usize) {
    // The next blank and its column, and the column that is taken.
    let (mut at, mut column, mut taken) = (0, 0, 0);
    let indent = |at: usize, column: usize| {
        let mut end = (at, column);
        while let Some(b' ' | b'\t') = line.get(end.0) {
            end.1 = column_after(end.1, line[end.0]);
            end.0 += 1;
        }
        end
    };
    for container in containers {
        let (text, text_column) = indent(at, column);
        match container {
            Container::Quote if text_column - taken < 4 && line.get(text) == Some(&b'>') => {
                (at, column) = (text + 1, text_column + 1);
                taken = column + usize::from(matches!(line.get(at), Some(b' ' | b'\t')));
            }
            Container::Indent(columns) if text_column - taken >= *columns => taken += columns,
            _ => break,
        }
    }
    let text = indent(at, column).0;
    while column < taken && at < text {
        column = column_after(column, line[at]);
        at += 1;
    }
    (at, text)
}

/// The lines of `s[range]`: where each starts, where it ends, and where the
/// next one starts.
fn lines(s: &str, range: Range<usize>) -> impl Iterator<Item = (usize, usize, usize)> {
    let mut at = range.start;
    std::iter::from_fn(move || {
        let start = at;
        if start >= range.end {
            return None;
        }
        let rest = &s.as_bytes()[start..range.end];
        let len = rest.iter().position(|b| b"\r\n".contains(b));
        let end = start + len.unwrap_or(rest.len());
        at = match s.as_bytes()[end..range.end] {
            [b'\r', b'\n', ..] => end + 2,
            [_, ..] => end + 1,
            [] => end,
        };
        Some((start, end, at))
    })
}

/// What is written in the block `node` at `source`, a fence, marks included.
pub(crate) fn of_fence(ctx: &Ctx<'_>, node: Node<'_>, source: Range<usize>) -> Vec<Span> {
    let s = ctx.text.text();
    // The marks are where the parser has read them, which is as long as `s`.
    debug_assert_eq!(s.len(), ctx.read.len());
    let containers = containers(ctx, node);
    let mut leaves = Vec::new();
    let mut break_from = None;
    for (start, end, next) in lines(s, source.clone()) {
        // The first line starts at the fence.
        let start = match break_from {
            Some(_) => start + text_start(&ctx.read.as_bytes()[start..end], &containers).0,
            None => start,
        };
        if let Some(source) = break_from {
            leaves.push(Written { source, text: None });
        }
        if start < end {
            leaves.push(Written {
                source: start..end,
                text: Some(s[start..end].to_string()),
            });
        }
        break_from = Some(end..next);
    }
    spans(ctx, &leaves)
}

/// The text of a block as the parser looks for spans in it: its lines without
/// what is before them, and an escaped bar in a table as a bar.
struct Text {
    text: String,
    leaf: Leaf,
    /// Whether it can start with link definitions, and its lines with a
    /// footnote.
    can_define: bool,
    /// What no formula in it may have.
    bans: &'static [char],
    /// Offsets in `text` and what they are in the file, where the difference
    /// of the two is another than before.
    places: Vec<(usize, usize)>,
}

impl Text {
    /// The text of `node`, if it can have a formula in it.
    fn of(ctx: &Ctx<'_>, s: &str, node: Node<'_>) -> Option<Text> {
        let ast = node.data();
        let is_cell = matches!(ast.value, NodeValue::TableCell);
        let last = node.last_child()?;
        let (mut start, mut end) = ctx.offsets(ast.sourcepos);
        match &ast.value {
            NodeValue::Paragraph | NodeValue::TableCell => {}
            NodeValue::Heading(heading) => {
                end = ctx.offsets(last.data().sourcepos).1;
                if !heading.setext {
                    start += usize::from(heading.level);
                }
            }
            _ => return None,
        }
        let written = s.get(start..end)?;
        // A formula has two dollar signs at least.
        written.bytes().filter(|&b| b == b'$').nth(1)?;
        let blanks = &written[..written.len() - written.trim_start_matches(blank).len()];
        // Under a task's box the text starts with the end of the box's line, and
        // its first line is a whole one, as the others are.
        let line_end = blanks.rfind(['\r', '\n']);
        start += line_end.map_or(blanks.len(), |at| at + 1);
        end -= written.len() - written.trim_end_matches(blank).len();

        let has_bars = is_cell || is_above_table(node);
        let can_define = !is_cell && !matches!(&ast.value, NodeValue::Heading(h) if !h.setext);
        let bans = match node.parent() {
            Some(row) if is_cell => banned(&s[ctx.offsets(row.data().sourcepos).0..]),
            _ => &[],
        };
        let mut out = Text {
            text: String::with_capacity(end - start),
            leaf: Leaf::of(node),
            can_define,
            bans,
            places: Vec::new(),
        };
        let mut around = None;
        for (i, (from, to, _)) in lines(s, start..end).enumerate() {
            let mut from = from;
            if i > 0 {
                out.text.push('\n');
            }
            if i > 0 || line_end.is_some() {
                let around = around.get_or_insert_with(|| containers(ctx, node));
                // A mark that is hidden from the parser is none of theirs.
                from += text_start(&ctx.read.as_bytes()[from..to], around).1;
            }
            out.push(s, from..to, has_bars);
        }
        Some(out)
    }

    /// The formulas in the text, but for those in what their images would make
    /// the label of a link definition or of a footnote.
    fn formulas(&self, labels: &Labels) -> Vec<Found> {
        let found = Reader::new(&self.text, labels, self.bans).formulas(Vec::new());
        let not_in = self.false_labels(&found);
        if not_in.is_empty() {
            return found;
        }
        Reader::new(&self.text, labels, self.bans).formulas(not_in)
    }

    /// The labels at the start of the text and of its lines, that are none with
    /// the square brackets in `found`, and are some with the images of these,
    /// which have none. In order.
    fn false_labels(&self, found: &[Found]) -> Vec<Range<usize>> {
        if !self.can_define || found.is_empty() {
            return Vec::new();
        }
        let is_footnote = |start: &usize| self.text[*start..].starts_with("[^");
        let later = self.text.match_indices('\n').map(|(at, _)| at + 1);
        let footnotes = [0].into_iter().chain(later).filter(is_footnote);
        let mut out: Vec<_> = footnotes
            .filter_map(|start| self.false_label(start + 2, found, true))
            .collect();
        // Only a text can start with the definition of a link.
        let has_first = out.first().is_some_and(|label| label.start <= 2);
        if !has_first && self.text.starts_with('[') {
            out.extend(self.false_label(1, found, false));
            out.sort_by_key(|label| label.start);
        }
        out
    }

    /// The label that starts at `start`, if it is one of [`Self::false_labels`].
    /// That of a footnote has no blank, and that of a link no bracket that
    /// opens; a bracket can be escaped in the latter.
    fn false_label(
        &self,
        start: usize,
        found: &[Found],
        is_footnote: bool,
    ) -> Option<Range<usize>> {
        let bytes = self.text.as_bytes();
        let next = found.partition_point(|found| found.all.start < start);
        let mut formulas = found[next..].iter().peekable();
        let mut has_brackets = false;
        let mut at = start;
        loop {
            if let Some(formula) = formulas.next_if(|formula| formula.all.start == at) {
                let text = &self.text[formula.all.clone()];
                if is_footnote && text.contains(blank) {
                    return None;
                }
                has_brackets |= text.contains(['[', ']']);
                at = formula.all.end;
                continue;
            }
            match bytes.get(at)? {
                b']' => break,
                b'[' if !is_footnote => return None,
                b'\\' if !is_footnote => {
                    let next = bytes.get(at + 1);
                    at += 1 + usize::from(next.is_some_and(u8::is_ascii_punctuation));
                }
                b if is_footnote && is_blank(*b) => return None,
                _ => at += 1,
            }
        }
        (has_brackets && bytes.get(at + 1) == Some(&b':')).then_some(start..at)
    }

    /// Adds the line `s[line]`.
    fn push(&mut self, s: &str, line: Range<usize>, has_bars: bool) {
        self.places.push((self.text.len(), line.start));
        let mut from = line.start;
        let mut at = from;
        while has_bars && let Some(next) = s[at..line.end].find('\\') {
            let backslash = at + next;
            if s[backslash + 1..line.end].starts_with('|') {
                self.text.push_str(&s[from..backslash]);
                // The bar's place is that of the backslash.
                self.places.push((self.text.len(), backslash));
                self.text.push('|');
                self.places.push((self.text.len(), backslash + 2));
                from = backslash + 2;
            }
            let escaped = s[backslash + 1..line.end].chars().next();
            at = backslash + 1 + escaped.map_or(0, char::len_utf8);
        }
        self.text.push_str(&s[from..line.end]);
    }

    /// Where the character at `at` is in the file.
    fn place(&self, at: usize) -> usize {
        let after = self.places.partition_point(|&(text, _)| text <= at);
        let (text, source) = self.places[after - 1];
        source + (at - text)
    }

    fn formula(&self, ctx: &Ctx<'_>, s: &str, found: &Found, stand_in: char) -> Formula {
        let Found { all, tex } = found;
        // Both ends are dollar signs.
        let source = self.place(all.start)..self.place(all.end - 1) + 1;
        let mut leaves: Vec<Written> = Vec::new();
        let mut image = Vec::new();
        let mut start = all.start;
        for line in self.text[all.clone()].split('\n') {
            let end = start + line.len();
            // The blanks at the end of a line are the line ending's.
            let is_last = end == all.end;
            let shown = if is_last {
                line
            } else {
                line.trim_end_matches(blank)
            };
            let from = self.place(start);
            if start > all.start {
                let before = leaves.last().map_or(from, |leaf| leaf.source.end);
                let ending = lines(s, before..source.end).next();
                leaves.push(Written {
                    source: before..ending.map_or(from, |(_, _, next)| next),
                    text: None,
                });
            }
            let first = leaves.len();
            self.leaves(ctx, start..start + shown.len(), &mut leaves);
            let to = leaves[first..].last().map_or(from, |leaf| leaf.source.end);
            image.push((
                from..to,
                self.image(start..start + shown.len(), all, stand_in),
            ));
            start = end + 1;
        }
        Formula {
            source,
            tex: ctx.written(&self.text[tex.clone()]),
            leaves,
            image,
            leaf: self.leaf,
            made: Cell::new(0),
        }
    }

    /// The leaves of the text at `range`, which is on one line. A bar that is
    /// escaped is one of its own.
    fn leaves(&self, ctx: &Ctx<'_>, range: Range<usize>, out: &mut Vec<Written>) {
        let first = self.places.partition_point(|&(at, _)| at <= range.start);
        let cuts = self.places[first..].iter().map(|&(at, _)| at);
        let mut from = range.start;
        for to in cuts.take_while(|&at| at < range.end).chain([range.end]) {
            if from < to {
                let start = self.place(from);
                let end = if self.is_escaped_bar(from) {
                    start + 2
                } else {
                    start + (to - from)
                };
                out.push(Written {
                    source: start..end,
                    text: Some(ctx.written(&self.text[from..to])),
                });
            }
            from = to;
        }
    }

    /// Whether at `at` is a bar that has a backslash before it in the file.
    fn is_escaped_bar(&self, at: usize) -> bool {
        let of = |at| self.places.binary_search_by_key(&at, |&(text, _)| text);
        let (Ok(bar), Ok(after)) = (of(at), of(at + 1)) else {
            return false;
        };
        self.places[after].1 == self.places[bar].1 + 2
    }

    /// The image of the text at `range`, a line of the formula at `all`.
    fn image(&self, range: Range<usize>, all: &Range<usize>, stand_in: char) -> String {
        let stays = |c: char| "\"'<>()|-:\\ \t".contains(c);
        let mut out = String::with_capacity(range.len());
        let mut chars = self.text[range.clone()].char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let at = range.start + i;
            let next = chars.peek().map(|&(_, next)| next);
            // What means something with what is after it.
            let is_mark = match c {
                // Of an address, `<$-a@b.c>`.
                '<' => {
                    let mut unclosed = Unclosed::default();
                    at + 2 == all.end && reader::angle(&self.text, at, &mut unclosed).is_some()
                }
                ':' => next == Some('/'),
                '\\' => !next.is_some_and(stays),
                _ => false,
            };
            if at == all.start || at + 1 == all.end {
                out.push('$');
            } else if c == '|' && self.is_escaped_bar(at) {
                out.extend([stand_in; 2]);
            } else if !stays(c) || is_mark {
                out.extend(std::iter::repeat_n(stand_in, c.len_utf8()));
            } else {
                out.push(c);
                if c == '\\' {
                    // An escape: what is after it means nothing.
                    out.extend(chars.next().map(|(_, next)| next));
                }
            }
        }
        out
    }
}

/// Whether `c` is a blank that the parser takes off a line.
fn blank(c: char) -> bool {
    u8::try_from(c).is_ok_and(is_blank)
}

/// What no formula may have in the table row that `row` starts with. A row that
/// has no bar before it starts its line, and without this in its formulas the
/// parser would read a footnote there, or a fence.
fn banned(row: &str) -> &'static [char] {
    if row.starts_with("[^") {
        &['[', ']']
    } else if row.starts_with("```") || row.starts_with("~~~") {
        &['`']
    } else {
        &[]
    }
}

/// Whether `node` is a paragraph right above a table, which the parser has
/// read as a part of it.
fn is_above_table(node: Node<'_>) -> bool {
    let ast = node.data();
    matches!(ast.value, NodeValue::Paragraph)
        && node.next_sibling().is_some_and(|next| {
            let next = next.data();
            matches!(next.value, NodeValue::Table(_))
                && next.sourcepos.start.line == ast.sourcepos.end.line + 1
        })
}

/// The labels that link definitions and footnotes have.
struct Labels {
    links: HashSet<String>,
    footnotes: HashSet<String>,
}

impl Labels {
    /// Those below `root`, as they are written.
    fn below(ctx: &Ctx<'_>, root: Node<'_>) -> Self {
        let mut out = Labels {
            links: HashSet::new(),
            footnotes: HashSet::new(),
        };
        for node in root.descendants() {
            match &node.data().value {
                NodeValue::LinkReferenceDefinition(link) => {
                    let label = ctx.stand_ins.put_back(link.label.to_string());
                    out.links.insert(folded(&label));
                }
                NodeValue::FootnoteDefinition(note) => {
                    let name = ctx.stand_ins.put_back(note.name.clone());
                    out.footnotes.insert(name);
                }
                _ => {}
            }
        }
        out
    }

    fn has_link(&self, label: &str) -> bool {
        !self.links.is_empty() && self.links.contains(&folded(label))
    }
}

/// `label` in the form that is the same for all that are one label.
fn folded(label: &str) -> String {
    let words: Vec<&str> = label.split_whitespace().collect();
    // By way of the capitals, `ß` is `ss`.
    words.join(" ").to_uppercase().to_lowercase()
}

/// Where a formula is in the text of its block, with its marks and without.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    all: Range<usize>,
    tex: Range<usize>,
}

/// A `[` or `![` that nothing has closed yet.
#[derive(Clone, Copy)]
struct Bracket {
    /// Where the text after it starts.
    text: usize,
    is_image: bool,
    /// Whether another one is after it.
    has_after: bool,
}

/// What an address can be in at the most: it ends before a blank or a `<`.
#[derive(Clone, Copy, Default)]
struct Word {
    end: usize,
    /// The last character in it that is read here.
    read: Option<usize>,
    /// How often the parser was asked for an address in it that was none.
    asked: usize,
}

/// The longest run of backticks that the parser takes for the mark of a code
/// span.
const MOST_TICKS: usize = 80;

/// How many addresses that are none are asked for in one word. The rest of it
/// is passed over then.
const MOST_ASKED: usize = 8;

/// Reads the text of a block from left to right for its formulas.
struct Reader<'t> {
    text: &'t str,
    bytes: &'t [u8],
    labels: &'t Labels,
    /// What no formula may have.
    bans: &'static [char],
    at: usize,
    brackets: Vec<Bracket>,
    /// How many of the brackets are around a link, and so can be none.
    dead: usize,
    unclosed: Unclosed,
    /// Where the parser last saw each length of backticks, once it has looked
    /// for some in vain.
    ticks_seen: Option<Box<[usize; MOST_TICKS + 1]>>,
    /// All runs of backticks: where each starts and the next as long.
    ticks: Option<Vec<(usize, Option<usize>)>>,
    /// The last closing marks found, for one dollar sign and for two.
    closers: [Option<usize>; 2],
    /// The last word that seemed to have an address in it.
    word: Word,
    /// Where no formula may start, in order.
    not_in: Vec<Range<usize>>,
    /// How far line endings were looked for, and the start of the line there.
    line: (usize, usize),
    found: Vec<Found>,
}

impl<'t> Reader<'t> {
    fn new(text: &'t str, labels: &'t Labels, bans: &'static [char]) -> Self {
        Reader {
            text,
            bytes: text.as_bytes(),
            labels,
            bans,
            at: 0,
            brackets: Vec::new(),
            dead: 0,
            unclosed: Unclosed::default(),
            ticks_seen: None,
            ticks: None,
            closers: [Some(0); 2],
            word: Word::default(),
            not_in: Vec::new(),
            line: (0, 0),
            found: Vec::new(),
        }
    }

    /// The formulas in the text, of which none starts in `not_in`.
    fn formulas(mut self, not_in: Vec<Range<usize>>) -> Vec<Found> {
        self.not_in = not_in;
        let last = self.text.rfind('$').unwrap_or(0);
        // What is found can still be the label of a link that ends after it.
        while self.at < last
            || self.at < self.bytes.len() && !self.found.is_empty() && !self.brackets.is_empty()
        {
            match self.bytes[self.at] {
                b'\\' => {
                    let next = self.bytes.get(self.at + 1);
                    self.at += 1 + usize::from(next.is_some_and(u8::is_ascii_punctuation));
                }
                b'`' => self.code(),
                b'$' => self.dollars(),
                b'<' => {
                    let end = reader::angle(self.text, self.at, &mut self.unclosed);
                    self.at = end.unwrap_or(self.at + 1);
                }
                b'[' => self.open_bracket(false),
                b'!' if self.bytes.get(self.at + 1) == Some(&b'[')
                    && self.bytes.get(self.at + 2) != Some(&b'^') =>
                {
                    self.at += 1;
                    self.open_bracket(true);
                }
                b']' => self.close_bracket(),
                b'w' | b':' => self.at = self.address().unwrap_or(self.at + 1),
                _ => self.at += 1,
            }
        }
        self.found
    }

    /// The length of the run of the byte at `at`.
    fn run(&self, at: usize) -> usize {
        let of = self.bytes[at];
        self.bytes[at..].iter().take_while(|&&b| b == of).count()
    }

    fn code(&mut self) {
        let ticks = self.run(self.at);
        self.at += ticks;
        if let Some(end) = self.code_end(ticks) {
            self.at = end;
        }
    }

    /// The end of the code span that `ticks` backticks before the place read
    /// now open. Once the parser has looked for some that are not there, it
    /// finds only those that it has seen after the place by then, and forgets
    /// them: so does this.
    fn code_end(&mut self, ticks: usize) -> Option<usize> {
        if ticks > MOST_TICKS {
            return None;
        }
        if let Some(seen) = &self.ticks_seen
            && seen[ticks] <= self.at
        {
            return None;
        }
        let mut seen = self.ticks_seen.take();
        let mut passed = Vec::new();
        let mut at = self.at;
        let end = loop {
            let Some(next) = self.text[at..].find('`') else {
                break None;
            };
            let start = at + next;
            let len = self.run(start);
            at = start + len;
            if len <= MOST_TICKS {
                match &mut seen {
                    Some(seen) => seen[len] = start,
                    None => passed.push((len, start)),
                }
            }
            if len == ticks {
                break Some(at);
            }
        };
        if end.is_none() && seen.is_none() {
            // What it has seen before is of no use to it: all of that is
            // before the place.
            let mut all = Box::new([0; MOST_TICKS + 1]);
            for (len, start) in passed {
                all[len] = start;
            }
            seen = Some(all);
        }
        self.ticks_seen = seen;
        end
    }

    /// Where the backticks start that are as many as those at `at`, and the
    /// next that are.
    fn closing_ticks(&mut self, at: usize) -> Option<usize> {
        if self.ticks.is_none() {
            let mut next: [Option<usize>; MOST_TICKS + 1] = [None; MOST_TICKS + 1];
            let mut runs = Vec::new();
            let mut end = self.bytes.len();
            while let Some(last) = self.text[..end].rfind('`') {
                let start = self.text[..last].trim_end_matches('`').len();
                let len = last + 1 - start;
                if len <= MOST_TICKS {
                    runs.push((start, next[len].replace(start)));
                }
                end = start;
            }
            runs.reverse();
            self.ticks = Some(runs);
        }
        let runs = self.ticks.as_ref()?;
        let run = runs.binary_search_by_key(&at, |&(start, _)| start).ok()?;
        runs[run].1
    }

    /// Where the first `dollars` dollar signs start that are at `from` or after
    /// it and not escaped.
    fn closing_dollars(&mut self, from: usize, dollars: usize) -> Option<usize> {
        // None after an earlier place is none after this one.
        let last = self.closers[dollars - 1]?;
        if last < from {
            let is_closer = |at: usize| {
                let before = &self.bytes[from..at];
                let escapes = before.iter().rev().take_while(|&&b| b == b'\\').count();
                escapes % 2 == 0 && (dollars == 1 || self.bytes.get(at + 1) == Some(&b'$'))
            };
            let mut at = from;
            self.closers[dollars - 1] = loop {
                let Some(next) = self.text[at..].find('$') else {
                    break None;
                };
                if is_closer(at + next) {
                    break Some(at + next);
                }
                at += next + 1;
            };
        }
        self.closers[dollars - 1]
    }

    /// Reads the dollar signs at the place read now, and the formula if they
    /// open one.
    fn dollars(&mut self) {
        let start = self.at;
        let dollars = self.run(start);
        let from = start + dollars;
        self.at = from;
        let next = self.not_in.partition_point(|text| text.end <= start);
        if self
            .not_in
            .get(next)
            .is_some_and(|text| text.contains(&start))
        {
            return;
        }
        let in_code = dollars == 1 && self.bytes.get(from) == Some(&b'`');
        let (tex, end) = if in_code {
            let ticks = self.run(from);
            let Some(close) = self.closing_ticks(from) else {
                return;
            };
            if self.bytes.get(close + ticks) != Some(&b'$') {
                return;
            }
            (from + ticks..close, close + ticks + 1)
        } else if dollars <= 2 {
            let Some(close) = self.closing_dollars(from, dollars) else {
                return;
            };
            (from..close, close + dollars)
        } else {
            return;
        };
        let within = &self.text[tex.clone()];
        let blank_ends =
            within.starts_with(char::is_whitespace) || within.ends_with(char::is_whitespace);
        let all = start..end;
        if within.is_empty()
            || blank_ends && !in_code && !(dollars == 2 && self.has_its_lines(&all))
            || is_quoted(within)
            || self.text[all.clone()].contains(self.bans)
            || !self.is_alone(&all)
            || (in_code || within.contains('`')) && self.is_after_fence(start)
        {
            return;
        }
        self.at = end;
        self.found.push(Found { all, tex });
    }

    /// Whether `at` is in a line that starts with the marks of a fence.
    fn is_after_fence(&mut self, at: usize) -> bool {
        let (read, start) = self.line;
        let ending = self.text[read..at].rfind('\n');
        let start = ending.map_or(start, |ending| read + ending + 1);
        self.line = (at, start);
        self.text[start..].starts_with("```")
    }

    /// Whether what is at `marks` begins a line and ends one.
    fn has_its_lines(&self, marks: &Range<usize>) -> bool {
        let mut after = self.text[marks.end..].chars();
        let next = after.find(|&c| c == '\n' || !c.is_whitespace());
        (marks.start == 0 || self.bytes[marks.start - 1] == b'\n') && next.is_none_or(|c| c == '\n')
    }

    /// Whether what is right outside `marks` lets them be a formula's.
    fn is_alone(&self, marks: &Range<usize>) -> bool {
        let of_a_word = |grapheme: &str| {
            grapheme.starts_with(char::is_alphanumeric)
                && width_of(grapheme, WidthOptions::default()) < 2
        };
        !of_a_word(self.grapheme_before(marks.start)) && {
            let after = graphemes(&self.text[marks.end..]).next();
            !after.is_some_and(|c| of_a_word(c) || matches!(c, "{" | "("))
        }
    }

    /// The grapheme that ends at `at`, or nothing at the start of the text.
    fn grapheme_before(&self, at: usize) -> &'t str {
        // Enough for the marks of any letter there is.
        const WINDOW: usize = 64;
        let before = &self.text[..at];
        if at < 2 || before.as_bytes()[at - 2..].is_ascii() {
            let last = before.chars().next_back().map_or(0, char::len_utf8);
            return &before[at - last..];
        }
        let start = before.char_indices().rev().take(WINDOW).last();
        let window = &before[start.map_or(0, |(start, _)| start)..];
        graphemes(window).last().unwrap_or_default()
    }

    /// The end of the address without brackets that has its `www.` or `://` at
    /// the place read now. In brackets the parser looks for none.
    fn address(&mut self) -> Option<usize> {
        let at = self.at;
        let rest = &self.text[at..];
        if !self.brackets.is_empty() {
            return None;
        }
        let start = if rest.starts_with("www.") {
            let is_before = |b: u8| is_blank(b) || b"*_~([".contains(&b);
            (at == 0 || is_before(self.bytes[at - 1])).then_some(at)?
        } else {
            let host = rest.strip_prefix("://")?.chars().next()?;
            if host.is_ascii_punctuation() || host.is_whitespace() {
                return None;
            }
            let letters = self.bytes[..at].iter().rev();
            // No scheme is as long as this.
            let letters = letters.take(6).take_while(|b| b.is_ascii_alphabetic());
            let start = at - letters.count();
            let scheme = &self.text[start..at];
            let schemes = ["http", "https", "ftp"];
            let is_scheme = schemes.iter().any(|s| scheme.eq_ignore_ascii_case(s));
            is_scheme.then_some(start)?
        };
        let word = self.word(at);
        // Nothing is lost if it has nothing in it that is read here.
        if word.read.is_none_or(|read| read < start) {
            return None;
        }
        if word.asked == MOST_ASKED {
            return Some(word.end);
        }
        let end = address_end(&self.text[start..word.end]);
        self.word.asked += usize::from(end.is_none());
        Some(start + end?)
    }

    /// The word that `at` is in.
    fn word(&mut self, at: usize) -> Word {
        if at >= self.word.end {
            let rest = &self.bytes[at..];
            let len = rest.iter().position(|&b| is_blank(b) || b == b'<');
            let end = at + len.unwrap_or(rest.len());
            let read = self.bytes[at..end]
                .iter()
                .rposition(|b| b"$`[]\\".contains(b));
            self.word = Word {
                end,
                read: read.map(|read| at + read),
                asked: 0,
            };
        }
        self.word
    }

    fn open_bracket(&mut self, is_image: bool) {
        self.at += 1;
        if let Some(last) = self.brackets.last_mut() {
            last.has_after = true;
        }
        self.brackets.push(Bracket {
            text: self.at,
            is_image,
            has_after: false,
        });
    }

    fn close_bracket(&mut self) {
        let end = self.at;
        self.at += 1;
        let Some(&bracket) = self.brackets.last() else {
            return;
        };
        let is_dead = !bracket.is_image && self.brackets.len() <= self.dead;
        self.brackets.pop();
        self.dead = self.dead.min(self.brackets.len());
        if is_dead {
            return;
        }
        let after = self.at;
        let target = (self.bytes.get(after) == Some(&b'('))
            .then(|| reader::target(self.text, after))
            .flatten();
        let own = &self.text[bracket.text..end];
        let label = reader::label(self.text, after);
        let is_own = label.is_none_or(|(label, _)| label.is_empty()) && !bracket.has_after;
        let link = target.or_else(|| {
            let (label, end) = match label {
                Some((_, end)) if is_own => (own, end),
                Some(label) => label,
                None if is_own => (own, after),
                None => return None,
            };
            self.labels.has_link(label).then_some(end)
        });
        let names_note = || {
            let name = own.strip_prefix('^').filter(|_| !bracket.has_after);
            name.is_some_and(|name| self.labels.footnotes.contains(name))
        };
        if link.is_some() && target.is_none() && is_own || link.is_none() && names_note() {
            // The dollar signs are those of a label.
            while self
                .found
                .last()
                .is_some_and(|found| found.all.start >= bracket.text)
            {
                self.found.pop();
            }
        }
        if let Some(end) = link {
            self.at = end;
            if !bracket.is_image {
                self.dead = self.brackets.len();
            }
        }
    }
}

/// Whether `within`, the text between two marks, begins or ends as what is
/// between two signs in quotes or brackets does: `"$@" or "$*"`, `($) and ($)`.
fn is_quoted(within: &str) -> bool {
    let mut before = within.chars();
    let ends = match before.next_back() {
        Some('(' | '{' | '"') => {
            let escapes = before.rev().take_while(|&c| c == '\\').count();
            escapes % 2 == 0
        }
        Some('\'') => before.next_back().is_some_and(char::is_whitespace),
        _ => false,
    };
    ends || within.starts_with([')', '}', '"', '\''])
}

/// The length of the address that `text` starts with, by the parser itself: it
/// alone knows which characters can be in one.
fn address_end(text: &str) -> Option<usize> {
    let arena = comrak::Arena::new();
    let root = comrak::parse_document(&arena, text, &crate::options());
    let first = root.first_child()?.first_child()?;
    let ast = first.data();
    matches!(ast.value, NodeValue::Link(_)).then_some(ast.sourcepos.end.column)
}

#[cfg(test)]
mod tests {
    use super::*;
    use comrak::Arena;
    use pathlamp_text::TextStore;
    use proptest::prelude::*;

    /// The sources of the formulas that are found in `md`.
    fn found(md: &str) -> Vec<Range<usize>> {
        let store = TextStore::from_bytes(md.as_bytes());
        let ctx = Ctx::new(&store);
        let arena = Arena::new();
        let root = comrak::parse_document(&arena, &ctx.read, &crate::options());
        let formulas = Formulas::find(&ctx, &ctx.read, root);
        formulas.all.into_iter().map(|f| f.source).collect()
    }

    /// The sources of the formulas in the document of `md`, and those of its
    /// images, whose text has none.
    fn shown(md: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
        fn in_spans(spans: &[Span], out: &mut (Vec<Range<usize>>, Vec<Range<usize>>)) {
            for span in spans {
                let source = span.source.start.offset..span.source.end.offset;
                match span.kind {
                    SpanKind::Math => out.0.push(source),
                    SpanKind::Image => out.1.push(source),
                    _ => in_spans(&span.children, out),
                }
                let link = span.link.as_ref();
                let title = link.and_then(|link| link.title.as_deref());
                let texts = [
                    Some(span.text.as_str()),
                    link.map(|l| l.target.as_str()),
                    title,
                ];
                for text in texts.into_iter().flatten() {
                    // A NUL is a character of the text, which is kept.
                    let is_image = |c: char| c.is_control() && !c.is_whitespace() && c != '\0';
                    assert!(!text.contains(is_image), "{span:?}");
                }
            }
        }
        fn in_blocks(blocks: &[Block], out: &mut (Vec<Range<usize>>, Vec<Range<usize>>)) {
            for block in blocks {
                if matches!(block.kind, BlockKind::Math { fence: None, .. }) {
                    out.0
                        .push(block.source.start.offset..block.source.end.offset);
                }
                in_spans(&block.spans, out);
                block
                    .rows
                    .iter()
                    .flatten()
                    .for_each(|cell| in_spans(cell, out));
                in_blocks(&block.children, out);
            }
        }
        let mut out = (Vec::new(), Vec::new());
        let doc = crate::parse("t.md", TextStore::from_bytes(md.as_bytes()));
        in_blocks(&doc.blocks, &mut out);
        out
    }

    /// Under a task's box the text starts with a line ending, of any kind.
    #[test]
    fn the_first_line_under_a_box_has_the_marks_of_its_quote_taken_off() {
        for md in [
            "> - [ ]\n>   $$ x $$",
            "> - [ ] \n>   $$ x $$",
            "> - [ ]\n>   $$ x $$\n>   ===",
            "- > - [ ]\n  >   $$ x $$",
        ] {
            for end in ["\n", "\r\n", "\r"] {
                let md = md.replace('\n', end);
                let at = md.find('$').unwrap();
                let formula = at..at + "$$ x $$".len();
                assert_eq!(found(&md), [formula], "{md:?}");
                assert_eq!(found(&md), shown(&md).0, "{md:?}");
            }
        }
    }

    /// What is beside a box is not at the start of a line: a `>` there is text.
    #[test]
    fn a_text_beside_a_box_has_no_marks_taken_off() {
        for md in ["> - [ ]  > $$ x $$", "> - [ ] \t> $$ x $$"] {
            assert_eq!(found(md), [], "{md:?}");
            assert_eq!(shown(md).0, [], "{md:?}");
        }
    }

    /// The columns that the lines of each task of `md` are indented, and of each
    /// item as the parser has them, by where their markers are.
    fn indents(md: &str) -> (HashMap<usize, usize>, HashMap<usize, usize>) {
        let store = TextStore::from_bytes(md.as_bytes());
        let ctx = Ctx::new(&store);
        let arena = Arena::new();
        let root = comrak::parse_document(&arena, &ctx.read, &crate::options());
        let (mut tasks, mut items) = (HashMap::new(), HashMap::new());
        for node in root.descendants() {
            let place = ctx.offsets(node.data().sourcepos).0;
            if let NodeValue::Item(list) = &node.data().value {
                items.insert(place, list.marker_offset + list.padding);
            }
            let inner = node.first_child();
            if let (NodeValue::TaskItem(_), Some(inner)) = (&node.data().value, inner) {
                let Some(Container::Indent(columns)) = containers(&ctx, inner).pop() else {
                    panic!("a task is an indent");
                };
                tasks.insert(place, columns);
            }
        }
        (tasks, items)
    }

    #[test]
    fn a_task_is_indented_from_what_is_around_it_to_its_text() {
        for (md, columns) in [
            ("- [ ] b", 2),
            ("  -   [ ] b", 6),
            ("10)\t[ ] b", 4),
            ("1.     \n   [ ] b", 3),
            ("1.\r   [ ] b", 3),
            ("1.   \r   [ ] b", 3),
            ("- 10. [ ] b", 4),
            (">  - [ ] b", 3),
            (">\t- [ ] b", 4),
            ("- a\r   - [ ] b", 3),
            ("[^\u{e9}]: -\t[ ] b", 5),
            ("\u{feff} -\t[ ] b", 4),
        ] {
            let (tasks, _) = indents(md);
            assert_eq!(tasks.into_values().collect::<Vec<_>>(), [columns], "{md:?}");
        }
    }

    #[test]
    fn a_nul_in_an_address_does_not_end_it() {
        for md in ["[a](\0$x$)", "[a](u\0 \"$x$\")", "<ab:\0$x$>"] {
            assert_eq!(found(md), [], "{md:?}");
            assert_eq!(shown(md).0, [], "{md:?}");
        }
    }

    /// None is found that would have to be given up.
    #[test]
    fn a_bracket_in_a_formula_ends_no_label() {
        for (md, formulas) in [
            ("[$[$]: c", 0),
            ("[^$]$]: x", 0),
            ("[^[$]$]: x", 0),
            ("a\n[^[$]$$]: $y$", 1),
            ("[^`$]$`$]$]: x", 1),
            ("a [$[$]: c", 1),
            ("[$[$] c", 1),
            ("[a [$[$]: c", 1),
            ("| [$[$]: c |\n|---|", 1),
            ("| [^$]$]: c |\n|---|", 1),
            ("[^$]$]: a | b\n--|--", 0),
            ("> a | b\n> --|--\n> [^$]$]: a | b", 0),
            ("[$[$]: a | b\n--|--", 1),
        ] {
            let found = found(md);
            assert_eq!(found, shown(md).0, "{md:?}");
            assert_eq!(found.len(), formulas, "{md:?}");
        }
    }

    /// Without a bar before it a row starts its line, and with the image of a
    /// formula it could be another block. What follows it keeps its formulas.
    #[test]
    fn a_formula_makes_no_other_block_of_a_row() {
        for (row, formulas) in [
            ("[^$]$|]:", 0),
            ("[^|$]$]:", 0),
            ("[^$]$]: a|$[$ $y$", 1),
            ("```|$x`y$", 0),
            ("```|$`x`$ $y$", 1),
            ("```$x`y$|b", 0),
            ("[^a]|$y$", 1),
            ("|[^|$]$]:", 1),
            ("|```|$x`y$", 1),
            ("a|$]$ $x`y$", 2),
        ] {
            for md in [
                format!("a|b\n--|--\n{row}\n$v$|c\n\nd $w$\n"),
                format!("> a|b\n> --|--\n> {row}\n> $v$|c\n\nd $w$\n"),
                format!("{row}\n--|--\n$v$|c\n\nd $w$\n"),
            ] {
                let found = found(&md);
                assert_eq!(found, shown(&md).0, "{md:?}");
                assert_eq!(found.len(), formulas + 2, "{md:?}");
            }
        }
    }

    /// The document of `md` with the images wrong that `which` tells.
    fn with_wrong(md: &str, which: fn(usize, &str) -> bool) -> pathlamp_model::Document {
        wrong::WHICH.set(which);
        let doc = crate::parse("t.md", TextStore::from_bytes(md.as_bytes()));
        wrong::WHICH.set(|_, _| false);
        doc
    }

    /// All text of `blocks`, and the TeX of the formulas.
    fn text_and_tex(blocks: &[Block]) -> (String, Vec<String>) {
        fn in_spans(spans: &[Span], out: &mut (String, Vec<String>)) {
            for span in spans {
                out.0.push_str(&span.text);
                out.1.extend(span.tex.clone());
                in_spans(&span.children, out);
            }
        }
        fn in_blocks(blocks: &[Block], out: &mut (String, Vec<String>)) {
            for block in blocks {
                in_spans(&block.spans, out);
                block
                    .rows
                    .iter()
                    .flatten()
                    .for_each(|cell| in_spans(cell, out));
                in_blocks(&block.children, out);
            }
        }
        let mut out = (String::new(), Vec::new());
        in_blocks(blocks, &mut out);
        out
    }

    const PLACES: &str = "a $x_1$ $lost$ b\n\n# $y$\n\n| $lost$ $v$ | $w$ |\n|---|---|\n\n- $z$\n";
    const ALL: &str = "a $x_1$ $lost$ b$y$$lost$ $v$$w$$z$";

    #[test]
    fn where_a_formula_is_lost_its_text_is_read_without_formulas() {
        let doc = with_wrong(PLACES, |_, tex| tex == "lost");
        let (text, tex) = text_and_tex(&doc.blocks);
        assert_eq!(text, ALL);
        assert_eq!(tex, ["y", "w", "z"]);
    }

    #[test]
    fn where_formulas_are_lost_again_the_whole_text_is_read_without_them() {
        let doc = with_wrong(PLACES, |number, _| number == 0);
        let (text, tex) = text_and_tex(&doc.blocks);
        assert_eq!(text, ALL);
        assert_eq!(tex, [""; 0]);
    }

    #[test]
    fn what_is_left_of_an_image_is_found_wherever_it_is() {
        for (md, place) in [
            ("a *b\u{1}*", "b\u{1}"),
            ("# a\u{1}", "a\u{1}"),
            ("| a |\n|---|\n| b\u{1} |", "b\u{1}"),
            ("- a\u{1}", "a\u{1}"),
            ("b [a](<u\u{1}>)", "[a](<u\u{1}>)"),
            ("[a](u \"\u{1}\")", "[a](u \"\u{1}\")"),
            ("```a\u{1}\n```", "```a\u{1}\n```"),
            ("[^\u{1}]: b", "[^\u{1}]: b"),
            ("$$x\u{1}$$", "$$x\u{1}$$"),
        ] {
            let doc = crate::parse("t.md", TextStore::from_bytes(md.as_bytes()));
            let mut left = Vec::new();
            left_in_blocks(&doc.blocks, '\u{1}', &mut left);
            let first = left.first().map_or("", |place| &md[place.clone()]);
            assert_eq!(first, place, "{md:?}");
        }
    }

    /// The character that stands for others is none that an entity shows.
    #[test]
    fn a_control_character_written_as_an_entity_loses_no_formula() {
        let entities: String = (1..32).map(|c| format!("&#{c};&#x{c:X};")).collect();
        let doc = crate::parse(
            "t.md",
            TextStore::from_bytes(format!("a{entities} $x$").as_bytes()),
        );
        assert_eq!(text_and_tex(&doc.blocks).1, ["x"]);
    }

    /// The innermost of the last blocks of `md`.
    fn innermost(md: &str) -> Block {
        let doc = crate::parse("t.md", TextStore::from_bytes(md.as_bytes()));
        let mut blocks = doc.blocks;
        loop {
            let last = blocks.pop().expect("a block");
            if last.children.is_empty() {
                return last;
            }
            blocks = last.children;
        }
    }

    /// The second line has as many marks as there are quotes, but more indent
    /// between them, so that it is past the limit of levels at the ninth: that
    /// and the tenth are of the formula, and none is a quote's.
    #[test]
    fn a_mark_past_the_limit_is_in_the_formula_also_where_a_quote_is_open() {
        let list: String = (0..17)
            .map(|i| format!("{}- a\n\n", "    ".repeat(i)))
            .collect();
        let start = " ".repeat(66);
        let first = format!("{list}{start}{}a $b\n", "> ".repeat(15));
        let md = format!("{first}{start}{}c$ d\n", ">   ".repeat(10));
        let block = innermost(&md);
        let spans: Vec<_> = block.spans.iter().map(|span| span.kind).collect();
        assert_eq!(spans, [SpanKind::Text, SpanKind::Math, SpanKind::Text]);
        let tex = block.spans[1].tex.as_deref();
        assert_eq!(tex, Some("b\n>   >   c"));
    }

    /// The dollar signs in the label of a link are the label's.
    #[test]
    fn a_mark_past_the_limit_can_be_in_the_label_of_a_link() {
        let deep = ">".repeat(16);
        let label = format!("[$x$ c\n{deep}> d]");
        let md = format!("{deep}{label}: /u\n{deep}\n{deep}{label}\n");
        let [link] = &innermost(&md).spans[..] else {
            panic!("other spans than a link");
        };
        assert_eq!(
            link.link.as_ref().map(|link| link.target.as_str()),
            Some("/u")
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        /// The parser has them of the same item without a box.
        #[test]
        fn a_task_is_indented_as_an_item_is(
            pieces in prop::collection::vec(prop::sample::select(&[
                "- ", "- ", "-", "1.", "10) ", "123456789. ", ">", "> ", "[^n]: ", "[^\u{e9}a]:",
                " ", " ", "  ", "    ", "\t", "\t", "@@@ b", "@@@ b", "@@@", "@@@ b\n", "@@@ b\n\n",
                "a", "\n", "\r", "\r\n", "\n  ", "\n    ", "\n> ", "\n>\t", "\0",
            ][..]), 1..24),
            is_marked in any::<bool>(),
        ) {
            let mark = if is_marked { "\u{feff}" } else { "" };
            let md = format!("{mark}{}", pieces.concat());
            let (tasks, _) = indents(&md.replace("@@@", "[ ]"));
            let (_, items) = indents(&md.replace("@@@", "bbb"));
            for (at, columns) in tasks {
                prop_assert_eq!(Some(&columns), items.get(&at), "{:?} at {}", md, at);
            }
        }

        /// The parser finds what was found before it, whatever is around it: it
        /// has read all that is before a formula as this module has.
        #[test]
        fn each_formula_found_is_in_the_document(
            pieces in prop::collection::vec(prop::sample::select(&[
                "$", "$", "$", "$", " $", "$ ", "$$", "$$", "$`", "`$", "a", "b ", " ", " ",
                "`", "`", "``", "\\", "\\|", "[", "[", "]", "](", "](u ", "](<", ")", "(", ">)",
                "![", "[^", "\\\\", "\\\\|", "]:", "]: x", "\n[", "\n[^", "\x0b", "\x0c", "&copy;", "$x$", "$a\nb$", "$[$",
    "[r]", "[^n]", "\"", "\"", "'", "<b ", "<b t=\"", "\">", ">", "<",
                "<!--", "-->", "<!X ", "<?", "?>", "<http:", "http://a.b/", "http://é", " www.a.b",
                "@b.co", "&amp;", "*", "_", "**", "~~", "|", "\n", "\n", "\r\n", "\n\n", "\n> ",
                "\n- ", "\n  ", "\n| h | i |\n|---|---|\n| ", " | ", "日", "e\u{301}", "\t", ".",
                "\n--|--\n", "# ", "- [ ] ", "\n  > ", "\n- [x] > ", "\n    ", "  \n", "www.",
                "\n[z]: ", "é", "\0", "&#36;", "\n\n[^m]: ", "\n===\n", "~~~",
            ][..]), 0..32),
        ) {
            let md = format!("{}\n\n[r]: /r\n\n[^n]: n\n", pieces.concat());
            let (shown, images) = shown(&md);
            let is_shown = |f: &Range<usize>| {
                !images.iter().any(|image| image.start <= f.start && f.end <= image.end)
            };
            let found: Vec<_> = found(&md).into_iter().filter(is_shown).collect();
            prop_assert_eq!(shown, found, "{:?}", md);
        }
    }
}
