//! A panic of the markdown parser ends nothing: the text is a document of
//! the kind `text`, and says so. The panics here are made on purpose
//! ([`panic_on`]), each on a mark of its own test.

use pathlamp_markdown::{outline, panic_on, parse};
use pathlamp_model::{BlockKind, Document, DocumentKind};
use pathlamp_text::TextStore;

fn store(text: &str) -> TextStore {
    TextStore::from_bytes(text.as_bytes())
}

/// `text` parsed by a parser that panics on `mark`, which is in it.
#[track_caller]
fn failed(mark: &str, text: &str) -> Document {
    assert!(text.contains(mark));
    panic_on(mark);
    let doc = parse("dir/a.md", store(text));
    assert!(doc.parse_failed, "{text:?}");
    doc
}

#[test]
fn a_text_the_parser_panics_on_is_a_text_document_with_a_line_block_to_a_line() {
    let text = "# mark-lines *b*\n\n- [x] c\r\n\u{a0}d\u{c}\u{b}\n\n| no last line end";
    let doc = failed("mark-lines", text);
    let expected = Document {
        parse_failed: true,
        ..Document::from_text("dir/a.md", store(text))
    };
    assert_eq!(doc, expected);
    assert_eq!(doc.kind, DocumentKind::Text);
    assert_eq!(doc.path, "dir/a.md");
    assert_eq!(doc.text.text(), text);
    let lines: Vec<_> = doc
        .blocks
        .iter()
        .map(|block| {
            assert_eq!(block.kind, BlockKind::Line);
            &text[block.source.start.offset..block.source.end.offset]
        })
        .collect();
    assert_eq!(
        lines,
        [
            "# mark-lines *b*",
            "",
            "- [x] c",
            "\u{a0}d\u{c}\u{b}",
            "",
            "| no last line end"
        ]
    );
}

#[test]
fn it_has_no_front_matter_no_headings_and_no_links() {
    let doc = failed(
        "mark-front",
        "---\ntitle: a\n---\n\n# mark-front\n\n[a](b)\n",
    );
    assert_eq!(doc.front_matter, None);
    assert!(outline(&doc).is_empty());
    assert_eq!(doc.links().count(), 0);
}

#[test]
fn the_next_text_is_parsed_as_ever() {
    let next = "# A\n\nb *c* [d](e)\n";
    let before = parse("dir/a.md", store(next));
    for _ in 0..3 {
        failed("mark-next", "# mark-next\n");
        assert_eq!(parse("dir/a.md", store(next)), before);
    }
    assert!(!before.parse_failed);
    assert_eq!(before.kind, DocumentKind::Markdown);
}

#[test]
fn many_threads_parse_at_once_and_only_their_own_texts_fail() {
    panic_on("mark-threads");
    std::thread::scope(|scope| {
        for n in 0..8 {
            scope.spawn(move || {
                for _ in 0..50 {
                    let bad = n % 2 == 0;
                    let text = if bad { "# mark-threads\n" } else { "# fine\n" };
                    let doc = parse("a.md", store(text));
                    assert_eq!(doc.parse_failed, bad);
                    assert_eq!(doc.kind == DocumentKind::Text, bad);
                }
            });
        }
    });
}
