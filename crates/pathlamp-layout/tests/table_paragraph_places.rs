//! A paragraph right above a table in a file with CRLF is drawn as with
//! LF, and each cell maps to its own source (release 2,
//! places-above-crlf-table).

mod common;

use common::{doc, lay, text, texts};
use pathlamp_layout::Cell;

#[test]
fn a_crlf_paragraph_above_a_table_maps_to_its_own_source() {
    let lf = "b *c* [z](u) d\n| a |\n|---|\n| e |\n";
    let md = lf.replace('\n', "\r\n");
    let layout = lay(&doc(&md));
    assert_eq!(texts(&layout), texts(&lay(&doc(lf))));
    let row = &layout.lines[0];
    assert_eq!(text(row), "b c z d");
    let linked: Vec<_> = row
        .runs
        .iter()
        .filter(|r| r.link.is_some())
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(linked, ["z"]);
    let sources: Vec<_> = [0, 2, 4, 6]
        .iter()
        .map(|&col| layout.map.to_source(Cell { line: 0, col }))
        .collect();
    let at = |c| md.find(c);
    assert_eq!(sources, [at('b'), at('c'), at('z'), at('d')]);
}
