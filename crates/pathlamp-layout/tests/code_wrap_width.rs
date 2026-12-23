//! A wrapped row of a code block is not wider than the width, as drawn
//! (its style runs measured one by one): a cluster that joined the space
//! or tab before it is wider at the start of a row than where it joined.
//! The one exception is a row of a single grapheme of code that is wider
//! than the room (the frame and the gutter around it left out). A grapheme
//! is at most two cells and a framed block has two columns of code at
//! least, so this happens only unframed, at width 1.

mod common;

use common::doc;
use pathlamp_layout::{Glyphs, LayoutOptions, layout, line_width};
use pathlamp_text::{AmbiguousWidth, graphemes};
use proptest::prelude::*;

fn options(numbers: bool, tab: usize, wide: bool) -> LayoutOptions {
    let mut o = LayoutOptions {
        code_line_numbers: numbers,
        tab_width: tab,
        ..LayoutOptions::default()
    };
    if wide {
        o.width.ambiguous = AmbiguousWidth::Wide;
    }
    o
}

/// Every row of the fenced `code` at `w` as `(drawn text, width, single)`,
/// where `single` says the row holds a single grapheme of code that may be
/// wider than the room: the frame, the gutter and the padding spaces
/// around the code are left out, as a framed row always has them.
fn rows(code: &str, w: usize, o: &LayoutOptions) -> Vec<(String, usize, bool)> {
    let l = layout(&doc(&format!("```\n{code}\n```")), w, o, Glyphs::Unicode);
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
            let single = w < 2 && graphemes(code.trim_matches(' ')).count() == 1;
            (text, line_width(line, o), single)
        })
        .collect()
}

fn assert_fits(code: &str, w: usize, o: &LayoutOptions) -> Result<(), TestCaseError> {
    for (text, width, single) in rows(code, w, o) {
        prop_assert!(
            width <= w || single,
            "width {w}, numbers {}, tab {}, {:?}: row {text:?} is {width} wide, code {code:?}",
            o.code_line_numbers,
            o.tab_width,
            o.width.ambiguous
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
            let o = options(numbers, LayoutOptions::default().tab_width, false);
            for (text, width, single) in rows(code, w, &o) {
                if width > w && !single {
                    wide.push((numbers, w, width, text));
                }
            }
        }
    }
    assert!(wide.is_empty(), "rows wider than their width: {wide:?}");
}

/// A tab after two prepended marks, tab width 5: a row of 7 cells at
/// width 6.
#[test]
fn a_tab_after_prepended_marks_does_not_widen_its_row() {
    let o = options(false, 5, false);
    let wide: Vec<_> = rows("\u{600}\u{600}\t", 6, &o)
        .into_iter()
        .filter(|&(_, width, single)| width > 6 && !single)
        .collect();
    assert!(wide.is_empty(), "rows wider than 6: {wide:?}");
}

proptest! {
    #[test]
    fn no_code_row_is_wider_than_its_width(
        code in "[a-d \t\u{301}\u{600}\u{1933}\u{11D93}\u{4e2d}]{0,24}",
        w in 1usize..=16,
        numbers in any::<bool>(),
        tab in 1usize..=8,
        wide in any::<bool>(),
    ) {
        assert_fits(&code, w, &options(numbers, tab, wide))?;
    }
}
