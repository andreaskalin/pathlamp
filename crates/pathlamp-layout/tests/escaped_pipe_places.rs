//! Release 2, escaped-pipe-above-table: in a paragraph right above a table
//! each cell maps to its own source after `\|` too, and a code span over
//! two lines is drawn the same with CRLF as with LF.

mod common;

use common::{doc, lay, text};
use pathlamp_layout::Cell;

#[test]
fn text_after_escaped_pipes_above_a_table_maps_to_its_own_source() {
    let md = "a \\| b \\| c \\| d *e* [f](u) g\n| t |\n|---|\n";
    let layout = lay(&doc(md));
    let drawn = text(&layout.lines[0]);
    assert_eq!(drawn, "a | b | c | d e f g");
    for letter in "abcdefg".chars() {
        let col = drawn.find(letter).unwrap();
        let source = layout.map.to_source(Cell { line: 0, col });
        assert_eq!(source, md.find(letter), "{letter}");
    }
}

#[test]
fn a_code_span_over_two_lines_is_drawn_the_same_with_crlf() {
    let drawn = |md: &str| text(&lay(&doc(md)).lines[0]);
    assert_eq!(drawn("x `\nb\n` y\n"), "x b y");
    assert_eq!(drawn("x `\r\nb\r\n` y\r\n"), "x b y");
}
