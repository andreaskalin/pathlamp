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

/// Each character shown in the code spans of `md`, but for spaces, with
/// the offset it maps to, the same at widths 1 to 5 and 80 and under both
/// kinds of glyphs.
fn code_places(md: &str) -> Vec<(String, usize)> {
    let doc = doc(md);
    let at = |width, glyphs| -> Vec<(String, usize)> {
        let layout = layout(&doc, width, &LayoutOptions::default(), glyphs);
        let start = md.find('`').unwrap();
        (0..layout.lines.len())
            .flat_map(|line| places(&layout, line))
            .filter(|&(_, offset)| offset >= start)
            .collect()
    };
    let wide = at(80, Glyphs::Unicode);
    for width in [1, 2, 3, 4, 5, 80] {
        for glyphs in [Glyphs::Unicode, Glyphs::Ascii] {
            assert_eq!(at(width, glyphs), wide, "{md:?} at {width}, {glyphs:?}");
        }
    }
    wide
}

/// The characters of `md` at `offsets`, each with its offset.
fn written(md: &str, offsets: &[usize]) -> Vec<(String, usize)> {
    offsets
        .iter()
        .map(|&at| (md[at..].chars().next().unwrap().to_string(), at))
        .collect()
}

#[test]
fn a_shown_quote_marker_right_before_the_backticks_keeps_the_blank_at_the_start() {
    // There is no blank at the end, so none is stripped.
    for (md, offsets) in [
        ("- x` a\n      >`\n", [5, 13]),
        ("- [ ] x` 日\n      >`\n", [9, 19]),
        ("> - x` a\n>       >`\n", [7, 17]),
        ("> [!NOTE]\n> - x` a\n>       >`\n", [17, 27]),
        ("[^1]\n\n[^1]: x` a\n        >`\n", [15, 25]),
        ("x` a\n\t>`\n", [3, 6]),
    ] {
        assert_eq!(code_places(md), written(md, &offsets), "{md:?}");
    }
}

#[test]
fn a_code_span_that_shows_only_a_quote_marker_maps_to_it() {
    for (md, at) in [
        ("- x`\n      > `\n", 11),
        ("- > x`\n      > `\n", 13),
        ("> > x`\n>       > `\n", 15),
        ("- x`\n      \t>`\n", 12),
    ] {
        assert_eq!(code_places(md), written(md, &[at]), "{md:?}");
    }
}

#[test]
fn a_hidden_quote_marker_before_the_backticks_is_not_the_one_shown() {
    for (md, offsets) in [
        ("> x` a>\n>`\n", vec![5, 6]),
        ("> x`  a >\n> `\n", vec![6, 8]),
        ("- > x`a\n  > `\n", vec![6]),
    ] {
        assert_eq!(code_places(md), written(md, &offsets), "{md:?}");
    }
}

/// `md` with a CRLF for each of its LFs, and where its offsets `lf` are
/// there: further by the CRs before them.
fn over_crlf(md: &str, lf: &[usize]) -> (String, Vec<usize>) {
    let offsets = lf
        .iter()
        .map(|&at| at + md[..at].matches('\n').count())
        .collect();
    (md.replace('\n', "\r\n"), offsets)
}

#[test]
fn the_places_of_quote_markers_over_lines_that_end_in_crlf() {
    // The example of the story code-span-places-crlf.
    let md = "- > x`\r\n      > `\r\n";
    assert_eq!(code_places(md), written(md, &[14]));

    // The documents of the tests above that are right over CRLF already.
    for (md, lf) in [
        ("- x` a\n      >`\n", vec![5, 13]),
        ("- [ ] x` 日\n      >`\n", vec![9, 19]),
        ("> - x` a\n>       >`\n", vec![7, 17]),
        ("> [!NOTE]\n> - x` a\n>       >`\n", vec![17, 27]),
        ("[^1]\n\n[^1]: x` a\n        >`\n", vec![15, 25]),
        ("x` a\n\t>`\n", vec![3, 6]),
        ("- x`\n      > `\n", vec![11]),
        ("- x`\n      \t>`\n", vec![12]),
        ("> x` a>\n>`\n", vec![5, 6]),
        ("> x`  a >\n> `\n", vec![6, 8]),
        ("- > x`a\n  > `\n", vec![6]),
    ] {
        let (md, offsets) = over_crlf(md, &lf);
        assert_eq!(code_places(&md), written(&md, &offsets), "{md:?}");
    }
}

#[test]
fn a_quote_marker_alone_under_two_quotes_maps_to_it_over_crlf() {
    let md = "> > x`\r\n>       > `\r\n";
    assert_eq!(code_places(md), written(md, &[16]));
}

#[test]
fn quote_markers_before_the_closing_backticks_have_their_own_places_over_crlf() {
    let md = "- [ ] > [!NOTE]\r\n      > > [!NOTE]\r\n      > > - ```\r\n      > >   code line\r\n      > >   ```\r\n";
    let wide = lay_at(md, 80);
    let shown = places(&wide, 0);
    assert_eq!(
        shown[shown.len() - 3..],
        [("e".into(), 73), (">".into(), 82), (">".into(), 84)]
    );
    let narrow = lay_at(md, 1);
    let last = narrow.lines.len() - 1;
    assert_eq!(places(&narrow, last - 1), [(">".into(), 82)]);
    assert_eq!(places(&narrow, last), [(">".into(), 84)]);
}

#[test]
fn a_shown_marker_on_the_last_of_the_lines_of_a_crlf_span_is_not_the_blank_before_it() {
    for (md, offsets) in [
        ("`\r\na\r\n\t> `", vec![3, 7]),
        ("`\r\na\r\n    > `", vec![3, 10]),
        ("> `\r\n> a\r\n>     > `", vec![7, 16]),
        ("- `\r\n  a\r\n      > `", vec![7, 16]),
    ] {
        assert_eq!(code_places(md), written(md, &offsets), "{md:?}");
    }
}

#[test]
fn a_shown_marker_of_a_crlf_span_is_not_the_hidden_marker_of_a_line_before_it() {
    // With and without a blank before the closing backticks.
    for (md, at) in [
        ("> `\r\n>     > `", 11),
        ("> `\r\n>     >\r\n>`", 11),
        (">`\r\n>     >\r\n>`", 10),
        ("> x`\r\n>     >\r\n>`", 12),
        ("> > `\r\n> >     >\r\n>`", 15),
    ] {
        assert_eq!(code_places(md), written(md, &[at]), "{md:?}");
    }
}
