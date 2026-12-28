//! An SVG that is made into a bitmap opens no file and nothing that is in it
//! as data (markdown 6, formula-bitmaps). The SVG of a formula has no
//! reference to anything (`formula_svg.rs`); this is the wall behind that.
//!
//! What another picture would paint is red, and the ink is not. `tests/opened`
//! has the files; a test runs in the directory of its package.

#![cfg(feature = "pictures")]

mod bitmap_common;

use bitmap_common::{INK, WIDE, covered, look, png_pixels};
use pathlamp_draw::{FormulaSvg, NotDrawn, formula_bitmap};

const HERE: &str = env!("CARGO_MANIFEST_DIR");
const CELL: (u16, u16) = (20, 40);

/// 10 by 10 em with a square of ink of 2 by 2 em, and `more`.
fn with(more: &str) -> FormulaSvg {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" \
         viewBox=\"0 0 100 100\"><rect width=\"20\" height=\"20\" fill=\"currentColor\"/>{more}</svg>"
    );
    FormulaSvg {
        svg,
        width: 10.0,
        height: 10.0,
        depth: 0.0,
    }
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let at = |n: usize| u32::from(three.get(n).copied().unwrap_or(0));
        let number = at(0) << 16 | at(1) << 8 | at(2);
        for digit in 0..4 {
            let value = number >> (18 - 6 * digit) & 63;
            let filled = digit <= three.len();
            text.push(if filled {
                DIGITS[value as usize].into()
            } else {
                '='
            });
        }
    }
    text
}

/// Every way to name the red pictures.
fn names() -> Vec<String> {
    let mut names = Vec::new();
    for (file, kind) in [("red.svg", "image/svg+xml"), ("red.png", "image/png")] {
        let bytes = std::fs::read(format!("{HERE}/tests/opened/{file}")).unwrap();
        names.push(format!("tests/opened/{file}"));
        names.push(format!("{HERE}/tests/opened/{file}"));
        names.push(format!("file://{HERE}/tests/opened/{file}"));
        names.push(format!("data:{kind};base64,{}", base64(&bytes)));
    }
    let plain = "%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='10'%3E\
                 %3Crect width='10' height='10' fill='%23ff0000'/%3E%3C/svg%3E";
    names.push(format!("data:image/svg+xml,{plain}"));
    names.push(format!("data:image/svg+xml;utf8,{plain}"));
    names
}

#[test]
fn an_image_by_a_path_or_as_data_is_not_opened() {
    let alone = formula_bitmap(&with(""), look(CELL, INK), WIDE).unwrap();
    let ink = covered(&png_pixels::read(&alone.png).unwrap());
    let right = (2.0 * 37.6_f64).powi(2);
    assert!((ink / right - 1.0).abs() < 0.04, "{ink}, not {right}");

    let place = "x=\"30\" y=\"30\" width=\"60\" height=\"60\"";
    for name in names() {
        for more in [
            format!("<image href=\"{name}\" {place}/>"),
            format!("<image xlink:href=\"{name}\" {place}/>"),
            format!(
                "<defs><pattern id=\"p\" width=\"1\" height=\"1\"><image href=\"{name}\" \
                 width=\"60\" height=\"60\"/></pattern></defs><rect {place} fill=\"url(#p)\"/>"
            ),
            format!(
                "<filter id=\"f\"><feImage href=\"{name}\"/></filter>\
                 <rect {place} fill=\"none\" filter=\"url(#f)\"/>"
            ),
        ] {
            // It may refuse the whole SVG as well.
            let Ok(made) = formula_bitmap(&with(&more), look(CELL, INK), WIDE) else {
                continue;
            };
            let pixels = png_pixels::read(&made.png).unwrap();
            let red = pixels
                .pixels
                .iter()
                .filter(|p| p[..3] == [255, 0, 0] && p[3] > 0);
            assert_eq!(red.count(), 0, "{more}");
            let found = covered(&pixels);
            assert!(
                (found / ink - 1.0).abs() < 0.01,
                "{found}, not {ink}: {more}"
            );
        }
    }
}

/// A formula of no size has none of these, but the type lets them be made.
#[test]
fn an_svg_that_is_none_or_has_no_size_is_refused() {
    for svg in ["", "x", "<svg", "<svg></g>"] {
        let set = FormulaSvg {
            svg: svg.into(),
            ..with("")
        };
        let given = formula_bitmap(&set, look(CELL, INK), WIDE);
        assert_eq!(given, Err(NotDrawn::Invalid), "{svg}");
    }
    for wrong in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MAX] {
        for set in [
            FormulaSvg {
                width: wrong,
                ..with("")
            },
            FormulaSvg {
                height: wrong,
                ..with("")
            },
        ] {
            let given = formula_bitmap(&set, look(CELL, INK), WIDE);
            let refused = matches!(given, Err(NotDrawn::Invalid | NotDrawn::TooLarge));
            assert!(refused, "{wrong}: {given:?}");
        }
    }
}
