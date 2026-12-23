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
//! * a code span that spans lines ends in comrak before its closing
//!   backticks; it ends with the next backtick run of the same length;
//! * an HTML tag that spans lines ends in comrak behind the prefix of
//!   another line; it ends where its text does behind its last line's own.
//!
//! A tab in the indent of a continuation line inside a nested list makes
//! comrak report every column of that line, start and end, of every node,
//! too far right by the same one to three bytes. The shift of a line is
//! found from its indent and the blocks around it (see `crate::prefix`), and
//! taken off every position on that line; a node
//! that spans lines takes each end's own line's shift.
//!
//! comrak takes the link reference definitions at the start of a paragraph,
//! or of a setext heading, out of its text without counting their lines, so
//! it reports every place that many lines too early, in a column counted on
//! from the prefix (`> `, an indent) of the line it names. The definitions
//! are read again to count their lines (see `crate::definitions`), and each
//! place is put on its own line, behind that line's prefix. The indent that
//! comrak keeps before a first line of text that is a lazy continuation is
//! no text. The block keeps the lines of the definitions; its spans start
//! after them.
//!
//! After that a text
//! span that is a literal slice of the source is still placed by its
//! content (see `anchor_literal`): its range holds exactly its text, where
//! a NUL is a space.
//!
//! # Nesting cap
//!
//! Containers nested deeper than [`MAX_SPAN_DEPTH`] levels are replaced by
//! one literal `text` leaf that holds their plain text (breaks as `"\n"`),
//! so recursion in the model stays bounded and no text is lost.

use crate::blocks::{Ctx, sound};
use crate::definitions::definition_lines;
use crate::links;
use crate::places::{Places, places};
use crate::prefix::{Container, ContainerKind, Prefix, prefix, task_indent};
use comrak::Node;
use comrak::nodes::{LineColumn, NodeValue, Sourcepos};
use pathlamp_model::{Span, SpanKind};
use pathlamp_text::Range;
use std::cell::{LazyCell, OnceCell};
use std::collections::HashMap;

/// Containers nested this deep (the top level is 0) keep their own span
/// but are flattened into a literal text leaf.
pub const MAX_SPAN_DEPTH: usize = 16;

/// How the lines and columns comrak reports for the nodes of a block or a
/// cell differ from those of the source.
struct Columns {
    /// The first source byte of a table cell, whose `\|` escapes comrak
    /// reduces.
    cell: Option<usize>,
    /// Where the lines comrak names are, by their number; a line that is
    /// right is left out.
    lines: HashMap<usize, Line>,
    /// The blocks around the block, once a node has asked for them.
    around: OnceCell<Vec<Container>>,
}

/// Where a line that comrak names is in the source.
struct Line {
    number: usize,
    /// How far into the line comrak's columns count what it takes for its
    /// prefix, in bytes.
    counted: usize,
    /// The bytes of the prefix it has.
    prefix: usize,
}

/// The link reference definitions at the start of a block.
struct Definitions {
    /// How many lines they take.
    lines: usize,
    /// The prefixes of the block's lines, theirs included.
    prefixes: Vec<Prefix>,
}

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
        let Some(definitions) = self.definitions(node) else {
            let columns = Columns {
                cell: None,
                lines: self.shifted_lines(node),
                around: OnceCell::new(),
            };
            return self.level(node, block, 0, &columns);
        };
        let first = node.data().sourcepos.start.line + definitions.lines;
        let prefix = &definitions.prefixes[definitions.lines];
        drop_indent(node, prefix.spaces + prefix.indent);
        let start = self.line_bytes(first).0 + prefix.len + prefix.indent;
        let text = Range {
            start: self.pos(start.clamp(block.start.offset, block.end.offset)),
            end: block.end,
        };
        let columns = Columns {
            cell: None,
            lines: moved_lines(first, &definitions),
            around: OnceCell::new(),
        };
        self.level(node, text, 0, &columns)
    }

    /// The inline spans of a table cell `node` whose first source byte is
    /// `start` (see the crate docs for the escaped pipe repair).
    pub(crate) fn cell_spans(&self, node: Node<'_>, within: Range, start: usize) -> Vec<Span> {
        let columns = Columns {
            cell: Some(start),
            lines: HashMap::new(),
            around: OnceCell::new(),
        };
        self.level(node, within, 0, &columns)
    }

    /// The lines of `node`, a block that starts with no definition, whose
    /// columns comrak reports shifted.
    ///
    /// A lazy continuation line is shifted (one that is not indented to the
    /// innermost block around it) when a block further out takes a part of a
    /// tab in its prefix. comrak puts spaces in the text for the rest of the
    /// tab and counts them besides the tab itself.
    fn shifted_lines(&self, node: Node<'_>) -> HashMap<usize, Line> {
        let around = LazyCell::new(|| self.around(node));
        let lines = node.data().sourcepos;
        (lines.start.line + 1..=lines.end.line)
            .filter_map(|number| {
                let text = self.read_line(number);
                // All that can be the prefix of a line that opens no block.
                let rest = text.trim_start_matches([' ', '\t', '>']);
                if !text[..text.len() - rest.len()].contains('\t') {
                    return None;
                }
                let counted = prefix(text, number, &around).spaces;
                let line = Line {
                    number,
                    counted,
                    prefix: 0,
                };
                (counted > 0).then_some((number, line))
            })
            .collect()
    }

    /// The definitions that comrak took out of the start of `node`, unless
    /// there are none.
    ///
    /// Nothing comrak says shows how many lines they took: after a link over
    /// two lines its last line is too early as well, and the text can look
    /// like a definition. So they are read from the source, by comrak's
    /// rules and in the text it had.
    fn definitions(&self, node: Node<'_>) -> Option<Definitions> {
        let (first, last) = self.defining_lines(node)?;
        let around = self.around(node);
        let mut content = String::new();
        let mut prefixes = Vec::new();
        for number in first..=last {
            let (start, end) = self.line_bytes(number);
            let prefix = prefix(self.read_line(number), number, &around);
            let text = &self.read[start + prefix.len..end];
            if number == first && !text.starts_with('[') {
                return None;
            }
            content.extend(std::iter::repeat_n(' ', prefix.spaces));
            content.push_str(text);
            prefixes.push(prefix);
        }
        let lines = definition_lines(&content);
        (0 < lines && lines < prefixes.len()).then_some(Definitions { lines, prefixes })
    }

    /// The first and the last line of the text of `node` if comrak takes
    /// definitions out of it and it can start with one.
    fn defining_lines(&self, node: Node<'_>) -> Option<(usize, usize)> {
        let ast = node.data();
        let (first, end) = (ast.sourcepos.start.line, ast.sourcepos.end.line);
        let last = match &ast.value {
            // comrak made a paragraph of the lines right above a table's
            // header without taking the definitions out.
            NodeValue::Paragraph if starts_table(node.next_sibling(), end + 1) => return None,
            NodeValue::Paragraph => end,
            // The last line is the underline.
            NodeValue::Heading(heading) if heading.setext => end - 1,
            _ => return None,
        };
        self.read_line(first).contains('[').then_some((first, last))
    }

    /// The text of `line` as comrak reads it.
    fn read_line(&self, line: usize) -> &str {
        let start = self.line_bytes(line).0;
        let len = self.text.line_text(line).map_or(0, str::len);
        &self.read[start..start + len]
    }

    /// The quotes, list items and footnote definitions around `node`, from
    /// the outermost in.
    fn around(&self, node: Node<'_>) -> Vec<Container> {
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

    /// The source bytes of a node comrak reports at `sp`.
    fn reported(&self, sp: Sourcepos, columns: &Columns) -> (usize, usize) {
        let place = |at: LineColumn| match columns.lines.get(&at.line) {
            Some(line) => (
                line.number,
                at.column.saturating_sub(line.counted) + line.prefix,
            ),
            None => (at.line, at.column),
        };
        // The column is put right before `bytes` clamps the end into its
        // line: a shifted end can lie past the end of the line.
        let (a, b) = self.bytes(place(sp.start), place(sp.end));
        self.on_characters(match columns.cell {
            Some(start) => (self.unescape_pipes(a, start), self.unescape_pipes(b, start)),
            None => (a, b),
        })
    }

    fn level(&self, parent: Node<'_>, within: Range, depth: usize, columns: &Columns) -> Vec<Span> {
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
            let mut offsets = self.reported(ast.sourcepos, columns);
            match &ast.value {
                NodeValue::Text(t) => {
                    offsets = self.anchor_literal(t, offsets, lo, within.end.offset, |from, to| {
                        let known = ahead.as_ref().filter(|known| known.to == to);
                        if let Some(places) = known.and_then(|known| known.places.get(&i)) {
                            return *places;
                        }
                        let found = self.look_ahead(node, i, (from, to), columns);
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
                NodeValue::HtmlInline(tag) => {
                    if let Some(end) = self.tag_end(node, tag, columns) {
                        offsets.1 = end;
                    }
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
                    // the `\r`: the pair is one space, as a bare LF is.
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
                            columns,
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
                            .with_children(self.level(node, range, depth + 1, columns))
                            .with_link(link)
                    }
                }
                NodeValue::Image(l) => {
                    let alt = plain_text(node);
                    let link = links::image(&l.url, &alt);
                    let pieces = (depth < MAX_SPAN_DEPTH)
                        .then(|| leaves(self.level(node, range, depth + 1, columns)))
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

    /// comrak does not count some line endings (one inside the destination
    /// of a link), so a text node's `(start, end)` can be off from the bytes
    /// that hold its text. This is the check after the shift of its line is
    /// taken off (see [`Ctx::shifted_lines`]), and it leaves a range that holds `text`
    /// alone (no occurrence is nearer than the one at comrak's start).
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
        columns: &Columns,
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
                let near = self.reported(ast.sourcepos, columns).0;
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

    /// comrak ends a code span that spans lines too early. The span ends
    /// with the next backtick run of exactly `ticks` backticks after its
    /// opening run at `start`; keep comrak's `end` if there is none.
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

    /// comrak ends a tag that spans lines behind the prefix of another line
    /// of the block than the tag's last. It ends where its last line in
    /// `tag`, the tag's text, does behind that line's own prefix. `None` for
    /// a tag on one line, and where the source has another text there: after
    /// a link over two lines comrak names too early a line.
    fn tag_end(&self, node: Node<'_>, tag: &str, columns: &Columns) -> Option<usize> {
        let (_, last) = tag.rsplit_once(['\n', '\r'])?;
        // The rest of a split tab is spaces in the tag.
        let last = last.trim_start_matches([' ', '\t']);
        let named = node.data().sourcepos.end.line;
        let number = columns.lines.get(&named).map_or(named, |line| line.number);
        let around = columns.around.get_or_init(|| self.around(node));
        let line = self.read_line(number);
        let prefix = prefix(line, number, around);
        let at = prefix.len + prefix.indent;
        let holds = line[at..].starts_with(last);
        holds.then(|| self.line_bytes(number).0 + at + last.len())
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

/// Whether `node` is a table that starts on `line`.
fn starts_table(node: Option<Node<'_>>, line: usize) -> bool {
    node.is_some_and(|node| {
        let ast = node.data();
        matches!(ast.value, NodeValue::Table(_)) && ast.sourcepos.start.line == line
    })
}

/// Where the lines comrak names in a block are, whose text starts on line
/// `first` after `definitions`: `k` lines further on, `k` being the lines
/// comrak did not count. Its columns count the prefix of the line it names.
fn moved_lines(first: usize, definitions: &Definitions) -> HashMap<usize, Line> {
    let named = definitions.prefixes.iter();
    let own = definitions.prefixes[definitions.lines..].iter();
    (first..)
        .zip(named.zip(own))
        .map(|(number, (named, own))| {
            let line = Line {
                number,
                counted: named.len + own.spaces,
                prefix: own.len,
            };
            (number - definitions.lines, line)
        })
        .collect()
}

/// Take the first `indent` bytes off the text of `node`: comrak left the
/// indent of its first line there.
fn drop_indent(node: Node<'_>, indent: usize) {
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
    let dropped = indent.min(text.len() - rest.len());
    *text = text[dropped..].to_string().into();
    let empty = text.is_empty();
    ast.sourcepos.start.column += dropped;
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
