//! Release 2, front-matter-after-bom: a file with a byte order mark is drawn
//! as one without, its front matter left out.

mod common;

use common::{doc, lay, text, texts};
use pathlamp_layout::Cell;

#[test]
fn a_file_with_a_byte_order_mark_does_not_show_its_front_matter() {
    let md = "---\na: 1\n---\n\nbody\n";
    let marked = format!("\u{feff}{md}");
    let layout = lay(&doc(&marked));
    assert_eq!(texts(&layout), texts(&lay(&doc(md))));
    let line = layout
        .lines
        .iter()
        .position(|l| text(l) == "body")
        .expect("the body");
    let source = layout.map.to_source(Cell { line, col: 0 });
    assert_eq!(source, marked.find("body"));
}
