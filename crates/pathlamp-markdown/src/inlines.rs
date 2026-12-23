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
//!   backticks; it ends with the next backtick run of the same length.
//!
//! A tab in the indent of a continuation line inside a nested list makes
//! comrak report every column of that line, start and end, of every node,
//! too far right by the same one to three bytes. The shift of a line is
//! read from its first node, which starts right after the line's indent
//! (see `line_shift`), and taken off every position on that line; a node
//! that spans lines takes each end's own line's shift. After that a text
//! span that is a literal slice of the source is still placed by its
//! content (see `anchor_literal`): its range holds exactly its text.
//!
//! # Nesting cap
//!
//! Containers nested deeper than [`MAX_SPAN_DEPTH`] levels are replaced by
//! one literal `text` leaf that holds their plain text (breaks as `"\n"`),
//! so recursion in the model stays bounded and no text is lost.

use crate::blocks::{Ctx, sound};
use crate::links;
use comrak::Node;
use comrak::nodes::NodeValue;
use pathlamp_model::{Span, SpanKind};
use pathlamp_text::Range;

/// Containers nested this deep (the top level is 0) keep their own span
/// but are flattened into a literal text leaf.
pub const MAX_SPAN_DEPTH: usize = 16;

impl Ctx<'_> {
    /// The inline spans of a paragraph or heading `node` whose block
    /// covers `block`.
    pub(crate) fn spans(&self, node: Node<'_>, block: Range) -> Vec<Span> {
        self.level(node, block, 0, None, &self.line_shifts(node))
    }

    /// The inline spans of a table cell `node` whose first source byte is
    /// `start` (see the crate docs for the escaped pipe repair).
    pub(crate) fn cell_spans(&self, node: Node<'_>, within: Range, start: usize) -> Vec<Span> {
        self.level(node, within, 0, Some(start), &[])
    }

    /// How far comrak reports the columns of each line below `node` that
    /// follows a break shifted, as `(line, bytes)`. Only such a line can
    /// be: its first node, at any depth, is the evidence (see
    /// [`Ctx::line_shift`]).
    fn line_shifts(&self, node: Node<'_>) -> Vec<(usize, usize)> {
        let mut shifts = Vec::new();
        let mut after_break = false;
        for n in node.descendants().skip(1) {
            let ast = n.data.borrow();
            if matches!(ast.value, NodeValue::SoftBreak | NodeValue::LineBreak) {
                after_break = true;
            } else if std::mem::take(&mut after_break) {
                let at = ast.sourcepos.start;
                let text = matches!(ast.value, NodeValue::Text(_));
                shifts.push((at.line, self.line_shift(at.line, at.column, text)));
            }
        }
        shifts
    }

    /// How many bytes too far right comrak reports the columns of `line`,
    /// whose first node it reports at `column`.
    ///
    /// That node starts at the first byte after the line's indent, so the
    /// difference is the shift. A text that starts with an escaped
    /// character (`\*`) is reported after its backslash, which is not a
    /// shift. Only a tab in the indent shifts a line, by at most three
    /// bytes; any other difference (a quote marker before the node) is
    /// none.
    fn line_shift(&self, line: usize, column: usize, text: bool) -> usize {
        let s = self.text.text();
        let start = self.offsets((line, 1), (line, 1)).0;
        let indent = s[start..]
            .bytes()
            .take_while(|b| matches!(b, b' ' | b'\t'))
            .count();
        if !s[start..start + indent].contains('\t') {
            return 0;
        }
        let escaped = text
            && matches!(s.as_bytes()[start + indent..], [b'\\', c, ..] if c.is_ascii_punctuation());
        let first = indent + 1 + usize::from(escaped);
        column
            .checked_sub(first)
            .filter(|&shift| shift <= 3)
            .unwrap_or(0)
    }

    fn level(
        &self,
        parent: Node<'_>,
        within: Range,
        depth: usize,
        cell: Option<usize>,
        shifts: &[(usize, usize)],
    ) -> Vec<Span> {
        let shift = |line| {
            shifts
                .iter()
                .find(|&&(l, _)| l == line)
                .map_or(0, |&(_, bytes)| bytes)
        };
        let mut out: Vec<Span> = Vec::new();
        // The last span came from a comrak `Text` node and may absorb the
        // next one.
        let mut mergeable = false;
        for node in parent.children() {
            let ast = node.data.borrow();
            let sp = ast.sourcepos;
            let floor = out
                .last()
                .map_or(within.start.offset, |s| s.source.end.offset);
            let lo = floor.max(within.start.offset);
            // The shift comes off before `offsets` clamps the end into its
            // line: a shifted end can lie past the end of the line.
            let mut offsets = self.offsets(
                (
                    sp.start.line,
                    sp.start.column.saturating_sub(shift(sp.start.line)),
                ),
                (
                    sp.end.line,
                    sp.end.column.saturating_sub(shift(sp.end.line)),
                ),
            );
            if let Some(start) = cell {
                offsets = (
                    self.unescape_pipes(offsets.0, start),
                    self.unescape_pipes(offsets.1, start),
                );
            }
            match &ast.value {
                NodeValue::Text(t) => {
                    offsets = self.anchor_literal(t, offsets, lo, within.end.offset);
                    offsets.0 = self.include_escape(offsets.0, lo);
                }
                NodeValue::SoftBreak => offsets = self.break_offsets(lo, false),
                NodeValue::LineBreak => offsets = self.break_offsets(lo, true),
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
                            cell,
                            shifts,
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
                            .with_children(self.level(node, range, depth + 1, cell, shifts))
                            .with_link(link)
                    }
                }
                NodeValue::Image(l) => {
                    let alt = plain_text(node);
                    let link = links::image(&l.url, &alt);
                    let pieces = (depth < MAX_SPAN_DEPTH)
                        .then(|| leaves(self.level(node, range, depth + 1, cell, shifts)))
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

    /// comrak parses a table cell with its `\|` escapes already reduced to
    /// `|`, so every position after one in the cell is one byte too early.
    /// `offset` counts bytes of the reduced cell from `start`, the cell's
    /// first source byte; return the offset in the source.
    fn unescape_pipes(&self, offset: usize, start: usize) -> usize {
        let s = self.text.text();
        let bytes = s.as_bytes();
        let mut pos = start.min(s.len());
        if offset <= pos {
            return offset;
        }
        let mut reduced = pos;
        while reduced < offset && pos < s.len() {
            pos += if bytes[pos..].starts_with(b"\\|") {
                2
            } else {
                1
            };
            reduced += 1;
        }
        while !s.is_char_boundary(pos) {
            pos += 1;
        }
        pos
    }

    /// comrak counts the columns of a line after a tab in expanded columns
    /// and a tab inside a list indent is consumed, so a text node's
    /// `(start, end)` can be shifted from the bytes that hold its text. The
    /// shift of its line is already taken off (see `line_shift`); this is
    /// the check after it, and it leaves a range that holds `text` alone
    /// (no occurrence is nearer than the one at comrak's start). It places
    /// a text on a line whose shift has no evidence: one a code span runs
    /// onto, which has no first node of its own.
    ///
    /// A text node that is a literal slice of the source (no escape or
    /// entity in it, so comrak's range is no longer than the text) is
    /// anchored by its content: it is the occurrence of `text` in the line
    /// that comrak's end is on, nearest to comrak's start, never before
    /// `lo` or past `hi`. The range then holds exactly `text`. Siblings
    /// cannot get the same occurrence: the previous one ends at `lo`. A
    /// text that is not found (unescaped or decoded) keeps comrak's range.
    fn anchor_literal(
        &self,
        text: &str,
        (a, b): (usize, usize),
        lo: usize,
        hi: usize,
    ) -> (usize, usize) {
        let s = self.text.text();
        let n = text.len();
        // A range longer than the text is an entity or similar: the text
        // is decoded and the range is right.
        if n == 0 || b.saturating_sub(a) > n {
            return (a, b);
        }
        // `b` is clamped into its own line by `offsets`, and `lo`, `hi`
        // and `b` are character boundaries, so the slices below are safe.
        debug_assert!(s.is_char_boundary(b.min(s.len())));
        let b = b.min(s.len());
        // Start at the line ending before the line, if any: `text` has none.
        let from = s[..b].rfind(['\n', '\r']).unwrap_or(0).max(lo);
        let to = s[b..].find(['\n', '\r']).map_or(s.len(), |i| b + i).min(hi);
        let mut best: Option<usize> = None;
        let mut at = from;
        while at <= to
            && let Some(i) = s[at..to].find(text)
        {
            let x = at + i;
            if best.is_none_or(|y| x.abs_diff(a) < y.abs_diff(a)) {
                best = Some(x);
            }
            // Occurrences may overlap: go on one character after this one.
            at = x + s[x..].chars().next().map_or(1, char::len_utf8);
        }
        best.map_or((a, b), |x| (x, x + n))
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
    /// (an empty range, or a range one space short).
    fn break_offsets(&self, lo: usize, hard: bool) -> (usize, usize) {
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
