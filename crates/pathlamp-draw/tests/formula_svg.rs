//! The SVG of a formula (markdown 6, formula-svg): outlines and nothing else,
//! the right way up, in the size it says.

#![cfg(feature = "pictures")]

mod formula_common;

use formula_common::{draw, draw_as, painted, same};
use pathlamp_draw::formula_svg;

/// One of each kind the story names, and how many letters, signs and lines
/// it has at least.
const FORMULAS: [(&str, usize); 14] = [
    (r"\frac{a+b}{c}", 5),
    (r"\sqrt{x}+\sqrt[3]{y}", 8),
    (r"\begin{pmatrix}a&b\\c&d\end{pmatrix}", 6),
    (r"\begin{aligned}a&=b+c\\d&=e\end{aligned}", 8),
    ("\\begin{align}\na &= b + c \\\\\nd &= e\n\\end{align}", 8),
    (r"\sum_{i=1}^{n} i^2 = \int_0^1 f(x)\,dx", 17),
    (
        r"|x| = \begin{cases}x & x \ge 0\\-x & \text{otherwise}\end{cases}",
        19,
    ),
    (r"\ce{2H2 + O2 -> 2H2O}", 11),
    (r"\ce{SO4^2-}", 5),
    (r"\cancel{x} + \boxed{y}", 5),
    (r"\textcircled{a}", 2),
    (r"\left(\frac{\alpha}{\beta}\right)^{\gamma}", 6),
    (
        r"\overbrace{a+\cdots+z}^{26} \xrightarrow{f} \widehat{abc}",
        14,
    ),
    (r"\mathbb{R} \subset \mathcal{C} \ne \mathfrak{g}", 5),
];

#[test]
fn a_formula_is_an_svg_of_outlines_and_nothing_else() {
    for (tex, least) in FORMULAS {
        for block in [true, false] {
            // `draw_as` reads it as XML and refuses every other element,
            // attribute, reference, address and text.
            let shapes = draw_as(tex, block).shapes;
            assert!(shapes.len() >= least, "{} shapes: {tex}", shapes.len());
            for shape in &shapes {
                assert_eq!(shape.paint, "currentColor", "{tex}");
            }
        }
    }
}

#[test]
fn each_letter_sign_and_line_is_painted_once() {
    for (tex, count) in [
        ("x", 1),
        ("a+b", 3),
        ("x x x", 3),
        (r"\frac{a}{b}", 3),
        (r"\cancel{x}", 2),
        (r"\textcircled{a}", 2),
        (r"\rule{1em}{1em}", 1),
    ] {
        assert_eq!(draw(tex).shapes.len(), count, "{tex}");
    }
}

/// `y` points down in an SVG and up in a font.
#[test]
fn a_formula_stands_the_right_way_up() {
    let middles = |tex: &str| -> Vec<(f64, f64)> {
        let shapes = draw(tex).shapes;
        shapes.iter().map(|s| s.bounds().middle()).collect()
    };
    let power = middles("x^2");
    assert!(power[1].1 < power[0].1 && power[1].0 > power[0].0);
    let index = middles("x_2");
    assert!(index[1].1 > index[0].1 && index[1].0 > index[0].0);

    let fraction = draw(r"\frac{x}{y}").shapes;
    let bar = fraction
        .iter()
        .find(|s| s.points.len() == 4 || s.kind == "line");
    let bar = bar.expect("a fraction has a line").bounds();
    let rest: Vec<_> = fraction.iter().map(|s| s.bounds()).collect();
    assert_eq!(rest.iter().filter(|b| b.bottom < bar.top).count(), 1);
    assert_eq!(rest.iter().filter(|b| b.top > bar.bottom).count(), 1);

    // An `L` has its foot at the bottom, and to the right.
    let l = draw(r"\mathrm{L}").shapes.remove(0);
    let b = l.bounds();
    let right = l.points.iter().filter(|p| p.0 > b.right - 0.01);
    let highest = right.map(|p| p.1).fold(f64::MAX, f64::min);
    assert!(highest > b.middle().1, "{highest} in {b:?}");
}

#[test]
fn turned_mirrored_and_scaled_boxes_are_so() {
    let turned = draw(r"\rotatebox{90}{xl}").shapes;
    let [x, l] = [0, 1].map(|i| turned[i].bounds());
    assert!(l.bottom <= x.top + 0.1, "{l:?} is not above {x:?}");
    assert!(l.right - l.left > l.bottom - l.top, "{l:?} stands");

    let mirrored = draw(r"\reflectbox{xl}").shapes;
    let [x, l] = [0, 1].map(|i| mirrored[i].bounds());
    assert!(l.right <= x.left + 0.1, "{l:?} is not left of {x:?}");

    let height = |tex: &str| {
        let b = draw(tex).shapes[0].bounds();
        b.bottom - b.top
    };
    let times = height(r"\scalebox{3}{x}") / height(r"\scalebox{1}{x}");
    assert!((times - 3.0).abs() < 0.05, "{times}");
}

/// The part below the baseline is `depth`, and is part of `height`. The
/// baseline is in the picture, also when all that is painted is above it or
/// below it: no part is less than none.
#[test]
fn the_size_is_in_em_with_the_depth_in_the_height() {
    for (tex, width, height, depth) in [
        (r"\rule{1em}{1em}", 1.0, 1.0, 0.0),
        (r"\rule{2em}{3em}", 2.0, 3.0, 0.0),
        (r"\rule[-0.5em]{4em}{2em}", 4.0, 2.0, 0.5),
        (r"\rule{1em}{1em}\rule[-1em]{1em}{1em}", 2.0, 2.0, 1.0),
        (r"\rule[1em]{1em}{1em}", 1.0, 2.0, 0.0),
        (r"\rule[-2em]{1em}{1em}", 1.0, 2.0, 2.0),
        (r"\rule{1em}{1em}\hspace{2em}\rule{1em}{1em}", 4.0, 1.0, 0.0),
    ] {
        for block in [true, false] {
            let set = formula_svg(tex, block).unwrap_or_else(|why| panic!("{why:?}: {tex}"));
            for (found, right) in [(set.width, width), (set.height, height), (set.depth, depth)] {
                assert!((found - right).abs() < 0.01, "{found}, not {right}: {tex}");
            }
            painted(&set).unwrap();
        }
    }
    // A line that the library sets above the baseline, with a depth below zero.
    draw(r"\begin{array}{c|c}\hline\end{array}");
}

/// A sum has its limits above and below it only when it is displayed.
#[test]
fn a_formula_in_a_line_is_set_as_one() {
    let tex = r"\sum_{i=1}^{n} \frac{i}{2}";
    let [block, line] = [true, false].map(|block| formula_svg(tex, block).unwrap());
    assert!(block.height > line.height * 1.3, "{block:?} {line:?}");
}

#[test]
fn a_formula_is_the_same_each_time_and_knows_no_other() {
    let tex = r"\newcommand{\half}{\frac{1}{2}}\half + \half";
    let first = formula_svg(tex, true).unwrap();
    assert_eq!(formula_svg(tex, true).unwrap(), first);
    // A macro of one formula is not carried to the next.
    assert!(formula_svg(r"\half", true).is_err());
    assert!(same(&draw("\n  x\n+ y  \n"), &draw("x+y")));
}
