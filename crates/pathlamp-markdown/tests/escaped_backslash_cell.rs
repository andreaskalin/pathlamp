//! What follows a `\\|` in a cell has its own source: the pipe belongs to the
//! cell, and no backslash is taken out before it, as one is of a `\|`
//! (release 2, inline-places-parser). See also `pipe_after_backslashes.rs`.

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
