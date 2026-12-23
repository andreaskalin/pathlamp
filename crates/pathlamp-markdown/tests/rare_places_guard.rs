//! Places beside the ones `rare_places.rs` is about that are right today
//! and stay so (release 2, inline-places-parser).

use pathlamp_markdown::parse;
use pathlamp_model::{Block, Span};
use pathlamp_text::TextStore;

/// The source of every span, depth first, of the last block with spans or
/// of the last cell.
fn sources(md: &str) -> Vec<String> {
    fn last(blocks: &[Block]) -> Option<&[Span]> {
        blocks.iter().rev().find_map(|b| {
            let own = b.rows.last().and_then(|r| r.last()).unwrap_or(&b.spans);
            last(&b.children).or((!own.is_empty()).then_some(own.as_slice()))
        })
    }
    fn walk(spans: &[Span], md: &str, out: &mut Vec<String>) {
        for s in spans {
            out.push(md[s.source.start.offset..s.source.end.offset].to_string());
            walk(&s.children, md, out);
        }
    }
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let mut out = Vec::new();
    walk(last(&doc.blocks).expect("spans"), md, &mut out);
    out
}

#[test]
fn a_wide_character_before_the_escaped_pipes_of_a_cell() {
    assert_eq!(
        sources("| h |\n|---|\n| 世\\|\\|[x](v) |\n"),
        ["世\\|\\|", "[x](v)", "x"]
    );
}

#[test]
fn a_nul_that_is_at_its_reported_place_or_part_of_a_longer_text() {
    assert_eq!(sources("x\0[b](u) c\n"), ["x\0", "[b](u)", "b", " c"]);
    assert_eq!(sources("a\0b *c*\n"), ["a\0b ", "*c*", "c"]);
    assert_eq!(sources("*a*\0 b c\n"), ["*a*", "a", "\0 b c"]);
}

#[test]
fn a_tabbed_line_after_a_link_that_is_not_shifted() {
    assert_eq!(
        sources("- - [a\n\t](u)b *c*\n"),
        ["[a\n\t](u)", "a", "\n", "b ", "*c*", "c"]
    );
}

#[test]
fn a_shifted_line_that_starts_with_no_closing() {
    assert_eq!(sources("1. - x\n\ty *c*\n"), ["x", "\n", "y ", "*c*", "c"]);
}

/// `\\|` above a table is a backslash and a pipe, which comrak leaves as
/// they are (release 2, escaped-pipe-above-table).
#[test]
fn an_escaped_backslash_before_a_pipe_above_a_table() {
    for end in ["\n", "\r\n", "\r"] {
        let md = "a \\\\| *b*\n`c\\\\|d` \\\\| [e](u)\n| t |\n|---|\n".replace('\n', end);
        let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
        let spans = &doc.blocks[0].spans;
        let found: Vec<_> = spans
            .iter()
            .map(|s| &md[s.source.start.offset..s.source.end.offset])
            .collect();
        let expected = [r"a \\| ", "*b*", end, r"`c\\|d`", r" \\| ", "[e](u)"];
        assert_eq!(found, expected, "{md:?}");
    }
}
