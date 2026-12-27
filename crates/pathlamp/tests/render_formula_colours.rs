//! `pathlamp render --color` gives the TeX of formulas the colours that the
//! viewer gives it (markdown 6, tex-colours-in-render), as a black box.

mod common;
mod render_formula_common;

use render_formula_common::*;

#[test]
fn formulas_have_the_viewer_s_colours_in_rgb() {
    assert_as_viewed(FORMULAS, "rgb", "fn last");
}

#[test]
fn formulas_have_the_viewer_s_colours_in_16() {
    assert_as_viewed(FORMULAS, "16", "fn last");
}

/// Beside the viewer, so that both cannot lose the colours: the commands, the
/// numbers and the operators of each form are in the colours of the same in
/// a fence of `latex`, and the marks in that of a formula.
#[test]
fn commands_numbers_and_operators_have_their_colours_in_every_form() {
    let latex = "```latex\n$\\alpha + 1$\n```\n";
    let (_dir, path) = fixture(latex);
    for color in ["16", "rgb"] {
        let fence = printed(&path, color);
        let of = |text: &str| cells_of(&fence, "alpha", text)[0].fg;
        let (command, operator, number) = (of("\\alpha"), of("+"), of("1"));
        let (_dir, path) = fixture(FORMULAS);
        let rows = printed(&path, color);
        for (row, text, expected) in [
            ("so $", "\\alpha", command),
            ("so $", "+", operator),
            ("so $", "12", number),
            ("On $", "\\gamma", command),
            ("On $", "6", number),
            ("Of $", "7", number),
            ("to the", "\\delta", command),
            ("to the", "8", number),
            ("item", "\\eta", command),
            ("item", "9", number),
            ("deep", "10", number),
            ("P(A|B)", "11", number),
            ("quoted", "\\iota", command),
            ("quoted", "13", number),
            ("lambda", "\\lambda", command),
            ("lambda", "14", number),
            ("\\mu", "\\mu", command),
            ("\\mu", "15", number),
            ("long", "\\nu", command),
            ("long", "16", number),
        ] {
            for cell in cells_of(&rows, row, text) {
                assert_eq!(cell.fg, expected, "{text:?} beside {row:?} in {color}");
                assert_eq!(cell.underline, row == "to the", "{text:?} beside {row:?}");
                assert!(!cell.bold, "{text:?} beside {row:?}");
            }
        }
        let mark = cells_of(&rows, "so $", "$")[0].fg;
        assert!(![command, operator, number].contains(&mark), "{mark:?}");
        for row in ["item", "P(A|B)", "quoted", "lambda"] {
            assert_eq!(cells_of(&rows, row, "$")[0].fg, mark, "{row:?}");
        }
    }
}
