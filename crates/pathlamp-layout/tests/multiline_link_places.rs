//! Text after a link written over two lines is drawn with its links, and
//! each cell maps to its own source (release 2,
//! places-after-multiline-link).

mod common;

use common::{doc, lay, text};
use pathlamp_layout::Cell;

#[test]
fn text_after_a_link_over_two_lines_maps_to_its_own_source() {
    for md in [
        "[a](\nu) *c* [z](v) d\n",
        "> [a](\r\n> u) *c* [z](v\r\n> ) d\r\n",
    ] {
        let layout = lay(&doc(md));
        let row = &layout.lines[0];
        let drawn = text(row);
        let drawn = &drawn[drawn.find('a').unwrap()..];
        assert_eq!(drawn, "a c z d", "{md:?}");
        let linked: Vec<_> = row
            .runs
            .iter()
            .filter(|r| r.link.is_some())
            .map(|r| r.text.as_str())
            .collect();
        assert_eq!(linked, ["a", "z"], "{md:?}");
        let first = text(row).chars().position(|c| c == 'a').unwrap();
        let sources: Vec<_> = [0, 2, 4, 6]
            .iter()
            .map(|&col| {
                let col = first + col;
                layout.map.to_source(Cell { line: 0, col })
            })
            .collect();
        let at = |c| md.find(c);
        assert_eq!(sources, [at('a'), at('c'), at('z'), at('d')], "{md:?}");
    }
}
