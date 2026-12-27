//! Formulas in markdown shown as it is written have the colours of the
//! rendered view, marks included, and prices have none (markdown 6,
//! formulas-in-the-model and markdown-source-colours).

mod source_colours_common;

use source_colours_common::*;

#[test]
fn formulas_in_text_are_painted_with_their_marks_and_prices_are_plain() {
    assert_colours(
        "Costs $5 or $10, and $a_1 + b_1$ with $`c_2`$.\n\n\
         *so $x$ is* here and [there $y$](u)\n\n\
         over $p +\nq$ two lines\n",
        &[
            ("$a_1 + b_1$", "math.inline"),
            ("$`c_2`$", "math.inline"),
            ("*so $x$ is*", "emphasis"),
            ("$x$", "math.inline"),
            ("[there $y$](u)", "link+link"),
            ("$y$", "math.inline+link"),
            ("$p +", "math.inline"),
            ("q$", "math.inline"),
        ],
    );
}

#[test]
fn a_formula_in_a_heading_and_a_cell_is_painted() {
    assert_colours(
        "# On $E$ now\n\n| f | g |\n|---|---|\n| $h$ | $5 |\n",
        &[
            ("# On $E$ now", "heading.1"),
            ("$E$", "heading.1.math.inline"),
            ("$h$", "math.inline"),
        ],
    );
}

#[test]
fn a_formula_of_its_own_is_painted_and_what_is_before_its_lines_is_plain() {
    assert_colours(
        "$$\nx_1 *y*\n$$\n\n> $$z\n> w$$\n\nend\n",
        &[
            ("$$\nx_1 *y*\n$$", "math.block"),
            ("$$z", "math.block"),
            ("w$$", "math.block"),
        ],
    );
}

#[test]
fn a_formula_in_a_fence_is_painted_as_code_in_one_is() {
    assert_colours(
        "```math\nx_1 + *y*\n```\n\n> ~~~ math\n> z_2\n>\n> w\n> ~~~~\n\nend\n",
        &[
            ("```math\nx_1 + *y*\n```", "code.frame"),
            ("```math", "code.frame"),
            ("math\nx_1", "code.lang"),
            ("x_1 + *y*", "math.block"),
            ("~~~ math", "code.frame"),
            ("math\n> z_2", "code.lang"),
            ("> z_2", "plain"),
            ("z_2", "math.block"),
            ("w\n", "math.block"),
            ("~~~~", "code.frame"),
        ],
    );
}
