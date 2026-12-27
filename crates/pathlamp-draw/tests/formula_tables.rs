//! Where the parts of a table stand, and how large they are (markdown 6,
//! formula-svg). Seen on rules, which are as large as they are written.

#![cfg(feature = "pictures")]

mod formula_common;

use formula_common::{
    draw,
    svg::{Bounds, ROUNDING},
};

fn rules(tex: &str) -> Vec<Bounds> {
    let drawn = draw(tex);
    let rects = drawn.shapes.iter().filter(|shape| shape.kind == "rect");
    rects.map(|shape| shape.bounds()).collect()
}

#[track_caller]
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < ROUNDING, "{a} is not {b}");
}

#[test]
fn the_columns_of_eqnarray_stand_right_centre_and_left() {
    for name in ["eqnarray", "eqnarray*"] {
        let row = |width: &str| vec![format!(r"\rule{{{width}}}{{1em}}"); 3].join("&");
        let (short, long) = (row("1em"), row("3em"));
        let found = rules(&format!(r"\begin{{{name}}}{short}\\{long}\end{{{name}}}"));
        let [a, b, c, d, e, f] = found[..] else {
            panic!("{found:?}");
        };
        near(a.right, d.right);
        near(b.middle().0, e.middle().0);
        near(c.left, f.left);
        assert!(d.right < e.left && e.right < f.left, "{found:?}");
    }
}

/// As in a formula on a line of its own.
#[test]
fn a_fraction_in_eqnarray_is_as_large_as_in_a_formula() {
    let fraction = r"\frac{\rule{1em}{1em}}{x}";
    let wide = |rules: Vec<Bounds>| {
        let wide: Vec<f64> = rules.iter().map(|r| r.right - r.left).collect();
        wide.into_iter().fold(0.0, f64::max)
    };
    let alone = wide(rules(fraction));
    let table =
        format!(r"\begin{{eqnarray}}{fraction}&=&{fraction}\\&=&{fraction}\end{{eqnarray}}");
    near(wide(rules(&table)), alone);
}

#[test]
fn a_length_after_a_row_moves_the_next_one_down() {
    let apart = |length: &str| {
        let rule = r"\rule{1em}{1em}";
        let found = rules(&format!(
            r"\begin{{matrix}}{rule}\\{length}{rule}\end{{matrix}}"
        ));
        found[1].bottom - found[0].bottom
    };
    near(apart(""), 1.36);
    near(apart("[1em]"), 2.36);
    near(apart("[-1em]"), 1.36);
}
