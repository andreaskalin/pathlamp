//! Inline spans of paragraphs and headings.
//!
//! [`Ctx::level`] turns the inline nodes of a comrak paragraph or heading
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
//!   text does not show. Its [`Link`] is of kind `explicit`, target the
//!   image source and `title` the whole alt text. The image's own title
//!   attribute is not kept. `source` covers `![alt](src "t")`.
//! * A footnote reference (`[^id]`, only when the footnote is defined) is
//!   a `link` leaf of class `footnote.ref` whose `text` is its raw source
//!   and whose [`Link`] is of kind `footnote` with the footnote id as
//!   target.
//! * `math`: a container of class `math.inline` with an empty `text`, whose
//!   `tex` is the formula without its marks, blanks included, and whose
//!   `children` are what is written: a `text` for each line, one more for an
//!   escaped bar in a table, and soft `break`s, which have the blanks at the
//!   end of their line. In an alt text these leaves are the image's.
//! * Any other inline node is a single literal `text` leaf whose `text`
//!   is its raw source.
//!
//! # Ranges
//!
//! comrak's inline positions are used: every range is moved onto character
//! boundaries and clamped into its parent's range (the block, or the
//! enclosing span) and after the previous sibling, so no input yields an
//! invalid range. Two kinds of node have another range here than comrak
//! gives them:
//!
//! * the text of an escaped punctuation character (`\*`) starts after
//!   its backslash in comrak; the backslash is included;
//! * a hard break of more than two spaces starts at the last two in comrak;
//!   all of them are included.
//!
//! The indent of a line is no text, and neither is the prefix of a quote. A
//! link's, an image's, a code span's or a tag's source holds those of the
//! later lines it is on. The block keeps the lines of the link reference
//! definitions at its start; its spans start after them.
//!
//! # Nesting cap
//!
//! Containers nested deeper than [`MAX_SPAN_DEPTH`] levels are replaced by
//! one literal `text` leaf that holds their plain text (breaks as `"\n"`),
//! so recursion in the model stays bounded and no text is lost: a footnote
//! reference is in it as it is written, unless an alt text has it.

use crate::blocks::Ctx;
use crate::formulas::{self, Formula};
use crate::links;
use comrak::Node;
use comrak::arena_tree::NodeEdge;
use comrak::nodes::NodeValue;
use pathlamp_model::{Span, SpanKind};
use pathlamp_text::Range;

/// Containers nested this deep (the top level is 0) keep their own span
/// but are flattened into a literal text leaf.
pub const MAX_SPAN_DEPTH: usize = 16;

impl Ctx<'_> {
    /// The inline spans of the nodes below `parent`, whose text is `within`:
    /// a paragraph, a heading, a table cell or, with a `depth` above 0, a span.
    pub(crate) fn level(&self, parent: Node<'_>, within: Range, depth: usize) -> Vec<Span> {
        let mut out: Vec<Span> = Vec::new();
        // The last span came from a comrak `Text` node and may absorb the
        // next one.
        let mut mergeable = false;
        let mut open = None;
        for node in parent.children() {
            let ast = node.data.borrow();
            let floor = out
                .last()
                .map_or(within.start.offset, |s| s.source.end.offset);
            let lo = floor.max(within.start.offset);
            let mut offsets = self.offsets(ast.sourcepos);
            if is_in(open, offsets) {
                continue;
            }
            match &ast.value {
                NodeValue::Text(_) => offsets.0 = self.include_escape(offsets.0, lo),
                NodeValue::LineBreak => offsets.0 = self.include_spaces(offsets.0, lo),
                _ => {}
            }
            let range = self.fit(offsets, floor, within);
            let span = match &ast.value {
                NodeValue::Text(t) => {
                    let t = self.text_of(node, t);
                    self.pieces(&t, range, &mut open, &mut |piece| {
                        let (range, t) = match piece {
                            Piece::Formula(range, formula) => {
                                mergeable = false;
                                out.push(self.formula(range, formula));
                                return;
                            }
                            Piece::Text(range, t) => (range, t),
                        };
                        if let (true, Some(last)) = (mergeable, out.last_mut())
                            && last.source.end.offset == range.start.offset
                        {
                            last.text.push_str(t);
                            last.source.end = range.end;
                            return;
                        }
                        mergeable = true;
                        out.push(Span::new(SpanKind::Text, range, t));
                    });
                    continue;
                }
                NodeValue::SoftBreak => Span::line_break(range, false),
                NodeValue::LineBreak => Span::line_break(range, true),
                NodeValue::Code(c) => Span::new(SpanKind::Code, range, self.written(&c.literal))
                    .with_class("code.inline"),
                NodeValue::HtmlInline(h) => {
                    Span::new(SpanKind::Text, range, self.written(h)).with_class("html.inline")
                }
                NodeValue::Emph(_) | NodeValue::Strong(_) | NodeValue::Strikethrough(_) => {
                    let kind = match ast.value {
                        NodeValue::Emph(_) => SpanKind::Emphasis,
                        NodeValue::Strong(_) => SpanKind::Strong,
                        _ => SpanKind::Strike,
                    };
                    if depth >= MAX_SPAN_DEPTH {
                        Span::new(SpanKind::Text, range, self.plain_text(node, true))
                    } else {
                        Span::new(kind, range, "").with_children(self.level(node, range, depth + 1))
                    }
                }
                NodeValue::Link(l) => {
                    let raw = &self.text.text()[range.start.offset..range.end.offset];
                    let link = if raw.starts_with('[') {
                        links::link(raw, &self.unescaped(&l.url), &self.unescaped(&l.title))
                    } else {
                        links::link(raw, &self.written(&l.url), "")
                    };
                    if depth >= MAX_SPAN_DEPTH {
                        Span::new(SpanKind::Text, range, self.plain_text(node, true))
                    } else {
                        Span::new(SpanKind::Link, range, "")
                            .with_children(self.level(node, range, depth + 1))
                            .with_link(link)
                    }
                }
                NodeValue::Image(l) => {
                    // Its formulas are counted once, in the children.
                    let alt = self.plain_text(node, depth >= MAX_SPAN_DEPTH);
                    let link = links::image(&self.unescaped(&l.url), &alt);
                    let children = if depth < MAX_SPAN_DEPTH {
                        leaves(self.level(node, range, depth + 1))
                    } else {
                        vec![Span::new(SpanKind::Text, range, alt)]
                    };
                    Span::new(SpanKind::Image, range, "")
                        .with_children(children)
                        .with_link(link)
                }
                NodeValue::FootnoteReference(r) => {
                    let raw = &self.text.text()[range.start.offset..range.end.offset];
                    Span::new(SpanKind::Link, range, raw)
                        .with_class("footnote.ref")
                        .with_link(links::footnote(&self.written(&r.name)))
                }
                // comrak makes no other inline node with the options that are
                // set.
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

    /// The span of `formula`.
    fn formula(&self, range: Range, formula: &Formula) -> Span {
        formula.count();
        let mut span = Span::new(SpanKind::Math, range, "")
            .with_class("math.inline")
            .with_children(formula.spans(self));
        span.tex = Some(formula.tex.clone());
        span
    }

    /// Calls `f` with the texts and the formulas in `text`, which is that of
    /// a text node at `range`. `open` is the last formula, which can go on in
    /// the nodes after that of its first line.
    fn pieces<'f>(
        &'f self,
        text: &str,
        range: Range,
        open: &mut Option<&'f Formula>,
        f: &mut dyn FnMut(Piece<'_>),
    ) {
        let mut text = text;
        let place = |start: usize, end: usize| Range {
            start: self.pos(start),
            end: self.pos(end),
        };
        // The start is after what is before it: a formula that has ended here
        // ends at it.
        if let Some(formula) = open.take_if(|open| !open.is_on_one_line())
            && formula.source.end == range.start.offset
        {
            text = text
                .strip_prefix(&formula.first_and_last().1)
                .unwrap_or(text);
        }
        let (mut from, end) = (range.start.offset, range.end.offset);
        let first = self.formulas.all.partition_point(|f| f.source.start < from);
        let formulas = self.formulas.all[first..].iter();
        for formula in formulas.take_while(|f| f.source.start < end) {
            let (image, _) = formula.first_and_last();
            let before = &self.read[from..formula.source.start];
            let at = if formula.is_on_one_line() {
                Some(self.unescaped(&formulas::unescaped(before)).len())
            } else {
                text.strip_suffix(&image).map(str::len)
            };
            let is_image = |at: &usize| text.get(*at..).is_some_and(|t| t.starts_with(&image));
            let Some(at) = at.filter(is_image) else {
                continue;
            };
            let (start, after) = (formula.source.start, formula.source.end);
            if at > 0 {
                f(Piece::Text(place(from, start), &text[..at]));
            }
            f(Piece::Formula(place(start, after), formula));
            *open = Some(formula);
            text = &text[at + image.len()..];
            from = after;
        }
        if !text.is_empty() {
            f(Piece::Text(place(from, end.max(from)), text));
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

    /// comrak starts a hard break of more than two spaces two spaces before
    /// the line ending. Move `start` back over all of them.
    fn include_spaces(&self, start: usize, floor: usize) -> usize {
        let s = self.read.as_bytes();
        // Otherwise it starts with a backslash, and that is all of it.
        if s.get(start) != Some(&b' ') || start < floor {
            return start;
        }
        let spaces = s[floor..start].iter().rev().take_while(|&&b| b == b' ');
        start - spaces.count()
    }

    /// The text `t` of the text node `node`. comrak reads the escapes in every
    /// text but that of an autolink.
    fn text_of(&self, node: Node<'_>, t: &str) -> String {
        if self.paired.is_none() {
            return self.written(t);
        }
        let is_autolink = |link: Node<'_>| {
            let ast = link.data();
            matches!(ast.value, NodeValue::Link(_))
                && !self.read[self.offsets(ast.sourcepos).0..].starts_with('[')
        };
        if node.parent().is_some_and(is_autolink) {
            self.written(t)
        } else {
            self.unescaped(t)
        }
    }

    /// The plain text below `node`: text and code literals, breaks as `"\n"`,
    /// inline HTML and footnote references as written. An alt text, of `node`,
    /// around it or in it, has no footnote references.
    /// `counts` says whether the formulas in it are counted.
    fn plain_text(&self, node: Node<'_>, counts: bool) -> String {
        let mut out = String::new();
        let mut open = None;
        // Where the leaves so far end.
        let mut floor = 0;
        let is_image = |n: Node<'_>| matches!(n.data().value, NodeValue::Image(_));
        // The images that the walk is in.
        let mut images = node.ancestors().skip(1).filter(|n| is_image(n)).count();
        for edge in node.traverse() {
            let n = match edge {
                NodeEdge::Start(n) => n,
                NodeEdge::End(n) => {
                    images -= usize::from(is_image(n));
                    continue;
                }
            };
            images += usize::from(is_image(n));
            if n.same_node(node) {
                continue;
            }
            let ast = n.data.borrow();
            let offsets = self.offsets(ast.sourcepos);
            if is_in(open, offsets) {
                continue;
            }
            match &ast.value {
                NodeValue::Text(t) => {
                    let floor = open.map_or(floor, |open: &Formula| floor.max(open.source.end));
                    let start = self.include_escape(offsets.0, floor).max(floor);
                    let range = Range {
                        start: self.pos(start),
                        end: self.pos(offsets.1.max(start)),
                    };
                    let text = self.text_of(n, t);
                    self.pieces(&text, range, &mut open, &mut |piece| match piece {
                        Piece::Text(_, text) => out.push_str(text),
                        Piece::Formula(_, formula) => {
                            if counts {
                                formula.count();
                            }
                            out.push_str(&formula.text());
                        }
                    });
                }
                NodeValue::Code(c) => out.push_str(&self.written(&c.literal)),
                NodeValue::HtmlInline(h) => out.push_str(&self.written(h)),
                NodeValue::SoftBreak | NodeValue::LineBreak => out.push('\n'),
                NodeValue::FootnoteReference(_) if images == 0 => {
                    out.push_str(&self.text.text()[offsets.0.max(floor)..offsets.1]);
                }
                _ => continue,
            }
            floor = floor.max(offsets.1);
        }
        out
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

/// What [`Ctx::pieces`] finds, and where.
enum Piece<'p> {
    Text(Range, &'p str),
    Formula(Range, &'p Formula),
}

/// Whether the node at `offsets` has nothing after the formula `open`, which
/// started in a node before it.
fn is_in(open: Option<&Formula>, offsets: (usize, usize)) -> bool {
    open.is_some_and(|open| offsets.0 < open.source.end && offsets.1 <= open.source.end)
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
