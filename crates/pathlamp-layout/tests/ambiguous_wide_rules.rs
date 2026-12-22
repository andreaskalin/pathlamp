//! With ambiguous characters drawn two cells wide, a heading rule and
//! the frame round a code block stay within the layout width, and every
//! line of one frame is equally wide. Widths are measured by
//! `line_width` with the same options the layout got. The one exception
//! is a row whose code is a single grapheme wider than the room (only
//! `code.block` runs counted), as in `code_wrap_width`.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, layout, line_width};
use pathlamp_text::{AmbiguousWidth, graphemes};
use proptest::prelude::*;

fn options(wide: bool, numbers: bool) -> LayoutOptions {
    let mut o = LayoutOptions {
        code_line_numbers: numbers,
        ..LayoutOptions::default()
    };
    if wide {
        o.width.ambiguous = AmbiguousWidth::Wide;
    }
    o
}

fn lay(md: &str, w: usize, o: &LayoutOptions, glyphs: Glyphs) -> Layout {
    layout(&doc(md), w, o, glyphs)
}

fn widths(l: &Layout, o: &LayoutOptions) -> Vec<usize> {
    l.lines.iter().map(|line| line_width(line, o)).collect()
}

fn glyphs() -> impl Strategy<Value = Glyphs> {
    prop_oneof![Just(Glyphs::Unicode), Just(Glyphs::Basic)]
}

proptest! {
    #[test]
    fn a_rule_is_not_wider_than_the_width_with_ambiguous_wide(
        w in 2usize..=100,
        g in glyphs(),
        marker in prop_oneof![Just("---"), Just("***"), Just("___")],
        heading in any::<bool>(),
    ) {
        let o = options(true, false);
        let md = if heading { "# Title\n\n---\n".to_string() } else { format!("{marker}\n") };
        let l = lay(&md, w, &o, g);
        for (t, n) in texts(&l).iter().zip(widths(&l, &o)) {
            let rule = !t.is_empty() && t.chars().all(|c| "─-=*_━".contains(c));
            prop_assert!(!rule || n <= w, "width {w}: rule {t:?} is {n} wide");
        }
    }

    #[test]
    fn a_code_frame_fits_and_is_even_with_ambiguous_wide(
        code in "[a-d \u{4e2d}]{0,24}",
        label in prop_oneof![Just(""), Just("rust")],
        w in 1usize..=40,
        numbers in any::<bool>(),
        g in glyphs(),
    ) {
        let o = options(true, numbers);
        let l = lay(&format!("```{label}\n{code}\n```"), w, &o, g);
        let mut frame = Vec::new();
        for line in &l.lines {
            let n = line_width(line, &o);
            let code_text: String = line
                .runs
                .iter()
                .filter(|r| r.class == "code.block")
                .map(|r| r.text.as_str())
                .collect();
            let single = graphemes(code_text.trim_matches(' ')).count() == 1;
            let t: String = line.runs.iter().map(|r| r.text.as_str()).collect();
            prop_assert!(
                n <= w || single,
                "width {w}, numbers {numbers}, {g:?}: {t:?} is {n} wide, code {code:?}"
            );
            if !single {
                frame.push((n, t));
            }
        }
        if let Some((first, _)) = frame.first().filter(|_| w >= 6) {
            prop_assert!(
                frame.iter().all(|(n, _)| n == first),
                "width {w}, numbers {numbers}, {g:?}: lines of unequal width {frame:?}"
            );
        }
    }
}

#[test]
fn a_thematic_break_at_an_odd_width_fits_with_ambiguous_wide() {
    let o = options(true, false);
    let l = lay("---\n", 7, &o, Glyphs::Unicode);
    let rule = l
        .lines
        .iter()
        .zip(widths(&l, &o))
        .find(|(line, _)| line.runs.iter().any(|r| r.text.contains('─')))
        .expect("a rule line");
    assert!(rule.1 <= 7, "the rule is {} wide at width 7", rule.1);
}

#[test]
fn a_one_line_block_at_an_odd_width_is_framed_evenly_with_ambiguous_wide() {
    let o = options(true, false);
    let l = lay("```\nab\n```", 7, &o, Glyphs::Unicode);
    let w = widths(&l, &o);
    assert!(w.len() >= 3, "a frame has three lines: {:?}", texts(&l));
    assert!(
        w.iter().all(|&n| n <= 7),
        "wider than 7: {w:?} {:?}",
        texts(&l)
    );
    assert!(
        w.iter().all(|&n| n == w[0]),
        "uneven frame: {w:?} {:?}",
        texts(&l)
    );
}

/// What narrow ambiguous width and the Ascii glyphs drew before: the
/// lines are pinned here as text, so a change of the wide path cannot
/// leak into them.
#[test]
fn narrow_ambiguous_width_and_ascii_glyphs_draw_what_they_drew() {
    let o = options(false, false);
    let unicode = lay("```\nab\n```", 8, &o, Glyphs::Unicode);
    let ascii = lay("```\nab\n```", 8, &o, Glyphs::Ascii);
    let rule = lay("---\n", 7, &o, Glyphs::Unicode);
    let rule_ascii = lay("---\n", 7, &o, Glyphs::Ascii);
    let all = [unicode, ascii, rule, rule_ascii].map(|l| texts(&l));
    for (got, want) in all.iter().zip(EXPECTED) {
        assert_eq!(got.as_slice(), want);
    }
}

const EXPECTED: [&[&str]; 4] = [
    &["┌──────┐", "│ ab   │", "└──────┘"],
    &["+------+", "| ab   |", "+------+"],
    &["─────"],
    &["-----"],
];
