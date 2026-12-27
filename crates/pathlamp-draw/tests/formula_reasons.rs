//! Why a formula is not drawn (markdown 6, formula-svg).

#![cfg(feature = "pictures")]

mod formula_common;

use formula_common::{draw, painted, why_not};
use pathlamp_draw::{MAX_TEX, NotDrawn, formula_svg};

#[track_caller]
fn refused(tex: &str, why: NotDrawn) {
    let shown: String = tex.chars().take(80).collect();
    for block in [true, false] {
        assert_eq!(formula_svg(tex, block).err(), Some(why), "{shown}");
    }
}

#[test]
fn wrong_tex_is_invalid() {
    for tex in [
        r"\nosuchcommand",
        r"\begin{nosuch}x\end{nosuch}",
        "{x",
        "x}",
        r"\frac{a}{b",
        r"\left( x",
        r"\begin{matrix}x",
        "x^a^b",
    ] {
        refused(tex, NotDrawn::Invalid);
    }
}

#[test]
fn a_character_the_font_lacks_is_invalid() {
    for tex in ["日", r"\text{日本}", r"x + \text{a 😀}", "\u{e000}\u{f8ff}"] {
        refused(tex, NotDrawn::Invalid);
    }
}

#[test]
fn a_macro_without_end_is_invalid() {
    for tex in [
        r"\newcommand{\a}{\a}\a",
        r"\def\a{\a\a}\a",
        r"\def\a{x\b}\def\b{\a}\a",
        r"\newcommand{\a}[1]{\a{#1#1}}\a{x}",
    ] {
        refused(tex, NotDrawn::Invalid);
    }
}

#[test]
fn a_formula_of_65_levels_is_invalid_and_one_of_60_is_drawn() {
    let nested = |levels: usize| format!("{}x{}", "{".repeat(levels), "}".repeat(levels));
    draw(&nested(60));
    refused(&nested(65), NotDrawn::Invalid);
    refused(&nested(2_000), NotDrawn::Invalid);
}

/// An overflow of the stack ends the program, so this is on a thread with as
/// much of it as a job's has.
#[test]
fn deep_formulas_fit_the_stack_of_a_job() {
    let job = std::thread::Builder::new().stack_size(2 * 1024 * 1024);
    let deep = || {
        for (open, close) in [
            (r"\begin{pmatrix}", r"\end{pmatrix}"),
            (r"\frac{1}{", "}"),
            (r"\sqrt{", "}"),
            (r"\left(", r"\right)"),
            ("x^{", "}"),
        ] {
            draw(&format!("{}x{}", open.repeat(25), close.repeat(25)));
            let deeper = format!("{}x{}", open.repeat(70), close.repeat(70));
            assert_eq!(why_not(&deeper), Some(NotDrawn::Invalid), "{open}");
        }
    };
    job.spawn(deep).unwrap().join().unwrap();
}

#[test]
fn nothing_to_draw_is_invalid() {
    for tex in [
        "",
        " ",
        "\n\n",
        "% only a comment",
        "{}",
        r"\phantom{x}",
        r"\hspace{1em}",
        r"\quad",
        r"\rule{0em}{1em}",
        r"\rule{1em}{0em}",
        r"\frac{}{\vphantom{x}}",
    ] {
        refused(tex, NotDrawn::Invalid);
    }
}

#[test]
fn a_width_below_zero_is_invalid() {
    for tex in [r"x\hspace{-5em}", r"\kern-3em x", r"\hspace{-9em}"] {
        refused(tex, NotDrawn::Invalid);
    }
}

/// TeX moves back by such a rule and paints nothing. An SVG has no `rect` of
/// that size, and [`painted`] lets none through.
#[test]
fn a_rule_below_zero_in_a_formula_is_no_rect() {
    for tex in [
        r"xxx\rule{-1em}{1em}x",
        r"xxx\rule{1em}{-1em}x",
        r"\begin{pmatrix}\rule{-1em}{1em}&b\end{pmatrix}",
    ] {
        match formula_svg(tex, true) {
            Ok(set) => {
                let drawn = painted(&set).unwrap_or_else(|wrong| panic!("{wrong}: {tex}"));
                assert!(drawn.shapes.iter().all(|s| s.kind != "rect"), "{tex}");
            }
            Err(why) => assert_eq!(why, NotDrawn::Invalid, "{tex}"),
        }
    }
}

/// The library reads what begins so as MathML, whatever it is told.
#[test]
fn mathml_is_invalid() {
    for tex in [
        "<math><mi>x</mi></math>",
        " \n<math display=\"block\"><mi>x</mi></math>",
        "<math",
        "<mathx",
    ] {
        refused(tex, NotDrawn::Invalid);
    }
    draw("a < math");
}

#[test]
fn a_source_over_the_limit_is_too_large_unread() {
    let filled = |bytes: usize| format!("x{}", " ".repeat(bytes - 1));
    draw(&filled(MAX_TEX));
    refused(&filled(MAX_TEX + 1), NotDrawn::TooLarge);
    // Wrong as well, but that is not seen. In bytes, not in characters.
    refused(
        &format!(r"\nosuch{}", "é".repeat(MAX_TEX / 2)),
        NotDrawn::TooLarge,
    );
    refused(&"{".repeat(1_000_000), NotDrawn::TooLarge);
}

/// Brackets as high as they get: many parts, in a short source without
/// macros, and neither long nor high.
#[test]
fn over_ten_thousand_parts_are_too_large() {
    let bracket = r"\left(\rule{1em}{500em}\right.";
    let parts = draw(bracket).shapes.len();
    assert!(parts > 150, "{parts}");
    let most = bracket.repeat(9_500 / parts);
    assert!(draw(&most).shapes.len() > 9_000);
    refused(&bracket.repeat(10_500 / parts + 1), NotDrawn::TooLarge);
}

#[test]
fn a_side_over_a_thousand_em_is_too_large() {
    for tex in [
        r"\rule{990em}{1em}",
        r"\rule{1em}{990em}",
        r"\rule[-600em]{1em}{800em}",
    ] {
        draw(tex);
    }
    for tex in [
        r"\rule{1010em}{1em}",
        r"\rule{1em}{1010em}",
        r"\rule[-600em]{1em}{1100em}",
        r"x\hspace{1010em}x",
        // Its width is small: what it paints is not.
        r"\mathrlap{\rule{1010em}{1em}}",
        r"\mathllap{\rule{1010em}{1em}}",
    ] {
        refused(tex, NotDrawn::TooLarge);
    }
}
