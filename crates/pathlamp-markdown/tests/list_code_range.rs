//! An indented code block inside a list item covers all its lines: comrak
//! 0.55 reported its end at its start column.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document};
use pathlamp_text::TextStore;
use proptest::prelude::*;

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

fn source<'a>(doc: &'a Document, b: &Block) -> &'a str {
    &doc.text.text()[b.source.start.offset..b.source.end.offset]
}

fn find<'a>(bs: &'a [Block], pred: &dyn Fn(&Block) -> bool, out: &mut Vec<&'a Block>) {
    for b in bs {
        if pred(b) {
            out.push(b);
        }
        find(&b.children, pred, out);
    }
}

fn code_blocks(doc: &Document) -> Vec<&Block> {
    let mut v = Vec::new();
    find(
        &doc.blocks,
        &|b| matches!(b.kind, BlockKind::Code { fence: None, .. }),
        &mut v,
    );
    v
}

fn items(doc: &Document) -> Vec<&Block> {
    let mut v = Vec::new();
    find(
        &doc.blocks,
        &|b| matches!(b.kind, BlockKind::Item { .. }),
        &mut v,
    );
    v
}

#[test]
fn one_line_block_covers_its_line_and_the_item_reaches_it() {
    let doc = parse_str("1. a\n\n        printf x; cat -v\n");
    let code = code_blocks(&doc);
    assert_eq!(code.len(), 1);
    assert_eq!(source(&doc, code[0]), " printf x; cat -v");
    let item = items(&doc)[0];
    assert!(item.source.end.offset >= code[0].source.end.offset);
}

#[test]
fn one_line_block_followed_by_another_item_keeps_its_line() {
    let doc = parse_str("1. a\n\n        printf x; cat -v\n\n2. b\n");
    assert_eq!(source(&doc, code_blocks(&doc)[0]), " printf x; cat -v");
    assert!(items(&doc)[0].source.end.offset >= code_blocks(&doc)[0].source.end.offset);
}

#[test]
fn three_two_and_seven_space_blocks_cover_all_lines() {
    let doc = parse_str("1. a\n\n        one\n        two\n        three\n\n2. b\n");
    assert_eq!(
        source(&doc, code_blocks(&doc)[0]),
        " one\n        two\n        three"
    );
    let doc = parse_str("1. a\n\n        one\n        two\n");
    assert_eq!(source(&doc, code_blocks(&doc)[0]), " one\n        two");
    let doc = parse_str("1. a\n\n       seven\n");
    assert_eq!(source(&doc, code_blocks(&doc)[0]), "seven");
}

fn code_text(doc: &Document, b: &Block) -> String {
    // The range text with each line's indent removed: the item's content
    // column plus four, which the first line has already lost.
    let src = source(doc, b);
    let mut lines = src.split('\n');
    let mut out = vec![lines.next().unwrap().to_string()];
    for l in lines {
        out.push(l.trim_start_matches(' ').to_string());
    }
    out.join("\n")
}

#[test]
fn range_text_is_the_code() {
    let doc = parse_str("1. a\n\n        one\n        two\n");
    assert_eq!(
        code_text(&doc, code_blocks(&doc)[0]).replace(' ', ""),
        "one\ntwo"
    );
}

proptest! {
    #[test]
    fn list_item_code_range_holds_the_code(
        lines in prop::collection::vec("[a-z]{1,6}( [a-z]{1,4})?", 1..6),
        pad in 0usize..3,
        marker in prop::sample::select(vec!["1. ", "- ", "10. "]),
        tail in prop::sample::select(vec!["", "\n", "\n2. b\n", "para\n"]),
    ) {
        let indent = " ".repeat(marker.len() + 4 + pad);
        let mut md = format!("{marker}a\n\n");
        for l in &lines {
            md.push_str(&format!("{indent}{l}\n"));
        }
        md.push_str(tail);
        let doc = parse_str(&md);
        let code = code_blocks(&doc);
        prop_assert_eq!(code.len(), 1);
        let got: Vec<String> = source(&doc, code[0])
            .split('\n')
            .map(|l| l.trim_start().to_string())
            .collect();
        prop_assert_eq!(got, lines.clone());
        let first = source(&doc, code[0]).split('\n').next().unwrap();
        prop_assert_eq!(first.len() - first.trim_start().len(), pad);
        let item = items(&doc)[0];
        prop_assert!(item.source.end.offset >= code[0].source.end.offset);
    }
}
