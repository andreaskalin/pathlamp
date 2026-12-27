//! The colours that a formula names, as they are painted (markdown 6,
//! formula-bitmaps): one that nobody knows is the ink, never black, and never
//! nothing.

#![cfg(feature = "pictures")]

mod bitmap_common;
mod formula_common;

use bitmap_common::{INK, WIDE, bitmap, covered, pixels};
use formula_common::draw;

const CELL: (u16, u16) = (20, 40);

/// The name of no colour of CSS, a mix with one, and those that paint nothing.
const UNKNOWN: [&str; 13] = [
    "NavyBlue",
    "foo",
    "NavyBlue!50",
    "red!50!NavyBlue",
    "NavyBlue!50!red",
    "navy!50",
    "none",
    "None",
    "transparent",
    "transparent!50",
    "inherit",
    "currentColor",
    "rebeccapurple",
];

#[test]
fn a_colour_that_nobody_knows_is_the_ink() {
    for colour in UNKNOWN {
        for (tex, plain) in [
            (format!(r"\color{{{colour}}}x + y"), "x + y"),
            (format!(r"\textcolor{{{colour}}}{{x}}"), "x"),
            (format!(r"\color[named]{{{colour}}}x"), "x"),
            (
                format!(r"\text{{a\textcolor{{{colour}}}{{b}}}}"),
                r"\text{ab}",
            ),
            (
                format!(r"\textcolor{{{colour}}}{{\cancel{{x}}}}"),
                r"\cancel{x}",
            ),
            (format!(r"\cancel{{\color{{{colour}}}x}}"), r"\cancel{x}"),
            (
                format!(r"\textcolor{{{colour}}}{{\boxed{{x}}}}"),
                r"\boxed{x}",
            ),
        ] {
            let paints = draw(&tex).shapes.into_iter().map(|shape| shape.paint);
            for paint in paints {
                assert_eq!(paint, "currentColor", "{tex}");
            }
            let same = bitmap(&tex, CELL, WIDE) == bitmap(plain, CELL, WIDE);
            assert!(same, "{tex} is not {plain}");
        }
    }
}

/// Also where it stands in another colour.
#[test]
fn a_colour_that_nobody_knows_is_the_ink_within_another() {
    let square = r"\rule{1em}{1em}";
    for colour in UNKNOWN {
        for tex in [
            format!(r"\textcolor{{red}}{{{square}\textcolor{{{colour}}}{{{square}}}}}"),
            format!(r"\color{{red}}{square}\color{{{colour}}}{square}"),
        ] {
            let found = pixels(&tex, CELL, WIDE).pixels;
            let count = |colour: [u8; 4]| found.iter().filter(|p| **p == colour).count();
            let (red, ink) = (count([255, 0, 0, 255]), count(ink()));
            assert!(red > 1000 && red.abs_diff(ink) < 100, "{red}, {ink}: {tex}");
        }
    }
}

fn ink() -> [u8; 4] {
    [INK.red, INK.green, INK.blue, 255]
}

/// Its letters are the ink, so a ground of it would hide them.
#[test]
fn a_box_of_a_colour_that_nobody_knows_has_no_ground() {
    let letter = covered(&pixels(r"\text{x}", CELL, WIDE));
    for colour in UNKNOWN {
        let found = pixels(&format!(r"\colorbox{{{colour}}}{{x}}"), CELL, WIDE);
        let painted = covered(&found);
        assert!(
            (painted / letter - 1.0).abs() < 0.05,
            "{painted}, not {letter}: {colour}"
        );
        assert!(found.pixels.contains(&ink()), "{colour}");
    }
}

#[test]
fn a_framed_box_keeps_of_its_two_colours_the_one_that_is_known() {
    let colours = |tex: &str| {
        let found = pixels(tex, CELL, WIDE).pixels.into_iter();
        let mut found: Vec<_> = found.filter(|p| p[3] == 255).collect();
        found.sort_unstable();
        found.dedup();
        found
    };
    let (red, yellow) = ([255, 0, 0, 255], [255, 255, 0, 255]);
    for colour in UNKNOWN {
        let framed = colours(&format!(r"\fcolorbox{{red}}{{{colour}}}{{x}}"));
        assert!(framed.contains(&red) && framed.contains(&ink()), "{colour}");
        assert_eq!(framed.len(), 2, "no ground: {framed:?} {colour}");
        let grounded = colours(&format!(r"\fcolorbox{{{colour}}}{{yellow}}{{x}}"));
        assert!(grounded.contains(&yellow) && grounded.contains(&ink()));
        assert!(!grounded.contains(&[0, 0, 0, 255]), "{colour}");
    }
}

#[test]
fn a_colour_that_is_known_is_painted() {
    for (colour, [red, green, blue]) in [
        ("red", [255, 0, 0]),
        ("RoyalBlue", [65, 105, 225]),
        ("ROYALBLUE", [65, 105, 225]),
        ("lightgoldenrodyellow", [250, 250, 210]),
        ("black", [0, 0, 0]),
        ("red!50", [255, 128, 128]),
        ("red!50!blue", [128, 0, 128]),
        ("#f00", [255, 0, 0]),
        ("own", [18, 52, 86]),
        // As the formula has it, not as CSS has.
        ("navy", [1, 2, 3]),
    ] {
        let defined = r"\definecolor{own}{HTML}{123456}\definecolor{navy}{RGB}{1,2,3}";
        for tex in [
            format!(r"{defined}\color{{{colour}}}\rule{{1em}}{{1em}}"),
            format!(r"{defined}\textcolor{{{colour}}}{{\rule{{1em}}{{1em}}}}"),
            format!(r"{defined}\colorbox{{{colour}}}{{\hspace{{1em}}}}x"),
        ] {
            let found = pixels(&tex, CELL, WIDE).pixels;
            let same = found.iter().filter(|p| **p == [red, green, blue, 255]);
            assert!(same.count() > 200, "{tex}");
        }
    }
}
