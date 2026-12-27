//! An HTML block (in a list or a quote) never reaches into the block after it.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, Document};
use pathlamp_text::TextStore;

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

/// Siblings are in order and do not overlap; children lie within parents.
fn assert_sound(bs: &[Block], parent: (usize, usize)) {
    let mut prev_end = parent.0;
    for b in bs {
        let (s, e) = (b.source.start.offset, b.source.end.offset);
        assert!(s >= prev_end, "siblings overlap: {b:#?}");
        assert!(
            s <= e && parent.0 <= s && e <= parent.1,
            "outside parent: {b:#?}"
        );
        prev_end = e;
        assert_sound(&b.children, (s, e));
    }
}

fn find<'a>(bs: &'a [Block], pred: &dyn Fn(&Block) -> bool) -> Option<&'a Block> {
    bs.iter().find_map(|b| {
        if pred(b) {
            Some(b)
        } else {
            find(&b.children, pred)
        }
    })
}

/// Parse `s`, check soundness, and check the html block ends at `html_end`
/// and the paragraph starts at `para_start`.
fn check(s: &str, html_end: usize, para_start: usize) {
    let doc = parse_str(s);
    assert_sound(&doc.blocks, (0, s.len()));
    let html = find(&doc.blocks, &|b| b.kind == BlockKind::Html).expect("html block");
    assert_eq!(html.source.end.offset, html_end, "html end of {s:?}");
    let para = find(&doc.blocks, &|b| b.kind == BlockKind::Paragraph).expect("paragraph");
    assert_eq!(
        para.source.start.offset, para_start,
        "paragraph start of {s:?}"
    );
}

#[test]
fn html_block_in_list_with_tabs_does_not_overlap_the_next_paragraph() {
    check("1. - <div>\n\t\t#\n\n#>", 14, 16);
}

#[test]
fn trailing_newline() {
    check("1. - <div>\n\t\t#\n\n#>\n", 14, 16);
}

#[test]
fn spaces_instead_of_tabs() {
    check("1. - <div>\n     #\n\n#>", 17, 19);
}

#[test]
fn blockquote_instead_of_list() {
    check("> <div>\n>\t\t#\n\n#>", 12, 14);
}

#[test]
fn top_level_html_block() {
    check("<div>\n\t\t#\n\n#>", 9, 11);
}
