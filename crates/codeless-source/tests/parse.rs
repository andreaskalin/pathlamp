//! Source text to document: kind, language, one `line` block per line,
//! one unclassified `token` span per non-empty line, byte ranges that
//! agree with the position map.

use codeless_model::{BlockKind, DocumentKind, SpanKind};
use codeless_source::parse;
use codeless_text::TextStore;
use proptest::prelude::*;

fn doc(path: &str, text: &str) -> codeless_model::Document {
    parse(path, TextStore::from_bytes(text.as_bytes()), 20_000)
}

#[test]
fn a_source_file_is_a_document_of_kind_source_with_its_language() {
    let d = doc("main.rs", "fn main() {}\n");
    assert_eq!(d.kind, DocumentKind::Source);
    assert_eq!(d.language.as_deref(), Some("rust"));
    assert_eq!(d.path, "main.rs");
}

#[test]
fn an_undetected_language_is_absent_from_the_json_not_null() {
    let d = doc("data.frobnicate", "x\n");
    assert_eq!(d.kind, DocumentKind::Source);
    assert_eq!(d.language, None);
    let json = serde_json::to_value(&d).unwrap();
    assert_eq!(json["kind"], "source");
    assert!(json.as_object().unwrap().get("language").is_none());
    let json = serde_json::to_value(doc("a.py", "x\n")).unwrap();
    assert_eq!(json["language"], "python");
}

#[test]
fn there_is_one_line_block_per_line() {
    let d = doc("a.rs", "one\ntwo\nthree\n");
    assert_eq!(d.blocks.len(), 3);
    assert!(d.blocks.iter().all(|b| b.kind == BlockKind::Line));
    let ids: Vec<&str> = d.blocks.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, ["b1", "b2", "b3"]);
}

#[test]
fn each_non_empty_line_holds_one_unclassified_token_span_over_its_text() {
    let d = doc("a.rs", "let a = 1;\n\n  b\n");
    assert_eq!(d.blocks.len(), 3);
    let first = &d.blocks[0].spans;
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].kind, SpanKind::Token);
    assert_eq!(first[0].text, "let a = 1;");
    assert_eq!(first[0].class, None);
    assert_eq!(first[0].source, d.blocks[0].source);
    assert!(d.blocks[1].spans.is_empty(), "an empty line has no span");
    assert_eq!(d.blocks[2].spans[0].text, "  b");
}

#[test]
fn ranges_cover_the_line_without_its_terminator_in_bytes() {
    // Columns count characters, offsets bytes.
    let d = doc("a.rs", "héllo\r\nw\rx\ny");
    let ranges: Vec<(usize, usize)> = d
        .blocks
        .iter()
        .map(|b| (b.source.start.offset, b.source.end.offset))
        .collect();
    assert_eq!(ranges, [(0, 6), (8, 9), (10, 11), (12, 13)]);
    let positions: Vec<(usize, usize, usize, usize)> = d
        .blocks
        .iter()
        .map(|b| {
            (
                b.source.start.line,
                b.source.start.col,
                b.source.end.line,
                b.source.end.col,
            )
        })
        .collect();
    assert_eq!(
        positions,
        [(1, 1, 1, 6), (2, 1, 2, 2), (3, 1, 3, 2), (4, 1, 4, 2)]
    );
}

#[test]
fn a_missing_final_newline_and_an_empty_file_work() {
    let d = doc("a.rs", "a\nb");
    assert_eq!(d.blocks.len(), 2);
    assert_eq!(d.blocks[1].spans[0].text, "b");
    let d = doc("a.rs", "");
    assert_eq!(d.kind, DocumentKind::Source);
    assert_eq!(d.blocks.len(), 1);
    assert!(d.blocks[0].spans.is_empty());
}

#[test]
fn a_source_document_has_no_links() {
    assert_eq!(doc("a.rs", "[a](b) https://x.y\n").links().count(), 0);
}

#[test]
fn every_range_agrees_with_the_position_map() {
    let text = "alpha\n  βeta\r\n\nlast";
    let d = doc("a.rs", text);
    for b in &d.blocks {
        for r in std::iter::once(&b.source).chain(b.spans.iter().map(|s| &s.source)) {
            for p in [r.start, r.end] {
                assert_eq!(d.text.offset_to_pos(p.offset).unwrap(), p);
            }
        }
    }
}

/// The text between the ranges of consecutive blocks, and after the last
/// and before the first, are line terminators; with them put back, the
/// text is the original.
fn rejoin(d: &codeless_model::Document) -> String {
    let text = d.text.text();
    let mut out = String::new();
    let mut at = 0;
    for b in &d.blocks {
        let (start, end) = (b.source.start.offset, b.source.end.offset);
        let gap = &text[at..start];
        assert!(matches!(gap, "" | "\n" | "\r\n" | "\r"), "gap {gap:?}");
        out.push_str(gap);
        out.push_str(&text[start..end]);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

proptest! {
    #[test]
    fn the_line_ranges_rejoined_by_offset_reproduce_the_text(
        text in "([a-z é\\t]{0,6}(\n|\r\n|\r)){0,8}[a-z é]{0,6}",
    ) {
        let d = doc("a.rs", &text);
        prop_assert_eq!(rejoin(&d), d.text.text());
        prop_assert_eq!(d.blocks.len(), d.text.line_count());
        let spans: String = d.blocks.iter().flat_map(|b| &b.spans).map(|s| s.text.as_str()).collect();
        let lines: String = (1..=d.text.line_count()).map(|l| d.text.line_text(l).unwrap()).collect();
        prop_assert_eq!(spans, lines);
    }

    #[test]
    fn arbitrary_bytes_parse_to_a_consistent_document(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
        let d = parse("x.rs", TextStore::from_bytes(&bytes), 20_000);
        prop_assert_eq!(rejoin(&d), d.text.text());
    }
}
