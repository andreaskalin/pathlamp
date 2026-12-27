//! Without the feature `pictures` no formula is drawn, and none is looked at
//! (markdown 6, formula-svg).

#![cfg(not(feature = "pictures"))]

use pathlamp_draw::{NotDrawn, formula_svg};

#[test]
fn every_formula_is_unsupported() {
    let long = "x".repeat(100_000);
    for tex in ["x", r"\frac{a}{b}", "", r"\nosuch", "{", "<math", &long] {
        for block in [true, false] {
            assert_eq!(formula_svg(tex, block), Err(NotDrawn::Unsupported));
        }
    }
}
