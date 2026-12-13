//! Blocks inside a list item whose line starts with a tab: each starts at
//! its first marker byte or after the consumed indent, never later.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::TextStore;

fn all<'a>(bs: &'a [Block], out: &mut Vec<&'a Block>) {
    for b in bs {
        out.push(b);
        all(&b.children, out);
    }
}

/// The source slice of the first block of `kind`.
fn slice(md: &str, is: fn(&BlockKind) -> bool) -> String {
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut v = Vec::new();
    all(&doc.blocks, &mut v);
    let b = v.iter().find(|b| is(&b.kind)).expect("a block");
    md[b.source.start.offset..b.source.end.offset].to_string()
}

#[test]
fn a_heading_after_a_tab_indent_starts_at_its_marker() {
    assert_eq!(
        slice("- a\n\n\t# h", |k| matches!(k, BlockKind::Heading { .. })),
        "# h"
    );
    assert_eq!(
        slice(" * * é\n\n\t\t# h", |k| matches!(
            k,
            BlockKind::Heading { .. }
        )),
        "# h"
    );
}

#[test]
fn a_fence_after_a_tab_indent_starts_at_its_fence() {
    let md = "- a\n\n\t```\n\tcode\n\t```";
    assert!(slice(md, |k| matches!(k, BlockKind::Code { .. })).starts_with("```"));
}

#[test]
fn a_nested_list_after_a_tab_indent_starts_at_its_marker() {
    let md = "- a\n\t- b\n";
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut v = Vec::new();
    all(&doc.blocks, &mut v);
    let inner = v
        .iter()
        .rfind(|b| matches!(b.kind, BlockKind::List { .. }))
        .unwrap();
    assert_eq!(
        &md[inner.source.start.offset..inner.source.end.offset],
        "- b"
    );
}

#[test]
fn blocks_in_a_nested_item_after_one_tab_start_at_their_marker() {
    assert_eq!(
        slice("- a\n  - b\n\n\t# h", |k| matches!(
            k,
            BlockKind::Heading { .. }
        )),
        "# h"
    );
    let md = "- a\n  - b\n\n\t- c";
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut v = Vec::new();
    all(&doc.blocks, &mut v);
    let last = v
        .iter()
        .rfind(|b| matches!(b.kind, BlockKind::Item { .. }))
        .unwrap();
    assert_eq!(&md[last.source.start.offset..last.source.end.offset], "- c");
}
