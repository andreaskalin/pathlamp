//! A plain-text document is one `line` block per source line; its lines
//! follow each other with no blank lines between them.

use codeless_layout::{Glyphs, LayoutOptions, render_plain};
use codeless_model::Document;
use codeless_text::TextStore;

#[test]
fn a_text_file_is_not_double_spaced() {
    let doc = Document::from_text("a.txt", TextStore::from_bytes(b"one\ntwo\n\nfour\n"));
    let lines = render_plain(&doc, 80, &LayoutOptions::default(), Glyphs::Unicode);
    assert_eq!(lines, ["one", "two", "", "four"]);
}
