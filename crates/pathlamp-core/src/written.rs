//! A markdown document as it is written (`view.format`): the file's text,
//! one line to a line, with the links the parse found.
//!
//! It is a document beside the session's, which stays the markdown one:
//! its id, path and revision are those of the session's, its kind is
//! `source` and its language `markdown`, by which nothing takes a text
//! that begins with `{` for JSON. A client lays it out in the place of the
//! rendered one, and asks the session everything else.
//!
//! A link keeps the id it has in the markdown document, which is what
//! `nav.follow` looks up. All of what is written of it is the link, its
//! brackets and its target too; of a link in another (an image) the inner
//! one has its text. One over several lines is a span on each.
//!
//! What it looks like is not in it: [`pieces`] finds, in the markdown
//! document, what a part of the text is when it is rendered.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::fmt::Write;
use std::ops::Range;

use pathlamp_layout::{CodeLine, code_line, span_class};
use pathlamp_model::{Block, BlockKind, Document, DocumentKind, Link, Span, SpanKind};
use pathlamp_text::{Pos, Range as Source, TextStore};

/// `document`, a markdown document, as it is written.
pub fn as_written(document: &Document) -> Document {
    let mut written = Document {
        id: String::new(),
        kind: DocumentKind::Source,
        path: String::new(),
        revision: document.revision,
        text: document.text.clone(),
        blocks: lines(&document.text),
        front_matter: None,
        language: Some("markdown".to_owned()),
        parse_failed: false,
        tab_width: None,
    };
    relink(&mut written, document);
    written
}

/// Makes `written`, a document as it is written, the one of `document`,
/// which has the same text and may have other links: the lines are the
/// same, and are not made again.
pub fn relink(written: &mut Document, document: &Document) {
    written.id.clone_from(&document.id);
    written.path.clone_from(&document.path);
    written.revision = document.revision;
    written.text = document.text.clone();
    written.tab_width = document.tab_width;
    let mut links = apart(links_of(document)).into_iter().peekable();
    let mut here = Vec::new();
    for line in &mut written.blocks {
        let (start, end) = (line.source.start.offset, line.source.end.offset);
        here.clear();
        while let Some((bytes, link)) = links.peek().filter(|(bytes, _)| bytes.start < end) {
            let on_line = bytes.start.max(start)..bytes.end.min(end);
            if !on_line.is_empty() {
                here.push((on_line, *link));
            }
            if bytes.end > end {
                // It goes on, on the next line.
                break;
            }
            links.next();
        }
        if !are(&line.spans, &here) {
            line.spans = spans(&document.text, line.source.start, &here);
        }
    }
}

/// A `line` block to each line of `text`, as [`Document::from_text`] makes
/// them, off the line index of the text: the reader waits for them, and
/// looking up the place of each and making its id after took twice as long.
fn lines(text: &TextStore) -> Vec<Block> {
    let starts = text.line_starts().iter().zip(1..=text.line_count());
    let line = |(&offset, line)| {
        let written = text.line_text(line).unwrap_or_default();
        let start = Pos {
            offset,
            line,
            col: 1,
        };
        let end = Pos {
            offset: offset + written.len(),
            line,
            col: 1 + written.chars().count(),
        };
        let mut block = Block::new(BlockKind::Line, Source { start, end });
        block.id.reserve(8);
        let _ = write!(block.id, "b{line}");
        block
    };
    starts.map(line).collect()
}

/// A piece of a markdown text that is not plain: its bytes, and what a run
/// of it is when it is rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece<'d> {
    pub bytes: Range<usize>,
    /// The theme class, `text` for plain text in a link.
    pub class: Cow<'d, str>,
    /// Whether it is in a link.
    pub linked: bool,
}

/// The pieces of the text of `document`, a markdown document, that are not
/// plain and are in `within`, cut to it: in the order of the text and apart,
/// each of the innermost thing it is in.
pub fn pieces(document: &Document, within: Range<usize>) -> Vec<Piece<'_>> {
    let mut finder = Finder {
        text: &document.text,
        within,
        found: Vec::new(),
    };
    if let Some(matter) = &document.front_matter {
        finder.add(bytes_of(matter), PLAIN.with("token.comment"));
    }
    finder.in_blocks(&document.blocks);
    finder.found
}

/// What text in a span is.
#[derive(Clone, Copy)]
struct Look<'d> {
    class: &'d str,
    linked: bool,
    /// The level of the heading it is in.
    heading: Option<u8>,
}

const PLAIN: Look<'static> = Look {
    class: "text",
    linked: false,
    heading: None,
};

impl<'d> Look<'d> {
    fn with(self, class: &'d str) -> Look<'d> {
        Look { class, ..self }
    }

    /// The class it has when rendered: in a heading all are under that of
    /// the heading.
    fn theme_class(self) -> Cow<'d, str> {
        match (self.heading, self.class) {
            (None, class) => Cow::from(class),
            (Some(level), "text") => Cow::from(format!("heading.{level}")),
            (Some(level), class) => Cow::from(format!("heading.{level}.{class}")),
        }
    }
}

/// Finds the [`Piece`]s in `within`. What is before and after it is not
/// looked at, but for some looks to find the place.
struct Finder<'d> {
    text: &'d TextStore,
    within: Range<usize>,
    found: Vec<Piece<'d>>,
}

impl<'d> Finder<'d> {
    fn add(&mut self, bytes: Range<usize>, look: Look<'d>) {
        let bytes = bytes.start.max(self.within.start)..bytes.end.min(self.within.end);
        let class = look.theme_class();
        if bytes.is_empty() || (class == "text" && !look.linked) {
            return;
        }
        if let Some(last) = self.found.last_mut()
            && (last.bytes.end, &last.class, last.linked) == (bytes.start, &class, look.linked)
        {
            last.bytes.end = bytes.end;
            return;
        }
        self.found.push(Piece {
            bytes,
            class,
            linked: look.linked,
        });
    }

    fn in_blocks(&mut self, blocks: &'d [Block]) {
        for block in on(blocks, self.within.clone(), |block| &block.source) {
            let bytes = bytes_of(&block.source);
            match &block.kind {
                BlockKind::Heading { level } => self.in_heading(block, *level),
                BlockKind::Code { lang, .. } => self.in_code(block, lang.is_some(), "code.block"),
                BlockKind::Math { fence: Some(_), .. } => self.in_code(block, true, "math.block"),
                BlockKind::Rule => self.add(bytes, PLAIN.with("rule")),
                BlockKind::Html => self.add(bytes, PLAIN.with("html.block")),
                BlockKind::Table { .. } => self.in_table(block),
                _ => self.in_spans(&block.spans, bytes, PLAIN),
            }
            self.in_blocks(&block.children);
        }
    }

    fn in_heading(&mut self, block: &'d Block, level: u8) {
        let mut bytes = bytes_of(&block.source);
        // The block of an underlined one starts with the link definitions
        // right above it, which are not of the heading.
        if !self.text.text()[bytes.clone()].starts_with('#')
            && let Some(first) = block.spans.first()
        {
            bytes.start = first.source.start.offset;
        }
        let look = Look {
            heading: Some(level.clamp(1, 6)),
            ..PLAIN
        };
        self.in_spans(&block.spans, bytes, look);
    }

    /// The lines of `block` that have something in `within`, each with its
    /// bytes.
    fn lines_on(&self, block: &Block) -> impl Iterator<Item = (usize, Range<usize>)> + use<'d> {
        let bytes = bytes_of(&block.source);
        let (from, to) = (
            bytes.start.max(self.within.start),
            bytes.end.min(self.within.end),
        );
        let text = self.text;
        let starts = text.line_starts();
        let first = starts.partition_point(|&start| start <= from);
        let last = starts.partition_point(|&start| start < to);
        (first..=last).filter_map(move |line| {
            let start = starts[line - 1];
            Some((line, start..start + text.line_text(line)?.len()))
        })
    }

    /// A block of code, or of a formula in a fence, whose lines are of `class`.
    fn in_code(&mut self, block: &'d Block, has_lang: bool, class: &'d str) {
        for (_, line) in self.lines_on(block) {
            match code_line(self.text.text(), block, line) {
                CodeLine::Open(fence) => self.add_fence(fence, has_lang),
                CodeLine::Code(code) => self.add(code, PLAIN.with(class)),
                CodeLine::Close(fence) => self.add(fence, PLAIN.with("code.frame")),
            }
        }
    }

    /// A row is a line, and the second line has none: it is the divider. So
    /// the row of a line is known without a look at the others, which may
    /// have nothing in them that has a place.
    fn in_table(&mut self, block: &'d Block) {
        for (line, bytes) in self.lines_on(block) {
            let row = match line - block.source.start.line {
                0 => 0,
                1 => continue,
                line => line - 1,
            };
            let Some(cells) = block.rows.get(row) else {
                return;
            };
            // What is over is not written: the row is filled up.
            let cells = &cells[..cells.len().min(bytes.len())];
            for cell in &cells[first_cell(cells, self.within.start)..] {
                let Some(first) = cell.first() else {
                    continue;
                };
                if first.source.start.offset >= self.within.end {
                    break;
                }
                self.in_spans(cell, self.within.clone(), PLAIN);
            }
        }
    }

    /// The line a fence starts with, the first word of which is the
    /// language if it `has_lang`.
    fn add_fence(&mut self, fence: Range<usize>, has_lang: bool) {
        let frame = PLAIN.with("code.frame");
        let written = &self.text.text()[fence.clone()];
        let mark = written.chars().next().unwrap_or('`');
        let words = written.trim_start_matches(mark).trim_start();
        let start = fence.end - words.len();
        let len = words.find(char::is_whitespace).unwrap_or(words.len());
        let lang = start..start + if has_lang { len } else { 0 };
        self.add(fence.start..lang.start, frame);
        self.add(lang.clone(), PLAIN.with("code.lang"));
        self.add(lang.end..fence.end, frame);
    }

    /// `spans`, which are all the spans in `bytes`, and what is around them
    /// there, which is of `look`.
    fn in_spans(&mut self, spans: &'d [Span], bytes: Range<usize>, look: Look<'d>) {
        let mut at = bytes.start.max(self.within.start);
        for span in on(spans, self.within.clone(), |span| &span.source) {
            let source = bytes_of(&span.source);
            self.add(at..source.start, look);
            at = source.end;
            let inner = Look {
                class: span_class(span, look.class),
                linked: look.linked || span.link.is_some(),
                ..look
            };
            self.in_spans(&span.children, source, inner);
        }
        self.add(at..bytes.end, look);
    }
}

fn bytes_of(source: &Source) -> Range<usize> {
    source.start.offset..source.end.offset
}

/// The first of `cells`, the cells of a row, that may have something from
/// `at` on. An empty one has no place, so it is asked of the next that has.
fn first_cell(cells: &[Vec<Span>], at: usize) -> usize {
    let (mut from, mut to) = (0, cells.len());
    while from < to {
        let middle = from + (to - from) / 2;
        let ends = |cell: &Vec<Span>| Some(cell.last()?.source.end.offset);
        let next = (middle..to).find_map(|index| Some((index, ends(&cells[index])?)));
        match next {
            Some((index, end)) if end <= at => from = index + 1,
            _ => to = middle,
        }
    }
    from
}

/// Those of `items`, each written in its `source` and in the order of the
/// text, that have something in `within`.
fn on<T>(items: &[T], within: Range<usize>, source: fn(&T) -> &Source) -> impl Iterator<Item = &T> {
    let first = items.partition_point(|item| source(item).end.offset <= within.start);
    items[first..]
        .iter()
        .take_while(move |item| source(item).start.offset < within.end)
}

/// The links of `document`, each with the bytes it is written in, by where
/// they start, a link before those in it.
fn links_of(document: &Document) -> Vec<(Range<usize>, &Link)> {
    let mut found = Vec::new();
    in_blocks(&document.blocks, &mut found);
    found.sort_by_key(|(bytes, _)| (bytes.start, Reverse(bytes.end)));
    found
}

fn in_blocks<'a>(blocks: &'a [Block], found: &mut Vec<(Range<usize>, &'a Link)>) {
    for block in blocks {
        in_spans(&block.spans, found);
        for cell in block.rows.iter().flatten() {
            in_spans(cell, found);
        }
        in_blocks(&block.children, found);
    }
}

fn in_spans<'a>(spans: &'a [Span], found: &mut Vec<(Range<usize>, &'a Link)>) {
    for span in spans {
        let bytes = span.source.start.offset..span.source.end.offset;
        found.extend(span.link.as_ref().map(|link| (bytes, link)));
        in_spans(&span.children, found);
    }
}

/// `links`, in the order of [`links_of`], cut so that no two share a byte:
/// a link in another has its own, and the other what is around it.
fn apart(links: Vec<(Range<usize>, &Link)>) -> Vec<(Range<usize>, &Link)> {
    let mut cut = Vec::with_capacity(links.len());
    // The links that `at` is in, the innermost last.
    let mut around: Vec<(usize, &Link)> = Vec::new();
    let mut at = 0;
    for (bytes, link) in links {
        close(&mut around, &mut at, bytes.start, &mut cut);
        if let Some(&(_, outer)) = around.last() {
            cut.push((at..bytes.start, outer));
        }
        at = bytes.start.max(at);
        around.push((bytes.end, link));
    }
    close(&mut around, &mut at, usize::MAX, &mut cut);
    cut.retain(|(bytes, _)| !bytes.is_empty());
    cut
}

/// Ends the links of `around` that end at `to` or before it, from `at` on.
fn close<'a>(
    around: &mut Vec<(usize, &'a Link)>,
    at: &mut usize,
    to: usize,
    cut: &mut Vec<(Range<usize>, &'a Link)>,
) {
    while let Some((end, link)) = around.pop_if(|(end, _)| *end <= to) {
        cut.push((*at..end, link));
        *at = end.max(*at);
    }
}

/// Whether `spans`, of a line, are those of `links`: the bytes on the line
/// of each and the link.
fn are(spans: &[Span], links: &[(Range<usize>, &Link)]) -> bool {
    let is = |(span, (bytes, link)): (&Span, &(Range<usize>, &Link))| {
        let (start, end) = (span.source.start.offset, span.source.end.offset);
        (start..end) == *bytes && span.link.as_ref() == Some(*link)
    };
    spans.len() == links.len() && spans.iter().zip(links).all(is)
}

/// A span for each of `links`, with the bytes it has on the line of `text`
/// that starts at `from`.
fn spans(text: &TextStore, from: Pos, links: &[(Range<usize>, &Link)]) -> Vec<Span> {
    let mut known = from;
    let mut place = |offset| {
        known = text
            .offset_to_pos_from(known, offset)
            .expect("a link starts and ends between characters");
        known
    };
    let span = |(bytes, link): &(Range<usize>, &Link)| {
        let (start, end) = (place(bytes.start), place(bytes.end));
        let written = &text.text()[bytes.clone()];
        Span::new(SpanKind::Token, Source { start, end }, written).with_link((*link).clone())
    };
    links.iter().map(span).collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn markdown(text: &str) -> Document {
        let store = TextStore::from_bytes(text.as_bytes());
        let mut document = pathlamp_markdown::parse("doc.md", store);
        document.id = "the-id".to_owned();
        document.revision = 7;
        document.tab_width = Some(3);
        document
    }

    #[test]
    fn it_is_the_same_document_with_a_line_block_to_each_line() {
        let text = "---\nt: 1\n---\n\n# T\r\n\na\nb";
        let rendered = markdown(text);
        let written = as_written(&rendered);
        assert_eq!(written.kind, DocumentKind::Source);
        assert_eq!(written.language.as_deref(), Some("markdown"));
        assert_eq!(
            (written.id.as_str(), written.path.as_str()),
            ("the-id", "doc.md")
        );
        assert_eq!((written.revision, written.tab_width), (7, Some(3)));
        assert!(written.text.is_same(&rendered.text), "the text is shared");
        let lines: Vec<&str> = written
            .blocks
            .iter()
            .map(|block| {
                assert_eq!(block.kind, BlockKind::Line);
                &text[block.source.start.offset..block.source.end.offset]
            })
            .collect();
        assert_eq!(lines, ["---", "t: 1", "---", "", "# T", "", "a", "b"]);
    }
    /// The text of each span with a link and the target, line by line.
    fn linked(document: &Document) -> Vec<(usize, &str, &str)> {
        let blocks = document.blocks.iter();
        blocks
            .flat_map(|block| &block.spans)
            .map(|span| {
                assert_eq!(span.kind, SpanKind::Token);
                let (start, end) = (span.source.start, span.source.end);
                assert_eq!(document.text.offset_to_pos(start.offset), Ok(start));
                assert_eq!(document.text.offset_to_pos(end.offset), Ok(end));
                assert_eq!(&document.text.text()[start.offset..end.offset], span.text);
                let link = span.link.as_ref().expect("a span with a link");
                (start.line, span.text.as_str(), link.target.as_str())
            })
            .collect()
    }

    #[test]
    fn all_that_is_written_of_a_link_is_the_link_and_the_inner_one_has_its_own() {
        let rendered = markdown(
            "\u{e9} [a](a.md) [b](b.md)\n\n[![i](i.png)](c.md)\n\n| [d](d.md) |\n|---|\n\n\
             > a [link\n> over](e.md) two\n",
        );
        let written = as_written(&rendered);
        assert_eq!(
            linked(&written),
            [
                (1, "[a](a.md)", "a.md"),
                (1, "[b](b.md)", "b.md"),
                (3, "[", "c.md"),
                (3, "![i](i.png)", "i.png"),
                (3, "](c.md)", "c.md"),
                (5, "[d](d.md)", "d.md"),
                (8, "[link", "e.md"),
                (9, "> over](e.md)", "e.md"),
            ]
        );
        let known: Vec<_> = rendered.links().collect();
        for link in written.links() {
            assert!(known.contains(&link), "{link:?} is not of the document");
        }
    }
    /// The pieces of `text` in `within`: what is written, and the class,
    /// `+link` after it in a link.
    fn pieces_in(text: &str, within: Range<usize>) -> Vec<(String, String)> {
        let document = markdown(text);
        let piece = |piece: Piece<'_>| {
            let link = if piece.linked { "+link" } else { "" };
            let class = format!("{}{link}", piece.class);
            (text[piece.bytes].to_owned(), class)
        };
        pieces(&document, within).into_iter().map(piece).collect()
    }

    #[track_caller]
    fn assert_pieces(text: &str, expected: &[(&str, &str)]) {
        let found = pieces_in(text, 0..text.len());
        let found: Vec<_> = found.iter().map(|(t, c)| (&t[..], &c[..])).collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn a_span_is_a_piece_with_its_marks_around_what_is_in_it() {
        assert_pieces(
            "a *b **c** `d`* e [f *g*](h) ![i *j*](k)",
            &[
                ("*b ", "emphasis"),
                ("**c**", "strong"),
                (" ", "emphasis"),
                ("`d`", "code.inline"),
                ("*", "emphasis"),
                ("[f ", "link+link"),
                ("*g*", "emphasis+link"),
                ("](h)", "link+link"),
                ("![i *j*](k)", "image+link"),
            ],
        );
    }
    #[test]
    fn a_heading_a_rule_html_and_front_matter_are_pieces_whole() {
        assert_pieces(
            "---\nt: 1\n---\n## a *b* [c](d) ##\n\n> [r]: u\n> e\n> ===\n>\n> ---\n\n<p>\n*x*\n",
            &[
                ("---\nt: 1\n---", "token.comment"),
                ("## a ", "heading.2"),
                ("*b*", "heading.2.emphasis"),
                (" ", "heading.2"),
                ("[c](d)", "heading.2.link+link"),
                (" ##", "heading.2"),
                ("e\n> ===", "heading.1"),
                ("---", "rule"),
                ("<p>\n*x*", "html.block"),
            ],
        );
    }
    #[test]
    fn a_line_of_a_fence_is_a_piece_without_the_prefix() {
        assert_pieces(
            "> ~~~  rust x\n> a\n>\n> b\n> ~~~~\n\n    c\n\n```\nd",
            &[
                ("~~~  ", "code.frame"),
                ("rust", "code.lang"),
                (" x", "code.frame"),
                ("a", "code.block"),
                ("b", "code.block"),
                ("~~~~", "code.frame"),
                ("c", "code.block"),
                ("```", "code.frame"),
                ("d", "code.block"),
            ],
        );
    }
    #[test]
    fn what_is_in_the_cells_of_a_table_is_a_piece() {
        assert_pieces(
            "| *a* | | b |\n|---|---|---|\n| | | |\n| | **c** | [d](e) `f` |\n| g |\n| *h* |\n",
            &[
                ("*a*", "emphasis"),
                ("**c**", "strong"),
                ("[d](e)", "link+link"),
                ("`f`", "code.inline"),
                ("*h*", "emphasis"),
            ],
        );
    }

    /// What is asked of a part is what the whole has there, wherever it is
    /// cut.
    #[track_caller]
    fn assert_parts_are_of_the_whole(text: &str, step: usize) {
        let document = markdown(text);
        let whole = pieces(&document, 0..text.len());
        let ends = || (0..=text.len() + 1).step_by(step);
        for within in ends().flat_map(|from| ends().map(move |to| from..to)) {
            let mut cut = whole.clone();
            for Piece { bytes, .. } in &mut cut {
                *bytes = bytes.start.max(within.start)..bytes.end.min(within.end);
            }
            cut.retain(|piece| !piece.bytes.is_empty());
            assert_eq!(pieces(&document, within.clone()), cut, "{within:?}");
        }
    }

    #[test]
    fn a_part_of_a_table_with_empty_cells_has_its_pieces() {
        let text = "> | | *a* | | | *b* c *d* | |\n> |-|-|-|-|-|-|\n> | | | | | | |\n\
                    > | *e* |\n> |\n> | | | | | | *f* |\n>\n> *g*\n";
        assert!(!pieces_in(text, 0..text.len()).is_empty());
        assert_parts_are_of_the_whole(text, 1);
    }

    proptest! {
        #[test]
        fn a_part_of_a_text_has_the_pieces_the_whole_has_there(
            atoms in prop::collection::vec(prop::sample::select(vec![
                "a", " ", "*", "**", "`", "[a", "](b)", "![", "<b>", "\u{e9}", "| ", "|\n", "|-|-|\n",
                "\n", "\n", "\n\n", "\r\n", "> ", "- ", "# ", "===\n", "---\n", "```", "~~~rust x\n",
                "    ", "[^n]", "[^n]: ", "[r]: u\n", "[r]", "<p>\n",
            ]), 0..40),
        ) {
            assert_parts_are_of_the_whole(&atoms.concat(), 3);
        }
    }

    proptest! {
        /// The lines are those of a text file of the same text, whatever
        /// ends them.
        #[test]
        fn the_lines_are_those_of_a_text_file(
            atoms in prop::collection::vec(prop::sample::select(vec![
                "a", "\u{e9}\u{301}", "\u{feff}", " ", "\n", "\n\n", "\r\n", "\r", "\u{2028}", "\u{0}",
            ]), 0..40),
        ) {
            let store = TextStore::from_bytes(atoms.concat().as_bytes());
            let blocks = Document::from_text("a", store.clone()).blocks;
            prop_assert_eq!(lines(&store), blocks);
        }
    }
    /// Takes the links of `spans` off that `keep` says no to, asked once
    /// for each.
    fn unlink(spans: &mut [Span], keep: &mut impl FnMut() -> bool) {
        for span in spans {
            if span.link.is_some() && !keep() {
                span.link = None;
            }
            unlink(&mut span.children, keep);
        }
    }

    proptest! {
        /// Links that come and go on the lines there are those of a
        /// document made anew.
        #[test]
        fn relinked_is_as_made_anew(
            atoms in prop::collection::vec(prop::sample::select(vec![
                "[a](a.md)", "[![i](i.png)](c.md)", "[over\nlines](d.md)", "<https://e.org>",
                "word ", "\n", "\n\n", "\n\n", "\u{e9}",
            ]), 0..30),
            keep in prop::collection::vec(any::<bool>(), 64),
        ) {
            let all = markdown(&atoms.concat());
            let mut some = all.clone();
            some.revision += 1;
            some.path = "moved.md".to_owned();
            let mut keep = keep.into_iter().cycle();
            for block in &mut some.blocks {
                unlink(&mut block.spans, &mut || keep.next().unwrap());
            }
            let mut written = as_written(&all);
            relink(&mut written, &some);
            prop_assert_eq!(&written, &as_written(&some), "links gone");
            relink(&mut written, &all);
            prop_assert_eq!(&written, &as_written(&all), "and come");
        }
    }
}
