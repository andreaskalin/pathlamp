//! Where the ink is in the cells of a formula's bitmap (markdown 6,
//! formula-bitmaps).

#![cfg(feature = "pictures")]

mod bitmap_common;

use bitmap_common::{WIDE, pixels};

/// A rule is ink from edge to edge; what is left of its cells is shared.
#[test]
fn a_formula_is_in_the_middle_of_its_cells_both_ways() {
    let mut most = (0, 0);
    for cell in [(9, 17), (20, 40), (31, 60)] {
        for (wide, high) in [(1.1, 1.3), (2.3, 1.2), (3.0, 2.6), (0.4, 0.5)] {
            let tex = format!(r"\rule{{{wide}em}}{{{high}em}}");
            let found = pixels(&tex, cell, WIDE);
            let ink = found.extent(|[.., opaque]| opaque > 0).unwrap();
            let is_ink = |x, y| found.at(x, y)[3] > 0;
            let row = (0..found.height).find(|y| (0..found.width).any(|x| is_ink(x, *y)));
            let col = (0..found.width).find(|x| (0..found.height).any(|y| is_ink(*x, y)));
            let (left, top) = (col.unwrap(), row.unwrap());
            let right = found.width - left - ink.width();
            let bottom = found.height - top - ink.height();
            // A part of a pixel is on one side.
            assert!(
                left.abs_diff(right) <= 2,
                "{left}, {right}: {tex} in {cell:?}"
            );
            assert!(
                top.abs_diff(bottom) <= 2,
                "{top}, {bottom}: {tex} in {cell:?}"
            );
            most = (most.0.max(left), most.1.max(top));
        }
    }
    assert!(most.0 > 5 && most.1 > 5, "the premise: {most:?}");
}
