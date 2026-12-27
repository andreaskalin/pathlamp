//! Any text of TeX words gives a formula or a reason, never a panic (markdown
//! 6, formula-svg).

#![cfg(feature = "pictures")]

mod formula_common;

use formula_common::{painted, svg::ROUNDING, why_not};
use pathlamp_draw::{NotDrawn, formula_svg};
use proptest::prelude::*;

/// The library panics on this one, and on no other that is known.
#[test]
fn a_formula_the_library_panics_on_is_invalid() {
    for tex in [
        r"\text{\hphantom\textcolor{blue}{x}}",
        r"\text{\vphantom\textcolor{blue}{x}}",
        r"x + \text{a \hphantom\textcolor{red}{y} b}",
    ] {
        assert_eq!(why_not(tex), Some(NotDrawn::Invalid), "{tex}");
    }
    // The one after it is drawn as ever.
    assert_eq!(why_not("x"), None);
}

/// Words of TeX, whole and broken, among them all that open a group.
const WORDS: [&str; 96] = [
    "x",
    "f",
    "1",
    "+",
    "=",
    " ",
    "\n",
    ",",
    "'",
    "%",
    "~",
    "&",
    r"\\",
    "{",
    "{",
    "}",
    "}",
    "^",
    "_",
    "^{",
    "_{",
    "[",
    "]",
    "(",
    ")",
    "$",
    "#1",
    "#",
    "日",
    "é",
    "<",
    "-",
    r"\",
    r"\frac",
    r"\frac{",
    r"\sqrt{",
    r"\sqrt[",
    r"\text{",
    r"\textbf{",
    r"\mathbf{",
    r"\bm{",
    r"\left(",
    r"\left.",
    r"\right)",
    r"\right|",
    r"\middle|",
    r"\big(",
    r"\color{red}",
    r"\color{",
    r"\textcolor{blue}{",
    r"\textcolor",
    r"\colorbox{red}{",
    r"\definecolor{c}{HTML}{ABCDEF}",
    r"\phantom{",
    r"\hphantom",
    r"\hphantom{",
    r"\vphantom",
    r"\smash{",
    r"\mathllap{",
    r"\newcommand{\a}{",
    r"\newcommand{\a}[1]{",
    r"\def\a{",
    r"\def\b{\a\a}",
    r"\a",
    r"\b",
    r"\let\c\a",
    r"\begin{pmatrix}",
    r"\end{pmatrix}",
    r"\begin{cases}",
    r"\end{cases}",
    r"\begin{array}{c|c}",
    r"\end{array}",
    r"\begin{aligned}",
    r"\end{aligned}",
    r"\hline",
    r"\ce{",
    r"\ce{H2O}",
    r"\ce{A ->[",
    r"\chemfig{A-B",
    r"\cancel{",
    r"\boxed{",
    r"\textcircled{",
    r"\rotatebox{30}{",
    r"\scalebox{2}{",
    r"\reflectbox{",
    r"\rule{1em}{2em}",
    r"\hspace{-1em}",
    r"\hspace{",
    r"\sum",
    r"\limits",
    r"\overbrace{",
    r"\xrightarrow{",
    r"\hat",
    r"\not",
    r"\htmlStyle{color:red}{",
    r"\tag{1}",
];

fn words() -> impl Strategy<Value = String> {
    let word = prop_oneof![
        12 => prop::sample::select(&WORDS[..]).prop_map(str::to_owned),
        1 => any::<String>(),
    ];
    prop::collection::vec(word, 0..24).prop_map(|words| words.concat())
}

/// What a formula within another is put in.
const AROUND: [(&str, &str); 24] = [
    ("{", "}"),
    ("{", "}^{2}"),
    ("x_{", "}"),
    (r"\frac{", "}{b}"),
    (r"\frac{a}{", "}"),
    (r"\sqrt{", "}"),
    (r"\sqrt[3]{", "}"),
    (r"\left(", r"\right)"),
    (r"\textcolor{red}{", "}"),
    (r"{\color{#123456}", "}"),
    (r"a\phantom{", "}b"),
    (r"a\hphantom{", "}"),
    (r"a\vphantom{", "}"),
    (r"\mathbf{", "}"),
    (r"\cancel{", "}"),
    (r"\boxed{", "}"),
    (r"\underbrace{", "}_{n}"),
    (r"\begin{pmatrix}", r"&b\\c&d\end{pmatrix}"),
    (r"\begin{cases}", r"& x\\y\end{cases}"),
    (r"\begin{aligned}a&=", r"\\&=b\end{aligned}"),
    (r"\class{a}{", "}"),
    (r"\sum_{", "}^{n}"),
    (r"\hat{", "}"),
    (r"\smash{", "}"),
];

/// A formula that is right: formulas in formulas, beside each other, in a
/// macro of their own or as its argument. `at` makes the macros' names differ.
fn right() -> impl Strategy<Value = String> {
    let leaf = prop::sample::select(vec![
        "x",
        "f",
        "1",
        r"\alpha",
        r"\bm{f}",
        r"\ce{H2O}",
        r"\text{if }",
        "+",
        r"\rule{1em}{1em}",
    ]);
    leaf.prop_map(str::to_owned)
        .prop_recursive(5, 24, 3, |inner| {
            let around = prop::sample::select(&AROUND[..]);
            prop_oneof![
                4 => (around, inner.clone())
                    .prop_map(|((open, close), within)| format!("{open}{within}{close}")),
                2 => prop::collection::vec(inner.clone(), 1..4).prop_map(|all| all.join(" ")),
                1 => inner.clone().prop_map(|body| format!(r"{{\def\m{{{body}}}\m+\m}}")),
                1 => inner
                    .prop_map(|given| format!(r"{{\newcommand{{\k}}[1]{{(#1)}}\k{{{given}}}}}")),
            ]
        })
}

/// What holds of every answer.
fn is_an_answer(tex: &str, block: bool) -> Result<bool, TestCaseError> {
    match formula_svg(tex, block) {
        Ok(set) => {
            let drawn = painted(&set);
            let drawn = drawn.map_err(|wrong| TestCaseError::fail(format!("{wrong}: {tex:?}")))?;
            let past = drawn.outside();
            let most = ROUNDING + (set.width + set.height) / 1000.0;
            prop_assert!(past < most, "{} em past: {:?}", past, tex);
            prop_assert!(set.width < 1001.0 && set.height < 1001.0, "{:?}", tex);
            Ok(true)
        }
        Err(why) => {
            let known = matches!(why, NotDrawn::Invalid | NotDrawn::TooLarge);
            prop_assert!(known, "{:?}: {:?}", why, tex);
            Ok(false)
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn any_words_give_a_formula_or_a_reason(tex in words(), block in any::<bool>()) {
        is_an_answer(&tex, block)?;
    }

    #[test]
    fn a_right_formula_gives_an_svg_that_holds_it(tex in right(), block in any::<bool>()) {
        prop_assert!(is_an_answer(&tex, block)?, "not drawn: {:?}", tex);
    }

    /// One word less, one twice, or a cut in the middle.
    #[test]
    fn a_changed_formula_gives_a_formula_or_a_reason(
        tex in right(),
        cut in any::<prop::sample::Index>(),
        word in prop::sample::select(&WORDS[..]),
    ) {
        let places: Vec<usize> = tex.char_indices().map(|(at, _)| at).collect();
        let at = places[cut.index(places.len())];
        is_an_answer(&tex[..at], true)?;
        is_an_answer(&tex[at..], true)?;
        is_an_answer(&format!("{}{word}{}", &tex[..at], &tex[at..]), true)?;
    }
}
