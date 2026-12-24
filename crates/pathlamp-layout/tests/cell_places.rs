//! Release 2, cells-without-leading-pipe: a row that starts elsewhere than
//! the header is drawn rendered, and each cell maps to its own source.

mod common;

use common::{doc, lay, text, texts};
use pathlamp_layout::Cell;

#[test]
fn a_row_without_the_space_after_the_quote_marker_is_drawn_like_any_other() {
    let even = "> h | i\n> --|--\n> k *l* | [m](u)\n";
    let md = "> h | i\n> --|--\n>k *l* | [m](u)\n";
    let layout = lay(&doc(md));
    assert_eq!(texts(&layout), texts(&lay(&doc(even))));
    let line = layout.lines.len() - 1;
    let drawn = text(&layout.lines[line]);
    for letter in "klm".chars() {
        let col = drawn.chars().position(|c| c == letter).unwrap();
        let source = layout.map.to_source(Cell { line, col });
        assert_eq!(source, md.find(letter), "{letter} in {drawn:?}");
    }
}
