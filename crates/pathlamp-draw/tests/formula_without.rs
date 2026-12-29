//! Without the feature `pictures` no formula is drawn and no image decoded,
//! and none is looked at (markdown 6, formula-svg, formula-bitmaps and
//! image-bitmap).

#![cfg(not(feature = "pictures"))]

use pathlamp_draw::{
    CellPixels, FormulaSvg, Ink, NotDrawn, PictureLook, formula_bitmap, formula_line_bitmap,
    formula_svg, image_bitmap, is_drawing,
};

#[test]
fn every_formula_is_unsupported() {
    let long = "x".repeat(100_000);
    for tex in ["x", r"\frac{a}{b}", "", r"\nosuch", "{", "<math", &long] {
        for block in [true, false] {
            assert_eq!(formula_svg(tex, block), Err(NotDrawn::Unsupported));
        }
    }
}

#[test]
fn no_bitmap_is_made() {
    let set = FormulaSvg {
        svg: "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\"/>".into(),
        width: 1.0,
        height: 1.0,
        depth: 0.0,
    };
    let cell = CellPixels {
        width: 9,
        height: 17,
    };
    let ink = Ink {
        red: 1,
        green: 2,
        blue: 3,
    };
    for cols in [0, 1, 80] {
        let given = formula_bitmap(&set, PictureLook { cell, ink }, cols);
        assert_eq!(given, Err(NotDrawn::Unsupported));
    }
    let given = formula_line_bitmap(&set, PictureLook { cell, ink });
    assert_eq!(given, Err(NotDrawn::Unsupported));
    assert!(!is_drawing());
}

#[test]
fn every_image_is_unsupported() {
    let png = include_bytes!("images/rgb.png");
    let given = image_bitmap(png, 1, (80, 80), (10, 20));
    assert_eq!(given, Err(NotDrawn::Unsupported));
}
