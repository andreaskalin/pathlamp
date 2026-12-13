//! A tab that starts a row of a wrapped source line, with less room on
//! the row than the tab is wide, is split over rows as a code line's
//! tab is: no row is wider than the width, and only the first piece
//! maps to the source (release 2, wrap-long-lines).

use pathlamp_layout::{Glyphs, LayoutOptions, layout, line_width};
use pathlamp_model::Document;
use pathlamp_text::TextStore;

#[test]
fn a_tab_wider_than_the_width_is_split_over_rows() {
    let d = Document::from_text("t.txt", TextStore::from_bytes(b"\tx\n"));
    let options = LayoutOptions {
        tab_width: 8,
        ..LayoutOptions::default()
    };
    let l = layout(&d, 3, &options, Glyphs::Unicode);
    let texts: Vec<String> = l
        .lines
        .iter()
        .map(|line| line.runs.iter().map(|r| r.text.as_str()).collect())
        .collect();
    assert_eq!(texts, ["   ", "   ", "  x"]);
    for line in &l.lines {
        assert!(line_width(line, &options) <= 3);
    }
    let mapped: Vec<usize> = (0..l.lines.len()).map(|i| l.map.units(i).count()).collect();
    assert_eq!(mapped, [1, 0, 1], "the tab maps on its first row only");
    assert_eq!(l.lines[0].source.start.offset, 0);
    assert_eq!(l.lines.last().unwrap().source.end.offset, 2);
}
