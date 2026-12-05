//! `blame::blame_document`: the `blame` document of a file and its
//! blame ranges. The fixtures are captured from git as described in
//! `parse.rs`; `three.*` is a three-line file with two authors, and
//! `mixed.*` has an author with a raw ESC byte in the name, a CJK
//! author and an uncommitted line.

use codeless_git::blame::{BlameRange, CommitKind, blame_document, parse_incremental};
use codeless_model::{BlockKind, Document, DocumentKind, SpanKind};
use codeless_text::{TextStore, WidthOptions, width_of};
use proptest::prelude::*;

const THREE: &[u8] = include_bytes!("fixtures/three.incremental");
const THREE_TXT: &[u8] = include_bytes!("fixtures/three.txt");
const MIXED: &[u8] = include_bytes!("fixtures/mixed.incremental");
const MIXED_TXT: &[u8] = include_bytes!("fixtures/mixed.txt");

fn document(path: &str, incremental: &[u8], file: &[u8]) -> Document {
    let ranges = parse_incremental(incremental).unwrap();
    blame_document(path, &TextStore::from_bytes(file), &ranges)
}

fn line_of(doc: &Document, i: usize) -> &str {
    let b = &doc.blocks[i];
    &doc.text.text()[b.source.start.offset..b.source.end.offset]
}

fn gutter_width(line: &str) -> usize {
    let (gutter, _) = line.split_once('│').expect("every line has the separator");
    width_of(gutter, WidthOptions::default())
}

fn range(commit: &str, start: usize, count: usize, author: &str) -> BlameRange {
    BlameRange {
        commit: commit.repeat(40 / commit.len()),
        kind: CommitKind::Normal,
        start_line: start,
        line_count: count,
        author: author.to_string(),
        author_mail: "<a@example.com>".to_string(),
        author_time: 1_577_930_645,
        author_zone: 60,
        committer_time: 1_577_930_645,
        summary: "s".to_string(),
        previous: None,
    }
}

/// The spans of every line cover it from its first byte to its last,
/// all of kind text, the code span last and equal to the file's line.
fn assert_covers(doc: &Document, file: &TextStore) {
    let lines = if file.text().is_empty() {
        0
    } else {
        file.line_count()
    };
    assert_eq!(doc.blocks.len(), lines);
    for (i, block) in doc.blocks.iter().enumerate() {
        assert_eq!(block.kind, BlockKind::Line);
        let mut at = block.source.start.offset;
        for span in &block.spans {
            assert_eq!(span.kind, SpanKind::Text);
            assert_eq!(span.source.start.offset, at, "no gap");
            assert_eq!(&doc.text.text()[at..span.source.end.offset], span.text);
            at = span.source.end.offset;
        }
        assert_eq!(at, block.source.end.offset, "to the last byte");
        let code = block.spans.last().expect("a code span");
        assert_eq!(code.text, file.line_text(i + 1).unwrap());
    }
}

#[test]
fn three_lines_give_three_blame_lines() {
    let doc = document("g.txt", THREE, THREE_TXT);
    assert_eq!(doc.kind, DocumentKind::Blame);
    assert_eq!(doc.id, "git:blame:g.txt");
    assert_eq!(doc.blocks.len(), 3);
    assert_eq!(line_of(&doc, 0), "fa302ed6 Alice       2020-01-02 │ alpha");
    assert_eq!(line_of(&doc, 1), "a4febd88 Bob Builder 2021-03-04 │ middle");
    assert_eq!(line_of(&doc, 2), "fa302ed6 Alice       2020-01-02 │ omega");
    assert_covers(&doc, &TextStore::from_bytes(THREE_TXT));
}

#[test]
fn the_gutter_spans_are_classed() {
    let doc = document("g.txt", THREE, THREE_TXT);
    let spans = &doc.blocks[1].spans;
    let classes: Vec<_> = spans.iter().map(|s| s.class.as_deref()).collect();
    assert_eq!(
        classes,
        [
            Some("blame.id"),
            Some("blame.author"),
            Some("blame.date"),
            Some("rule"),
            None
        ]
    );
    assert_eq!(spans[4].text, "middle");
    let code = spans[4].source;
    assert_eq!(code.end.offset - code.start.offset, "middle".len());
}

#[test]
fn an_empty_line_has_an_empty_code_span() {
    let file = TextStore::from_bytes(b"a\n\nc\n");
    let ranges = [range("ab", 1, 3, "Alice")];
    let doc = blame_document("e.txt", &file, &ranges);
    let code = doc.blocks[1].spans.last().unwrap();
    assert_eq!(code.text, "");
    assert_eq!(code.source.start, code.source.end);
    assert_covers(&doc, &file);
}

#[test]
fn an_escape_in_an_author_is_in_caret_form_and_the_column_lines_up() {
    let file = TextStore::from_bytes(MIXED_TXT);
    let doc = blame_document("f.txt", &file, &parse_incremental(MIXED).unwrap());
    assert_covers(&doc, &file);
    assert!(
        !doc.text.text().contains('\u{1b}'),
        "no control character in the text"
    );
    assert!(line_of(&doc, 4).contains("Es^[c"));
    assert!(line_of(&doc, 1).contains("山田太郎"));
    assert!(line_of(&doc, 6).contains("Not Committed Yet"));
    assert!(line_of(&doc, 6).starts_with("00000000 "));
    let widths: Vec<_> = (0..doc.blocks.len())
        .map(|i| gutter_width(line_of(&doc, i)))
        .collect();
    assert!(widths.iter().all(|&w| w == widths[0]), "{widths:?}");
}

#[test]
fn an_author_wider_than_twenty_cells_is_cut_to_twenty() {
    let file = TextStore::from_bytes(b"a\nb\nc\n");
    let ranges = [
        range("ab", 1, 1, &"x".repeat(30)),
        range("cd", 2, 1, &"山".repeat(15)),
        range("ef", 3, 1, &format!("a{}", "山".repeat(15))),
    ];
    let doc = blame_document("w.txt", &file, &ranges);
    let widths: Vec<_> = (0..3).map(|i| gutter_width(line_of(&doc, i))).collect();
    assert_eq!(widths, [widths[0]; 3]);
    // id 8 + space, 20 author cells + space, date 10 + space.
    assert_eq!(widths[0], 8 + 1 + 20 + 1 + 10 + 1);
    assert!(line_of(&doc, 0).contains(&format!(" {} ", "x".repeat(20))));
    assert!(!line_of(&doc, 0).contains(&"x".repeat(21)));
    assert!(line_of(&doc, 1).contains(&"山".repeat(10)));
}

#[test]
fn lines_no_range_covers_get_a_blank_gutter_of_the_same_width() {
    let file = TextStore::from_bytes(b"a\nb\nc\nd\n");
    let doc = blame_document("p.txt", &file, &[range("ab", 2, 2, "Alice")]);
    assert_covers(&doc, &file);
    let width = gutter_width(line_of(&doc, 1));
    for i in [0, 3] {
        let line = line_of(&doc, i);
        assert_eq!(gutter_width(line), width);
        let (gutter, _) = line.split_once('│').unwrap();
        assert!(gutter.trim().is_empty(), "{line:?}");
    }
}

#[test]
fn a_range_past_the_last_line_is_dropped() {
    let file = TextStore::from_bytes(b"a\nb\n");
    let doc = blame_document(
        "p.txt",
        &file,
        &[range("ab", 2, 100, "Alice"), range("cd", 50, 3, "Bob")],
    );
    assert_covers(&doc, &file);
    assert!(line_of(&doc, 1).contains("Alice"));
    assert!(!doc.text.text().contains("Bob"));
}

proptest! {
    #[test]
    fn any_ranges_and_text_give_a_document_without_a_panic(
        lines in prop::collection::vec("[a-z 山\\t]{0,6}", 0..12),
        raw in prop::collection::vec(
            (0usize..20, prop_oneof![0usize..8, Just(usize::MAX)], "[A-Za-z 山\\x1b]{0,30}"),
            0..8,
        ),
    ) {
        let mut text = lines.join("\n");
        if !lines.is_empty() {
            text.push('\n');
        }
        let file = TextStore::from_bytes(text.as_bytes());
        let ranges: Vec<_> = raw
            .iter()
            .enumerate()
            .map(|(i, (start, count, author))| range(&format!("{:x}", i + 10), *start, *count, author))
            .collect();
        let doc = blame_document("p.txt", &file, &ranges);
        assert_covers(&doc, &file);
        if doc.blocks.len() > 1 {
            let first = gutter_width(line_of(&doc, 0));
            for i in 0..doc.blocks.len() {
                prop_assert_eq!(gutter_width(line_of(&doc, i)), first);
            }
        }
    }
}
