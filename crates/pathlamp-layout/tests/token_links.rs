//! A `token` span that carries a link gives its id to the runs of its text
//! (markdown 6, markdown-as-written): the rows, the text and the position
//! map are those of the line without it.

use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout};
use pathlamp_model::{Document, DocumentKind, Link, LinkKind, Span, SpanKind};
use pathlamp_text::{Range, TextStore};
use proptest::prelude::*;

/// A source document of `text`, whose `token` spans are cut at `links`:
/// byte ranges, in order and apart, each within a line, and the id of its
/// link.
fn document(text: &str, links: &[(std::ops::Range<usize>, &str)]) -> Document {
    let mut document = Document::from_text("doc.md", TextStore::from_bytes(text.as_bytes()));
    document.kind = DocumentKind::Source;
    document.language = Some("markdown".to_owned());
    let store = document.text.clone();
    let span = |from: usize, to: usize| {
        let range = Range {
            start: store.offset_to_pos(from).unwrap(),
            end: store.offset_to_pos(to).unwrap(),
        };
        Span::new(SpanKind::Token, range, &text[from..to])
    };
    for block in &mut document.blocks {
        let (mut at, end) = (block.source.start.offset, block.source.end.offset);
        for (range, id) in links {
            if range.start < at || range.end > end {
                continue;
            }
            if at < range.start {
                block.spans.push(span(at, range.start));
            }
            let mut link = Link::new("a.md", LinkKind::Explicit);
            link.id = (*id).to_owned();
            block
                .spans
                .push(span(range.start, range.end).with_link(link));
            at = range.end;
        }
        if at < end {
            block.spans.push(span(at, end));
        }
    }
    document
}

fn laid_out(document: &Document, width: usize, wrap_lines: bool) -> Layout {
    let options = LayoutOptions {
        wrap_lines,
        ..LayoutOptions::default()
    };
    layout(document, width, &options, Glyphs::Unicode)
}

/// The text of the runs of link `id`, in order, over all the rows.
fn text_of(layout: &Layout, id: &str) -> String {
    let runs = layout.lines.iter().flat_map(|line| &line.runs);
    runs.filter(|run| run.link.as_deref() == Some(id))
        .map(|run| run.text.as_str())
        .collect()
}

fn rows(layout: &Layout) -> Vec<String> {
    let text = |line: &pathlamp_layout::Line| line.runs.iter().map(|run| &*run.text).collect();
    layout.lines.iter().map(text).collect()
}

#[test]
fn the_runs_of_a_token_span_with_a_link_have_its_id() {
    let text = "see [one](a.md) and [two](b.md).\nplain\n";
    let document = document(text, &[(4..15, "k1"), (20..31, "k2")]);
    for width in [80, 9] {
        let layout = laid_out(&document, width, true);
        assert_eq!(text_of(&layout, "k1"), "[one](a.md)", "at {width}");
        assert_eq!(text_of(&layout, "k2"), "[two](b.md)", "at {width}");
        let linked = |run: &&pathlamp_layout::Run| run.link.is_some();
        let all: String = layout
            .lines
            .iter()
            .flat_map(|line| &line.runs)
            .filter(linked)
            .map(|run| run.text.as_str())
            .collect();
        assert_eq!(all, "[one](a.md)[two](b.md)", "at {width}");
    }
}

/// A line that is laid out in pieces: the link is in one of the later, and
/// one is over a cut.
#[test]
fn a_link_in_a_line_of_several_pieces_has_its_id() {
    let piece = pathlamp_layout::PIECE_BYTES;
    let text = format!("{}\n", "word ".repeat(piece));
    let over = piece - 4..piece + 6;
    let far = 3 * piece + 5..3 * piece + 25;
    let document = document(&text, &[(over.clone(), "k1"), (far.clone(), "k2")]);
    for wrap in [true, false] {
        let layout = laid_out(&document, 100, wrap);
        assert_eq!(text_of(&layout, "k1"), text[over.clone()], "wrap {wrap}");
        assert_eq!(text_of(&layout, "k2"), text[far.clone()], "wrap {wrap}");
    }
}

proptest! {
    /// Wherever the link is, it moves nothing.
    #[test]
    fn a_link_changes_no_row_and_no_position(
        atoms in prop::collection::vec(prop::sample::select(vec![
            "word", " ", "\t", "[", "](a.md)", "\u{6f22}", "e\u{301}", "\u{301}", "\u{1b}",
            "\u{1f468}\u{200d}\u{1f469}",
        ]), 1..30),
        from in 0usize..30,
        count in 1usize..30,
        width in 1usize..50,
        wrap in any::<bool>(),
    ) {
        let text = atoms.concat();
        let from = from.min(atoms.len() - 1);
        let start = atoms[..from].concat().len();
        let end = start + atoms[from..].iter().take(count).map(|a| a.len()).sum::<usize>();
        let plain = laid_out(&document(&text, &[]), width, wrap);
        let linked = laid_out(&document(&text, &[(start..end, "k1")]), width, wrap);
        prop_assert_eq!(rows(&linked), rows(&plain));
        prop_assert_eq!(&linked.map, &plain.map);
        prop_assert!(!text_of(&linked, "k1").is_empty() || text_of(&plain, "k1").is_empty());
    }
}
