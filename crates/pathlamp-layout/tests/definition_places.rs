//! Text under a link reference definition, with no blank line between, is
//! drawn with its links, and each cell maps to its own source (release 2,
//! places-after-definition).

mod common;

use common::{doc, lay, text};
use pathlamp_layout::Cell;

#[test]
fn text_under_a_definition_maps_to_its_own_source() {
    let md = "[z]: /z\nb *c* [z] d\n";
    let layout = lay(&doc(md));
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
    let at = |c| Some(md.rfind(c).unwrap());
    assert_eq!(sources, [at('b'), at('c'), Some(15), at('d')]);
}
