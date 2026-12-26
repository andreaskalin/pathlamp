//! The width asked for, the width a drawing needs, and the same rows for
//! the same input.

mod common;

use common::{DIAGRAMS, Grid, check, drawn};
use pathlamp_draw::{Glyphs, NotDrawn, mermaid_text};

const CHAIN: &str =
    "flowchart LR\n  a[Write] --> b[Check] --> c[Build] --> d[Test] --> e[Pack] --> f[Ship]";

#[test]
fn a_diagram_that_does_not_fit_says_which_width_it_needs() {
    for (name, source) in DIAGRAMS {
        for width in [0, 1, 4] {
            match check(source, width, Glyphs::Unicode) {
                Ok(Err(NotDrawn::TooNarrow { .. })) => {}
                other => panic!("{name} at {width}: {other:?}"),
            }
        }
    }
}

#[test]
fn at_every_width_it_fits_or_says_which_width_it_needs() {
    for (name, source) in DIAGRAMS {
        for width in [7, 12, 20, 30, 40, 60] {
            match check(source, width, Glyphs::Unicode) {
                Ok(Ok(_) | Err(NotDrawn::TooNarrow { .. })) => {}
                other => panic!("{name} at {width}: {other:?}"),
            }
        }
    }
}

/// A gantt diagram is left out: it uses all the width it gets.
#[test]
fn the_width_it_needs_is_no_more_than_it_takes_when_there_is_room() {
    for (name, source) in &DIAGRAMS[..5] {
        let roomy = drawn(source, 500, Glyphs::Unicode).width;
        let Err(NotDrawn::TooNarrow { needs }) = mermaid_text(source, 4, Glyphs::Unicode) else {
            panic!("{name} fits in 4 cells");
        };
        assert!(needs <= roomy, "{name}: needs {needs}, takes {roomy}");
    }
}

#[test]
fn a_wide_diagram_is_laid_out_anew_to_fit() {
    assert!(drawn(CHAIN, 200, Glyphs::Unicode).width > 40);
    let answer = check(CHAIN, 40, Glyphs::Unicode).unwrap();
    let grid = Grid::new(&answer.unwrap());
    let names = ["Write", "Check", "Build", "Test", "Pack", "Ship"];
    for pair in names.windows(2) {
        assert!(grid.joined(pair[0], pair[1]), "{pair:?}\n{grid}");
    }
}

#[test]
fn a_width_of_any_size_can_be_asked_for() {
    let roomy = drawn(CHAIN, 500, Glyphs::Unicode);
    // 65 540 is 4 when it is cut to 16 bits.
    for width in [65_535, 65_540, usize::MAX] {
        assert_eq!(
            mermaid_text(CHAIN, width, Glyphs::Unicode).as_ref(),
            Ok(&roomy)
        );
    }
}

#[test]
fn the_same_input_gives_the_same_rows() {
    for (name, source) in DIAGRAMS {
        for width in [30, 80] {
            let first = mermaid_text(source, width, Glyphs::Unicode);
            assert!(width == 30 || first.is_ok(), "{name}: {first:?}");
            for _ in 0..3 {
                assert_eq!(mermaid_text(source, width, Glyphs::Unicode), first);
            }
            let other_thread =
                std::thread::spawn(move || mermaid_text(source, width, Glyphs::Unicode));
            assert_eq!(other_thread.join().unwrap(), first, "{name}");
        }
    }
}
