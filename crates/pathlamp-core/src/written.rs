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

use std::cmp::Reverse;
use std::fmt::Write;
use std::ops::Range;

use pathlamp_model::{Block, BlockKind, Document, DocumentKind, Link, Span, SpanKind};
use pathlamp_text::{Pos, Range as Source, TextStore};

/// `document`, a markdown document, as it is written.
pub fn as_written(document: &Document) -> Document {
    let mut blocks = lines(&document.text);
    for (bytes, link) in apart(links_of(document)) {
        put(&mut blocks, &document.text, bytes, link);
    }
    Document {
        id: document.id.clone(),
        kind: DocumentKind::Source,
        path: document.path.clone(),
        revision: document.revision,
        text: document.text.clone(),
        blocks,
        front_matter: None,
        language: Some("markdown".to_owned()),
        tab_width: document.tab_width,
    }
}

/// Makes `written`, a document as it is written, the one of `document`,
/// which has the same text and may have other links: the lines are the
/// same, and are not made again.
pub fn relink(written: &mut Document, document: &Document) {
    let _ = (written, document);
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

/// Puts `link` on the text `bytes` of `text` in `blocks`, a block to a
/// line: a span on each line it has text on, after those there.
fn put(blocks: &mut [Block], text: &TextStore, bytes: Range<usize>, link: &Link) {
    let first = blocks.partition_point(|line| line.source.end.offset <= bytes.start);
    for line in &mut blocks[first..] {
        let (start, end) = (line.source.start, line.source.end);
        if start.offset >= bytes.end {
            return;
        }
        let known = line.spans.last().map_or(start, |span| span.source.end);
        let from = bytes.start.max(start.offset);
        let to = bytes.end.min(end.offset);
        let place = |known, at| text.offset_to_pos_from(known, at);
        let Ok(start) = place(known, from) else {
            return;
        };
        let Ok(end) = place(start, to) else { return };
        if from < to {
            let written = &text.text()[from..to];
            let span = Span::new(SpanKind::Token, Source { start, end }, written);
            // Most lines with a link have one: room for four is costly.
            if line.spans.is_empty() {
                line.spans.reserve_exact(1);
            }
            line.spans.push(span.with_link(link.clone()));
        }
    }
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
