//! A backslash that is itself escaped does not escape the pipe after it:
//! comrak leaves `\\|` in a cell as it is, so the places after it are right
//! (release 2, inline-places-parser).

use pathlamp_markdown::parse;
use pathlamp_model::Span;
use pathlamp_text::TextStore;

/// The sources of the spans of the one cell of `| {cell} |`.
fn sources(cell: &str) -> Vec<String> {
    let md = format!("| h |\n|---|\n| {cell} |\n");
    let doc = parse("t.md", TextStore::from_bytes(md.as_bytes()));
    let source = |s: &Span| md[s.source.start.offset..s.source.end.offset].to_string();
    doc.blocks[0].rows[1][0].iter().map(source).collect()
}

#[test]
fn emphasis_after_an_escaped_backslash_and_a_pipe() {
    assert_eq!(sources(r"\\| *b* c"), [r"\\| ", "*b*", " c"]);
    assert_eq!(sources(r"\\| é *b* c"), [r"\\| é ", "*b*", " c"]);
}

#[test]
fn emphasis_after_an_escaped_backslash_and_an_escaped_pipe() {
    assert_eq!(sources(r"\\\| é *b* c"), [r"\\\| é ", "*b*", " c"]);
}
