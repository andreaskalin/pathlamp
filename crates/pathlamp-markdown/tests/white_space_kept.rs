//! White space other than the blank, the tab and the line end is white
//! space to emphasis and a character of the text like any other. What
//! keeps comrak from failing on it in a footnote's label leaves that alone.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, BlockKind, LinkKind, SpanKind};
use pathlamp_text::TextStore;

const UNICODE: [char; 5] = ['\u{a0}', '\u{1680}', '\u{2003}', '\u{202f}', '\u{3000}'];

fn blocks(md: &str) -> Vec<Block> {
    parse("t.md", TextStore::from_bytes(md.as_bytes())).blocks
}

fn kinds(block: &Block) -> Vec<(SpanKind, &str)> {
    let spans = block.spans.iter();
    spans.map(|s| (s.kind, s.text.as_str())).collect()
}

#[test]
fn a_no_break_space_and_its_like_do_not_open_emphasis_and_are_shown() {
    for space in UNICODE {
        let md = format!("a *{space}b* c\n");
        let blocks = blocks(&md);
        assert_eq!(
            kinds(&blocks[0]),
            [(SpanKind::Text, md.trim_end())],
            "{space:?}"
        );
    }
}

#[test]
fn every_such_space_is_in_the_text_where_it_is_written() {
    for space in UNICODE.into_iter().chain(['\u{b}', '\u{c}', '\u{85}']) {
        let md = format!("a{space}b [^ {space}] `c{space}d` [{space}e]\n");
        let blocks = blocks(&md);
        assert_eq!(
            kinds(&blocks[0]),
            [
                (SpanKind::Text, format!("a{space}b [^ {space}] ").as_str()),
                (SpanKind::Code, format!("c{space}d").as_str()),
                (SpanKind::Text, format!(" [{space}e]").as_str()),
            ],
            "{space:?}"
        );
    }
}

#[test]
fn an_ordinary_footnote_beside_it_is_one() {
    for space in UNICODE.into_iter().chain(['\u{b}', '\u{c}']) {
        let blocks = blocks(&format!("a{space}[^k]{space}\n\n[^k]: b{space}[^k] c\n"));
        let reference = |block: &Block| {
            let mut links = block.spans.iter().filter_map(|span| span.link.as_ref());
            links.any(|link| link.kind == LinkKind::Footnote && link.target == "k")
        };
        assert!(reference(&blocks[0]), "{space:?}");
        assert!(
            matches!(&blocks[1].kind, BlockKind::Footnote { label } if label == "k"),
            "{space:?}"
        );
        assert!(reference(&blocks[1].children[0]), "{space:?}");
    }
}
