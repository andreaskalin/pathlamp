//! A table's units agree with the line they are on, whichever width the
//! reader gives East Asian Ambiguous characters. The borders a table
//! adds (`│ ─ ┼`) are Ambiguous themselves, so they must be measured
//! with the layout's width options like the rest of the line.

mod common;

use codeless_layout::{Glyphs, Layout, LayoutOptions, layout, line_width};
use codeless_text::{AmbiguousWidth, grapheme_width, graphemes};
use common::{doc, text};
use proptest::prelude::*;

fn options(ambiguous_wide: bool) -> LayoutOptions {
    let mut options = LayoutOptions::default();
    if ambiguous_wide {
        options.width.ambiguous = AmbiguousWidth::Wide;
    }
    options
}

fn lay(md: &str, ambiguous_wide: bool) -> Layout {
    layout(&doc(md), 400, &options(ambiguous_wide), Glyphs::Unicode)
}

/// Every line's units sit where the line's text puts the same grapheme,
/// measured with the layout's options; they do not overlap, and none
/// reaches past the line's width.
fn units_cover_lines(md: &str, l: &Layout, options: &LayoutOptions) -> Result<(), TestCaseError> {
    for (i, line) in l.lines.iter().enumerate() {
        let shown = text(line);
        let mut starts = Vec::new();
        let mut col = 0;
        for g in graphemes(&shown) {
            starts.push((col, g));
            col += grapheme_width(g, options.width);
        }
        prop_assert_eq!(col, line_width(line, options), "line {}: {:?}", i, shown);
        let mut end = 0;
        for u in l.map.units(i) {
            prop_assert!(u.col >= end, "line {i}: overlap at {}: {shown:?}", u.col);
            end = u.col + u.width;
            prop_assert!(end <= col, "line {i}: past the end: {shown:?}");
            let at = starts.iter().find(|(c, _)| *c == u.col);
            let source = graphemes(&md[u.offset..]).next();
            prop_assert_eq!(
                at.map(|(_, g)| *g),
                source,
                "line {}: unit at {} is not on a grapheme start: {:?}",
                i,
                u.col,
                shown
            );
            prop_assert_eq!(
                grapheme_width(source.unwrap_or(""), options.width),
                u.width,
                "line {}: width of the unit at {}: {:?}",
                i,
                u.col,
                shown
            );
        }
    }
    Ok(())
}

#[test]
fn a_two_by_two_table_with_ambiguous_wide_has_its_units_on_the_text() {
    let md = "| a | b |\n|---|---|\n| c | d |";
    let l = lay(md, true);
    let opts = options(true);
    // The borders are two cells wide: "│" stands between "a" and "b".
    let b = md.find('b').unwrap();
    let unit = l
        .map
        .units(0)
        .find(|u| u.offset == b)
        .expect("a unit for b");
    let shown = text(&l.lines[0]);
    let before: String = shown.split('b').next().unwrap().to_string();
    assert_eq!(
        unit.col,
        codeless_text::width_of(&before, opts.width),
        "{shown:?}"
    );
    units_cover_lines(md, &l, &opts).unwrap();
}

fn cell() -> impl Strategy<Value = String> {
    "[a-z±°·]{1,6}( [a-z±°·]{1,6}){0,2}"
}

fn table() -> impl Strategy<Value = String> {
    (1usize..5).prop_flat_map(|cols| {
        prop::collection::vec(prop::collection::vec(cell(), cols), 1..5).prop_map(|rows| {
            let line = |r: &Vec<String>| format!("| {} |", r.join(" | "));
            let mut out = vec![line(&rows[0])];
            out.push(format!("|{}", "---|".repeat(rows[0].len())));
            out.extend(rows[1..].iter().map(line));
            out.join("\n")
        })
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// With ambiguous characters wide, a table's units cover each line as
    /// `line_width` measures it.
    #[test]
    fn units_cover_the_line_with_ambiguous_wide(md in table()) {
        let l = lay(&md, true);
        units_cover_lines(&md, &l, &options(true))?;
    }

    /// With them narrow, the same holds; nothing changes.
    #[test]
    fn units_cover_the_line_with_ambiguous_narrow(md in table()) {
        let l = lay(&md, false);
        units_cover_lines(&md, &l, &options(false))?;
    }
}
