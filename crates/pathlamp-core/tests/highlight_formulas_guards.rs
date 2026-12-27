//! Guard (markdown 6, tex-colours): what is no formula has no token classes of
//! TeX, as before formulas had them.

#[path = "../../../test-support/tex_classes.rs"]
mod tex_classes;

use tex_classes::{Reader, told};

/// Prices, shell variables and what is in code are no formulas.
#[test]
fn what_is_no_formula_has_no_class() {
    let md = "Costs $5 or $10, $1_000 and US$5_0.\n\n\
              Set $HOME_1/bin:$PATH_2 or ${A_1}:${B_2}, \"$@\" or \"$*\", $(id_1)-$(id_2).\n\n\
              kill $$ and $$ of `$x_1$` and ``$`y_2`$``, \\$z_3\\$ and x_1 + 2 = 3\n\n\
              ```\n$$\na_1 + 2\n$$\n```\n\n    $b_1$\n\n<div>\n$c_1$\n</div>\n\n\
              ![$d_1$](u) <http://a.b/$e_1$>\n\n| $5 | $6_1 |\n|---|---|\n| $7 | US$8_2 |\n";
    let classes = Reader::default().tokens(md);
    assert_eq!(told(md, &classes), Vec::<String>::new());
}
