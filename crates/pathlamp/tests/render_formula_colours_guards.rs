//! Guards (markdown 6, tex-colours-in-render): what `pathlamp render` prints
//! where no formula is, and without colour, as a black box.

mod common;
mod render_formula_common;

use render_formula_common::*;

/// [`NO_FORMULAS`] in 16 colours, with a `^` for each escape character.
const NO_FORMULAS_IN_16: &str = r"^[1;4;36m# ^[0m^[1;4;36mCosts $5^[0m

It is $5 or $10, not ^[1;31m$x$^[0m, in $HOME/bin:$PATH and ^[4;94mUS$6^[0m.

 $5    ^[90m│^[0m ^[1mb^[0m
^[90m───────┼────^[0m
 $HOME ^[90m│^[0m $7

^[90m┌^[0m^[90m rust ^[0m^[90m────────────────────────────────────────────────────┐^[0m
^[90m│^[0m^[37m ^[0m^[35mfn^[0m^[37m ^[0m^[94mf^[0m^[37m() -> ^[0m^[35mu8^[0m^[37m { ^[0m^[36m1^[0m^[37m }                                       ^[0m^[90m│^[0m
^[90m└──────────────────────────────────────────────────────────┘^[0m
";

/// [`FORMULAS`] without colour.
const FORMULAS_PLAIN: &str = r"start

so $\alpha + 12$ and $`\beta = 3`$ in a paragraph, soft
$x^4$ and loud $y^5$


# On $\gamma = 6$ now


## Of $z^7$

to the $\delta + 8$ there

• item $\eta - 9$
  1. deep $\theta = 10$

 $f^2$         │ g
───────────────┼──────────────
 $P(A|B) = 11$ │ 漢 $漢 + 12$

│ quoted $\iota + 13 = \kappa$ here

$$ \lambda + 14 = \frac{a}{b} $$

┌ math ────────────────────────────────────────────────────┐
│ \mu + 15 = 漢^2                                          │
└──────────────────────────────────────────────────────────┘

long $\nu + 16 + \nu + 17 + \nu + 18 + \nu + 19 + \nu + 20 +
\nu + 21 = \xi$ wrapped

Costs $5 or $10 in $HOME:$PATH.

┌ rust ────────────────────────────────────────────────────┐
│ fn last                                                  │
└──────────────────────────────────────────────────────────┘
";

/// Guard: prices and shell variables are plain text, as in the viewer.
#[test]
fn prices_and_shell_variables_are_plain() {
    let (_dir, path) = fixture(FORMULAS);
    for color in ["16", "rgb"] {
        let text = render(&path, color);
        let line = text.lines().find(|line| line.contains("Costs"));
        assert_eq!(line, Some("Costs $5 or $10 in $HOME:$PATH."));
        assert_as_viewed(&format!("start\n\n{NO_FORMULAS}"), color, "fn f");
    }
}

/// Guard: a document without formulas is printed as it was before formulas
/// had colours, to the byte.
#[test]
fn a_document_without_formulas_is_printed_as_before() {
    let (_dir, path) = fixture(NO_FORMULAS);
    let printed = render(&path, "16").replace('\x1b', "^");
    assert_eq!(printed, NO_FORMULAS_IN_16);
}

/// Guard: without colour the lines are those with colour, and as before.
#[test]
fn without_colour_formulas_are_printed_as_before() {
    let (_dir, path) = fixture(FORMULAS);
    let plain = render(&path, "never");
    assert_eq!(plain, render(&path, "auto"));
    assert_eq!(plain, FORMULAS_PLAIN);
    let coloured = printed(&path, "rgb");
    for (n, line) in printed(&path, "never").iter().enumerate() {
        assert_eq!(text_of(line), text_of(&coloured[n]), "row {n}");
    }
}
