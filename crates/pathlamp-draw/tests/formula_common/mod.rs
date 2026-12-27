//! What the tests of formulas share: a formula set and read.

#![allow(dead_code)]

#[path = "../../../../test-support/svg.rs"]
pub mod svg;

use pathlamp_draw::{FormulaSvg, NotDrawn, formula_svg};
use svg::Drawn;

/// What `set` paints, in em from the left end of its baseline, y pointing
/// down; or what is wrong with it.
pub fn painted(set: &FormulaSvg) -> Result<Drawn, String> {
    svg::formula(&set.svg, set.width, set.height, set.depth)
}

/// What the displayed formula `tex` paints.
pub fn draw(tex: &str) -> Drawn {
    draw_as(tex, true)
}

pub fn draw_as(tex: &str, block: bool) -> Drawn {
    let set = formula_svg(tex, block).unwrap_or_else(|why| panic!("{why:?}: {tex}"));
    painted(&set).unwrap_or_else(|wrong| panic!("{wrong}: {tex}\n{}", set.svg))
}

pub fn why_not(tex: &str) -> Option<NotDrawn> {
    formula_svg(tex, true).err()
}

/// Whether two drawings have the same shapes in the same places.
pub fn same(a: &Drawn, b: &Drawn) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() < svg::ROUNDING;
    a.shapes.len() == b.shapes.len()
        && a.shapes.iter().zip(&b.shapes).all(|(a, b)| {
            let points = a.points.iter().zip(&b.points);
            a.points.len() == b.points.len()
                && points
                    .into_iter()
                    .all(|(a, b)| near(a.0, b.0) && near(a.1, b.1))
        })
}
