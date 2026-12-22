//! A wrapped row of a code block is not wider than the width, as drawn
//! (its style runs measured one by one): a cluster that joined the space
//! or tab before it is wider at the start of a row than where it joined.
//! The one exception is a row of a single grapheme of code that is wider
//! itself (the frame and the gutter around it left out).

mod common;

use common::doc;
use pathlamp_layout::{Glyphs, LayoutOptions, layout, line_width};
use pathlamp_text::graphemes;
use proptest::prelude::*;

fn options(numbers: bool) -> LayoutOptions {
    LayoutOptions {
        code_line_numbers: numbers,
        ..LayoutOptions::default()
    }
}

/// Every row of the fenced `code` at `w` as `(drawn text, width, single)`,
/// where `single` says the row holds a single grapheme of code: the
/// frame, the gutter and the padding spaces around the code are left out,
/// as a framed row always has them.
fn rows(code: &str, w: usize, numbers: bool) -> Vec<(String, usize, bool)> {
    let o = options(numbers);
    let l = layout(&doc(&format!("```\n{code}\n```")), w, &o, Glyphs::Unicode);
    l.lines
        .iter()
        .map(|line| {
            let text: String = line.runs.iter().map(|r| r.text.as_str()).collect();
            let code: String = line
                .runs
                .iter()
                .filter(|r| r.class == "code.block")
                .map(|r| r.text.as_str())
                .collect();
            let single = graphemes(code.trim_matches(' ')).count() == 1;
            (text, line_width(line, &o), single)
        })
        .collect()
}

fn assert_fits(code: &str, w: usize, numbers: bool) -> Result<(), TestCaseError> {
    for (text, width, single) in rows(code, w, numbers) {
        prop_assert!(
            width <= w || single,
            "width {w}, numbers {numbers}: row {text:?} is {width} wide, code {code:?}"
        );
    }
    Ok(())
}

/// U+1933 U+11D93 after a tab: at width 4 the row was 5 cells, at 3 it
/// was 4.
#[test]
fn a_cluster_that_joined_a_tab_does_not_widen_its_row() {
    let code = "a\t\u{1933}\u{11D93}bcdefghijklmnopq";
    let mut wide = Vec::new();
    for numbers in [false, true] {
        for w in 1..=14 {
            for (text, width, single) in rows(code, w, numbers) {
                if width > w && !single {
                    wide.push((numbers, w, width, text));
                }
            }
        }
    }
    assert!(wide.is_empty(), "rows wider than their width: {wide:?}");
}

proptest! {
    #[test]
    fn no_code_row_is_wider_than_its_width(
        code in "[a-d \t\u{301}\u{1933}\u{11D93}\u{4e2d}]{0,24}",
        w in 1usize..=16,
        numbers in any::<bool>(),
    ) {
        assert_fits(&code, w, numbers)?;
    }
}
