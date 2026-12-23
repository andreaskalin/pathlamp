//! Every row of a framed code block, borders included, is as wide as the
//! others, as drawn (its style runs measured one by one): neither a
//! prepended mark that joins the padding space after it nor a spacing
//! mark that joins the one before it moves a border.
//!
//! The exception of `code_wrap_width`, a row of a single grapheme wider
//! than the room, excuses no framed row: a frame leaves the code two
//! columns at least and no grapheme is wider than two. A grapheme that
//! joins a padding space is part of that room too. So a row of another
//! width than the rest is wrong whatever it holds. Unframed blocks (below
//! width 6, and scrolled ones too narrow to grow) have no borders and are
//! left to `code_wrap_width`.

mod common;

use common::{doc, texts};
use pathlamp_layout::{BlockMode, Glyphs, Layout, LayoutOptions, layout, line_width};
use pathlamp_text::AmbiguousWidth;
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

/// The fenced `code` with the language `label`, laid out at `w`, wrapped
/// or, with `scroll`, scrolled.
fn lay(label: &str, code: &str, w: usize, o: &mut LayoutOptions, scroll: bool) -> Layout {
    let d = doc(&format!("```{label}\n{code}\n```"));
    let l = layout(&d, w, o, Glyphs::Unicode);
    if !scroll {
        return l;
    }
    o.block_modes
        .insert(l.lines[0].block.clone(), BlockMode::Scroll);
    layout(&d, w, o, Glyphs::Unicode)
}

fn framed(l: &Layout) -> bool {
    l.lines[0].runs.iter().any(|r| r.class == "code.frame")
}

/// The width of every line and its text.
fn rows(l: &Layout, o: &LayoutOptions) -> Vec<(usize, String)> {
    l.lines
        .iter()
        .map(|line| line_width(line, o))
        .zip(texts(l))
        .collect()
}

fn even(rows: &[(usize, String)]) -> bool {
    rows.iter().all(|(n, _)| *n == rows[0].0)
}

/// A language of two spacing marks, U+09CB: at width 8 the top border was
/// one cell short.
#[test]
fn a_label_that_starts_with_a_spacing_mark_keeps_the_top_border() {
    let mut o = options(false, 4, false);
    let l = lay("\u{9cb}\u{9cb}", "ab", 8, &mut o, false);
    let rows = rows(&l, &o);
    assert!(framed(&l) && even(&rows), "uneven frame: {rows:?}");
}

/// A tab after two prepended marks, tab width 5, width 6: the rows were
/// 6, 5, 7 and 6 wide, the 5 where the right padding joins the last mark.
#[test]
fn prepended_marks_and_a_tab_keep_the_right_border_in_place() {
    let mut o = options(false, 5, false);
    let l = lay("", "\u{600}\u{600}\t", 6, &mut o, false);
    let rows = rows(&l, &o);
    assert!(framed(&l) && even(&rows), "uneven frame: {rows:?}");
}

proptest! {
    #[test]
    fn every_row_of_a_framed_block_is_equally_wide(
        label in "[a-d\u{301}\u{9cb}\u{600}\u{1933}\u{11D93}\u{4e2d}]{0,8}",
        code in "[a-d \t\u{301}\u{9cb}\u{600}\u{1933}\u{11D93}\u{4e2d}]{0,24}",
        w in 1usize..=24,
        numbers in any::<bool>(),
        tab in 1usize..=8,
        wide in any::<bool>(),
        scroll in any::<bool>(),
    ) {
        let mut o = options(numbers, tab, wide);
        let l = lay(&label, &code, w, &mut o, scroll);
        prop_assert!(framed(&l) || w < 6, "not framed at width {w}: {:?}", texts(&l));
        if framed(&l) {
            let rows = rows(&l, &o);
            prop_assert!(even(&rows), "uneven frame: {rows:?}");
        }
    }
}
