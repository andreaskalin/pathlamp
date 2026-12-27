//! Inline spans of paragraphs and headings.
//!
//! [`Ctx::spans`] turns the inline nodes of a comrak paragraph or heading
//! into model [`Span`]s with exact source ranges.
//!
//! # Span rules
//!
//! * `text`: a run of ordinary text. `text` is the rendered text: backslash
//!   escapes and entities are resolved as comrak resolves them, so the
//!   `source` (which keeps the raw syntax) can be longer than the text.
//!   Adjacent runs that touch in the source are merged into one span.
//! * `emphasis`, `strong`, `strike`: containers with the nested spans in
//!   `children` and an empty `text`. `source` covers the delimiters.
//! * `code`: a leaf with class `code.inline`. `text` is the literal
//!   content, never parsed further. comrak's rule applies: a line ending
//!   inside becomes a space, and when the content both starts and ends
//!   with a space (and is not all spaces) one space is stripped from each
//!   end. A CRLF is one space, like an LF: `text` never holds a `\r`.
//!   `source` covers the backtick runs.
//! * `break`: a soft break (a line ending) or a hard break (two or more
//!   trailing spaces, or a backslash, then the line ending). `text` is
//!   `"\n"` for both. `source` is the raw syntax including the line
//!   ending (`"\n"`, `"\r\n"`, `"  \n"`, `"\\\n"`), which is how the two
//!   are told apart. Container prefixes on the next line (`> `) and the
//!   indent of the next line are not part of it.
//! * Inline HTML (`<span>`, `</b>`) is never interpreted: one `text` leaf
//!   per tag, `text` the literal tag, class `html.inline`.
//! * `link`: a container with the link text as `children` and an empty
//!   `text`; `source` covers the whole `[text](url "title")`, `[text][id]`,
//!   `[text][]`, `[text]`, `<url>` or bare URL. Its [`Link`] has the
//!   resolved target and title and the kind (see [`crate::links`]).
//! * `image`: a container with an empty `text` whose `children` are the
//!   alt text: its `text`, `code` and `break` leaves, each with its
//!   source, also those in emphasis, a link or an image in it. Those
//!   containers are dropped, and so is a footnote reference, which an alt
//!   text does not show. Where comrak's positions leave a leaf without a
//!   source, the alt text is one `text` leaf with the image's. Its [`Link`] is of kind `explicit`, target the
//!   image source and `title` the whole alt text. The image's own title
//!   attribute is not kept. `source` covers `![alt](src "t")`.
//! * A footnote reference (`[^id]`, only when the footnote is defined) is
//!   a `link` leaf of class `footnote.ref` whose `text` is its raw source
//!   and whose [`Link`] is of kind `footnote` with the footnote id as
//!   target.
//! * Any other inline node is a single literal `text` leaf whose `text`
//!   is its raw source.
//!
//! # Ranges
//!
//! comrak's inline positions are used and verified: every range is moved
//! onto character boundaries and clamped into its parent's range (the
//! block, or the enclosing span) and after the previous sibling, so no
//! input yields an invalid range. Where comrak is wrong the ranges are
//! repaired from the source text:
//!
//! * the text of an escaped punctuation character (`\*`) starts after
//!   its backslash in comrak; the backslash is included;
//! * a break is recomputed: its line ending is the first one after the
//!   previous sibling, and a hard break reaches back over the backslash
//!   or all trailing spaces (comrak's range is empty or a space short
//!   after some inputs, notably with CRLF);
//! * a code span ends with the next backtick run of the length of its first
//!   one, which only matters where comrak's place for it is wrong (see
//!   `anchor_literal`).
//!
//! Before that, the places in a text of more than one line, and in one of any
//! length right above a table, are put right in comrak's tree (see
//! `crate::joined`). comrak does not count the lines of the link reference
//! definitions at the start of a paragraph or a setext heading, nor a line
//! ending in what closes a link or an image, and it puts the end of a code
//! span or a tag over lines behind the prefix of another line. It also counts
//! the rest of a tab, which a nested list takes a part of, besides the tab,
//! and in the lines above a table it reads `\|` as `|` and counts one byte for
//! it. The lines are joined again as comrak joins them, by the prefixes the
//! blocks around them give them (see `crate::prefix`), and the definitions
//! read again to count their lines (see `crate::definitions`). The indent that
//! comrak keeps before a first line of text that is a lazy continuation is no
//! text. The block keeps the lines of the definitions; its spans start after
//! them. A link's or an image's source holds the prefixes of the later lines
//! it is on, as a code span's does.
//!
//! After that a text span that is a literal slice of the source is still
//! placed by its content (see `anchor_literal`): its range holds exactly its
//! text, where a NUL is a space.
//!
//! # Nesting cap
//!
//! Containers nested deeper than [`MAX_SPAN_DEPTH`] levels are replaced by
//! one literal `text` leaf that holds their plain text (breaks as `"\n"`),
//! so recursion in the model stays bounded and no text is lost.

use crate::blocks::{CellPlace, Ctx, sound};
use crate::definitions::definition_lines;
use crate::joined::Joined;
use crate::links;
use crate::places::{Places, places};
use crate::prefix::{Container, ContainerKind, Prefix, prefix, task_indent};
use comrak::Node;
use comrak::nodes::{NodeValue, Sourcepos};
use pathlamp_model::{Span, SpanKind};
use pathlamp_text::Range;
use std::collections::HashMap;

/// Containers nested this deep (the top level is 0) keep their own span
/// but are flattened into a literal text leaf.
pub const MAX_SPAN_DEPTH: usize = 16;

/// Where the texts of a run of siblings on one line are found.
struct Ahead {
    /// The end of the part of the line searched.
    to: usize,
    /// The places of a text, by the index of its node.
    places: HashMap<usize, Places>,
}

impl Ctx<'_> {
    /// The inline spans of a paragraph or heading `node` whose block
    /// covers `block`.
    pub(crate) fn spans(&self, node: Node<'_>, block: Range) -> Vec<Span> {
        let lines = self.text_lines(node);
        let start = lines.and_then(|(first, last)| self.put_right(node, first, last));
        let text = Range {
            start: start.map_or(block.start, |start| {
                self.pos(start.clamp(block.start.offset, block.end.offset))
            }),
            end: block.end,
        };
        self.level_shown(node, text, None)
    }

    /// The inline spans of a table cell `node` that is at `cell` (see the
    /// crate docs for the escaped pipe repair).
    pub(crate) fn cell_spans(&self, node: Node<'_>, within: Range, cell: CellPlace) -> Vec<Span> {
        self.level_shown(node, within, Some(cell))
    }

    /// The spans of `node` with what was hidden from comrak put back.
    fn level_shown(&self, node: Node<'_>, within: Range, cell: Option<CellPlace>) -> Vec<Span> {
        let mut spans = self.level(node, within, 0, cell);
        if let Some(stand_ins) = &self.stand_ins {
            stand_ins.put_back(&mut spans);
        }
        spans
    }

    /// The first and the last line of the text of `node` if there are more
    /// than one, or if it is right above a table. comrak has the places in
    /// any other line right.
    fn text_lines(&self, node: Node<'_>) -> Option<(usize, usize)> {
        let ast = node.data();
        let (first, end) = (ast.sourcepos.start.line, ast.sourcepos.end.line);
        let last = match &ast.value {
            // The last line is the underline.
            NodeValue::Heading(heading) if heading.setext => end.saturating_sub(1),
            _ => end,
        };
        (first < last || is_above_table(node, last)).then_some((first, last))
    }

    /// Put the places comrak reports for the nodes below `node`, whose text
    /// is on lines `first..=last`, where they are in the source, and give the
    /// byte where the text starts, behind any definitions.
    ///
    /// `None`, with nothing done, when the lines are not the ones comrak had:
    /// a place does not fit them (see [`Joined::put_right`]), or a paragraph
    /// above a table starts with definitions and then the underline of a
    /// heading, where comrak names too early a line for its end and for the
    /// table as well.
    fn put_right(&self, node: Node<'_>, first: usize, last: usize) -> Option<usize> {
        let around = self.around(node);
        let above_table = is_above_table(node, last);
        let mut joined = if above_table {
            Joined::above_table()
        } else {
            Joined::default()
        };
        let mut prefixes = Vec::new();
        for number in first..=last {
            let (start, end) = self.line_bytes(number);
            let prefix = prefix(self.read_line(number), number, &around);
            joined.push(
                prefix.len,
                prefix.spaces,
                self.read.get(start + prefix.len..end)?,
            );
            prefixes.push(prefix);
        }
        let mut definitions = definition_lines(&joined.text);
        if definitions > 0 && above_table {
            if starts_with_underline(node) {
                return None;
            }
            // comrak made a paragraph of the lines right above the table's
            // header without taking the definitions out.
            definitions = 0;
        }
        joined.define(definitions);
        let prefix = prefixes.get(definitions)?;
        if !joined.put_right(node, first) {
            return None;
        }
        if definitions > 0 {
            drop_indent(node, prefix);
        }
        Some(self.line_bytes(first + definitions).0 + prefix.len + prefix.indent)
    }

    /// The text of `line` as comrak reads it.
    pub(crate) fn read_line(&self, line: usize) -> &str {
        let start = self.line_bytes(line).0;
        let len = self.text.line_text(line).map_or(0, str::len);
        &self.read[start..start + len]
    }

    /// The quotes, list items and footnote definitions around `node`, from
    /// the outermost in.
    pub(crate) fn around(&self, node: Node<'_>) -> Vec<Container> {
        let mut blocks: Vec<_> = node.ancestors().skip(1).collect();
        blocks.reverse();
        let mut around = Vec::new();
        for block in blocks {
            let ast = block.data();
            let line = ast.sourcepos.start.line;
            let kind = match &ast.value {
                NodeValue::Item(list) => ContainerKind::Item(list.marker_offset + list.padding),
                NodeValue::TaskItem(_) => {
                    ContainerKind::Item(task_indent(self.read_line(line), line, &around))
                }
                NodeValue::FootnoteDefinition(_) => ContainerKind::Footnote,
                NodeValue::BlockQuote | NodeValue::Alert(_) => ContainerKind::Quote,
                _ => continue,
            };
            around.push(Container { kind, line });
        }
        around
    }

    /// The source bytes of a node at `sp`: in a block, or in the table cell
    /// at `cell`, where comrak reduces `\|` escapes.
    fn reported(&self, sp: Sourcepos, cell: Option<CellPlace>) -> (usize, usize) {
        let (start, end) = (sp.start, sp.end);
        let places = |shift: isize| {
            let on = |column: usize| column.saturating_add_signed(shift);
            self.bytes((start.line, on(start.column)), (end.line, on(end.column)))
        };
        self.on_characters(match cell {
            Some(CellPlace { start, shift }) => {
                let (a, b) = places(shift);
                (self.unescape_pipes(a, start), self.unescape_pipes(b, start))
            }
            None => places(0),
        })
    }

    fn level(
        &self,
        parent: Node<'_>,
        within: Range,
        depth: usize,
        cell: Option<CellPlace>,
    ) -> Vec<Span> {
        let mut out: Vec<Span> = Vec::new();
        // The last span came from a comrak `Text` node and may absorb the
        // next one.
        let mut mergeable = false;
        let mut ahead: Option<Ahead> = None;
        for (i, node) in parent.children().enumerate() {
            let ast = node.data.borrow();
            let floor = out
                .last()
                .map_or(within.start.offset, |s| s.source.end.offset);
            let lo = floor.max(within.start.offset);
            let mut offsets = self.reported(ast.sourcepos, cell);
            match &ast.value {
                NodeValue::Text(t) => {
                    offsets = self.anchor_literal(t, offsets, lo, within.end.offset, |from, to| {
                        let known = ahead.as_ref().filter(|known| known.to == to);
                        if let Some(places) = known.and_then(|known| known.places.get(&i)) {
                            return *places;
                        }
                        let found = self.look_ahead(node, i, (from, to), cell);
                        let places = found.places[&i];
                        ahead = Some(found);
                        places
                    });
                    offsets.0 = self.include_escape(offsets.0, lo);
                }
                NodeValue::SoftBreak => offsets = self.break_offsets(lo, within.end.offset, false),
                NodeValue::LineBreak => offsets = self.break_offsets(lo, within.end.offset, true),
                NodeValue::Code(c) => {
                    offsets.1 = self.code_end(offsets.0, c.num_backticks, offsets.1);
                }
                _ => {}
            }
            let range = self.fit(offsets, floor, within);
            let span = match &ast.value {
                NodeValue::Text(t) => {
                    if let (true, Some(last)) = (mergeable, out.last_mut())
                        && last.source.end.offset == range.start.offset
                    {
                        last.text.push_str(t);
                        last.source.end = range.end;
                        continue;
                    }
                    mergeable = true;
                    out.push(Span::new(SpanKind::Text, range, t.as_ref()));
                    continue;
                }
                NodeValue::SoftBreak => Span::line_break(range, false),
                NodeValue::LineBreak => Span::line_break(range, true),
                NodeValue::Code(c) => {
                    // comrak turns the `\n` of a CRLF into a space and keeps
                    // the `\r`: where the places were not put right, and the
                    // text with them, it is taken out here.
                    Span::new(SpanKind::Code, range, c.literal.replace('\r', ""))
                        .with_class("code.inline")
                }
                NodeValue::HtmlInline(h) => {
                    Span::new(SpanKind::Text, range, h.as_str()).with_class("html.inline")
                }
                NodeValue::Emph | NodeValue::Strong | NodeValue::Strikethrough => {
                    let kind = match ast.value {
                        NodeValue::Emph => SpanKind::Emphasis,
                        NodeValue::Strong => SpanKind::Strong,
                        _ => SpanKind::Strike,
                    };
                    if depth >= MAX_SPAN_DEPTH {
                        Span::new(SpanKind::Text, range, plain_text(node))
                    } else {
                        Span::new(kind, range, "").with_children(self.level(
                            node,
                            range,
                            depth + 1,
                            cell,
                        ))
                    }
                }
                NodeValue::Link(l) => {
                    let raw = &self.text.text()[range.start.offset..range.end.offset];
                    let link = links::link(raw, &l.url, &l.title);
                    if depth >= MAX_SPAN_DEPTH {
                        Span::new(SpanKind::Text, range, plain_text(node))
                    } else {
                        Span::new(SpanKind::Link, range, "")
                            .with_children(self.level(node, range, depth + 1, cell))
                            .with_link(link)
                    }
                }
                NodeValue::Image(l) => {
                    let alt = plain_text(node);
                    let link = links::image(&l.url, &alt);
                    let pieces = (depth < MAX_SPAN_DEPTH)
                        .then(|| leaves(self.level(node, range, depth + 1, cell)))
                        .filter(|pieces| sound(pieces));
                    let children =
                        pieces.unwrap_or_else(|| vec![Span::new(SpanKind::Text, range, alt)]);
                    Span::new(SpanKind::Image, range, "")
                        .with_children(children)
                        .with_link(link)
                }
                NodeValue::FootnoteReference(r) => {
                    let raw = &self.text.text()[range.start.offset..range.end.offset];
                    Span::new(SpanKind::Link, range, raw)
                        .with_class("footnote.ref")
                        .with_link(links::footnote(&r.name))
                }
                // Replaced by the gfm-extras story.
                _ => {
                    let raw = &self.text.text()[range.start.offset..range.end.offset];
                    Span::new(SpanKind::Text, range, raw)
                }
            };
            mergeable = false;
            out.push(span);
        }
        out
    }

    /// A text node's `(start, end)` can be off from the bytes that hold its
    /// text: in a paragraph above a table that starts with definitions and
    /// the underline of a heading, and in that table's header, where comrak
    /// names too early a line. This leaves a range that
    /// holds `text` alone (no occurrence is nearer than the one at comrak's
    /// start).
    ///
    /// A text node that is a literal slice of the source (no escape or
    /// entity in it, so comrak's range is no longer than the text) is
    /// anchored by its content: it is the occurrence of `text` in the line
    /// that comrak's end is on, nearest to comrak's start, never before
    /// `lo` or past `hi`. The range then holds exactly `text`. Siblings
    /// cannot get the same occurrence: the previous one ends at `lo`. A
    /// text that is not found (unescaped or decoded) keeps comrak's range.
    /// The source is compared as comrak reads it: the space it makes of a
    /// NUL is found at the NUL.
    ///
    /// Nearly every text is at comrak's start. For the others `look_up`
    /// gives the places of `text` around `a` in the part of the line it is
    /// given, which it searches once for all the siblings on the line (see
    /// [`Ctx::look_ahead`]): a search for each would cost the square of the
    /// line's length.
    fn anchor_literal(
        &self,
        text: &str,
        (a, b): (usize, usize),
        lo: usize,
        hi: usize,
        look_up: impl FnOnce(usize, usize) -> Places,
    ) -> (usize, usize) {
        let s = self.read.as_ref();
        let n = text.len();
        // A range longer than the text is an entity or similar: the text
        // is decoded and the range is right.
        if n == 0 || b.saturating_sub(a) > n {
            return (a, b);
        }
        if (lo..=b).contains(&a)
            && a + n <= hi
            && s[a..].starts_with(text)
            && !text.contains(['\n', '\r'])
        {
            return (a, a + n);
        }
        // `b` is clamped into its own line by `offsets`, and `lo`, `hi`
        // and `b` are character boundaries, so the slices below are safe.
        debug_assert!(s.is_char_boundary(b.min(s.len())));
        let (start, end) = self.line_around(b.min(s.len()));
        // Start at the line ending before the line, if any: `text` has none.
        let from = start.saturating_sub(1).max(lo);
        let to = end.min(hi);
        if from + n > to {
            return (a, b);
        }
        let places = look_up(from, to);
        let before = places.before.filter(|&x| x >= from);
        let after = if a >= from {
            places.after
        } else if places.last.is_some_and(|x| x >= from) {
            // The previous sibling ends after comrak's start. The search
            // ends at a place, and the next sibling's starts after it.
            s[from..to].find(text).map(|i| from + i)
        } else {
            None
        };
        let nearest = match (before, after) {
            (Some(x), Some(y)) if a - x <= y - a => Some(x),
            (before, None) => before,
            (_, after) => after,
        };
        nearest.map_or((a, b), |x| (x, x + n))
    }

    /// Where the text of `node`, the child with index `i` of its parent, and
    /// the texts of the siblings after it on its line are found in the source
    /// `from..to`, around the places comrak reports for them.
    fn look_ahead(
        &self,
        node: Node<'_>,
        i: usize,
        (from, to): (usize, usize),
        cell: Option<CellPlace>,
    ) -> Ahead {
        let line = node.data.borrow().sourcepos.end.line;
        let mut indexes = Vec::new();
        let mut wanted = Vec::new();
        for (i, node) in (i..).zip(node.following_siblings()) {
            let ast = node.data.borrow();
            if ast.sourcepos.end.line != line {
                break;
            }
            if let NodeValue::Text(text) = &ast.value
                && !text.is_empty()
            {
                let near = self.reported(ast.sourcepos, cell).0;
                indexes.push(i);
                wanted.push((text.to_string(), near.saturating_sub(from)));
            }
        }
        let found = places(&self.read[from..to], &wanted);
        let in_text = |place: Option<usize>| place.map(|x| from + x);
        let found = found.into_iter().map(|p| Places {
            before: in_text(p.before),
            after: in_text(p.after),
            last: in_text(p.last),
        });
        Ahead {
            to,
            places: indexes.into_iter().zip(found).collect(),
        }
    }

    /// comrak starts the text of an escaped punctuation character
    /// (`\*`) after the backslash. Move `start` back over it.
    fn include_escape(&self, start: usize, floor: usize) -> usize {
        let s = self.text.text().as_bytes();
        let escaped = start > floor
            && s.get(start).is_some_and(u8::is_ascii_punctuation)
            && s[start - 1] == b'\\';
        if escaped { start - 1 } else { start }
    }

    /// The source of the break after the previous sibling, which ends at
    /// `lo`: only trailing spaces or a backslash can lie before the line
    /// ending. comrak's own break positions are off after some inputs
    /// (an empty range, or a range one space short). At the parent's end,
    /// `hi`, no source is left for a break: it is not searched for past it,
    /// again for every sibling.
    fn break_offsets(&self, lo: usize, hi: usize, hard: bool) -> (usize, usize) {
        if lo >= hi {
            return (hi, hi);
        }
        let s = self.text.text();
        let nl = s[lo..].find(['\n', '\r']).map_or(s.len(), |i| lo + i);
        let end = if s[nl..].starts_with("\r\n") {
            nl + 2
        } else {
            (nl + 1).min(s.len())
        };
        let mut start = nl;
        if hard {
            if start > lo && s.as_bytes()[start - 1] == b'\\' {
                start -= 1;
            } else {
                while start > lo && s.as_bytes()[start - 1] == b' ' {
                    start -= 1;
                }
            }
        }
        (start, end)
    }

    /// The end of a code span is off where its start is (see
    /// [`Ctx::anchor_literal`]). The span ends with the next backtick run of
    /// exactly `ticks` backticks after its opening run at `start`; keep
    /// comrak's `end` if there is none.
    fn code_end(&self, start: usize, ticks: usize, end: usize) -> usize {
        let s = self.text.text();
        let open = s[start..].bytes().take_while(|&b| b == b'`').count();
        if open != ticks {
            return end;
        }
        let mut at = start + open;
        while let Some(i) = s[at..].find('`') {
            let run_start = at + i;
            let run = s[run_start..].bytes().take_while(|&b| b == b'`').count();
            if run == ticks {
                return run_start + run;
            }
            at = run_start + run;
        }
        end
    }

    /// Turn byte offsets into a range inside `within` and not before
    /// `floor`.
    fn fit(&self, (a, b): (usize, usize), floor: usize, within: Range) -> Range {
        // `a`, `b`, `floor` and `within` are all on character boundaries,
        // and so is any of them chosen by max or min.
        let hi = within.end.offset;
        let a = a.max(floor).max(within.start.offset).min(hi);
        let b = b.max(a).min(hi);
        Range {
            start: self.pos(a),
            end: self.pos(b),
        }
    }
}

/// Whether `node` is a paragraph with its last line, `last`, right above a
/// table: comrak made both of one paragraph.
fn is_above_table(node: Node<'_>, last: usize) -> bool {
    matches!(node.data().value, NodeValue::Paragraph)
        && node.next_sibling().is_some_and(|next| {
            let ast = next.data();
            matches!(ast.value, NodeValue::Table(_)) && ast.sourcepos.start.line == last + 1
        })
}

/// Whether the text of `node`, a paragraph with definitions at its start,
/// starts with the underline of a heading. comrak takes the definitions out
/// when it comes to such a line, and as no text is left to make a heading of,
/// the line is text. If they are not taken out, the text starts with a `[`.
fn starts_with_underline(node: Node<'_>) -> bool {
    node.first_child().is_some_and(|first| {
        let ast = first.data();
        matches!(&ast.value, NodeValue::Text(text) if text.starts_with(['=', '-']))
    })
}

/// Take the indent of the first line, whose prefix is `prefix`, off the text of
/// `node`: comrak left it there. The spaces for a part of a tab are not in the
/// source, where the places are already.
fn drop_indent(node: Node<'_>, prefix: &Prefix) {
    // The marker of a task item is taken off already, the indent with it.
    let is_task = |item: Node<'_>| matches!(item.data().value, NodeValue::TaskItem(_));
    if node.previous_sibling().is_none() && node.parent().is_some_and(is_task) {
        return;
    }
    let Some(first) = node.first_child() else {
        return;
    };
    let mut ast = first.data_mut();
    let NodeValue::Text(text) = &mut ast.value else {
        return;
    };
    let rest = text.trim_start_matches([' ', '\t']);
    let dropped = (prefix.spaces + prefix.indent).min(text.len() - rest.len());
    *text = text[dropped..].to_string().into();
    let empty = text.is_empty();
    ast.sourcepos.start.column += dropped.saturating_sub(prefix.spaces);
    drop(ast);
    if empty {
        first.detach();
    }
}

/// The leaves of `spans` that an alt text shows, without the containers
/// around them and without footnote references.
fn leaves(spans: Vec<Span>) -> Vec<Span> {
    spans
        .into_iter()
        .flat_map(|span| match span.kind {
            SpanKind::Text | SpanKind::Code | SpanKind::Break => vec![span],
            _ => leaves(span.children),
        })
        .collect()
}

/// The plain text below `node`: text and code literals, breaks as `"\n"`,
/// inline HTML literally.
fn plain_text(node: Node<'_>) -> String {
    let mut out = String::new();
    for n in node.descendants().skip(1) {
        match &n.data.borrow().value {
            NodeValue::Text(t) => out.push_str(t),
            NodeValue::Code(c) => out.push_str(&c.literal),
            NodeValue::HtmlInline(h) => out.push_str(h),
            NodeValue::SoftBreak | NodeValue::LineBreak => out.push('\n'),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::parse;
    use pathlamp_text::TextStore;

    /// The sources of the top spans of the first block in `s`, a quote.
    fn quoted(s: &str) -> Vec<&str> {
        let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
        let spans = &doc.blocks[0].children[0].spans;
        spans
            .iter()
            .map(|span| &s[span.source.start.offset..span.source.end.offset])
            .collect()
    }

    #[test]
    fn a_tag_ends_at_its_own_bracket_not_at_a_quote_marker_or_a_later_one() {
        assert_eq!(
            quoted("> x\n> y <a\n>      > > z\n"),
            ["x", "\n", "y ", "<a\n>      >", " > z"]
        );
        assert_eq!(
            quoted("> x\n> y <a\n    > > z\n"),
            ["x", "\n", "y ", "<a\n    >", " > z"]
        );
    }
}
