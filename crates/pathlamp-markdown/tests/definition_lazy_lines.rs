//! Lazy lines below a definition or behind a tab: places that are found
//! with the prefixes of a paragraph's lines (release 2,
//! places-after-definition).

use pathlamp_markdown::parse;
use pathlamp_model::{Block, Span};
use pathlamp_text::TextStore;

/// The sources of the last paragraph's spans, depth first, and of the
/// paragraph.
fn sources(md: &str) -> (Vec<&str>, &str) {
    fn last(blocks: &[Block]) -> &Block {
        let block = blocks.last().expect("a block");
        if block.children.is_empty() {
            block
        } else {
            last(&block.children)
        }
    }
    fn walk<'a>(md: &'a str, spans: &[Span], out: &mut Vec<&'a str>) {
        for span in spans {
            out.push(&md[span.source.start.offset..span.source.end.offset]);
            walk(md, &span.children, out);
        }
    }
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let block = last(&doc.blocks);
    let mut out = Vec::new();
    walk(md, &block.spans, &mut out);
    let own = &md[block.source.start.offset..block.source.end.offset];
    (out, own)
}

/// The indent of a lazy line is no text, as on any other line, and a
/// definition is one only where it starts its line.
#[test]
fn the_indent_of_a_lazy_first_line_of_text() {
    let spans = ["b ", "*c*", "c"];
    assert_eq!(sources("> [z]: /z\n  b *c*\n").0, spans);
    assert_eq!(sources("> [z]: /z\n[y]: /y\n  b *c*\n").0, spans);
    assert_eq!(sources("1. - [z]: /z\n\t b *c*\n").0, spans);
    assert_eq!(sources("> [z]: /z\n  *c*\n").0, spans[1..]);
    assert_eq!(
        sources("> [z]: /z\n  [y]: /y\nb\n").0,
        ["[y]: /y", "\n", "b"]
    );
}

/// The marker of a task that comes after a definition is no text.
#[test]
fn a_task_marker_after_a_definition() {
    assert_eq!(sources("- [z]: /z\n  [x] b *c*\n").0, ["b ", "*c*", "c"]);
}

/// A lazy line of a `>` is text, and the last line of the blocks around.
#[test]
fn a_last_line_of_a_quote_marker_that_is_text() {
    for definition in ["", "[z]: /z\n"] {
        let md = format!("> - {definition}\ta\n\t> \n").replace("- \t", "- ");
        let (spans, own) = sources(&md);
        assert_eq!(spans, ["a", "\n", ">"], "{md:?}");
        assert_eq!(own, &md[4..md.len() - 1], "{md:?}");
    }
}

/// A tab behind a quote's marker of which a list item takes a part.
#[test]
fn a_tab_split_behind_a_quote_marker() {
    let spans = ["a", "\n", "*b*", "b", " c"];
    assert_eq!(sources("> 1. - - a\n> \t\t*b* c\n").0, spans);
    assert_eq!(sources("- > 1. a\n\t>\t*b* c\n").0, spans);
}
