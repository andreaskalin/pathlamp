//! Front matter after a byte order mark is what it is without (release 2,
//! front-matter-after-bom). Every place counts the mark's three bytes.

use pathlamp_markdown::parse;
use pathlamp_model::{Block, Document, Span};
use pathlamp_text::{Range, TextStore};

const MARK: &str = "\u{feff}";

fn parse_str(s: &str) -> Document {
    let doc = parse("t.md", TextStore::from_bytes(s.as_bytes()));
    assert!(!doc.parse_failed, "{s:?}");
    doc
}

/// The bytes, lines and columns of `range`, the bytes counted from `from`.
/// The mark is a character of the first line, so a column there is counted
/// from after it too.
fn place(range: Range, from: usize) -> String {
    let at = |p: pathlamp_text::Pos| {
        let col = p.col - usize::from(from > 0 && p.line == 1);
        format!("{}({}:{col})", p.offset - from, p.line)
    };
    format!("{}-{}", at(range.start), at(range.end))
}

/// The front matter, and every block and span with its place.
fn shape(doc: &Document, from: usize) -> Vec<String> {
    fn spans(list: &[Span], from: usize, out: &mut Vec<String>) {
        for s in list {
            let link = s.link.as_ref().map(|l| (l.kind, &l.target));
            let at = place(s.source, from);
            out.push(format!("{:?} {at} {:?} {link:?}", s.kind, s.text));
            spans(&s.children, from, out);
        }
    }
    fn blocks(list: &[Block], from: usize, out: &mut Vec<String>) {
        for b in list {
            out.push(format!("{:?} {}", b.kind, place(b.source, from)));
            spans(&b.spans, from, out);
            for cell in b.rows.iter().flatten() {
                out.push("cell".to_string());
                spans(cell, from, out);
            }
            blocks(&b.children, from, out);
        }
    }
    let matter = doc.front_matter.map(|r| place(r, from));
    let mut out = vec![format!("front matter {matter:?}")];
    blocks(&doc.blocks, from, &mut out);
    out
}

const DOCUMENTS: &[&str] = &[
    "---\na: 1\n---\n",
    "---\na: 1\n---",
    "---\n---\n# h *b*\n",
    "---\ntitle: '[x](y) é'\n\n# no heading\n---\n\npara [l](u)\n\n\
     | a |\n|---|\n| *b* |\n",
    "---\na: 1\n---\n[z]: /z\n*b* [z]\n",
];

#[test]
fn front_matter_after_a_byte_order_mark_is_left_out() {
    for md in DOCUMENTS {
        for end in ["\n", "\r\n"] {
            let md = md.replace('\n', end);
            let marked = parse_str(&format!("{MARK}{md}"));
            assert!(marked.front_matter.is_some(), "{md:?}");
            let expected = shape(&parse_str(&md), 0);
            assert_eq!(shape(&marked, MARK.len()), expected, "{md:?}");
        }
    }
}

#[test]
fn the_front_matter_starts_after_the_mark() {
    let md = "\u{feff}---\r\na: 1\r\n---\r\n# h\r\n";
    let range = parse_str(md).front_matter.expect("front matter");
    assert_eq!(
        &md[range.start.offset..range.end.offset],
        "---\r\na: 1\r\n---"
    );
    // The mark is the first character of the line.
    assert_eq!((range.start.offset, range.start.col), (3, 2));
}
