//! Formulas have the same colours in markdown shown as it is written and
//! rendered: their marks the class of a formula, and their TeX the classes of
//! LaTeX over it; and prices have none (markdown 6, formulas-in-the-model,
//! markdown-source-colours and tex-colours).

mod source_colours_common;
mod tex_colours_common;

use source_colours_common::*;
use tex_colours_common::*;

/// What the other tests ask of the highlighter, said once.
#[test]
fn a_command_a_number_and_an_operator_have_their_colours_and_the_marks_theirs() {
    let text = "a $\\frac{a}{b} + 2$ b\n\nend\n";
    assert_colours(
        text,
        &[
            ("$\\frac{a}{b} + 2$", "math.inline"),
            ("\\frac", "token.function"),
            ("+", "token.operator"),
            ("2", "token.number"),
        ],
    );
}

#[test]
fn formulas_in_text_are_painted_with_their_marks_and_prices_are_plain() {
    assert_tex(
        "Costs $5 or $10, and $a_1 + b_1$ with $`c_2`$, US$5_0.\n\n\
         *so $x$ is* here and *so $x_3$ is* and $$y^4$$ too\n\n\
         over $p_5 +\nq_6$ two lines, $HOME_1:$PATH_2\n\nend\n",
        &[
            ("*so $x$ is*", "emphasis"),
            ("$x$", "math.inline"),
            ("*so $x_3$ is*", "emphasis"),
        ],
        &[
            inline("$a_1 + b_1$", "a_1 + b_1"),
            inline("$`c_2`$", "c_2"),
            inline("$x_3$", "x_3"),
            inline("$$y^4$$", "y^4"),
            inline("$p_5 +\nq_6$", "p_5 +\nq_6"),
        ],
    );
}

/// The colours of what is in a link are over its underline.
#[test]
fn a_formula_in_a_link_is_painted_and_underlined_as_the_link() {
    let class = "math.inline+link";
    let of = |written, tex| Formula {
        written,
        tex,
        class,
    };
    assert_tex(
        "[there $y$](u) and [that $\\alpha_1 + z$ too](v)\n\nend\n",
        &[
            ("[there $y$](u)", "link+link"),
            ("$y$", "math.inline+link"),
            ("[that $\\alpha_1 + z$ too](v)", "link+link"),
        ],
        &[of("$\\alpha_1 + z$", "\\alpha_1 + z")],
    );
}

#[test]
fn a_formula_in_a_heading_a_list_and_a_quote_is_painted() {
    let of = |written, tex, class| Formula {
        written,
        tex,
        class,
    };
    assert_tex(
        "# On $E = mc^2$ now\n\nOf $F_1$\n---\n\n- so $a_1$\n  1. $b^2$\n\n> it $c_3$ is\n\nend\n",
        &[
            ("# On $E = mc^2$ now", "heading.1"),
            ("Of $F_1$\n---", "heading.2"),
        ],
        &[
            of("$E = mc^2$", "E = mc^2", "heading.1.math.inline"),
            of("$F_1$", "F_1", "heading.2.math.inline"),
            inline("$a_1$", "a_1"),
            inline("$b^2$", "b^2"),
            inline("$c_3$", "c_3"),
        ],
    );
}

#[test]
fn a_formula_in_a_cell_is_painted_and_an_escaped_bar_is_one_of_its_own() {
    assert_tex(
        "In a table:\n\n| $f_1$ | g |\n|---|---|\n| $h$ | $5_0 |\n| *a* $P(A\\|B) = 0.5$ b | $c^2$ |\n\nend\n",
        &[("$h$", "math.inline"), ("*a*", "emphasis")],
        &[
            inline("$f_1$", "f_1"),
            inline("$P(A\\|B) = 0.5$", "P(A|B) = 0.5"),
            inline("$c^2$", "c^2"),
        ],
    );
}

#[test]
fn a_formula_of_its_own_is_painted_and_what_is_before_its_lines_is_plain() {
    assert_tex(
        "$$\nx_1 *y*\n$$\n\n> $$z^2 +\n> \\text{if\n> so} 3$$\n\nend\n",
        &[],
        &[
            block("$$\nx_1 *y*\n$$", "x_1 *y*"),
            block("$$z^2 +\n> \\text{if\n> so} 3$$", "z^2 +\n\\text{if\nso} 3"),
        ],
    );
}

/// As in emphasis over two lines, the `>` is of the formula as it is written,
/// but it is no operator of its TeX.
#[test]
fn what_is_between_the_lines_of_a_formula_in_a_quote_has_no_colour_of_tex() {
    assert_tex(
        "> a $x_1 +\n> y^2 = 3$ b\n>\n> - c $z_4 +\n>   w^5$ d\n\nend\n",
        &[
            ("$x_1 +\n> y^2 = 3$", "math.inline"),
            ("$z_4 +\n>   w^5$", "math.inline"),
        ],
        &[
            inline("$x_1 +\n> y^2 = 3$", "x_1 +\ny^2 = 3"),
            inline("$z_4 +\n>   w^5$", "z_4 +\nw^5"),
        ],
    );
}

#[test]
fn a_formula_in_a_fence_is_painted_as_code_in_one_is() {
    assert_tex(
        "```math\nx_1 + *y*\n```\n\n> ~~~ math\n> z_2\n>\n> \\beta\n> ~~~~\n\nend\n",
        &[
            ("```math\nx_1 + *y*\n```", "code.frame"),
            ("```math", "code.frame"),
            ("math\nx_1", "code.lang"),
            ("~~~ math", "code.frame"),
            ("math\n> z_2", "code.lang"),
            ("> z_2", "plain"),
            ("~~~~", "code.frame"),
        ],
        &[
            block("```math\nx_1 + *y*\n```", "x_1 + *y*"),
            block("~~~ math\n> z_2\n>\n> \\beta\n> ~~~~", "z_2\n\n\\beta"),
        ],
    );
}

#[test]
fn tex_that_is_not_finished_colours_nothing_after_it() {
    assert_tex(
        "a $\\frac{a_1}{b$ 2 + 3 $c_4$ and $d % 5$ 6 $e_7$\n\n\
         $$\n\\text{f\n$$\n\ng 8 = 9 $h^1$\n\nend\n",
        &[],
        &[
            inline("$\\frac{a_1}{b$", "\\frac{a_1}{b"),
            inline("$c_4$", "c_4"),
            inline("$d % 5$", "d % 5"),
            inline("$e_7$", "e_7"),
            block("$$\n\\text{f\n$$", "\\text{f"),
            inline("$h^1$", "h^1"),
        ],
    );
}

#[test]
fn wide_characters_and_line_endings_of_two_are_no_matter() {
    let text = "a 漢字 $漢_1 + \u{1f600}^2$ 漢 $e\u{301}_3$ b\n\n> $$\n> 漢 = 4 \\\\\n> z_5\n> $$\n\nend\n";
    let crlf = text.replace('\n', "\r\n");
    let within = ["漢_1 + \u{1f600}^2", "e\u{301}_3"];
    let marked = within.map(|tex| format!("${tex}$"));
    for text in [text, &crlf] {
        let from = text.find("$$").unwrap();
        let to = text.rfind("$$").unwrap() + 2;
        assert_tex(
            text,
            &[],
            &[
                inline(&marked[0], within[0]),
                inline(&marked[1], within[1]),
                block(&text[from..to], "漢 = 4 \\\\\nz_5"),
            ],
        );
    }
}

/// Formulas and code are coloured beside each other, by one job.
#[test]
fn formulas_and_code_are_painted_in_one_document() {
    assert_tex(
        "a $x_1$ b\n\n```rust\nfn main\n```\n\nc $y^2$\n\n```rust\nlet z\n```\n\n$$\nw_3\n$$\n\nend\n",
        &[
            ("```rust\nfn main\n```", "code.frame"),
            ("rust\nfn main", "code.lang"),
            ("fn main", "code.block"),
            ("fn", "token.keyword"),
            ("main", "token.function"),
            ("```rust\nlet z\n```", "code.frame"),
            ("rust\nlet z", "code.lang"),
            ("let z", "code.block"),
            ("let", "token.keyword"),
        ],
        &[
            inline("$x_1$", "x_1"),
            inline("$y^2$", "y^2"),
            block("$$\nw_3\n$$", "w_3"),
        ],
    );
}
