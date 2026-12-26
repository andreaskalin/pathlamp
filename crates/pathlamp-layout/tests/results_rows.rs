//! The entries of a `results` document: `line` blocks that are one link
//! each. They wrap at words, or with `wrap_lines` off are one row each.

use pathlamp_layout::{Glyphs, Layout, LayoutOptions, heights, layout};
use pathlamp_model::{Document, DocumentKind, Link, LinkKind, Span, SpanKind};
use pathlamp_text::{AmbiguousWidth, TextStore, WidthOptions, sanitise_line};
use proptest::prelude::*;

/// The list of `entries`, as a search makes it.
fn results(entries: &[&str]) -> Document {
    let shown: Vec<String> = entries.iter().map(|entry| sanitise_line(entry)).collect();
    let text = TextStore::from_bytes((shown.join("\n") + "\n").as_bytes());
    let mut document = Document::from_text("results:t", text);
    document.kind = DocumentKind::Results;
    document.blocks.truncate(entries.len());
    for (block, shown) in document.blocks.iter_mut().zip(shown) {
        let link = Link::new("/a.txt:1".to_owned(), LinkKind::Explicit);
        block.spans.push(
            Span::new(SpanKind::Link, block.source, shown)
                .with_class("results.link")
                .with_link(link),
        );
    }
    document
}

fn options(wrap_lines: bool) -> LayoutOptions {
    LayoutOptions {
        wrap_lines,
        ..LayoutOptions::default()
    }
}

fn rows(layout: &Layout) -> Vec<String> {
    let text = |line: &pathlamp_layout::Line| line.runs.iter().map(|r| r.text.as_str()).collect();
    layout.lines.iter().map(text).collect()
}

const ENTRIES: [&str; 4] = ["  3: alpha  bravo charlie", "", "delta", " "];

#[test]
fn an_entry_is_one_row_when_lines_do_not_wrap() {
    let laid_out = layout(&results(&ENTRIES), 8, &options(false), Glyphs::Unicode);
    assert_eq!(rows(&laid_out), ENTRIES);
    let run = &laid_out.lines[0].runs[0];
    assert_eq!(run.class, "results.link");
    assert!(run.link.is_some());
}

#[test]
fn an_entry_wraps_at_words_when_lines_wrap() {
    let laid_out = layout(&results(&ENTRIES[2..3]), 8, &options(true), Glyphs::Unicode);
    assert_eq!(rows(&laid_out), ["delta"]);
    let laid_out = layout(
        &results(&["alpha bravo charlie"]),
        8,
        &options(true),
        Glyphs::Unicode,
    );
    assert_eq!(rows(&laid_out), ["alpha", "bravo", "charlie"]);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// The height pass gives an entry on one row the height and width the
    /// layout does.
    #[test]
    fn an_entry_on_one_row_measures_as_laid_out(
        entries in prop::collection::vec(
            prop::collection::vec(
                prop_oneof![
                    4 => "[ -~]{1,8}".boxed(),
                    1 => prop::sample::select(vec![
                        "\t", "\u{6f22}", "e\u{301}", "\u{301}", "\u{b1}", "\u{1f1f8}",
                        "\u{1f468}\u{200d}\u{1f469}", "\u{600}", "\u{200b}", "\u{202e}", "\x1b",
                    ]).prop_map(str::to_owned).boxed(),
                ],
                0..12,
            ),
            1..5,
        ),
        width in 1usize..=24,
        wide in any::<bool>(),
    ) {
        let entries: Vec<String> = entries.iter().map(|atoms| atoms.concat()).collect();
        let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
        let ambiguous = if wide { AmbiguousWidth::Wide } else { AmbiguousWidth::Narrow };
        let options = LayoutOptions { width: WidthOptions { ambiguous }, ..options(false) };
        let document = results(&entries);
        let laid_out = layout(&document, width, &options, Glyphs::Unicode);
        prop_assert_eq!(laid_out.lines.len(), entries.len());
        let measured = heights(&document, width, &options, Glyphs::Unicode);
        for (line, measured) in laid_out.lines.iter().zip(measured.blocks) {
            let blank = line.runs.iter().all(|run| run.text.is_empty());
            prop_assert_eq!(measured.height, 1);
            prop_assert_eq!(measured.first_text, (!blank).then_some(0));
            prop_assert_eq!(measured.widest, pathlamp_layout::line_width(line, &options));
        }
    }
}
