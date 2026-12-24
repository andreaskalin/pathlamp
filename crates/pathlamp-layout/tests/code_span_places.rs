//! The places of a code span over several lines whose last line shows
//! quote markers of its own before the closing backticks (release 2,
//! narrow-quoted-code-cell).
//!
//! After the box of a task a `>` opens no quote: all of these documents
//! are one paragraph, the lines after the first are indented too deep to
//! open anything, and the fences are the backticks of a code span.

mod common;

use common::{cells, doc, text};
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, layout};

fn lay_at(md: &str, width: usize) -> Layout {
    layout(&doc(md), width, &LayoutOptions::default(), Glyphs::Unicode)
}

/// Each character shown on line `line`, but for spaces, with the offset
/// it maps to; without the item's marker and box, which have none.
fn places(layout: &Layout, line: usize) -> Vec<(String, usize)> {
    cells(&layout.lines[line])
        .into_iter()
        .filter(|(_, shown)| shown != " ")
        .filter_map(|(col, shown)| Some((shown, layout.map.to_source(Cell { line, col })?)))
        .collect()
}

#[test]
fn quote_markers_shown_before_the_closing_backticks_have_their_own_places() {
    let md = "- [ ] > [!NOTE]\n      > > [!NOTE]\n      > > - ```\n      > >   code line\n      > >   ```\n";
    // The two markers of the last line.
    assert_eq!((&md[78..79], &md[80..81]), (">", ">"));

    let wide = lay_at(md, 80);
    assert_eq!(
        text(&wide.lines[0]),
        "• ☐ > [!NOTE] > > [!NOTE] > > - > >   code line > >  "
    );
    let shown = places(&wide, 0);
    assert_eq!(
        shown[shown.len() - 3..],
        [("e".into(), 70), (">".into(), 78), (">".into(), 80)]
    );

    // A line each at width 1, and the offsets lead back to them.
    let narrow = lay_at(md, 1);
    let last = narrow.lines.len() - 1;
    assert_eq!(places(&narrow, last - 1), [(">".into(), 78)]);
    assert_eq!(places(&narrow, last), [(">".into(), 80)]);
    assert_eq!(narrow.map.to_cell(78).unwrap().line, last - 1);
    assert_eq!(narrow.map.to_cell(80).unwrap().line, last);
}
